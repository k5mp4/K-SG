//! Kinds of anchors, the tension line, smoother joints, and opening and joining
//! contours.
use CurveTarget::{Anchor, Control};
use k_sg_core::*;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn near(a: Point, b: Point) {
    assert!(a.distance(b) < 1e-6, "{a:?} vs {b:?}")
}
/// One path in document coordinates.
fn draw(data: &str, fill: bool) -> (Editor, Id) {
    let mut e = Editor::default();
    let id = add(&mut e, data, fill);
    (e, id)
}
fn add(e: &mut Editor, data: &str, fill: bool) -> Id {
    let paint = if fill {
        "fill='#112233'"
    } else {
        "fill='none' stroke='#112233' stroke-width='3'"
    };
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='400' height='400'><path {paint} d='{data}'/></svg>"
    );
    let mut items: Vec<_> = import_svg(&svg).unwrap().items().cloned().collect();
    items.retain(|i| !i.kind.frame());
    items[0].parent = None;
    e.insert(items, Vec2::ZERO);
    e.primary().unwrap()
}
fn click(e: &mut Editor, at: Point, extend: bool) {
    e.press_points(at, 4., false, false, extend);
    e.finish()
}
fn arms(e: &Editor, id: Id, origin: Point) -> Vec<Point> {
    curve_handles(&e.eval(id).path)
        .into_iter()
        .filter(|h| h.origin.is_some_and(|o| o.distance(origin) < 1e-6))
        .map(|h| h.at)
        .collect()
}
fn reload(e: &Editor) -> Document {
    Document::decode(&e.doc().encode().unwrap()).unwrap()
}
const HILL: &str = "M0 100 C30 50 60 40 100 40 C160 40 180 60 200 100";

#[test]
fn kinds_decide_how_the_other_handle_follows() {
    let c = p(100., 40.);
    for (kind, other) in [
        (AnchorKind::Corner, p(60., 40.)),
        (AnchorKind::Smooth, p(100., 0.)),
        (AnchorKind::Symmetric, p(100., 20.)),
    ] {
        let (mut e, id) = draw(HILL, false);
        click(&mut e, c, false);
        assert_eq!(e.selected_kind(), Some(None));
        e.set_anchor_kind(kind).unwrap();
        assert_eq!(e.selected_kind(), Some(Some(kind)));
        assert_eq!(reload(&e), *e.doc());
        let before = e.doc().clone();
        let start = arms(&e, id, c)[1];
        for finish in [false, true] {
            assert_eq!(
                e.press_curve(start, 4., false, false),
                Some(Control(2, false))
            );
            e.drag_to(p(190., 90.), false, 0.);
            e.drag_to(p(100., 60.), false, 0.);
            let now = arms(&e, id, c);
            near(now[1], p(100., 60.));
            near(now[0], other);
            if finish {
                e.finish()
            } else {
                e.cancel()
            }
            assert_eq!(e.doc() == &before, !finish);
        }
        e.undo();
        assert_eq!(e.doc(), &before);
    }
}
#[test]
fn auto_follows_its_neighbors_until_a_handle_is_touched() {
    let (mut e, id) = draw("M0 100 L100 40 L200 100", false);
    let c = p(100., 40.);
    click(&mut e, c, false);
    e.set_anchor_kind(AnchorKind::Auto).unwrap();
    let level = arms(&e, id, c);
    assert!((level[0].y - 40.).abs() < 1e-6 && (level[1].y - 40.).abs() < 1e-6);
    let before = e.doc().clone();
    e.press_curve(p(200., 100.), 4., false, false);
    e.drag_to(p(200., 200.), false, 0.);
    let [a, b] = arms(&e, id, c)[..] else {
        panic!()
    };
    // Along the line between both neighbors.
    let v = p(200., 200.) - p(0., 100.);
    assert!((b - c).cross(v).abs() < 1e-6 && (c - a).cross(v).abs() < 1e-6);
    e.cancel();
    assert_eq!(e.doc(), &before);
    // A straight line beside the anchor bends without moving other anchors.
    e.press_curve(level[1], 4., false, false);
    e.drag_to(level[1] + Vec2::new(0., 20.), false, 0.);
    e.finish();
    assert_eq!(e.item(id).anchor_kinds[&1], AnchorKind::Smooth);
    e.undo();
    assert_eq!(e.doc(), &before);
}
#[test]
fn kinds_yield_to_locks_and_leave_with_handles() {
    let (mut e, id) = draw(HILL, false);
    let c = p(100., 40.);
    click(&mut e, c, false);
    e.set_anchor_kind(AnchorKind::Corner).unwrap();
    e.toggle_g2().unwrap();
    // A corner cannot be locked, so the lock wins.
    assert!(e.item(id).anchor_kinds.is_empty());
    e.set_anchor_kind(AnchorKind::Symmetric).unwrap();
    assert!(e.item(id).g2_locks.contains(&1));
    assert_eq!(e.selected_junctions()[0].continuity, Continuity::Smooth);
    e.set_anchor_kind(AnchorKind::Corner).unwrap();
    assert!(e.item(id).g2_locks.is_empty());
    e.set_anchor_kind(AnchorKind::Auto).unwrap();
    // Alt and a click remove the handles for good.
    e.press_curve(c, 4., false, true);
    e.finish();
    assert!(arms(&e, id, c).is_empty());
    assert_eq!(e.item(id).anchor_kinds[&1], AnchorKind::Corner);
}
#[test]
fn a_closing_line_can_bend_and_later_contours_keep_their_kinds() {
    let (mut e, id) = draw("M0 0 L100 0 L50 90 Z M200 0 L300 0 L250 90 Z", true);
    click(&mut e, p(300., 0.), false);
    e.set_anchor_kind(AnchorKind::Corner).unwrap();
    click(&mut e, p(0., 0.), false);
    e.set_anchor_kind(AnchorKind::Smooth).unwrap();
    assert_eq!(arms(&e, id, p(0., 0.)).len(), 2);
    let path = &e.eval(id).path;
    let at = |kind| {
        let kinds = &e.item(id).anchor_kinds;
        let (k, _) = kinds.iter().find(|k| *k.1 == kind).unwrap();
        path.elements()[*k].end_point().unwrap()
    };
    near(at(AnchorKind::Corner), p(300., 0.));
    near(at(AnchorKind::Smooth), p(0., 0.));
}
#[test]
fn symmetric_artwork_gets_the_same_kinds() {
    let (mut e, id) = draw("M100 0 L180 60 L160 150 L40 150 L20 60 Z", true);
    e.mirror = true;
    click(&mut e, p(180., 60.), false);
    e.set_anchor_kind(AnchorKind::Smooth).unwrap();
    let (a, b) = (arms(&e, id, p(180., 60.)), arms(&e, id, p(20., 60.)));
    assert_eq!((a.len(), b.len()), (2, 2));
    assert!(
        a.iter()
            .all(|v| b.iter().any(|w| (w.x - 200. + v.x).abs() < 1e-6))
    );
    assert_eq!(e.item(id).anchor_kinds.len(), 2);
}

#[test]
fn the_tension_line_keeps_ends_and_directions() {
    let (mut e, id) = draw("M0 100 C0 60 40 0 100 0", false);
    click(&mut e, p(27.5, 35.), false);
    assert_eq!(e.tension_target(), Some(1));
    let t = e.tunni(1).unwrap();
    let [a, b] = t.tensions().unwrap();
    assert!((a - 0.4).abs() < 1e-9 && (b - 0.6).abs() < 1e-9);
    let before = e.doc().clone();
    for finish in [false, true] {
        assert!(e.press_tunni(p(20., 30.), 1));
        assert_eq!(e.pulling_tunni(), Some(1));
        e.drag_to(p(50., 90.), false, 0.);
        e.drag_to(p(10., 20.), false, 0.);
        let u = e.tunni(1).unwrap();
        assert_eq!(u.ends.map(|v| v.y.round()), [100., 0.]);
        assert!(u.tips[0].x.abs() < 1e-6 && u.tips[1].y.abs() < 1e-6);
        assert!(u.lengths()[0] > 41. && u.lengths()[1] > 61.);
        if finish {
            e.finish()
        } else {
            e.cancel()
        }
        assert_eq!(e.doc() == &before, !finish);
    }
    e.undo();
    assert_eq!(e.doc(), &before);
    click(&mut e, p(27.5, 35.), false);
    e.command(Command::Set(Field::Tension(0), 0.7));
    assert!((e.tunni(1).unwrap().tensions().unwrap()[0] - 0.7).abs() < 1e-9);
    // The selection stays, so the other side can follow.
    e.begin_scrub(Field::Tension(1), 0.6);
    e.drag_to(p(0.2, 0.), false, 0.);
    e.finish();
    assert!((e.tunni(1).unwrap().tensions().unwrap()[1] - 0.8).abs() < 1e-9);
    e.balance(None).unwrap();
    let [a, b] = e.tunni(1).unwrap().tensions().unwrap();
    assert!((a - 0.75).abs() < 1e-9 && (b - 0.75).abs() < 1e-9);
    assert!(e.balance(None).is_err());
    assert_eq!(e.item(id).name, before.items().next().unwrap().name);
}

#[test]
fn harmonize_evens_out_the_curvature_without_a_lock() {
    let (mut e, id) = draw("M0 100 C10 80 60 40 90 40 C100 40 170 60 200 100", false);
    let k = |e: &Editor| junctions(&e.eval(id).path)[0].continuity;
    assert_eq!(k(&e), Continuity::Tangent);
    let before = e.doc().clone();
    assert_eq!(e.harmonize(), Ok(1));
    assert_eq!(k(&e), Continuity::Smooth);
    assert!(e.item(id).g2_locks.is_empty());
    // Only the anchor moved, along the line between the tips.
    let tips = arms(&e, id, junctions(&e.eval(id).path)[0].at);
    near(tips[0], p(60., 40.));
    near(tips[1], p(100., 40.));
    assert!(e.harmonize().is_err());
    e.undo();
    assert_eq!(e.doc(), &before);
    // Corners and straight neighbors stay.
    let (mut e, _) = draw("M0 0 L100 0 C140 0 180 40 180 100 L0 100 Z", true);
    assert!(e.harmonize().is_err());
    // A closed seam holds its anchor in two elements.
    let (mut e, id) = draw(
        "M100 0 C140 0 200 60 200 100 C200 170 0 170 0 100 C0 30 80 0 100 0 Z",
        true,
    );
    assert!(e.harmonize().unwrap() >= 1);
    let seam = junctions(&e.eval(id).path)
        .into_iter()
        .find(|j| j.index == 0);
    assert_eq!(seam.unwrap().continuity, Continuity::Smooth);
}

#[test]
fn opening_leaves_two_ends_and_joining_closes_them() {
    let (mut e, id) = draw("M0 0 L100 0 L100 100 L0 100 Z M20 20 L80 20 L50 80 Z", true);
    let area = kurbo::Shape::area(&e.eval(id).path);
    let before = e.doc().clone();
    click(&mut e, p(100., 100.), false);
    e.open_path().unwrap();
    // The fill and the other contour stay.
    assert_eq!(e.item(id).fill, Some(0x112233));
    let closed = e.eval(id).path.elements().iter();
    assert_eq!(closed.filter(|e| **e == PathEl::ClosePath).count(), 1);
    assert!((kurbo::Shape::area(&e.eval(id).path) - area).abs() < 1e-6);
    let opened = e.doc().clone();
    assert_eq!(e.anchors().len(), 1);
    // One end moves alone.
    e.press_curve(p(100., 100.), 4., false, false);
    e.drag_to(p(130., 120.), false, 0.);
    e.finish();
    let ends = curve_handles(&e.eval(id).path);
    let at = |q: Point| ends.iter().any(|h| h.at.distance(q) < 1e-6);
    assert!(at(p(130., 120.)) && at(p(100., 100.)));
    assert!(e.open_path().is_err());
    e.clear_anchors();
    e.join_paths().unwrap();
    let closed = e.eval(id).path.elements().iter();
    assert_eq!(closed.filter(|e| **e == PathEl::ClosePath).count(), 2);
    e.undo();
    e.undo();
    assert_eq!(e.doc(), &opened);
    e.undo();
    assert_eq!(e.doc(), &before);
}
#[test]
fn joining_two_shapes_keeps_their_other_contours() {
    let mut e = Editor::default();
    let a = add(&mut e, "M0 0 L50 0 M0 50 L40 50 L40 90 Z", false);
    let b = add(&mut e, "M90 0 L60 0 M60 50 L99 50 L99 90 Z", false);
    let before = e.doc().clone();
    e.select(Some(a), false);
    e.select(Some(b), true);
    e.join_paths().unwrap();
    assert_eq!(e.doc().items().count(), 1);
    let path = &e.eval(a).path;
    let count = |f: fn(&PathEl) -> bool| path.elements().iter().filter(|e| f(e)).count();
    assert_eq!(count(|e| matches!(e, PathEl::MoveTo(_))), 3);
    assert_eq!(count(|e| *e == PathEl::ClosePath), 2);
    assert_eq!(path.elements()[..4].len(), 4);
    near(path.elements()[3].end_point().unwrap(), p(90., 0.));
    e.undo();
    assert_eq!(e.doc(), &before);
    // The chosen ends decide, also inside of one path.
    let (mut e, id) = draw("M0 0 L50 0 M60 0 L90 0 M0 50 L90 50", false);
    click(&mut e, p(90., 0.), false);
    click(&mut e, p(90., 50.), true);
    assert_eq!(e.anchors().len(), 2);
    e.join_paths().unwrap();
    let path = &e.eval(id).path;
    let line = path.segments().any(|s| {
        use kurbo::ParamCurve;
        let (a, b) = (s.start(), s.end());
        (a.x - 90.).abs() + (b.x - 90.).abs() < 1e-6 && (a.y - b.y).abs() > 49.
    });
    assert!(line, "{path:?}");
    // One end alone closes its own contour.
    let (mut e, id) = draw("M0 0 L50 0 M100 0 L200 0 L200 80 L110 5", false);
    click(&mut e, p(100., 0.), false);
    e.join_paths().unwrap();
    let path = &e.eval(id).path;
    let closed = path.elements().iter().filter(|e| **e == PathEl::ClosePath);
    assert_eq!(closed.count(), 1);
    // A lone line cannot close.
    click(&mut e, p(0., 0.), false);
    assert!(matches!(e.anchors(), [_]) && e.join_paths().is_err());
    assert!(e.curve_at(p(0., 0.), 1.) == Some(Anchor(0)));
}

#[test]
fn an_inspection_runs_only_when_asked() {
    let (mut e, id) = draw("M0 100 C200 0 0 0 200 100 L200 200 L190 110 L0 200 Z", true);
    assert!(e.report().is_none());
    assert!(e.inspect().unwrap().problems.len() >= 2);
    let before = e.doc().clone();
    assert!(e.report().unwrap().is_some());
    // Any change makes it old, and it does not start again by itself.
    e.nudge(Vec2::new(1., 0.), false);
    assert!(e.report().unwrap().is_none());
    assert!(e.fix_problem(0).is_err());
    e.undo();
    assert!(e.report().unwrap().is_some());
    let find = |e: &Editor, kind| {
        let r = e.report().unwrap().unwrap();
        r.problems.iter().position(|p| p.kind == kind).unwrap()
    };
    let k = find(&e, ProblemKind::Tight);
    e.fix_problem(k).unwrap();
    let left = &e.report().unwrap().unwrap().problems;
    assert!(left.iter().all(|p| p.kind != ProblemKind::Tight));
    e.undo();
    assert_eq!(e.doc(), &before);
    // Both sides of a narrow turn are one place, and are fixed together.
    let valley = "M0 200 C40 200 92 100 100 100 C108 100 160 200 200 200 L200 0 L0 0 Z";
    let (mut v, _) = draw(valley, true);
    let tight = |e: &Editor| {
        let r = e.report().unwrap().unwrap();
        let tight = r.problems.iter().filter(|p| p.kind == ProblemKind::Tight);
        tight.count()
    };
    v.inspect().unwrap();
    assert_eq!(tight(&v), 1);
    let k = find(&v, ProblemKind::Tight);
    v.fix_problem(k).unwrap();
    assert_eq!(tight(&v), 0);
    // An accepted place is saved and stays accepted when the shape moves.
    e.inspect().unwrap();
    let k = find(&e, ProblemKind::Spike);
    e.keep_problem(k).unwrap();
    e.nudge(Vec2::new(50., 20.), false);
    let mut e = Editor::new(reload(&e));
    e.select(Some(id), false);
    let kept = |e: &mut Editor| {
        let r = e.inspect().unwrap();
        let all = r.problems.iter().filter(|p| p.kind == ProblemKind::Spike);
        all.map(|p| p.kept).collect::<Vec<_>>()
    };
    assert!(kept(&mut e).contains(&true));
    let k = find(&e, ProblemKind::Spike);
    e.keep_problem(k).unwrap();
    assert!(!kept(&mut e).contains(&true));
    e.close_report();
    assert!(e.report().is_none());
}

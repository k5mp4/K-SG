//! Making shapes symmetric, moving the axis, and keeping the symmetry.
use SymmetryKind::{Mirror, Radial};
use k_sg_core::*;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn draw(svg: &str) -> (Editor, Id) {
    let path = BezPath::from_svg(svg).unwrap();
    let r = kurbo::Shape::bounding_box(&path);
    let unit = Affine::new([r.width(), 0., 0., r.height(), r.x0, r.y0]).inverse();
    let mut e = Editor::default();
    e.insert(vec![Item::new(Kind::Path(unit * path), r, INK)], Vec2::ZERO);
    let id = e.selected()[0];
    (e, id)
}
fn anchors(e: &Editor, id: Id) -> Vec<Point> {
    let handles = curve_handles(&e.eval(id).path);
    let own = handles.iter().filter(|h| h.origin.is_none());
    own.map(|h| h.at).collect()
}
fn has(all: &[Point], q: Point) -> bool {
    all.iter().any(|a| a.distance(q) < 1e-6)
}
#[track_caller]
fn assert_symmetric(e: &Editor, id: Id) {
    let axis = e.symmetry_axis().expect("no symmetry");
    let points: Vec<_> = curve_handles(&e.eval(id).path)
        .iter()
        .map(|h| h.at)
        .collect();
    let map = axis.symmetry().affine();
    for &a in &points {
        let q = map * a;
        assert!(points.iter().any(|b| b.distance(q) < 1e-5), "{a:?} → {q:?}")
    }
}
#[track_caller]
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}")
}
/// Two sides of different width, with a notch on the left.
const LOPSIDED: &str = "M0 0 L200 0 L160 100 L200 200 L0 200 L40 120 L40 80 Z";
const BLOB: &str =
    "M100 0 C160 0 220 40 200 100 C190 160 150 210 100 200 C40 190 -10 150 0 90 C5 40 50 0 100 0 Z";

#[test]
fn the_side_under_the_pointer_stays() {
    let (mut e, id) = draw(LOPSIDED);
    let before = e.eval(id).path.clone();
    let plan = e.plan_symmetry(Mirror, 6, p(20., 100.)).unwrap();
    assert_eq!(e.eval(id).path, before);
    e.make_symmetric(Mirror, 6, p(20., 100.)).unwrap();
    assert_symmetric(&e, id);
    let all = anchors(&e, id);
    assert_eq!(plan.0.angle(), 90.);
    for q in [(0., 0.), (40., 80.), (160., 80.), (200., 200.)] {
        assert!(has(&all, p(q.0, q.1)), "{q:?} {all:?}")
    }
    // The lines across the axis need no anchor there.
    assert_eq!(all.len(), 8);
    e.undo();
    assert_eq!(e.eval(id).path, before);
    assert!(e.symmetry_axis().is_none());
    e.make_symmetric(Mirror, 6, p(190., 100.)).unwrap();
    let all = anchors(&e, id);
    assert!(has(&all, p(40., 100.)) && has(&all, p(160., 100.)));
    // Above and below, the axis lies flat.
    e.undo();
    e.make_symmetric(Mirror, 6, p(100., 10.)).unwrap();
    close(e.symmetry_axis().unwrap().angle(), 0.);
    assert_symmetric(&e, id);
    let copy = Document::decode(&e.doc().encode().unwrap()).unwrap();
    assert_eq!(&copy, e.doc());
}
#[test]
fn curves_cross_the_axis_smoothly() {
    let (mut e, id) = draw(BLOB);
    e.make_symmetric(Mirror, 6, p(10., 100.)).unwrap();
    assert_symmetric(&e, id);
    let on_axis = e.symmetry_axis().unwrap().at.x;
    let path = &e.eval(id).path;
    let joints: Vec<_> = junctions(path)
        .into_iter()
        .filter(|j| (path.elements()[j.index].end_point().unwrap().x - on_axis).abs() < 1e-6)
        .collect();
    assert_eq!(joints.len(), 2);
    assert!(joints.iter().all(|j| j.continuity != Continuity::Corner));
}
#[test]
fn counters_and_open_lines() {
    // An E becomes a frame with two holes.
    let (mut e, id) = draw(
        "M0 0 L100 0 L100 20 L20 20 L20 90 L100 90 L100 110 L20 110 L20 180 L100 180 L100 200 L0 200 Z",
    );
    e.make_symmetric(Mirror, 6, p(5., 100.)).unwrap();
    assert_symmetric(&e, id);
    let path = &e.eval(id).path;
    let closed = path.iter().filter(|e| *e == PathEl::ClosePath).count();
    assert_eq!(closed, 3);
    assert_eq!(kurbo::Shape::winding(path, p(50., 50.)), 0);
    assert_ne!(kurbo::Shape::winding(path, p(50., 10.)), 0);
    // Half a line continues on the other side.
    let (mut e, id) = draw("M0 0 L60 40 L100 40 L140 90");
    e.make_symmetric(Mirror, 6, p(5., 45.)).unwrap();
    let el = e.eval(id).path.elements().to_vec();
    assert_eq!(el.len(), 4);
    assert!(matches!(el[0], PathEl::MoveTo(q) if q.distance(p(0., 0.)) < 1e-9));
    assert!(matches!(el[3], PathEl::LineTo(q) if q.distance(p(140., 0.)) < 1e-9));
}
#[test]
fn points_follow_and_the_relation_is_kept() {
    let (mut e, id) = draw(LOPSIDED);
    e.make_symmetric(Mirror, 6, p(20., 100.)).unwrap();
    // Without the general switch.
    assert!(!e.mirror);
    e.press_points(p(160., 80.), 1., false, false, false);
    e.drag_to(p(150., 60.), false, 0.);
    e.finish();
    assert_symmetric(&e, id);
    assert!(has(&anchors(&e, id), p(50., 60.)));
    assert!(e.mirroring().is_none_or(|m| m.kept));
    // Two images chosen together cannot leave the axis.
    e.press_points(p(150., 60.), 1., false, false, false);
    e.finish();
    e.press_points(p(50., 60.), 1., false, false, true);
    e.finish();
    e.nudge_points(Vec2::new(7., 5.), false);
    assert_symmetric(&e, id);
    assert!(has(&anchors(&e, id), p(50., 65.)));
    // Everything together moves the axis.
    e.select_all_anchors();
    e.nudge_points(Vec2::new(30., 0.), false);
    assert_symmetric(&e, id);
    close(e.symmetry_axis().unwrap().at.x, 130.);
    e.release_symmetry();
    assert!(e.symmetry_axis().is_none());
}
#[test]
fn pulling_the_axis_changes_the_width() {
    let (mut e, id) = draw("M0 0 L100 0 L130 60 L100 150 L0 150 Z");
    e.make_symmetric(Mirror, 6, p(2., 75.)).unwrap();
    let start = e.eval(id).path.clone();
    let width = e.eval(id).rect.width();
    let [top, _] = e.axis_grips(1.)[..] else {
        panic!()
    };
    assert!(e.press_axis(top, 1.));
    e.drag_to(top + Vec2::new(10., 3.), false, 0.);
    close(e.eval(id).rect.width(), width + 20.);
    e.drag_to(top + Vec2::new(25., 90.), false, 0.);
    close(e.eval(id).rect.width(), width + 50.);
    close(e.eval(id).rect.x0, 0.);
    close(e.eval(id).rect.y1, 150.);
    assert_symmetric(&e, id);
    e.cancel();
    assert_eq!(e.eval(id).path, start);
    e.press_axis(top, 1.);
    e.drag_to(top + Vec2::new(25., 0.), false, 0.);
    e.finish();
    e.undo();
    assert_eq!(e.eval(id).path, start);
    // It stops before the part that stays.
    e.press_axis(top, 1.);
    e.drag_to(top - Vec2::new(500., 0.), false, 0.);
    assert!(e.eval(id).rect.width() > 1.);
    assert_symmetric(&e, id);
}
#[test]
fn points_on_the_axis_move_with_it() {
    // A roof with its tip on the axis.
    let (mut e, id) = draw("M0 100 L50 0 L100 90 L100 150 L0 150 Z");
    e.make_symmetric(Mirror, 6, p(5., 75.)).unwrap();
    assert!(has(&anchors(&e, id), p(50., 0.)));
    let grip = e.axis_grips(1.)[0];
    e.press_axis(grip, 1.);
    e.drag_to(grip + Vec2::new(20., 0.), false, 0.);
    e.finish();
    let all = anchors(&e, id);
    assert!(has(&all, p(70., 0.)) && has(&all, p(140., 100.)) && has(&all, p(0., 100.)));
    e.command(Command::Set(Field::AxisAngle, 80.));
    close(e.symmetry_axis().unwrap().angle(), 80.);
    assert_symmetric(&e, id);
    assert!(has(&anchors(&e, id), p(0., 100.)));
}
#[test]
fn a_half_turn() {
    let (mut e, id) = draw(BLOB);
    e.make_symmetric(SymmetryKind::Point, 6, p(100., 20.))
        .unwrap();
    assert_symmetric(&e, id);
    let Symmetry::Point(c) = e.symmetry_axis().unwrap().symmetry() else {
        panic!()
    };
    let a = anchors(&e, id)[0];
    e.press_points(a, 1., false, false, false);
    e.drag_to(a + Vec2::new(9., -5.), false, 0.);
    e.finish();
    assert_symmetric(&e, id);
    close(e.symmetry_axis().unwrap().at.distance(c), 0.);
}
fn petals(count: u32) -> (Editor, Id) {
    // Five uneven spikes.
    let mut path = BezPath::new();
    for k in 0..10 {
        let angle = f64::from(k) * 36_f64.to_radians();
        let r = if k % 2 == 0 {
            100. + 6. * f64::from(k)
        } else {
            50.
        };
        let q = p(200., 200.) + Vec2::from_angle(angle) * r;
        if k == 0 {
            path.move_to(q)
        } else {
            path.line_to(q)
        }
    }
    path.close_path();
    let (mut e, id) = draw(&path.to_svg());
    e.make_symmetric(Radial, count, p(400., 200.)).unwrap();
    (e, id)
}
#[test]
fn one_petal_changes_all() {
    let (mut e, id) = petals(5);
    assert_symmetric(&e, id);
    let n = anchors(&e, id).len();
    assert_eq!(n % 5, 0);
    let c = e.symmetry_axis().unwrap().at;
    let far = |e: &Editor| {
        let all = anchors(e, id);
        let top = all.iter().map(|q| q.distance(c)).fold(0., f64::max);
        (
            top,
            all.into_iter()
                .filter(|q| q.distance(c) > top - 1e-6)
                .collect::<Vec<_>>(),
        )
    };
    let (r, tips) = far(&e);
    assert_eq!(tips.len(), 5);
    let start = e.eval(id).path.clone();
    let out = (tips[2] - c) * 0.3;
    e.press_points(tips[2], 1., false, false, false);
    e.drag_to(tips[2] + out, false, 0.);
    assert_symmetric(&e, id);
    let (new, tips) = far(&e);
    close(new, r * 1.3);
    assert_eq!(tips.len(), 5);
    e.cancel();
    assert_eq!(e.eval(id).path, start);
    // A new point, a round corner and a deletion happen everywhere.
    let path = e.eval(id).path.clone();
    let seg = path.get_seg(1).unwrap();
    let q = kurbo::ParamCurve::eval(&seg, 0.4);
    e.press_points(q, 1., true, false, false);
    e.finish();
    assert_eq!(anchors(&e, id).len(), n + 5);
    assert_symmetric(&e, id);
    assert!(anchors(&e, id)[..].iter().any(|a| a.distance(q) < 1e-6));
    let k = e.anchors()[0];
    let at = e.eval(id).path.elements()[k].end_point().unwrap();
    assert!(at.distance(q) < 1e-6);
    e.delete_points();
    assert_eq!(anchors(&e, id).len(), n);
    assert_symmetric(&e, id);
    let tip = far(&e).1[0];
    let el = e.eval(id).path.elements().to_vec();
    let k = el
        .iter()
        .position(|e| e.end_point().is_some_and(|q| q.distance(tip) < 1e-6));
    e.command(Command::Set(Field::Fillet(k.unwrap()), 5.));
    assert!(e.symmetry_axis().is_some());
    assert_symmetric(&e, id);
}
#[test]
fn the_count_changes_later() {
    let (mut e, id) = petals(5);
    let start = e.eval(id).path.clone();
    let c = e.symmetry_axis().unwrap().at;
    let n = anchors(&e, id).len();
    e.begin_scrub(Field::SymmetryCount, 5.);
    for x in [1., 2., 3., 2.] {
        e.drag_to(p(x, 0.), false, 0.);
        assert_symmetric(&e, id)
    }
    e.finish();
    assert_eq!(e.symmetry_axis().unwrap().count, 7);
    assert_eq!(anchors(&e, id).len(), n / 5 * 7);
    assert!(e.symmetry_axis().unwrap().at.distance(c) < 1e-6);
    e.command(Command::Set(Field::SymmetryCount, 5.));
    assert_eq!(anchors(&e, id).len(), n);
    let (a, b) = (anchors(&e, id), {
        let handles = curve_handles(&start);
        handles
            .iter()
            .filter(|h| h.origin.is_none())
            .map(|h| h.at)
            .collect::<Vec<_>>()
    });
    assert!(a.iter().all(|&q| has(&b, q)));
    e.undo();
    e.undo();
    assert_eq!(e.eval(id).path, start);
}
#[test]
fn it_survives_moving_turning_and_flipping() {
    let (mut e, id) = draw(LOPSIDED);
    e.make_symmetric(Mirror, 6, p(20., 100.)).unwrap();
    e.nudge(Vec2::new(40., 10.), false);
    assert_symmetric(&e, id);
    e.flip(false).unwrap();
    assert_symmetric(&e, id);
    e.command(Command::Set(Field::W, 300.));
    assert_symmetric(&e, id);
    let r = e.eval(id).rect;
    let start = p(r.x1 + 12., r.y1 + 12.);
    assert!(e.press_turn(start, 1.));
    let turn = Affine::rotate_about(30_f64.to_radians(), r.center());
    e.drag_to(turn * start, false, 0.);
    e.finish();
    assert_symmetric(&e, id);
    let angle = e.symmetry_axis().unwrap().angle();
    assert!(
        (angle - 120.).abs() < 1e-6 || (angle - 60.).abs() < 1e-6,
        "{angle}"
    );
    // Squeezing a tilted one ends it.
    e.command(Command::Set(Field::W, 100.));
    assert!(e.symmetry_axis().is_none());
}
#[test]
fn symmetry_and_relations_work_together() {
    let (mut e, id) = draw(
        "M0 0 L50 0 L50 80 L150 80 L150 0 L190 0 L190 200 L150 200 L150 120 L50 120 L50 200 L0 200 Z",
    );
    e.make_symmetric(Mirror, 6, p(5., 100.)).unwrap();
    e.select_all_anchors();
    e.relate(RelationKind::EqualWidth).unwrap();
    let x = |e: &Editor| anchors(e, id);
    // The inner side of the left stem.
    e.press_points(p(50., 20.), 1., false, false, false);
    e.drag_to(p(60., 20.), false, 0.);
    e.finish();
    assert_symmetric(&e, id);
    let all = x(&e);
    let r = e.eval(id).rect;
    close(r.x0, 0.);
    assert!(all.iter().any(|q| (q.x - 60.).abs() < 1e-6), "{all:?}");
    assert!(e.relation_marks().iter().all(|m| !m.broken));
}

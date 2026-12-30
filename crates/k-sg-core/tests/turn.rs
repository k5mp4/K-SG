//! Turning a selection at its corners, drawing from the center, and removing
//! handles with a click.
use CurveTarget::{Anchor, Control};
use k_sg_core::*;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn place(kind: Kind, r: Rect) -> (Editor, Id) {
    let mut e = Editor::default();
    e.insert(vec![Item::new(kind, r, INK)], Vec2::ZERO);
    let id = e.primary().unwrap();
    (e, id)
}
fn same(a: &BezPath, b: &BezPath) {
    assert_eq!(a.elements().len(), b.elements().len());
    for (a, b) in a.iter().zip(b.iter()) {
        if let (Some(a), Some(b)) = (a.end_point(), b.end_point()) {
            assert!(a.distance(b) < 1e-6, "{a:?} vs {b:?}")
        }
    }
}

#[test]
fn the_area_outside_a_corner_turns() {
    let (e, _) = place(
        Kind::Rectangle { radius: 0. },
        Rect::new(100., 100., 300., 200.),
    );
    for (x, y, turns) in [
        (312., 212., true),
        (88., 88., true),
        (300., 215., true),
        // The corner itself resizes, and the inside moves.
        (304., 204., false),
        (285., 185., false),
        (330., 230., false),
        (200., 212., false),
    ] {
        assert_eq!(e.turn_at(p(x, y), 1.), turns, "{x} {y}");
    }
    // The distance is measured on the screen.
    assert!(!e.turn_at(p(312., 212.), 4.));
    let (frame, _) = place(Kind::Frame { clip: true }, Rect::new(0., 0., 100., 100.));
    assert!(!frame.turn_at(p(110., 110.), 1.));
}

#[test]
fn turning_a_shape_rotates_it_around_its_center() {
    let r = Rect::new(100., 100., 300., 200.);
    let star = Radial {
        count: 5,
        ..Default::default()
    };
    for (kind, r, keeps) in [
        (Kind::Rectangle { radius: 12. }, r, false),
        (Kind::Ellipse, r, false),
        (Kind::Radial(star), Rect::new(100., 100., 300., 300.), true),
        (Kind::Radial(star), r, false),
    ] {
        let (mut e, id) = place(kind, r);
        let before = e.doc().clone();
        let old = e.eval(id).path.clone();
        let c = r.center();
        let start = p(r.x1 + 10., r.y1 + 10.);
        let v = start - c;
        for finish in [false, true] {
            assert!(e.press_turn(start, 1.));
            e.drag_to(p(0., 0.), false, 0.);
            e.drag_to(c + Vec2::new(-v.y, v.x) * 2., false, 0.);
            let turn = Affine::rotate_about(std::f64::consts::FRAC_PI_2, c);
            same(&(turn * old.clone()), &e.eval(id).path);
            assert_eq!(matches!(e.item(id).kind, Kind::Radial(_)), keeps);
            if finish {
                e.finish();
                e.undo()
            } else {
                e.cancel()
            }
            assert_eq!(e.doc(), &before)
        }
        // Shift turns in steps of 15 degrees.
        assert!(e.press_turn(start, 1.));
        e.drag_to(Affine::rotate_about(0.3, c) * start, true, 0.);
        assert!((e.pivoting().unwrap().1 - 15.).abs() < 1e-9);
        e.cancel();
    }
}

#[test]
fn several_shapes_turn_together_inside_a_frame() {
    let mut e = Editor::default();
    e.create(p(50., 40.), Kind::Frame { clip: true }, 0xffffff);
    e.drag_to(p(700., 600.), false, 0.);
    e.finish();
    let mut ids = vec![];
    for (x, kind) in [
        (100., Kind::Radial(Radial::default())),
        (300., Kind::Ellipse),
        (450., Kind::Rectangle { radius: 0. }),
    ] {
        e.create(p(x, 200.), kind, INK);
        e.drag_to(p(x + 80., 280.), false, 0.);
        e.finish();
        ids.push(e.primary().unwrap());
        assert!(e.item(ids[0]).parent.is_some());
    }
    for &id in &ids[..2] {
        e.select(Some(id), true)
    }
    assert_eq!(e.selected().len(), 3);
    let before = e.doc().clone();
    let old: Vec<_> = ids.iter().map(|&id| e.eval(id).path.clone()).collect();
    let r = e.bounds(true).unwrap();
    let start = p(r.x1 + 10., r.y0 - 10.);
    let turn = Affine::rotate_about(0.7, r.center());
    assert!(e.press_turn(start, 1.));
    e.drag_to(turn * start, false, 0.);
    e.finish();
    // The radial shape is made of straight and curved parts around its center.
    same(&(turn * old[0].clone()), &e.eval(ids[0]).path);
    same(&(turn * old[2].clone()), &e.eval(ids[2]).path);
    let center = e.eval(ids[1]).rect.center();
    assert!(center.distance(turn * p(340., 240.)) < 1e-6);
    assert!(matches!(e.item(ids[1]).kind, Kind::Ellipse));
    e.undo();
    assert_eq!(e.doc(), &before);
}

#[test]
fn a_shape_can_be_drawn_from_its_center() {
    for kind in [Kind::Rectangle { radius: 0. }, Kind::Ellipse] {
        let mut e = Editor::default();
        let empty = e.doc().clone();
        e.create(p(100., 100.), kind, INK);
        assert!(e.creating());
        e.create_from_center(true);
        e.drag_to(p(130., 80.), false, 0.);
        let rect = |e: &Editor| e.eval(e.primary().unwrap()).rect;
        assert_eq!(rect(&e), Rect::new(70., 80., 130., 120.));
        // Equal sides, and back to a corner without moving.
        e.drag_to(p(130., 80.), true, 0.);
        assert_eq!(rect(&e), Rect::new(70., 70., 130., 130.));
        e.create_from_center(false);
        e.drag_to(p(130., 80.), false, 0.);
        assert_eq!(rect(&e), Rect::new(100., 80., 130., 100.));
        e.create_from_center(true);
        e.drag_to(p(120., 110.), false, 0.);
        e.finish();
        assert!(!e.creating());
        assert_eq!(rect(&e), Rect::new(80., 90., 120., 110.));
        e.undo();
        assert_eq!(e.doc().items().count(), 0);
        e.create(p(0., 0.), Kind::Ellipse, INK);
        e.create_from_center(true);
        e.drag_to(p(50., 50.), false, 0.);
        e.cancel();
        assert_eq!(e.doc().items().count(), empty.items().count());
    }
}

const ARCH: &str = "M100 300 C100 200 200 120 300 120 C420 120 500 200 620 260";
fn arch() -> (Editor, Id) {
    let kind = Kind::Path(Affine::scale(0.001) * BezPath::from_svg(ARCH).unwrap());
    place(kind, Rect::new(0., 0., 1000., 1000.))
}
fn handles(e: &Editor, id: Id) -> Vec<CurveTarget> {
    let all = curve_handles(&e.eval(id).path);
    all.iter()
        .filter(|h| h.origin.is_some())
        .map(|h| h.target)
        .collect()
}

#[test]
fn selection_modes_filter_hits_and_drag_as_one_edit() {
    for mode in [
        SelectionMode::Vertex,
        SelectionMode::Edge,
        SelectionMode::Face,
    ] {
        let (mut e, id) = arch();
        e.selection_mode = mode;
        let before = e.doc().clone();
        let at = p(300., 120.);
        assert_eq!(e.curve_at(p(200., 120.), 1.), None);
        for cancel in [true, false] {
            match mode {
                SelectionMode::Vertex => {
                    assert_eq!(e.press_curve(at, 1., false, false), Some(Anchor(1)));
                    assert_eq!(e.anchors(), &[1]);
                }
                SelectionMode::Edge => {
                    assert!(matches!(
                        e.press_curve(at, 1., false, false),
                        Some(CurveTarget::Segment(..))
                    ));
                    assert_eq!(e.anchors().len(), 2);
                }
                SelectionMode::Face => {
                    assert_eq!(e.curve_at(at, 1.), None);
                    e.press(at, 1., false);
                    assert_eq!(e.primary(), Some(id));
                    assert!(e.anchors().is_empty());
                }
                _ => unreachable!(),
            }
            e.drag_to(at + Vec2::new(35., 17.), false, 0.);
            assert_ne!(e.doc(), &before);
            if cancel {
                e.cancel()
            } else {
                e.finish();
                e.undo()
            }
            assert_eq!(e.doc(), &before);
        }
    }
}

#[test]
fn shift_clicks_add_and_remove_edges() {
    let square = BezPath::from_svg("M0 0 L1 0 L1 1 L0 1 Z").unwrap();
    let (mut e, _) = place(Kind::Path(square), Rect::new(0., 0., 100., 100.));
    e.selection_mode = SelectionMode::Edge;
    let (top, right, left) = (p(50., 0.), p(100., 50.), p(0., 50.));
    let click = |e: &mut Editor, at, extend| {
        e.press_points(at, 1., false, false, extend);
        e.finish();
        e.anchors().to_vec()
    };
    assert_eq!(click(&mut e, top, false), [0, 1]);
    assert_eq!(click(&mut e, right, true), [0, 1, 2]);
    assert_eq!(click(&mut e, right, true), [0, 1]);
    // The closing edge runs from the last point back to the first.
    assert_eq!(click(&mut e, left, true), [0, 1, 3]);

    let before = e.doc().clone();
    let bounds = e.bounds(true);
    for cancel in [true, false] {
        e.press_curve(top, 1., false, false);
        e.drag_to(top + Vec2::new(0., -20.), false, 0.);
        assert_ne!(e.bounds(true), bounds);
        assert_eq!(e.anchors(), [0, 1, 3]);
        if cancel {
            e.cancel()
        } else {
            e.finish();
            e.undo()
        }
        assert_eq!(e.doc(), &before);
    }
    e.select_all_anchors();
    assert_eq!(click(&mut e, top, true), [2, 3]);
}

#[test]
fn an_alt_click_removes_the_handles_of_a_point() {
    let (mut e, id) = arch();
    e.press_points(p(300., 120.), 1., false, false, false);
    e.finish();
    e.toggle_g2().unwrap();
    let before = e.doc().clone();
    // A hand may shake a little, but a real drag still pulls handles.
    e.press_points(p(300., 120.), 1., false, true, false);
    e.drag_to(p(301., 120.), false, 0.);
    e.finish();
    assert_eq!(handles(&e, id), [Control(1, false), Control(2, true)]);
    assert!(e.item(id).g2_locks.is_empty());
    assert_eq!(e.anchors(), [1]);
    e.undo();
    assert_eq!(e.doc(), &before);
    e.press_points(p(300., 120.), 1., false, true, false);
    e.drag_to(p(340., 100.), false, 0.);
    e.drag_to(p(300., 120.), false, 0.);
    e.finish();
    assert_eq!(e.doc(), &before);
    e.press_points(p(300., 120.), 1., false, true, false);
    e.cancel();
    assert_eq!(e.doc(), &before);
}

#[test]
fn an_alt_click_on_a_selected_point_straightens_all_selected() {
    let (mut e, id) = arch();
    let before = e.doc().clone();
    e.select_all_anchors();
    let hit = e.press_points(p(300., 120.), 1., false, true, false);
    assert_eq!(hit, Some(Anchor(1)));
    e.finish();
    assert!(handles(&e, id).is_empty());
    assert_eq!(e.anchors(), [0, 1, 2]);
    let el = e.eval(id).path.elements().to_vec();
    assert!(matches!(el[1], PathEl::LineTo(_)));
    e.undo();
    assert_eq!(e.doc(), &before);
    // A closed shape becomes a polygon of its points.
    let (mut e, id) = place(Kind::Ellipse, Rect::new(0., 0., 200., 100.));
    let before = e.doc().clone();
    e.select_all_anchors();
    let n = e.anchors().len();
    e.press_points(p(200., 50.), 1., false, true, false);
    e.finish();
    assert!(handles(&e, id).is_empty());
    assert_eq!(e.point_count(), Some(n));
    assert_eq!(e.eval(id).rect, Rect::new(0., 0., 200., 100.));
    e.undo();
    assert_eq!(e.doc(), &before);
}

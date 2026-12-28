//! Erasing pieces of lines, and rotations with a number or a smooth crossing.
use k_sg_core::*;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn load(paths: &[(&str, bool)]) -> (Editor, Vec<Id>) {
    let mut all = String::new();
    for (d, fill) in paths {
        let paint = if *fill {
            "fill='#123456'"
        } else {
            "fill='none' stroke='#123456' stroke-width='4'"
        };
        all += &format!("<path {paint} d='{d}'/>");
    }
    let svg =
        format!("<svg xmlns='http://www.w3.org/2000/svg' width='400' height='400'>{all}</svg>");
    let mut items: Vec<_> = import_svg(&svg).unwrap().items().cloned().collect();
    items.retain(|i| !i.kind.frame());
    for i in &mut items {
        i.parent = None
    }
    let mut e = Editor::default();
    e.insert(items, Vec2::ZERO);
    let ids = e.selected().to_vec();
    (e, ids)
}
fn erase(e: &mut Editor, from: Point, to: Point) -> bool {
    let hit = e.press_region(from, 1., true).unwrap();
    if hit {
        e.drag_to(to, false, 0.);
        assert!(!e.erasing_strands().is_empty());
        e.finish()
    }
    hit
}
fn length(e: &Editor, id: Id) -> f64 {
    kurbo::Shape::perimeter(&e.eval(id).path, 1e-3)
}

#[test]
fn a_line_loses_only_the_piece_beyond_a_crossing() {
    let grid = [
        ("M0 50 L200 50", false),
        ("M0 150 L200 150", false),
        ("M50 0 L50 200", false),
        ("M150 0 L150 200", false),
    ];
    let (mut e, ids) = load(&grid);
    e.refresh_regions();
    assert_eq!(e.strands().len(), 12);
    let before = e.doc().clone();
    assert!(erase(&mut e, p(20., 50.), p(20., 50.)));
    assert!((length(&e, ids[0]) - 150.).abs() < 1e-6);
    assert_eq!(e.eval(ids[0]).path.elements().len(), 2);
    // The middle leaves two pieces of the same object.
    e.refresh_regions();
    assert!(erase(&mut e, p(50., 100.), p(50., 101.)));
    assert_eq!(e.eval(ids[2]).path.elements().len(), 4);
    assert!((length(&e, ids[2]) - 100.).abs() < 1e-6);
    e.undo();
    e.undo();
    assert_eq!(e.doc(), &before);
    // One stroke across several pieces is one step.
    e.refresh_regions();
    assert!(e.press_region(p(100., 50.), 1., true).unwrap());
    e.drag_to(p(100., 150.), false, 0.);
    assert_eq!(e.erasing_strands().len(), 2);
    e.cancel();
    assert_eq!(e.doc(), &before);
    // Without Alt, areas between lines are still areas.
    e.refresh_regions();
    assert!(!e.press_region(p(20., 50.), 1., false).unwrap());
}
#[test]
fn a_closed_line_opens_and_filled_shapes_keep_their_areas() {
    let (mut e, ids) = load(&[
        ("M50 50 L150 50 L150 150 L50 150 Z", false),
        ("M0 100 L200 100", false),
    ]);
    e.refresh_regions();
    assert!(erase(&mut e, p(100., 50.), p(100., 50.)));
    let path = &e.eval(ids[0]).path;
    assert!(!path.elements().contains(&PathEl::ClosePath));
    assert!((length(&e, ids[0]) - 200.).abs() < 1e-6);
    let (mut e, ids) = load(&[
        ("M50 50 L150 50 L150 150 L50 150 Z", true),
        ("M0 100 L200 100", false),
    ]);
    e.refresh_regions();
    assert_eq!(e.strands().len(), 3);
    assert!(e.press_region(p(100., 70.), 1., true).unwrap());
    e.finish();
    let r = e.eval(ids[0]).rect;
    assert!((r.height() - 50.).abs() < 1e-6 && r.y0 > 99.);
    assert_eq!(e.doc().items().count(), 2);
}

const EIGHT: &str = "M100 100 C130 60 150 0 100 0 C50 0 70 60 100 100 C130 140 150 200 100 200 C50 200 70 140 100 100 Z";
fn bends(e: &Editor, id: Id) -> Vec<f64> {
    let joints = junctions(&e.eval(id).path);
    let here = joints
        .iter()
        .filter(|j| j.at.distance(p(100., 100.)) < 1e-6);
    here.map(|j| j.angle.unwrap()).collect()
}
#[test]
fn a_turned_crossing_can_be_smooth_and_change_its_angle() {
    let (mut e, ids) = load(&[(EIGHT, true)]);
    let id = ids[0];
    e.refresh_regions();
    let straight = bends(&e, id);
    assert!(
        straight.len() == 2 && straight.iter().all(|a| *a < 0.1),
        "{straight:?}"
    );
    let before = e.doc().clone();
    assert_eq!(e.turn_value(), None);
    let c = p(100., 100.);
    assert!(e.press_pivot(p(100., 180.), 1., c));
    e.drag_to(c + Vec2::new(-40., 69.282032302755), false, 0.);
    assert!((e.turn_value().unwrap() - 30.).abs() < 1e-4);
    e.finish();
    assert!(e.can_smooth_turn());
    assert!(bends(&e, id).iter().all(|a| (a - 30.).abs() < 1e-3));
    let corner = e.doc().clone();
    e.set_smooth_turn(true);
    assert!(
        bends(&e, id).iter().all(|a| *a < 0.1),
        "{:?}",
        bends(&e, id)
    );
    assert!((e.turn_value().unwrap() - 30.).abs() < 1e-4);
    // A typed angle counts from the original shape, and stays smooth.
    e.command(Command::Set(Field::Turn, 45.));
    assert_eq!(e.turn_value(), Some(45.));
    assert!(bends(&e, id).iter().all(|a| *a < 0.1));
    let typed = e.doc().clone();
    e.begin_scrub(Field::Turn, 45.);
    e.drag_to(p(-15., 0.), false, 0.);
    assert!((e.turn_value().unwrap() - 30.).abs() < 1e-6);
    e.cancel();
    assert_eq!(e.doc(), &typed);
    assert_eq!(e.turn_value(), Some(45.));
    e.set_smooth_turn(false);
    assert!(bends(&e, id).iter().all(|a| (a - 45.).abs() < 1e-3));
    e.undo();
    e.undo();
    e.undo();
    assert_eq!(e.doc(), &corner);
    assert!(e.turn_value().is_some());
    e.undo();
    assert_eq!(e.doc(), &before);
    assert_eq!(e.turn_value(), None);
}
#[test]
fn a_typed_angle_turns_a_shape_around_a_contact() {
    let (mut e, ids) = load(&[
        ("M0 0 L100 0 L100 100 L0 100 Z", true),
        ("M100 100 L200 100 L200 200 L100 200 Z", true),
    ]);
    e.refresh_regions();
    let before = e.doc().clone();
    assert!(!e.prepare_turn(p(10., 10.)));
    assert!(e.prepare_turn(p(100., 100.)));
    assert_eq!(e.turn_value(), Some(0.));
    e.command(Command::Set(Field::Turn, 90.));
    assert!((e.eval(ids[1]).rect.center() - p(50., 150.)).hypot() < 1e-6);
    assert_eq!(e.eval(ids[0]).rect.center(), p(50., 50.));
    assert!(!e.can_smooth_turn());
    e.command(Command::Set(Field::Turn, 180.));
    assert!((e.eval(ids[1]).rect.center() - p(50., 50.)).hypot() < 1e-6);
    e.undo();
    e.undo();
    assert_eq!(e.doc(), &before);
}
#[test]
fn a_smooth_crossing_can_turn_again() {
    let art = "M450 380 C540 270 600 100 450 100 C300 100 360 270 450 380 C540 490 600 660 450 660 C300 660 360 490 450 380 Z";
    let (mut e, ids) = load(&[(art, false)]);
    let c = p(450., 380.);
    e.set_smooth_turn(true);
    e.refresh_regions();
    for _ in 0..3 {
        assert!(e.press_pivot(c + Vec2::new(0., 200.), 1., c));
        e.drag_to(c + Vec2::new(-40., 196.), false, 0.);
        e.finish();
        e.command(Command::Set(Field::Turn, 10.));
        assert_eq!(e.angle_at(c), Some(10.));
        assert_eq!(e.angle_at(c + Vec2::new(5., 0.)), None);
        e.refresh_regions();
        assert_eq!(e.pivots().len(), 1);
        let joints = junctions(&e.eval(ids[0]).path);
        let here = joints.iter().filter(|j| j.at.distance(c) < 1e-6);
        assert!(here.clone().count() == 2 && here.clone().all(|j| j.angle.unwrap() < 0.1));
    }
}

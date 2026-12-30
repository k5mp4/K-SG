//! Copies made by dragging, arrow keys, matched handles and the gliding view.
use k_sg_core::*;
use kurbo::Affine;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn draw(e: &mut Editor, kind: Kind, r: Rect) -> Id {
    e.create(r.origin(), kind, INK);
    e.drag_to(p(r.x1, r.y1), false, 0.);
    e.finish();
    e.primary().unwrap()
}
const BOX: Kind = Kind::Rectangle { radius: 0. };
fn copy_to(e: &mut Editor, to: Point) {
    assert!(!e.drag_copy(to, 1.));
    e.drag_to(to, false, 0.);
}

#[test]
fn dragging_a_copy_leaves_the_original() {
    let mut e = Editor::default();
    let a = draw(&mut e, BOX, Rect::new(0., 0., 100., 100.));
    let b = draw(&mut e, Kind::Ellipse, Rect::new(200., 0., 300., 100.));
    e.select(Some(a), false);
    let before = e.doc().clone();
    // A click, a canceled drag and a return to the start add nothing.
    e.press_copy(p(50., 50.), 1.);
    assert!(e.drag_copy(p(51., 50.), 1.));
    e.finish();
    assert_eq!(e.doc(), &before);
    e.press_copy(p(50., 50.), 1.);
    copy_to(&mut e, p(70., 90.));
    assert!(e.copying());
    assert_eq!(e.doc().items().count(), 3);
    e.cancel();
    assert_eq!(e.doc(), &before);
    assert_eq!(e.selected(), [a]);
    e.press_copy(p(50., 50.), 1.);
    copy_to(&mut e, p(70., 90.));
    copy_to(&mut e, p(50., 50.));
    e.finish();
    assert_eq!(e.doc(), &before);
    // Alt may also be pressed after the drag began. The original goes back.
    e.press(p(50., 50.), 1., false);
    e.drag_to(p(300., 300.), false, 0.);
    copy_to(&mut e, p(60., 250.));
    copy_to(&mut e, p(80., 250.));
    e.finish();
    let copy = e.primary().unwrap();
    assert_eq!(e.doc().items().count(), 3);
    assert_eq!(e.eval(a).rect.origin(), Point::ZERO);
    assert_eq!(e.eval(copy).rect.origin(), p(30., 200.));
    e.undo();
    assert_eq!(e.doc(), &before);
    // An unselected shape is taken alone, a selected one with the selection.
    e.press_copy(p(250., 50.), 1.);
    copy_to(&mut e, p(250., 250.));
    e.finish();
    assert_eq!(e.selected().len(), 1);
    let copy = e.item(e.primary().unwrap());
    assert_eq!(copy.kind, Kind::Ellipse);
    assert_eq!(copy.rect.origin(), p(200., 200.));
    e.undo();
    e.select(None, false);
    e.press_copy(p(250., 50.), 1.);
    copy_to(&mut e, p(250., 250.));
    e.finish();
    assert_eq!(e.doc().items().count(), 3);
    e.undo();
    e.select(Some(a), false);
    e.select(Some(b), true);
    e.press_copy(p(250., 50.), 1.);
    copy_to(&mut e, p(250., 250.));
    e.finish();
    assert_eq!(e.doc().items().count(), 4);
    assert_eq!(e.selected().len(), 2);
}

#[test]
fn a_frame_is_copied_with_its_contents() {
    let mut e = Editor::default();
    let f = draw(
        &mut e,
        Kind::Frame { clip: true },
        Rect::new(0., 0., 200., 200.),
    );
    let a = draw(&mut e, BOX, Rect::new(100., 100., 150., 150.));
    let before = e.doc().clone();
    // The shape is selected, but the press is on the blank area of its frame.
    e.press_copy(p(30., 30.), 1.);
    copy_to(&mut e, p(330., 30.));
    e.finish();
    let copy = e.primary().unwrap();
    assert!(e.item(copy).kind.frame() && copy != f);
    assert_eq!(e.eval(copy).rect, Rect::new(300., 0., 500., 200.));
    let child = e.children(copy)[0];
    assert_eq!(e.eval(child).rect, Rect::new(400., 100., 450., 150.));
    assert_eq!(e.eval(a).rect, Rect::new(100., 100., 150., 150.));
    e.undo();
    assert_eq!(e.doc(), &before);
}

#[test]
fn arrow_keys_move_shapes_and_merge_while_held() {
    let mut e = Editor::default();
    let a = draw(&mut e, BOX, Rect::new(0., 0., 100., 100.));
    let before = e.doc().clone();
    e.snap = true;
    assert!(e.nudge(Vec2::new(1., 0.), false));
    assert_eq!(e.eval(a).rect.origin(), p(1., 0.));
    e.undo();
    assert_eq!(e.doc(), &before);
    e.nudge(Vec2::new(0., -10.), false);
    let once = e.doc().clone();
    e.nudge(Vec2::new(1., 0.), false);
    for _ in 0..150 {
        e.nudge(Vec2::new(1., 0.), true);
    }
    assert_eq!(e.eval(a).rect.origin(), p(151., -10.));
    e.undo();
    assert_eq!(e.doc(), &once);
    e.undo();
    assert_eq!(e.doc(), &before);
    e.select(None, false);
    assert!(!e.nudge(Vec2::new(1., 0.), false));
}

/// Two smooth spans and open ends, in document coordinates.
fn curve() -> (Editor, Id) {
    let raw = BezPath::from_svg("M100 300 C100 200 200 120 300 120 C420 120 500 200 620 260");
    let mut e = Editor::default();
    let kind = Kind::Path(Affine::scale(0.001) * raw.unwrap());
    e.insert(
        vec![Item::new(kind, Rect::new(0., 0., 1000., 1000.), INK)],
        Vec2::ZERO,
    );
    let id = e.primary().unwrap();
    (e, id)
}
fn arm(e: &Editor, id: Id, target: CurveTarget) -> Vec2 {
    let handles = curve_handles(&e.eval(id).path);
    let h = handles.iter().find(|h| h.target == target).unwrap();
    h.at - h.origin.unwrap()
}

#[test]
fn handles_match_a_base_handle() {
    use CurveTarget::Control;
    let (mut e, id) = curve();
    let before = e.doc().clone();
    let (base, end) = (Control(1, false), Control(2, true));
    let old = arm(&e, id, end);
    for (relation, goal) in [(Relation::Parallel, 0.), (Relation::Perpendicular, 90.)] {
        e.align_handles(base, &[end], relation).unwrap();
        let v = arm(&e, id, end);
        assert!((v.hypot() - old.hypot()).abs() < 1e-6);
        assert!(v.dot(old) > 0., "takes the nearest direction");
        let angle = handle_angle(&e.eval(id).path, base, end).unwrap();
        assert!((angle - goal).abs() < 1e-6);
        assert!(e.align_handles(base, &[end], relation).is_err());
        assert!((arm(&e, id, base) - Vec2::new(0., -100.)).hypot() < 1e-6);
        e.undo();
        assert_eq!(e.doc(), &before);
    }
    // From parallel, both right angles are equally near. Stay inside the curve.
    e.align_handles(base, &[end], Relation::Parallel).unwrap();
    e.align_handles(base, &[end], Relation::Perpendicular)
        .unwrap();
    assert!((arm(&e, id, end) + Vec2::new(old.hypot(), 0.)).hypot() < 1e-6);
    e.undo();
    e.undo();
    // The other side of a smooth anchor turns along and keeps its length.
    let (left, right) = (Control(1, true), Control(2, false));
    e.align_handles(base, &[left], Relation::Parallel).unwrap();
    assert!((arm(&e, id, left).hypot() - 100.).abs() < 1e-6);
    assert!((arm(&e, id, right).hypot() - 120.).abs() < 1e-6);
    let v = handle_angle(&e.eval(id).path, left, right).unwrap();
    assert!(v < 1e-6);
    e.undo();
    // Both sides of one anchor can form a right angle.
    e.align_handles(left, &[right], Relation::Perpendicular)
        .unwrap();
    assert!((arm(&e, id, left) - Vec2::new(-100., 0.)).hypot() < 1e-6);
    assert!(arm(&e, id, right).x.abs() < 1e-6);
    assert!(
        e.align_handles(left, &[Control(9, true)], Relation::Parallel)
            .is_err()
    );
}

#[test]
fn the_view_glides_around_its_anchor() {
    let start = Camera {
        center: p(40., -20.),
        zoom: 0.8,
    };
    let at = p(210., -90.);
    let mut goal = start;
    goal.zoom_at(at, 3.);
    let mut now = start;
    let mut last = now.zoom;
    while !now.reached(goal) {
        now = now.toward(goal, 0.2);
        assert!(now.zoom > last && now.zoom < goal.zoom);
        assert!(now.world(at).distance(start.world(at)) < 1e-9);
        last = now.zoom
    }
    let moved = Camera {
        center: p(500., 0.),
        ..start
    };
    assert_eq!(start.toward(moved, 0.5).center, p(270., -10.));
    assert!(start.toward(goal, 1.).reached(goal));
}

#[test]
fn shapes_and_whole_groups_line_up() {
    let mut e = Editor::default();
    let a = draw(&mut e, BOX, Rect::new(0., 0., 100., 100.));
    let b = draw(&mut e, Kind::Ellipse, Rect::new(300., 40., 340., 60.));
    let c = draw(&mut e, BOX, Rect::new(130., 200., 150., 280.));
    let d = draw(&mut e, BOX, Rect::new(170., 210., 190., 230.));
    let rect = |e: &Editor, id| e.eval(id).rect;
    // One shape without a frame has nothing to align to.
    assert_eq!(e.arrangeable(), None);
    assert!(e.arrange(Arrange::Left).is_err());
    e.select(Some(c), false);
    e.select(Some(d), true);
    assert_eq!(e.arrangeable(), Some(2));
    assert!(e.arrange(Arrange::Horizontal).is_err());
    e.group().unwrap();
    assert_eq!(e.arrangeable(), None);
    e.select(Some(a), true);
    e.select(Some(b), true);
    assert_eq!(e.arrangeable(), Some(3));
    let before = e.doc().clone();
    // The group keeps its inner distances: it is 60 wide and 80 high.
    for (how, expected) in [
        (Arrange::Left, [p(0., 0.), p(0., 40.), p(0., 200.)]),
        (Arrange::Center, [p(120., 0.), p(150., 40.), p(140., 200.)]),
        (Arrange::Right, [p(240., 0.), p(300., 40.), p(280., 200.)]),
        (
            Arrange::Horizontal,
            [p(0., 0.), p(300., 40.), p(170., 200.)],
        ),
        (Arrange::Top, [p(0., 0.), p(300., 0.), p(130., 0.)]),
        (Arrange::Middle, [p(0., 90.), p(300., 130.), p(130., 100.)]),
        (Arrange::Bottom, [p(0., 180.), p(300., 260.), p(130., 200.)]),
        (Arrange::Vertical, [p(0., 0.), p(300., 140.), p(130., 200.)]),
    ] {
        e.arrange(how).unwrap();
        let found = [a, b, c].map(|id| rect(&e, id).origin());
        assert_eq!(found, expected, "{how:?}");
        assert_eq!(rect(&e, d).origin(), expected[2] + Vec2::new(40., 10.));
        // Nothing is left to do, and that adds no history.
        let revision = e.revision();
        assert!(e.arrange(how).is_err(), "{how:?}");
        assert_eq!(e.revision(), revision);
        e.undo();
        assert_eq!(e.doc(), &before, "{how:?}");
    }
    // Inside of an entered group its members line up.
    e.select_item(c, false);
    e.select_item(d, true);
    assert_eq!(e.arrangeable(), Some(2));
    e.arrange(Arrange::Top).unwrap();
    assert_eq!(rect(&e, d).y0, 200.);
}

#[test]
fn a_single_shape_lines_up_in_its_frame() {
    let mut e = Editor::default();
    draw(
        &mut e,
        Kind::Frame { clip: true },
        Rect::new(100., 50., 500., 250.),
    );
    let a = draw(&mut e, BOX, Rect::new(120., 60., 160., 80.));
    assert!(e.item(a).parent.is_some());
    assert_eq!(e.arrangeable(), Some(1));
    e.arrange(Arrange::Center).unwrap();
    e.arrange(Arrange::Middle).unwrap();
    assert_eq!(e.eval(a).rect.center(), p(300., 150.));
    e.arrange(Arrange::Right).unwrap();
    e.arrange(Arrange::Bottom).unwrap();
    assert_eq!(e.eval(a).rect, Rect::new(460., 230., 500., 250.));
    // A frame itself has nothing around it.
    let frame = e.item(a).parent;
    e.select(frame, false);
    assert_eq!(e.arrangeable(), None);
}

#[test]
fn copies_of_a_part_and_relations_follow() {
    let mut e = Editor::default();
    let a = draw(&mut e, BOX, Rect::new(0., 0., 100., 100.));
    e.make_part().unwrap();
    e.press_copy(p(50., 50.), 1.);
    copy_to(&mut e, p(350., 90.));
    e.finish();
    let b = e.primary().unwrap();
    let shape = e.item(b).rect.size();
    e.select(None, false);
    e.select(Some(a), false);
    e.select(Some(b), true);
    assert_eq!(e.arrangeable(), Some(2));
    e.arrange(Arrange::Bottom).unwrap();
    assert_eq!(e.eval(a).rect, Rect::new(0., 40., 100., 140.));
    assert_eq!(e.eval(b).rect, Rect::new(300., 40., 400., 140.));
    assert_eq!(e.item(b).rect.size(), shape);
    // The place is part of the copy, so a later edit of the part keeps it.
    e.select(None, false);
    assert!(e.enter_group(p(50., 90.), 1.));
    e.command(Command::Set(Field::Radius, 20.));
    assert_eq!(e.eval(b).rect, Rect::new(300., 40., 400., 140.));

    // What a relation holds in place refuses to move.
    let mut e = Editor::default();
    let a = draw(&mut e, BOX, Rect::new(0., 0., 100., 100.));
    let b = draw(&mut e, BOX, Rect::new(200., 50., 300., 150.));
    for id in [a, b] {
        e.select(Some(id), false);
        e.relate(RelationKind::Fixed).unwrap();
    }
    e.select(Some(a), true);
    let before = e.doc().clone();
    assert!(e.arrange(Arrange::Top).is_err());
    assert_eq!(e.doc(), &before);
}

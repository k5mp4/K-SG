//! Generated shapes keep their numbers while their points are edited.
use k_sg_core::*;
use kurbo::Shape;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn near(a: Point, b: Point) {
    assert!(a.distance(b) < 1e-6, "{a:?} vs {b:?}")
}
const BOX: Rect = Rect::new(100., 100., 300., 300.);
fn star() -> Radial {
    Radial {
        count: 6,
        roundness: 0.,
        ..Default::default()
    }
}
fn place(kind: Kind) -> (Editor, Id) {
    let mut e = Editor::default();
    e.insert(vec![Item::new(kind, BOX, INK)], Vec2::ZERO);
    let id = e.primary().unwrap();
    (e, id)
}
fn drag(e: &mut Editor, from: Point, v: Vec2) {
    assert!(matches!(
        e.press_curve(from, 4., false, false),
        Some(CurveTarget::Anchor(_))
    ));
    e.drag_to(from + v, false, 0.);
    e.finish()
}
fn has(e: &Editor, id: Id, at: Point) -> bool {
    let all = curve_handles(&e.eval(id).path);
    all.iter().any(|h| h.at.distance(at) < 1e-6)
}
fn set(e: &mut Editor, f: Field, v: f64) {
    e.command(Command::Set(f, v))
}

#[test]
fn an_edited_star_keeps_its_numbers() {
    let s = star();
    let (mut e, id) = place(Kind::Radial(s));
    let before = e.doc().clone();
    let tip = s.vertex(BOX, 4);
    let v = Vec2::new(30., 25.);
    drag(&mut e, tip, v);
    assert_eq!(e.item(id).point_edits(), Some((1, 0)));
    assert!(matches!(e.item(id).made_from().0, Kind::Radial(_)));
    // Another number moves the other points and keeps the edit.
    set(&mut e, Field::Inner, 0.3);
    let thin = Radial { inner: 0.3, ..s };
    assert!(has(&e, id, thin.vertex(BOX, 1)) && has(&e, id, tip + v));
    assert_eq!(e.item(id).point_edits(), Some((1, 0)));
    // Without its corner the edit waits, also in a file.
    set(&mut e, Field::Count, 3.);
    assert_eq!(e.item(id).point_edits(), Some((1, 0)));
    set(&mut e, Field::Count, 2.);
    set(&mut e, Field::Count, 3.);
    let few = Radial { count: 3, ..thin };
    let along = (few.vertex(BOX, 4) - BOX.center()).normalize();
    let was = (tip - BOX.center()).normalize();
    // The change turns with the corner.
    let turned = Vec2::new(v.dot(was), was.cross(v));
    let moved = along * turned.x + Vec2::new(-along.y, along.x) * turned.y;
    assert!(has(&e, id, few.vertex(BOX, 4) + moved));
    set(&mut e, Field::Count, 6.);
    assert!(has(&e, id, tip + v));
    for _ in 0..6 {
        e.undo()
    }
    assert_eq!(e.doc(), &before);
}
#[test]
fn an_edit_without_its_corner_waits() {
    let s = star();
    let (mut e, id) = place(Kind::Radial(s));
    drag(&mut e, s.vertex(BOX, 10), Vec2::new(-20., -10.));
    set(&mut e, Field::Count, 4.);
    assert_eq!(e.item(id).point_edits(), Some((0, 1)));
    let saved = e.doc().encode().unwrap();
    let mut again = Editor::new(Document::decode(&saved).unwrap());
    assert_eq!(again.doc(), e.doc());
    again.select(Some(id), false);
    set(&mut again, Field::Count, 6.);
    assert_eq!(again.item(id).point_edits(), Some((1, 0)));
    assert!(has(&again, id, s.vertex(BOX, 10) + Vec2::new(-20., -10.)));
    e.discard_edits().unwrap();
    set(&mut e, Field::Count, 6.);
    assert_eq!(e.item(id).point_edits(), Some((0, 0)));
}
#[test]
fn dragging_a_number_can_be_cancelled() {
    let s = star();
    let (mut e, id) = place(Kind::Radial(s));
    drag(&mut e, s.vertex(BOX, 0), Vec2::new(0., -40.));
    let before = e.doc().clone();
    for finish in [false, true] {
        e.begin_scrub(Field::Count, 6.);
        for n in 1..5 {
            e.drag_to(p(n as f64, 0.), false, 0.);
        }
        assert!(matches!(e.item(id).made_from().0, Kind::Radial(s) if s.count == 10));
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
#[test]
fn a_rectangle_keeps_its_radius_after_moving_resizing_and_turning() {
    let (mut e, id) = place(Kind::Rectangle { radius: 0. });
    drag(&mut e, p(300., 300.), Vec2::new(40., 40.));
    set(&mut e, Field::Radius, 20.);
    // A sharp corner that was moved is rounded at its new place.
    assert!(has(&e, id, p(120., 100.)) && has(&e, id, p(340., 320.)));
    assert_eq!(e.item(id).point_edits(), Some((1, 0)));
    e.nudge(Vec2::new(10., 0.), false);
    set(&mut e, Field::Radius, 10.);
    assert!(has(&e, id, p(120., 100.)) && has(&e, id, p(350., 330.)));
    set(&mut e, Field::W, 480.);
    set(&mut e, Field::Radius, 0.);
    assert!(has(&e, id, p(110., 100.)));
    assert!((e.eval(id).rect.width() - 480.).abs() < 1e-6);
    e.flip(false).unwrap();
    set(&mut e, Field::Radius, 10.);
    assert!((e.eval(id).rect.x1 - 590.).abs() < 1e-6);

    // Turning a rectangle does not need any edits.
    let (mut e, id) = place(Kind::Rectangle { radius: 0. });
    assert!(e.press_turn(p(308., 308.), 1.));
    let c = BOX.center();
    e.drag_to(c + Vec2::new(0., 200.), false, 0.);
    e.finish();
    assert_eq!(e.item(id).point_edits(), Some((0, 0)));
    let area = e.eval(id).path.area();
    set(&mut e, Field::Radius, 30.);
    let cut = (4. - std::f64::consts::PI) * 900.;
    assert!((area - e.eval(id).path.area() - cut).abs() < 1.);
    near(e.eval(id).rect.center(), c);
}
#[test]
fn locks_and_kinds_follow_their_corner() {
    let s = Radial {
        roundness: 1.,
        ..star()
    };
    let (mut e, id) = place(Kind::Radial(s));
    let path = e.eval(id).path.clone();
    let at = path.elements()[4].end_point().unwrap();
    e.press_curve(at, 4., false, false);
    e.finish();
    e.set_anchor_kind(AnchorKind::Corner).unwrap();
    // Corner 2 and later ones move by two elements when corner 1 gets sharp.
    let k = *e.item(id).anchor_kinds.keys().next().unwrap();
    set(&mut e, Field::CornerRound(0), 0.);
    let new = *e.item(id).anchor_kinds.keys().next().unwrap();
    assert_eq!(new + 1, k);
    assert!(has(&e, id, at));
}
#[test]
fn reset_and_make_path_end_the_edits() {
    let s = star();
    let (mut e, id) = place(Kind::Radial(s));
    let before = e.doc().clone();
    drag(&mut e, s.vertex(BOX, 2), Vec2::new(30., 0.));
    e.reset_edits().unwrap();
    assert_eq!(e.item(id).kind, Kind::Radial(s));
    let (now, old) = (e.item(id).rect, before.items().next().unwrap().rect);
    near(now.origin(), old.origin());
    near(p(now.x1, now.y1), p(old.x1, old.y1));
    assert!(e.reset_edits().is_err());
    drag(&mut e, s.vertex(BOX, 2), Vec2::new(30., 0.));
    e.make_path().unwrap();
    assert_eq!(e.item(id).point_edits(), None);
    // Adding or removing points leaves the numbers behind.
    let (mut e, id) = place(Kind::Radial(s));
    e.press_curve(s.vertex(BOX, 2), 4., false, false);
    e.finish();
    assert!(e.delete_points());
    assert_eq!(e.item(id).point_edits(), None);
}
#[test]
fn old_files_and_plain_shapes_stay_as_they_were() {
    let (e, _) = place(Kind::Ellipse);
    let text = e.doc().encode().unwrap();
    for name in ["recipe", "anchor_kinds", "kept"] {
        assert!(!text.contains(name), "{name}");
    }
    for kind in [
        Kind::Ellipse,
        Kind::Superellipse(3.),
        Kind::Rectangle { radius: 100. },
        Kind::Radial(Radial::default()),
    ] {
        let (mut e, id) = place(kind);
        let first = e.eval(id).path.elements()[1].end_point().unwrap();
        let old = e.eval(id).path.clone();
        drag(&mut e, first, Vec2::new(9., 7.));
        assert!(has(&e, id, first + Vec2::new(9., 7.)));
        e.reset_edits().unwrap();
        assert!((e.eval(id).path.area() - old.area()).abs() < 1e-3);
    }
}
#[test]
fn copies_of_a_part_share_the_numbers() {
    let s = star();
    let (mut e, id) = place(Kind::Radial(s));
    e.make_part().unwrap();
    e.command(Command::Duplicate);
    let other = e.primary().unwrap();
    assert_ne!(id, other);
    e.select_item(other, false);
    let tip = s.vertex(e.eval(other).rect, 2);
    e.press_curve(tip, 4., false, false);
    e.drag_to(tip + Vec2::new(20., -20.), false, 0.);
    e.finish();
    assert_eq!(e.item(other).point_edits(), Some((1, 0)));
    assert_eq!(e.item(id).point_edits(), Some((1, 0)));
    e.clear_anchors();
    set(&mut e, Field::Inner, 0.25);
    for id in [id, other] {
        assert!(matches!(e.item(id).made_from().0, Kind::Radial(s) if s.inner == 0.25));
    }
}

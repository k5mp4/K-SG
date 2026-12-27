//! Endings on the sides of shapes, which leave their source as it is.
use k_sg_core::*;
use kurbo::Shape;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn stroke() -> (Editor, Id) {
    let mut e = Editor::new(Document::default());
    let rect = Rect::new(0., 0., 40., 300.);
    e.insert(
        vec![Item::new(Kind::Rectangle { radius: 0. }, rect, INK)],
        Vec2::ZERO,
    );
    let id = e.primary().unwrap();
    e.snap = false;
    (e, id)
}
fn click(e: &mut Editor, at: Point, extend: bool) {
    assert!(e.press_serif(at, 1., extend, false).unwrap());
    e.finish()
}
fn bounds(e: &Editor, id: Id) -> Rect {
    e.eval(id).outline().bounding_box()
}
fn tip(e: &Editor, end: usize) -> Point {
    let all = e.serif_handles();
    let part = |h: &&SerifHandle| h.end == end && h.part == SerifPart::Tip;
    all.iter().find(part).unwrap().at
}
fn near(a: Point, b: Point) -> bool {
    a.distance(b) < 1e-6
}

#[test]
fn a_click_on_a_side_shapes_it_in_one_step() {
    let (mut e, id) = stroke();
    let before = e.doc().clone();
    click(&mut e, p(20., 2.), false);
    assert_eq!(e.item(id).serifs().len(), 1);
    let b = bounds(&e, id);
    assert!(b.x0 < -10. && b.x1 > 50. && (b.x0 + b.x1 - 40.).abs() < 1e-6);
    // The source and the other end stay.
    assert_eq!(e.eval(id).path.bounding_box(), Rect::new(0., 0., 40., 300.));
    assert_eq!(e.hit(p(-8., 1.), 1.), Some(id));
    // Another click only chooses it again.
    let shaped = e.doc().clone();
    click(&mut e, p(20., 2.), false);
    assert_eq!(e.doc(), &shaped);
    e.undo();
    assert_eq!(e.doc(), &before);
    e.redo();
    assert_eq!(e.doc(), &shaped);
}
#[test]
fn open_paths_and_round_shapes_have_no_sides() {
    let mut e = Editor::new(Document::default());
    let r = Rect::new(0., 0., 100., 100.);
    e.insert(vec![Item::new(Kind::Ellipse, r, INK)], Vec2::ZERO);
    assert_eq!(e.press_serif(p(50., 0.), 1., false, false), Ok(false));
}
#[test]
fn every_style_can_be_chosen_later() {
    let (mut e, id) = stroke();
    click(&mut e, p(20., 0.), false);
    let mut seen = vec![];
    for style in SerifStyle::ALL {
        e.set_serif_style(style).unwrap();
        assert_eq!(e.item(id).serifs().len(), 1);
        let outline = e.eval(id).outline().clone();
        assert!(outline.area().abs() > 1000. && !seen.contains(&outline));
        seen.push(outline)
    }
    // A sweep ends in one point above the shape.
    assert!(near(tip(&e, 0), tip(&e, 1)));
    assert!(tip(&e, 0).y < -20.);
    // The next side gets the last style.
    click(&mut e, p(20., 300.), false);
    assert!(near(tip(&e, 0), tip(&e, 1)) && tip(&e, 0).y > 320.);
}
#[test]
fn tips_follow_the_pointer_and_escape_restores_them() {
    let (mut e, id) = stroke();
    click(&mut e, p(20., 0.), false);
    let before = e.doc().clone();
    let at = tip(&e, 1);
    assert!(e.press_serif(at, 1., false, false).unwrap());
    e.drag_to(at + Vec2::new(300., 80.), false, 0.);
    e.drag_to(at + Vec2::new(30., -12.), false, 0.);
    assert!(near(tip(&e, 1), at + Vec2::new(30., -12.)));
    assert!(near(e.pulling_serif().unwrap().at, tip(&e, 1)));
    e.cancel();
    assert_eq!(e.doc(), &before);
    // One step for a drag, none if it returns.
    assert!(e.press_serif(at, 1., false, false).unwrap());
    e.drag_to(at + Vec2::new(30., -12.), false, 0.);
    e.finish();
    assert_ne!(e.doc(), &before);
    e.undo();
    assert_eq!(e.doc(), &before);
    assert!(e.press_serif(at, 1., false, false).unwrap());
    e.drag_to(at + Vec2::new(30., -12.), false, 0.);
    e.drag_to(at, false, 0.);
    e.finish();
    assert_eq!(e.doc(), &before);
    // With both ends the other tip mirrors it.
    let other = tip(&e, 0);
    assert!(e.press_serif(at, 1., false, true).unwrap());
    e.drag_to(at + Vec2::new(10., -5.), false, 0.);
    assert!(near(tip(&e, 0), other + Vec2::new(-10., -5.)));
    e.finish();
    assert_eq!(e.item(id).serifs().len(), 1);
}
#[test]
fn roots_and_knees_shape_the_curve() {
    let (mut e, _) = stroke();
    click(&mut e, p(20., 0.), false);
    for part in [SerifPart::Root, SerifPart::Knee] {
        let find = |e: &Editor| {
            let all = e.serif_handles();
            *all.iter().find(|h| h.end == 1 && h.part == part).unwrap()
        };
        let before = e.doc().clone();
        let h = find(&e);
        assert!(e.press_serif(h.at, 1., false, false).unwrap());
        assert_eq!(e.pulling_serif().unwrap().part, part);
        e.drag_to(h.at + Vec2::new(0., 15.), false, 0.);
        assert!(near(find(&e).at, h.at + Vec2::new(0., 15.)), "{part:?}");
        e.cancel();
        assert_eq!(e.doc(), &before);
    }
}
#[test]
fn several_sides_change_together() {
    let (mut e, id) = stroke();
    click(&mut e, p(20., 0.), false);
    click(&mut e, p(20., 300.), true);
    assert_eq!(e.serif_edges().len(), 2);
    let before = e.doc().clone();
    let set = |e: &mut Editor, param, v| e.command(Command::Set(Field::Serif(0, param), v));
    set(&mut e, SerifParam::Length, 0.9);
    let all = e.item(id).serifs();
    assert!(all.iter().all(|s| s.get(0, SerifParam::Length) == 0.9));
    e.undo();
    assert_eq!(e.doc(), &before);
    // The same by dragging the number.
    e.begin_scrub(Field::Serif(1, SerifParam::Lift), 0.);
    e.drag_to(p(0.3, 0.), false, 0.);
    assert!(bounds(&e, id).y0 < -11.);
    e.cancel();
    assert_eq!(e.doc(), &before);
    e.remove_serifs().unwrap();
    assert!(e.item(id).serifs().is_empty());
    assert_eq!(bounds(&e, id), Rect::new(0., 0., 40., 300.));
    assert!(e.remove_serifs().is_err());
}
#[test]
fn endings_survive_other_edits_of_the_shape() {
    let (mut e, id) = stroke();
    e.set_serif_style(SerifStyle::Hane).unwrap();
    click(&mut e, p(20., 0.), false);
    let b = bounds(&e, id);
    // Turned over, the longer tip is on the other side.
    e.flip(false).unwrap();
    let f = bounds(&e, id);
    assert!((b.x1 - 40. + f.x0).abs() < 1e-6 && (f.x1 - 40. + b.x0).abs() < 1e-6);
    e.undo();
    // Another point on the side of the stroke.
    e.clear_serif_edges();
    e.press_points(p(0., 200.), 1., true, false, false);
    e.finish();
    assert_eq!(e.eval(id).path.elements().len(), 5 + 1);
    assert_eq!(e.item(id).serifs().len(), 1);
    assert_eq!(bounds(&e, id), b);
    // Rounding a free corner keeps it, also while the radius changes.
    let grips = e.round_grips(1., false);
    assert_eq!(grips.len(), 2, "corners with an ending offer no ring");
    let at = grips[0].position(1.);
    assert!(e.press_grip(at, 1., false));
    let inward = p(20., 200.) - at;
    e.drag_to(at + inward * 0.2, false, 0.);
    e.drag_to(at, false, 0.);
    e.drag_to(at + inward * 0.2, false, 0.);
    e.finish();
    assert_eq!(e.item(id).serifs().len(), 1);
    assert!((bounds(&e, id).x1 - b.x1).abs() < 1e-6);
}
#[test]
fn saved_and_read_again() {
    let (mut e, id) = stroke();
    let plain = e.doc().encode().unwrap();
    assert!(!plain.contains("serifs"), "old files look like this");
    Document::decode(&plain).unwrap();
    click(&mut e, p(20., 0.), false);
    let text = e.doc().encode().unwrap();
    let again = Document::decode(&text).unwrap();
    assert_eq!(&again, e.doc());
    let outline = e.eval(id).outline().clone();
    assert_eq!(Editor::new(again).eval(id).outline(), &outline);
    // A side that does not exist is refused.
    assert!(Document::decode(&text.replace("\"to\": 1", "\"to\": 99")).is_err());
}
#[test]
fn expand_makes_an_ordinary_path_that_can_become_anything() {
    let (mut e, id) = stroke();
    click(&mut e, p(20., 0.), false);
    let outline = e.eval(id).outline().clone();
    let before = e.doc().clone();
    e.edit_effects(EffectEdit::Expand).unwrap();
    assert!(e.item(id).serifs().is_empty());
    let b = e.eval(id).path.bounding_box();
    assert!((b.width() - outline.bounding_box().width()).abs() < 1e-6);
    e.undo();
    assert_eq!(e.doc(), &before);
}
#[test]
fn effects_come_after_endings() {
    let (mut e, id) = stroke();
    click(&mut e, p(20., 0.), false);
    let b = bounds(&e, id);
    e.edit_effects(EffectEdit::Add(Effect::Twist { angle: 0.001 }))
        .unwrap();
    assert!((bounds(&e, id).x1 - b.x1).abs() < 0.1);
}
#[test]
fn neighboring_sides_share_their_corner() {
    let (mut e, id) = stroke();
    for at in [p(20., 0.), p(40., 150.), p(20., 300.), p(0., 150.)] {
        e.clear_serif_edges();
        click(&mut e, at, false)
    }
    assert_eq!(e.item(id).serifs().len(), 4);
    assert!(e.eval(id).outline().area().abs() > 1000.);
}
#[test]
fn a_mirrored_partner_keeps_its_own_endings() {
    let art = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 300"><path d="M0 0H40V300H0Z"/><path d="M200 0H160V300H200Z"/></svg>"#;
    let mut e = Editor::new(import_svg(art).unwrap());
    e.mirror = true;
    e.snap = false;
    let ids: Vec<_> = e
        .doc()
        .items()
        .filter(|i| !i.kind.frame())
        .map(|i| i.id)
        .collect();
    let find = |e: &Editor, x| *ids.iter().find(|&&id| e.eval(id).rect.x0 == x).unwrap();
    let (a, b) = (find(&e, 0.), find(&e, 160.));
    click(&mut e, p(180., 300.), false);
    e.clear_serif_edges();
    e.select(Some(a), false);
    e.refresh_symmetry();
    e.press_points(p(0., 200.), 1., true, false, false);
    e.finish();
    let count = |id| e.eval(id).path.elements().len();
    assert_eq!(
        (count(a), count(b)),
        (6, 6),
        "the partner got the point too"
    );
    assert_eq!(e.item(b).serifs().len(), 1);
    assert!(bounds(&e, b).y1 >= 300. && bounds(&e, b).x0 < 155.);
}
#[test]
fn a_side_without_its_corner_loses_its_ending() {
    let (mut e, id) = stroke();
    click(&mut e, p(20., 0.), false);
    click(&mut e, p(20., 300.), false);
    let before = e.doc().clone();
    // Moving it keeps both.
    e.command(Command::Set(Field::Y, 40.));
    assert_eq!(e.item(id).serifs().len(), 2);
    e.undo();
    e.press_points(p(0., 0.), 1., false, false, false);
    e.finish();
    assert!(e.delete_points());
    assert_eq!(e.item(id).serifs().len(), 1);
    assert!(bounds(&e, id).y1 >= 300. && bounds(&e, id).x1 > 45.);
    e.undo();
    assert_eq!(e.doc(), &before);
}

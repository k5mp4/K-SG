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
    e.set_serif_style(SerifStyle::Harai).unwrap();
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

/// A level bar with an ending on its left side, like the crossbar of a T.
fn crossbar() -> (Editor, Id) {
    let mut e = Editor::new(Document::default());
    let rect = Rect::new(100., 100., 400., 150.);
    e.insert(
        vec![Item::new(Kind::Rectangle { radius: 0. }, rect, INK)],
        Vec2::ZERO,
    );
    e.snap = false;
    let id = e.primary().unwrap();
    click(&mut e, p(100., 125.), false);
    (e, id)
}
fn corners(e: &Editor, id: Id) -> Vec<Point> {
    let path = &e.eval(id).path;
    path.elements()
        .iter()
        .filter_map(|k| k.end_point())
        .collect()
}
fn grip(e: &Editor, end: usize, part: SerifPart) -> SerifHandle {
    let all = e.serif_handles();
    *all.iter().find(|h| h.end == end && h.part == part).unwrap()
}
#[test]
fn turning_a_side_keeps_its_neighbors_parallel() {
    let (mut e, id) = crossbar();
    let before = e.doc().clone();
    let old = corners(&e, id);
    let turn = |e: &mut Editor| {
        e.begin_serif_transform(Transform::Rotate, p(100., 25.), 1.)
            .unwrap();
        // 45 degrees around the middle of the side.
        e.drag_to(p(180., -300.), false, 0.);
        e.drag_to(p(200., 25.), false, 0.);
    };
    turn(&mut e);
    let t = e.transforming().unwrap();
    assert_eq!(t.sliding, Some(true));
    assert!((t.angle.to_degrees() - 45.).abs() < 1e-9);
    for (a, b) in old.iter().zip(corners(&e, id)) {
        assert!((a.y - b.y).abs() < 1e-6, "no height changes");
        let moved = if a.x < 200. { 25. } else { 0. };
        assert!(((a.x - b.x).abs() - moved).abs() < 1e-6);
    }
    // The tips stay on the slanted side.
    assert_eq!(e.item(id).serifs().len(), 1);
    let (a, b) = (tip(&e, 0), tip(&e, 1));
    assert!(((a - b).x.abs() - (a - b).y.abs()).abs() < 1e-6);
    // R again turns the side as it is, and once more slides it.
    let slanted = corners(&e, id);
    e.toggle_sliding().unwrap();
    assert_eq!(e.transforming().unwrap().sliding, Some(false));
    let turned = corners(&e, id);
    assert!(turned.iter().zip(&old).any(|(a, b)| (a.y - b.y).abs() > 5.));
    e.toggle_sliding().unwrap();
    assert_eq!(corners(&e, id), slanted);
    e.cancel();
    assert_eq!(e.doc(), &before);
    turn(&mut e);
    e.finish();
    assert_ne!(e.doc(), &before);
    e.undo();
    assert_eq!(e.doc(), &before);
}
#[test]
fn turning_anchors_slides_only_the_end_of_a_stroke() {
    let (mut e, id) = crossbar();
    e.clear_serif_edges();
    let before = e.doc().clone();
    let old = corners(&e, id);
    let start = p(100., 25.);
    // With and without the symmetry of the bar.
    for mirror in [false, true] {
        e.clear_anchors();
        e.mirror = mirror;
        e.press_points(p(100., 100.), 1., false, false, false);
        e.finish();
        e.press_points(p(100., 150.), 1., false, false, true);
        e.finish();
        assert_eq!(e.anchors().len(), 2);
        e.begin_transform(Transform::Rotate, start, 1.).unwrap();
        e.drag_to(p(200., 25.), false, 0.);
        assert_eq!(e.transforming().unwrap().sliding, Some(true));
        for (a, b) in old.iter().zip(corners(&e, id)) {
            assert!((a.y - b.y).abs() < 1e-6);
            if a.x < 200. {
                assert!(((a.x - b.x).abs() - 25.).abs() < 1e-6, "{mirror} {b:?}")
            }
        }
        e.cancel();
        assert_eq!(e.doc(), &before);
    }
}
#[test]
fn one_tip_can_be_stretched_alone() {
    let (mut e, id) = crossbar();
    let before = e.doc().clone();
    let (a, b) = (grip(&e, 0, SerifPart::Tip), grip(&e, 1, SerifPart::Tip));
    click(&mut e, a.at, false);
    assert_eq!(e.doc(), &before);
    assert_eq!(e.chosen_serif_handles().len(), 1);
    let arm = a.at - a.origin;
    // Far away the same part of the distance means the same length.
    let start = a.origin + arm.normalize() * 100.;
    e.begin_serif_transform(Transform::Stretch, start, 1.)
        .unwrap();
    e.drag_to(a.origin + arm.normalize() * 350., false, 0.);
    e.drag_to(a.origin + arm.normalize() * 200., false, 0.);
    assert!(near(grip(&e, 0, SerifPart::Tip).at, a.origin + arm * 2.));
    assert!(near(grip(&e, 1, SerifPart::Tip).at, b.at));
    e.cancel();
    assert_eq!(e.doc(), &before);
    // Shift adds the other tip.
    assert!(e.press_serif(b.at, 1., true, false).unwrap());
    assert_eq!(e.chosen_serif_handles().len(), 2);
    // Without a choice both tips stretch as well, and one step takes it back.
    for choose in [true, false] {
        if !choose {
            assert!(e.clear_serif_handles() && !e.clear_serif_handles());
        }
        e.begin_serif_transform(Transform::Stretch, p(300., 125.), 1.)
            .unwrap();
        e.drag_to(p(500., 125.), false, 0.);
        for old in [a, b] {
            let new = grip(&e, old.end, SerifPart::Tip).at;
            assert!(near(new, old.origin + (old.at - old.origin) * 2.));
        }
        e.finish();
        e.undo();
        assert_eq!(e.doc(), &before);
    }
    assert_eq!(e.item(id).serifs().len(), 1);
}
#[test]
fn points_of_endings_move_and_turn() {
    let (mut e, _) = crossbar();
    let before = e.doc().clone();
    let a = grip(&e, 0, SerifPart::Tip);
    // The point under the pointer is enough.
    e.begin_serif_transform(Transform::Grab, a.at, 1.).unwrap();
    e.drag_to(a.at + Vec2::new(-30., 12.), false, 0.);
    e.toggle_axis(0);
    assert!(near(
        grip(&e, 0, SerifPart::Tip).at,
        a.at + Vec2::new(-30., 0.)
    ));
    e.cancel();
    e.begin_serif_transform(Transform::Rotate, a.at, 1.)
        .unwrap();
    let arm = a.at - a.origin;
    let turned = Vec2::new(-arm.y, arm.x);
    e.drag_to(a.origin + turned * 3., false, 0.);
    assert!(near(grip(&e, 0, SerifPart::Tip).at, a.origin + turned));
    e.cancel();
    assert_eq!(e.doc(), &before);
    let root = grip(&e, 0, SerifPart::Root);
    click(&mut e, root.at, false);
    assert!(
        e.begin_serif_transform(Transform::Rotate, root.at, 1.)
            .is_err()
    );
    // The common tip of a sweep moves once, even if both are chosen.
    e.set_serif_style(SerifStyle::Harai).unwrap();
    let at = tip(&e, 0);
    e.clear_serif_handles();
    e.begin_serif_transform(Transform::Stretch, p(100., 325.), 1.)
        .unwrap();
    e.drag_to(p(100., 325.), false, 0.);
    assert!(near(tip(&e, 0), at) && near(tip(&e, 1), at));
    e.cancel();
    // Without points a side moves with its ending.
    e.set_serif_style(SerifStyle::Serif).unwrap();
    let at = tip(&e, 0);
    e.begin_serif_transform(Transform::Grab, p(100., 125.), 1.)
        .unwrap();
    e.drag_to(p(60., 130.), false, 0.);
    e.toggle_axis(0);
    assert!(near(tip(&e, 0), at - Vec2::new(40., 0.)));
    e.cancel();
    assert!(near(tip(&e, 0), at));
}

/// Drag a rectangle where there is no side.
fn enclose(e: &mut Editor, a: Point, b: Point, extend: bool) {
    assert_eq!(e.press_serif(a, 1., extend, false), Ok(false));
    e.press_serif_marquee(a, 1., extend, None);
    e.drag_to(b, false, 0.);
}
#[test]
fn a_rectangle_chooses_sides_or_points() {
    let (mut e, id) = crossbar();
    click(&mut e, p(400., 125.), false);
    let shaped = e.doc().clone();
    // Everything: both sides, without single points.
    enclose(&mut e, p(20., 20.), p(480., 230.), false);
    assert!(e.marquee().is_some());
    assert_eq!(e.serif_edges().len(), 2);
    assert!(e.chosen_serif_handles().is_empty());
    // It follows the pointer back, and Escape restores the earlier choice.
    e.drag_to(p(200., 230.), false, 0.);
    assert_eq!(e.serif_edges().len(), 1);
    e.cancel();
    assert_eq!(e.serif_edges().len(), 1);
    assert_eq!(e.serif_edges()[0].line.bounding_box().x0, 400.);
    // Only the upper tips of both ends.
    enclose(&mut e, p(20., 20.), p(480., 95.), false);
    e.finish();
    let chosen = e.chosen_serif_handles();
    assert_eq!((e.serif_edges().len(), chosen.len()), (2, 2));
    assert!(
        chosen
            .iter()
            .all(|h| h.part == SerifPart::Tip && h.at.y < 100.)
    );
    // Shift adds the lower ones.
    enclose(&mut e, p(20., 230.), p(480., 155.), true);
    e.finish();
    assert_eq!(e.chosen_serif_handles().len(), 4);
    // A rectangle around nothing keeps the shape, and a click lets it go.
    enclose(&mut e, p(20., 300.), p(80., 340.), false);
    e.finish();
    assert!(e.serif_edges().is_empty());
    assert_eq!(e.selected(), [id]);
    e.press_serif_marquee(p(20., 300.), 1., false, None);
    e.finish();
    assert!(e.selected().is_empty());
    // It also finds endings of shapes that are not selected.
    enclose(&mut e, p(20., 20.), p(200., 230.), false);
    e.finish();
    assert_eq!((e.selected(), e.serif_edges().len()), (&[id][..], 1));
    e.press_serif_marquee(p(250., 125.), 1., false, Some(id));
    e.finish();
    assert_eq!(e.selected(), [id]);
    assert_eq!(e.doc(), &shaped);
}
#[test]
fn an_end_can_be_mirrored() {
    let (mut e, id) = crossbar();
    assert_eq!(e.flip_serifs(), Ok(false));
    e.set_serif_style(SerifStyle::Brush).unwrap();
    e.begin_serif_transform(Transform::Rotate, p(100., 25.), 1.)
        .unwrap();
    e.drag_to(p(160., 45.), false, 0.);
    e.finish();
    let before = e.doc().clone();
    let points = |e: &Editor| {
        let mut all: Vec<_> = corners(e, id);
        all.extend(e.serif_handles().iter().map(|h| h.at));
        all
    };
    let old = points(&e);
    assert_eq!(e.flip_serifs(), Ok(true));
    // Every point has a mirror image across the middle of the bar.
    let new = points(&e);
    for a in &old {
        let image = p(a.x, 250. - a.y);
        assert!(new.iter().any(|b| b.distance(image) < 1e-6), "{a:?}");
    }
    assert_ne!(e.doc(), &before);
    e.undo();
    assert_eq!(e.doc(), &before);
    e.clear_serif_edges();
    assert!(e.flip_serifs().is_err());
}
#[test]
fn tilting_ignores_chosen_points() {
    let (mut e, id) = crossbar();
    e.set_serif_style(SerifStyle::Serif).unwrap();
    let shaped = e.doc().clone();
    let tip = e
        .serif_handles()
        .into_iter()
        .find(|h| h.part == SerifPart::Tip);
    let tip = tip.unwrap().at;
    let start = p(100., 25.);
    let heights = |e: &Editor| {
        let mut all: Vec<_> = corners(e, id).iter().map(|q| q.y.round() as i64).collect();
        all.sort_unstable();
        all
    };
    let level = heights(&e);
    // R turns the chosen point and leaves the side alone.
    e.press_serif(tip, 1., false, false).unwrap();
    e.finish();
    assert_eq!(e.chosen_serif_handles().len(), 1);
    let sides = corners(&e, id);
    e.begin_serif_transform(Transform::Rotate, start, 1.)
        .unwrap();
    e.drag_to(p(160., 45.), false, 0.);
    assert_eq!(e.transforming().unwrap().sliding, None);
    assert_eq!(corners(&e, id), sides);
    // T changes over to the side, from the shape before R.
    e.begin_serif_tilt(start, 1.).unwrap();
    assert_eq!(e.doc(), &shaped);
    e.drag_to(p(160., 45.), false, 0.);
    assert_eq!(e.transforming().unwrap().sliding, Some(true));
    assert_ne!(corners(&e, id), sides);
    assert_eq!(heights(&e), level);
    let tilted = e.doc().clone();
    // R turns the side as it is, and T goes back.
    e.toggle_sliding().unwrap();
    assert_ne!(heights(&e), level);
    e.begin_serif_tilt(p(160., 45.), 1.).unwrap();
    assert_eq!(e.doc(), &tilted);
    e.cancel();
    assert_eq!(e.doc(), &shaped);
    // Even with the pointer on a point. One undo takes it back.
    e.begin_serif_tilt(tip, 1.).unwrap();
    e.drag_to(p(160., 45.), false, 0.);
    e.finish();
    assert_ne!(e.doc(), &shaped);
    assert_eq!(e.chosen_serif_handles().len(), 1);
    e.undo();
    assert_eq!(e.doc(), &shaped);
    e.clear_serif_edges();
    assert!(e.begin_serif_tilt(start, 1.).is_err());
}
#[test]
fn a_turning_end_snaps_to_the_other_one() {
    let (mut e, _) = crossbar();
    e.smart = true;
    let turn = |e: &mut Editor, x: f64, degrees: f64, shift: bool, bypass: bool| {
        let c = p(x, 125.);
        e.begin_serif_transform(Transform::Rotate, c - Vec2::new(0., 100.), 1.)
            .unwrap();
        let v = Vec2::from_angle((degrees - 90.).to_radians()) * 100.;
        e.drag_with_modifiers(c + v, shift, 0., bypass);
        let snapped = e.parallel_to().is_some();
        (e.transforming().unwrap().angle.to_degrees(), snapped)
    };
    // No other ending, so nothing to snap to.
    let (angle, snapped) = turn(&mut e, 100., 40., false, false);
    assert!((angle - 40.).abs() < 1e-9 && !snapped);
    e.finish();
    click(&mut e, p(400., 125.), false);
    for (by, shift, bypass, expected, on) in [
        (37., false, false, 40., true),
        (43., false, false, 40., true),
        (30., false, false, 30., false),
        (37., false, true, 37., false),
        (37., true, false, 30., false),
    ] {
        let (angle, snapped) = turn(&mut e, 400., by, shift, bypass);
        assert!((angle - expected).abs() < 1e-6, "{by} {angle}");
        assert_eq!(snapped, on, "{by}");
        e.cancel();
    }
    e.smart = false;
    assert!(!turn(&mut e, 400., 38., false, false).1);
    e.cancel();
    // The points of the side do the same.
    e.smart = true;
    e.clear_serif_edges();
    e.press_points(p(400., 100.), 1., false, false, false);
    e.finish();
    e.press_points(p(400., 150.), 1., false, false, true);
    e.finish();
    e.begin_transform(Transform::Rotate, p(400., 25.), 1.)
        .unwrap();
    let v = Vec2::from_angle((38. - 90_f64).to_radians()) * 100.;
    e.drag_to(p(400., 125.) + v, false, 0.);
    assert!((e.transforming().unwrap().angle.to_degrees() - 40.).abs() < 1e-6);
    assert!(e.parallel_to().is_some());
}

#[test]
fn moving_a_plain_edge_keeps_the_slanted_ending() {
    for direct in [false, true] {
        let (mut e, id) = crossbar();
        e.begin_serif_transform(Transform::Rotate, p(100., 25.), 1.)
            .unwrap();
        e.drag_to(p(200., 25.), false, 0.);
        e.finish();
        let before = e.doc().clone();
        let drag = |e: &mut Editor| {
            let start = p(250., 100.);
            if direct {
                assert!(matches!(
                    e.press_points(start, 1., false, false, false),
                    Some(CurveTarget::Segment(..))
                ));
            } else {
                assert!(e.press_serif(start, 1., false, false).unwrap());
            }
            e.drag_to(p(290., 120.), false, 0.);
            e.drag_to(p(260., 80.), false, 0.);
            let pts = corners(e, id);
            let upper = pts
                .iter()
                .find(|v| v.x < 200. && (v.y - 80.).abs() < 1e-6)
                .unwrap();
            let lower = pts
                .iter()
                .find(|v| v.x < 200. && (v.y - 150.).abs() < 1e-6)
                .unwrap();
            assert!((upper.x - lower.x - 70.).abs() < 1e-6);
            assert_eq!(e.item(id).serifs().len(), 1);
        };
        drag(&mut e);
        e.cancel();
        assert_eq!(e.doc(), &before);
        drag(&mut e);
        e.finish();
        assert_eq!(e.item(id).serifs().len(), 1);
        e.undo();
        assert_eq!(e.doc(), &before);
    }
}

#[test]
fn face_drag_moves_the_shape_as_one_edit() {
    for direct in [false, true] {
        let (mut e, id) = crossbar();
        e.smart = false;
        let before = e.doc().clone();
        let old = corners(&e, id);
        let drag = |e: &mut Editor| {
            let at = p(250., 125.);
            if direct {
                e.press_points(at, 1., false, false, false);
            } else {
                e.press_serif_marquee(at, 1., false, Some(id));
            }
            e.drag_to(p(300., 135.), false, 0.);
            e.drag_to(p(260., 145.), false, 0.);
            for (a, b) in old.iter().zip(corners(e, id)) {
                assert!(b.distance(*a + Vec2::new(10., 20.)) < 1e-6);
            }
        };
        drag(&mut e);
        e.cancel();
        assert_eq!(e.doc(), &before);
        drag(&mut e);
        e.finish();
        e.undo();
        assert_eq!(e.doc(), &before);
    }
}

#[test]
fn curl_fields_round_trip_cancel_and_undo() {
    let (mut e, id) = stroke();
    click(&mut e, p(20., 0.), false);
    e.set_serif_style(SerifStyle::Curl).unwrap();
    let before = e.doc().clone();
    let full = bounds(&e, id);
    assert!(full.x1 > 150. && full.y0 < -90.);
    let field = Field::Serif(1, SerifParam::Wrap);
    for cancel in [true, false] {
        e.begin_scrub(field, 0.);
        e.drag_to(p(-0.1, 0.), false, 0.);
        e.drag_to(p(-0.5, 0.), false, 0.);
        assert_eq!(e.item(id).serifs()[0].get(1, SerifParam::Wrap), 0.25);
        assert!(bounds(&e, id).y0 > -50.);
        if cancel {
            e.cancel()
        } else {
            e.finish();
            e.undo();
        }
        assert_eq!(e.doc(), &before);
    }
    let area = e.eval(id).outline().area().abs();
    e.command(Command::Set(Field::Serif(1, SerifParam::Taper), 1.));
    assert!(e.eval(id).outline().area().abs() < area);
    assert_eq!(
        Document::decode(&e.doc().encode().unwrap()).unwrap(),
        *e.doc()
    );
    e.swap_serifs().unwrap();
    assert!(bounds(&e, id).x0 < -110.);
    assert!(e.eval(id).outline().is_finite());
}

#[test]
fn curl_handles_move_from_the_start_and_undo_on_either_end() {
    for end in [0, 1] {
        let (mut e, id) = stroke();
        click(&mut e, p(20., 0.), false);
        e.set_serif_style(SerifStyle::Curl).unwrap();
        if end == 0 {
            e.swap_serifs().unwrap();
        }
        let radius = grip(&e, end, SerifPart::Radius);
        let before = e.doc().clone();
        for cancel in [true, false] {
            assert!(e.press_serif(radius.at, 1., false, false).unwrap());
            e.drag_to(radius.at + Vec2::new(20., -30.), false, 0.);
            e.drag_to(radius.at + Vec2::new(0., -10.), false, 0.);
            assert!((e.item(id).serifs()[0].ends[end].radius - 1.41).abs() < 1e-8);
            if cancel {
                e.cancel()
            } else {
                e.finish();
                e.undo();
            }
            assert_eq!(e.doc(), &before);
        }
        e.set_curl_mode(CurlMode::Archimedean).unwrap();
        let arch = e.eval(id).outline().clone();
        e.set_curl_mode(CurlMode::Circle).unwrap();
        assert_eq!(e.doc(), &before);
        e.set_curl_mode(CurlMode::Logarithmic).unwrap();
        assert_ne!(&arch, e.eval(id).outline());
        let before = e.doc().clone();
        assert_eq!(Document::decode(&before.encode().unwrap()).unwrap(), before);
        let h = grip(&e, end, SerifPart::Wrap);
        let arm = h.at - h.origin;
        let dir = if end == 1 { -1. } else { 1. };
        for cancel in [true, false] {
            assert!(e.press_serif(h.at, 1., false, false).unwrap());
            for i in 1..=8 {
                let angle = dir * std::f64::consts::TAU * f64::from(i) / 8.;
                let v = Vec2::from_angle(arm.atan2() + angle) * arm.hypot();
                e.drag_to(h.origin + v, false, 0.);
                let wrap = e.item(id).serifs()[0].ends[end].wrap;
                assert!((wrap - 1.75 - f64::from(i) / 8.).abs() < 1e-8);
            }
            if cancel {
                e.cancel()
            } else {
                e.finish();
                e.undo();
            }
            assert_eq!(e.doc(), &before);
        }
    }
}

#[test]
fn pitch_drag_tracks_the_pointer_without_changing_radius_or_wrap() {
    for mode in [CurlMode::Archimedean, CurlMode::Logarithmic] {
        let (mut e, id) = stroke();
        click(&mut e, p(20., 0.), false);
        e.set_serif_style(SerifStyle::Curl).unwrap();
        e.set_curl_mode(mode).unwrap();
        let h = grip(&e, 1, SerifPart::Spacing);
        let before = e.doc().clone();
        let old = e.item(id).serifs()[0].ends[1];
        for cancel in [true, false] {
            assert!(e.press_serif(h.at, 2., false, false).unwrap());
            e.drag_to(h.at + Vec2::new(0., -4.), false, 0.);
            let dst = h.at + Vec2::new(0., 2.);
            e.drag_to(dst, false, 0.);
            assert!(grip(&e, 1, SerifPart::Spacing).at.distance(dst) < 1e-7);
            let new = e.item(id).serifs()[0].ends[1];
            assert_eq!((new.wrap, new.radius), (old.wrap, old.radius));
            assert!(new.pitch_offset > 0.);
            if cancel {
                e.cancel()
            } else {
                e.finish();
                e.undo();
            }
            assert_eq!(e.doc(), &before);
        }
    }
}

#[test]
fn arc_width_and_smooth_are_independent_of_the_arm() {
    let (mut e, id) = stroke();
    click(&mut e, p(20., 0.), false);
    e.set_serif_style(SerifStyle::Curl).unwrap();
    let old = e.item(id).serifs()[0].ends[1];
    let right = bounds(&e, id).x1;
    let set = |e: &mut Editor, param, value| e.command(Command::Set(Field::Serif(1, param), value));
    set(&mut e, SerifParam::ArcWidth, 0.2);
    assert!((bounds(&e, id).x1 - right - 4.2).abs() < 0.02);
    assert_eq!(e.item(id).serifs()[0].ends[1].thickness, old.thickness);
    let smooth = e.eval(id).outline().clone();
    let entrance = |path: &kurbo::BezPath| {
        use kurbo::{ParamCurve, ParamCurveCurvature};
        path.segments()
            .find(|s| s.start().distance(p(106., 0.)) < 1e-6)
            .unwrap()
            .to_cubic()
            .curvature(0.)
            .abs()
    };
    set(&mut e, SerifParam::Smooth, 0.);
    assert!(entrance(&smooth) < 0.1 * entrance(e.eval(id).outline()));
    set(&mut e, SerifParam::Smooth, 1.);
    set(&mut e, SerifParam::Taper, 1.);
    set(&mut e, SerifParam::Wrap, 0.04);
    assert!(e.eval(id).outline().is_finite());
    assert_eq!(
        Document::decode(&e.doc().encode().unwrap()).unwrap(),
        *e.doc()
    );
}

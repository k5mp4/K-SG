//! Ornaments along paths, brushes and live symmetry.
use k_sg_core::*;
use kurbo::Shape;
use std::sync::Arc;

const WAVE: &str = "M20 120C80 20 150 20 200 110C240 180 320 170 380 60";
fn editor(d: &str) -> Editor {
    let mut e = Editor::new(Document::default());
    draw(&mut e, d);
    e
}
/// A new path with a line, which gets selected.
fn draw(e: &mut Editor, d: &str) {
    let path = BezPath::from_svg(d).unwrap();
    let mut r = path.bounding_box();
    r.y1 = r.y1.max(r.y0 + 0.001);
    let unit = Affine::scale_non_uniform(r.width().recip(), r.height().recip())
        * Affine::translate(-r.origin().to_vec2());
    let mut item = Item::new(Kind::Path(unit * path), r, INK);
    (item.fill, item.stroke) = (None, Some(INK));
    e.insert(vec![item], Vec2::ZERO)
}
fn select_all(e: &mut Editor) {
    let ids: Vec<_> = e.doc().items().map(|i| i.id).collect();
    for id in ids {
        e.select(Some(id), true)
    }
}
fn preset(key: &str) -> Arc<Brush> {
    presets().iter().find(|p| p.key == key).unwrap().brush()
}
fn shown(e: &Editor) -> &Arc<Decorated> {
    e.eval(e.primary().unwrap()).decorated().unwrap()
}
fn layer(e: &Editor, k: usize) -> &DecorLayer {
    &e.item(e.primary().unwrap()).decor().unwrap().layers[k]
}
fn set(e: &mut Editor, k: usize, p: DecorParam, v: f64) {
    e.command(Command::Set(Field::Decor(k, p), v))
}
fn anchors(e: &Editor) -> Vec<Point> {
    shown(e).spots.iter().map(|s| s.anchor).collect()
}
fn near(a: Point, b: Point) -> bool {
    a.distance(b) < 1e-4
}
/// Pull a grip. Escape must bring everything back, and so must one Undo.
fn pull(e: &mut Editor, handle: DecorHandle, by: Vec2) {
    let grip = *e
        .decor_grips(1.)
        .iter()
        .find(|g| g.handle == handle)
        .unwrap_or_else(|| panic!("no {handle:?}"));
    let press = |e: &mut Editor| assert_eq!(e.press_decor(grip.at, 1.), Some(handle));
    check_drag(e, press, grip.at, by)
}
fn check_drag(e: &mut Editor, press: impl Fn(&mut Editor), at: Point, by: Vec2) {
    let before = e.doc().clone();
    press(e);
    e.drag_to(at + by * 0.4, false, 0.);
    e.drag_to(at + by, false, 0.);
    assert!(*e.doc() != before, "nothing moved");
    let there = e.doc().clone();
    // The way to a place does not matter.
    e.drag_to(at - by * 0.7, false, 0.);
    e.drag_to(at + by, false, 0.);
    assert!(*e.doc() == there, "steps add up");
    e.cancel();
    assert!(*e.doc() == before, "Escape");
    press(e);
    e.drag_to(at + by, false, 0.);
    e.finish();
    assert!(*e.doc() == there);
    e.undo();
    assert!(*e.doc() == before, "Undo");
    e.redo();
    assert!(*e.doc() == there)
}

#[test]
fn a_brush_follows_the_path_and_keeps_its_spacing() {
    let mut e = editor(WAVE);
    e.add_brush(&preset("leaf")).unwrap();
    set(&mut e, 0, DecorParam::Spacing, 25.);
    let id = e.primary().unwrap();
    let rail = &Rail::all(e.eval(id).outline(), false)[0];
    let feet: Vec<f64> = anchors(&e).iter().map(|p| rail.nearest(*p).0).collect();
    let gaps: Vec<f64> = feet.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.len() > 10);
    assert!(
        gaps.iter()
            .all(|g| (g - gaps[0]).abs() < 0.01 && (g - 25.).abs() < 2.),
        "{gaps:?}"
    );
    // Leaves take turns, and point away from the path on both sides.
    let sides: Vec<bool> = shown(&e).spots.iter().map(|s| s.slot & 1 == 1).collect();
    assert!(sides.windows(2).all(|w| w[0] != w[1]));
    // An edit of the path moves them at once.
    let old = anchors(&e);
    let end = e.eval(id).path.elements()[1].end_point().unwrap();
    let before = e.doc().clone();
    e.press_curve(end, 1., false, false).unwrap();
    e.drag_to(end + Vec2::new(30., 40.), false, 0.);
    let new = anchors(&e);
    assert!(old.iter().zip(&new).any(|(a, b)| a.distance(*b) > 10.));
    let rail = &Rail::all(e.eval(id).outline(), false)[0];
    assert!(new.iter().all(|p| rail.nearest(*p).1 < 0.01));
    e.finish();
    e.undo();
    assert!(*e.doc() == before);
}
#[test]
fn all_modes_draw_along_open_and_closed_paths() {
    for d in [
        WAVE,
        "M0 0H200V120H0Z",
        "M100 0C160 0 160 100 100 100S40 0 100 0Z",
    ] {
        for mode in BrushMode::ALL {
            for side in BrushSide::ALL {
                let mut e = editor(d);
                e.add_brush(&preset("vine")).unwrap();
                e.edit_decor(DecorEdit::Mode(0, mode)).unwrap();
                e.edit_decor(DecorEdit::Side(0, side)).unwrap();
                let s = shown(&e);
                assert!(!s.pieces.is_empty(), "{mode:?} {side:?}");
                assert!(s.pieces.iter().all(|p| p.path.is_finite()));
                let r = e.eval(e.primary().unwrap()).rect.inflate(120., 120.);
                for p in &s.pieces {
                    let b = p.path.bounding_box();
                    assert!(r.contains(b.origin()) && r.contains(Point::new(b.x1, b.y1)))
                }
            }
        }
    }
}
#[test]
fn a_stretched_bar_keeps_its_width_and_its_length() {
    let mut e = editor("M0 0H300");
    e.add_brush(&preset("single-line")).unwrap();
    let r = shown(&e).pieces[0].path.bounding_box();
    assert!(
        (r.width() - 300.).abs() < 1e-3 && (r.height() - 2.4).abs() < 1e-3,
        "{r}"
    );
    // Between two ends that keep their shape, only the middle gets longer.
    e.edit_decor(DecorEdit::Mode(0, BrushMode::Between))
        .unwrap();
    let r = shown(&e).pieces[0].path.bounding_box();
    assert!((r.width() - 300.).abs() < 1e-3);
}
#[test]
fn single_copies_keep_their_changes() {
    let mut e = editor(WAVE);
    e.add_brush(&preset("dot")).unwrap();
    set(&mut e, 0, DecorParam::Spacing, 40.);
    let all = anchors(&e);
    assert!(e.press_spot(all[2], 1.));
    e.finish();
    assert_eq!(e.spot().unwrap().slot, 4);
    assert!(!e.can_undo() || e.spot_edit().unwrap() == Edit::default());
    check_drag(
        &mut e,
        |e| assert!(e.press_spot(all[2], 1.)),
        all[2],
        Vec2::new(6., -30.),
    );
    assert!(near(e.spot().unwrap().anchor, all[2] + Vec2::new(6., -30.)));
    pull(&mut e, DecorHandle::Size, Vec2::new(5., 5.));
    pull(&mut e, DecorHandle::Turn, Vec2::new(0., 20.));
    e.edit_spot(SpotEdit::Color(Some(0xff0000))).unwrap();
    let slot = e.spot().unwrap().slot;
    let edit = e.spot_edit().unwrap();
    // The path changes, the difference stays.
    let id = e.primary().unwrap();
    e.command(Command::Set(Field::W, 500.));
    set(&mut e, 0, DecorParam::Spacing, 55.);
    let kept = &layer(&e, 0).brush().unwrap().edits[&slot];
    assert_eq!(*kept, edit);
    let red = shown(&e).pieces.iter().filter(|p| p.color == 0xff0000);
    assert_eq!(red.count(), 1);
    // Hide it, bring it back, and forget all of it.
    e.choose_spot(Some((0, slot, 0)));
    e.edit_spot(SpotEdit::Hide).unwrap();
    assert!(shown(&e).pieces.iter().all(|p| p.slot != Some(slot)));
    e.edit_spot(SpotEdit::Hide).unwrap();
    e.edit_spot(SpotEdit::ResetParam(SpotParam::X)).unwrap();
    assert_eq!(e.spot_edit().unwrap().get(SpotParam::X), 0.);
    e.edit_spot(SpotEdit::Reset).unwrap();
    assert!(layer(&e, 0).brush().unwrap().edits.is_empty());
    assert_eq!(e.primary(), Some(id))
}
#[test]
fn master_and_instance_edits_stay_apart() {
    let mut e = editor(WAVE);
    e.add_brush(&preset("diamond")).unwrap();
    let brush = layer(&e, 0).brush().unwrap().brush;
    let count = shown(&e).spots.len();
    let area = |e: &Editor| -> Vec<f64> {
        let all = shown(e).pieces.iter();
        all.map(|p| p.path.area().abs()).collect()
    };
    let old = area(&e);
    // The artwork of all copies.
    let target = BenchTarget::Brush(brush);
    let before = e.doc().clone();
    let (mut child, _) = e.open_bench(target).unwrap();
    select_all(&mut child);
    child.command(Command::Set(Field::W, 128.));
    e.show_bench(target, &child).unwrap();
    assert!(
        area(&e)
            .iter()
            .zip(&old)
            .all(|(a, b)| (a / b - 2.).abs() < 1e-6)
    );
    e.close_bench(false);
    assert!(*e.doc() == before);
    let (mut child, _) = e.open_bench(target).unwrap();
    select_all(&mut child);
    child.command(Command::Set(Field::W, 128.));
    e.show_bench(target, &child).unwrap();
    e.close_bench(true);
    let twice = area(&e);
    e.undo();
    assert!(*e.doc() == before, "one entry");
    e.redo();
    assert_eq!(area(&e), twice);
    // One copy.
    let id = e.primary().unwrap();
    let slot = shown(&e).spots[3].slot;
    e.choose_spot(Some((0, slot, 0)));
    let target = BenchTarget::Spot {
        item: id,
        layer: 0,
        slot,
    };
    let (mut child, at) = e.open_bench(target).unwrap();
    assert!(near(
        at * child.brush_anchor().unwrap(),
        e.spot().unwrap().anchor
    ));
    select_all(&mut child);
    child.command(Command::Set(Field::H, 300.));
    e.show_bench(target, &child).unwrap();
    e.close_bench(true);
    let one = area(&e);
    let changed = one
        .iter()
        .zip(&twice)
        .filter(|(a, b)| (*a - *b).abs() > 1e-6);
    assert_eq!((changed.count(), one.len()), (1, count));
    assert!(e.spot_edit().unwrap().own_shape());
    // The brush takes over the artwork of the copy.
    e.push_spot().unwrap();
    assert!(!e.spot_edit().unwrap().own_shape());
    let all = area(&e);
    assert!(all.iter().all(|a| (a - one[3]).abs() < 1e-6));
    e.undo();
    e.choose_spot(Some((0, slot, 0)));
    e.edit_spot(SpotEdit::Relink).unwrap();
    assert_eq!(area(&e), twice)
}
#[test]
fn the_anchor_point_of_a_brush_moves_with_one_undo() {
    let mut e = editor(WAVE);
    e.add_brush(&preset("leaf")).unwrap();
    let target = BenchTarget::Brush(layer(&e, 0).brush().unwrap().brush);
    let (mut child, _) = e.open_bench(target).unwrap();
    let at = child.brush_anchor().unwrap();
    check_drag(
        &mut child,
        |c| assert!(c.press_anchor(at, 1.)),
        at,
        Vec2::new(20., -10.),
    );
    assert!(near(
        child.brush_anchor().unwrap(),
        at + Vec2::new(20., -10.)
    ));
    child.place_anchor(0.5, 0.5);
    let old = shown(&e).pieces[0].path.bounding_box();
    e.show_bench(target, &child).unwrap();
    e.close_bench(true);
    assert!(shown(&e).pieces[0].path.bounding_box() != old);
    // The mark never gets into a file.
    assert!(!e.doc().encode().unwrap().contains("\"anchor\": null"))
}
#[test]
fn every_grip_can_be_taken_back() {
    let mut e = editor(WAVE);
    e.add_brush(&preset("leaf")).unwrap();
    for (handle, by) in [
        (DecorHandle::Start, Vec2::new(40., -30.)),
        (DecorHandle::End, Vec2::new(-40., 50.)),
        (DecorHandle::Size, Vec2::new(12., -9.)),
        (DecorHandle::Turn, Vec2::new(9., 20.)),
        (DecorHandle::Offset, Vec2::new(-10., -16.)),
        (DecorHandle::Spacing, Vec2::new(12., -8.)),
    ] {
        pull(&mut e, handle, by)
    }
    e.add_decor(Make::Offset(Default::default())).unwrap();
    assert_eq!(e.decor_layer(), Some(1));
    pull(&mut e, DecorHandle::Distance, Vec2::new(10., -16.));
    e.add_decor(Make::Spiral(Default::default())).unwrap();
    pull(&mut e, DecorHandle::Curl(0), Vec2::new(10., -16.));
    pull(&mut e, DecorHandle::Curl(1), Vec2::new(10., 16.));
    e.add_decor(Make::Branch(Default::default())).unwrap();
    pull(&mut e, DecorHandle::Position, Vec2::new(50., 26.));
    pull(&mut e, DecorHandle::Tip, Vec2::new(10., 26.));
    e.add_decor(Make::Width(Default::default())).unwrap();
    pull(&mut e, DecorHandle::Width(0, true), Vec2::new(-4., 6.));
    pull(&mut e, DecorHandle::Width(1, false), Vec2::new(4., -6.));
    e.add_decor(Make::Symmetry(Default::default())).unwrap();
    pull(&mut e, DecorHandle::Center, Vec2::new(33., 14.));
    pull(&mut e, DecorHandle::Angle, Vec2::new(33., 14.));
    let f = Field::Decor(0, DecorParam::Size);
    check_drag(
        &mut e,
        |e| e.begin_scrub(f, 40.),
        Point::ZERO,
        Vec2::new(30., 0.),
    );
}
#[test]
fn width_stops_and_ramps_are_pulled_from_their_start() {
    let mut e = editor("M0 0H200");
    e.add_decor(Make::Width(WidthLine {
        width: 20.,
        taper: [0.; 2],
        ..Default::default()
    }))
    .unwrap();
    // The first line of an unfilled path replaces its plain one.
    assert!(e.item(e.primary().unwrap()).decor().unwrap().bare);
    let stops = |e: &Editor| match &layer(e, 0).make {
        Make::Width(l) => l.shape.stops.clone(),
        _ => unreachable!(),
    };
    check_drag(
        &mut e,
        |e| assert!(e.press_rail(Point::new(80., 0.), 1.)),
        Point::new(80., 0.),
        Vec2::new(20., -10.),
    );
    let s = stops(&e);
    assert_eq!(s.len(), 3);
    assert!((s[1].t - 0.5).abs() < 1e-6 && s[1].v > 1.5, "{s:?}");
    let top = shown(&e).pieces[0].path.bounding_box();
    assert!((top.y0 + 10. * s[1].v).abs() < 0.1, "{top} {s:?}");
    // The curve in the inspector.
    let press = |e: &mut Editor| e.press_ramp(0, RampKind::Width, Some(1), Point::new(0.5, 2.));
    check_drag(&mut e, press, Point::new(0.5, 2.), Vec2::new(0.1, -1.2));
    let press = |e: &mut Editor| e.press_ramp(0, RampKind::Width, None, Point::new(0.25, 0.7));
    check_drag(&mut e, press, Point::new(0.25, 0.7), Vec2::new(0.05, 0.3));
    assert_eq!(stops(&e).len(), 4);
    e.remove_ramp_stop(0, RampKind::Width, 1);
    e.remove_ramp_stop(0, RampKind::Width, 0);
    assert_eq!(stops(&e).len(), 3);
    // Both sides with profiles of their own.
    e.edit_decor(DecorEdit::Halves(0)).unwrap();
    pull(&mut e, DecorHandle::Width(2, true), Vec2::new(0., 10.));
    let r = shown(&e).pieces[0].path.bounding_box();
    assert!(r.y1 > 15. && r.y0 > -18.5, "{r}");
}
#[test]
fn attached_copies_slide_along_the_path() {
    let mut e = editor("M0 0H200");
    e.add_brush(&preset("star")).unwrap();
    e.edit_decor(DecorEdit::Mode(0, BrushMode::Attach)).unwrap();
    assert_eq!(anchors(&e).len(), 3);
    check_drag(
        &mut e,
        |e| assert!(e.press_spot(Point::new(100., 0.), 1.)),
        Point::new(100., 0.),
        Vec2::new(30., -20.),
    );
    assert!(near(e.spot().unwrap().anchor, Point::new(130., 0.)));
    e.choose_spot(None);
    check_drag(
        &mut e,
        |e| assert!(e.press_rail(Point::new(60., 3.), 1.)),
        Point::new(60., 3.),
        Vec2::new(-10., 0.),
    );
    assert_eq!(anchors(&e).len(), 4);
    assert!(near(e.spot().unwrap().anchor, Point::new(50., 0.)));
    assert!(e.remove_spot());
    assert_eq!(anchors(&e).len(), 3);
    // Counted copies become free with all their differences.
    e.edit_decor(DecorEdit::Mode(0, BrushMode::Repeat)).unwrap();
    set(&mut e, 0, DecorParam::Spacing, 50.);
    e.choose_spot(Some((0, 4, 0)));
    e.edit_spot(SpotEdit::Color(Some(0xff))).unwrap();
    let (old, places) = (shown(&e).pieces[2].path.to_svg(), anchors(&e));
    e.edit_decor(DecorEdit::Attach(0)).unwrap();
    assert_eq!(anchors(&e), places);
    assert_eq!(shown(&e).pieces[2].path.to_svg(), old);
    assert_eq!(shown(&e).pieces[2].color, 0xff)
}
#[test]
fn symmetry_repeats_everything_and_can_be_released() {
    let mut e = editor(WAVE);
    e.add_brush(&preset("leaf")).unwrap();
    let one = shown(&e).pieces.len();
    e.add_decor(Make::Symmetry(LiveSymmetry::default()))
        .unwrap();
    assert_eq!(shown(&e).pieces.len(), 4 * one);
    let id = e.primary().unwrap();
    let r = e.eval(id).extent();
    let c = e.decor_axes()[0].1;
    assert!((r.center() - c).hypot() < 0.01, "{r} {c}");
    // The path itself shows four times, too.
    assert_eq!(
        e.eval(id)
            .ornaments(e.item(id))
            .filter(|b| b.line.is_some())
            .count(),
        3
    );
    // The axes stay where they are while the path is edited.
    let end = e.eval(id).path.elements()[0].end_point().unwrap();
    e.press_curve(end, 1., false, false).unwrap();
    e.drag_to(end - Vec2::new(60., 45.), false, 0.);
    e.finish();
    assert!(near(e.decor_axes()[0].1, c));
    let whole: f64 = shown(&e).pieces.iter().map(|p| p.path.area().abs()).sum();
    let before = e.doc().clone();
    e.release_twins().unwrap();
    assert_eq!(e.selected().len(), 4);
    let ids = e.selected().to_vec();
    let parts: f64 = ids
        .iter()
        .flat_map(|&id| &e.eval(id).decorated().unwrap().pieces)
        .map(|p| p.path.area().abs())
        .sum();
    assert!((parts - whole).abs() < 1e-3 * whole);
    // The same picture, leaf by leaf.
    for &id in &ids {
        for s in &e.eval(id).decorated().unwrap().spots {
            assert!(r.inflate(70., 70.).contains(s.anchor))
        }
    }
    e.undo();
    assert!(*e.doc() == before);
    let one = shown(&e).pieces.len() / 4;
    for (kind, count) in [
        (MirrorKind::X, 2),
        (MirrorKind::Radial, 6),
        (MirrorKind::Axis, 2),
    ] {
        e.edit_decor(DecorEdit::Mirror(1, kind)).unwrap();
        assert_eq!(shown(&e).pieces.len(), count * one)
    }
}
#[test]
fn released_reflections_match_the_live_ones() {
    let mut e = editor(WAVE);
    e.add_brush(&preset("leaf")).unwrap();
    e.edit_decor(DecorEdit::Side(0, BrushSide::Left)).unwrap();
    e.add_decor(Make::Symmetry(LiveSymmetry::default()))
        .unwrap();
    let boxes = |p: &[Piece]| -> Vec<Rect> { p.iter().map(|p| p.path.bounding_box()).collect() };
    let live = boxes(&shown(&e).pieces);
    e.release_twins().unwrap();
    let ids = e.selected().to_vec();
    let free = ids
        .iter()
        .flat_map(|&id| boxes(&e.eval(id).decorated().unwrap().pieces));
    for r in free {
        let near = |b: &Rect| (b.origin() - r.origin()).hypot() + (b.x1 - r.x1).abs() < 1e-3;
        assert!(live.iter().any(near), "{r}")
    }
}
#[test]
fn expanding_gives_plain_curves_with_the_same_picture() {
    let mut e = editor(WAVE);
    e.add_decor(Make::Width(Default::default())).unwrap();
    e.add_brush(&preset("leaf")).unwrap();
    e.add_decor(Make::Spiral(Default::default())).unwrap();
    e.add_decor(Make::Symmetry(Default::default())).unwrap();
    let (id, before) = (e.primary().unwrap(), e.doc().clone());
    let pieces: Vec<_> = shown(&e).pieces.iter().map(|p| p.path.clone()).collect();
    let made = e.expand_decor().unwrap();
    assert_eq!(made, pieces.len());
    // The guide stays, but it was not visible before.
    assert!(e.item(id).hidden && e.item(id).decor().is_none());
    let items: Vec<_> = e.doc().items().filter(|i| i.id != id).collect();
    for (i, p) in items.iter().zip(&pieces) {
        assert!(matches!(i.kind, Kind::Path(_)) && i.fill.is_some());
        let (a, b) = (e.eval(i.id).outline(), p);
        assert_eq!(a.elements().len(), b.elements().len());
        assert!((a.area() - b.area()).abs() < 1e-6 * b.area().abs().max(1.))
    }
    // Lines need few points.
    let line = pieces[0].elements().len();
    assert!(line < 40, "{line}");
    e.undo();
    assert!(*e.doc() == before)
}
#[test]
fn brushes_come_from_shapes_and_groups() {
    let mut e = editor("M0 0H200");
    let path = e.primary().unwrap();
    let mut round = Item::new(Kind::Ellipse, Rect::new(300., 0., 320., 20.), 0xaa0000);
    let mut square = Item::new(
        Kind::Rectangle { radius: 3. },
        Rect::new(310., 10., 340., 40.),
        0x00aa00,
    );
    (round.id, square.id) = (1, 2);
    e.insert(vec![round, square], Vec2::ZERO);
    e.group().unwrap();
    let id = e.brush_from_selection().unwrap();
    let brush = e.doc().brushes()[&id].clone();
    assert_eq!(brush.picture().len(), 2);
    assert!(brush.plan.colors && e.brush_uses(id) == 0);
    e.select(Some(path), false);
    e.add_brush(&brush).unwrap();
    assert_eq!((e.doc().brushes().len(), e.brush_uses(id)), (1, 1));
    let colors: std::collections::HashSet<_> = shown(&e).pieces.iter().map(|p| p.color).collect();
    assert_eq!(colors, [0xaa0000, 0x00aa00].into());
    e.edit_decor(DecorEdit::Color(0, Some(0x123456))).unwrap();
    assert!(shown(&e).pieces.iter().all(|p| p.color == 0x123456));
    assert!(e.remove_brush(id).is_err());
    e.edit_decor(DecorEdit::Remove(0)).unwrap();
    // A brush of the user stays without a use.
    assert!(e.doc().brushes().contains_key(&id));
    e.remove_brush(id).unwrap();
    assert!(e.doc().brushes().is_empty());
    e.undo();
    assert_eq!(e.doc().brushes().len(), 1);
    // Ornaments become a part of a brush as plain areas.
    e.select(Some(path), false);
    e.add_brush(&preset("dot")).unwrap();
    let dots = shown(&e).pieces.len();
    let id = e.brush_from_selection().unwrap();
    assert_eq!(e.doc().brushes()[&id].picture().len(), dots + 1)
}
#[test]
fn a_file_holds_everything_it_needs() {
    let mut e = editor(WAVE);
    e.add_decor(Make::Width(Default::default())).unwrap();
    e.add_brush(&preset("acanthus")).unwrap();
    let slot = shown(&e).spots[1].slot;
    e.choose_spot(Some((1, slot, 0)));
    e.edit_spot(SpotEdit::Color(Some(0xff00ff))).unwrap();
    let ramp = Ramp::shape(RampShape::Swell);
    e.edit_decor(DecorEdit::Ramp(1, RampKind::Size, ramp))
        .unwrap();
    e.add_decor(Make::Branch(Default::default())).unwrap();
    e.add_decor(Make::Symmetry(Default::default())).unwrap();
    let text = e.doc().encode().unwrap();
    let mut again = Editor::new(Document::decode(&text).unwrap());
    assert!(again.doc() == e.doc());
    select_all(&mut again);
    let paths =
        |e: &Editor| -> Vec<String> { shown(e).pieces.iter().map(|p| p.path.to_svg()).collect() };
    assert_eq!(paths(&again), paths(&e));
    set(&mut again, 1, DecorParam::Size, 20.);
    assert_ne!(paths(&again), paths(&e));
    // Presets that are no longer used leave the file.
    again.edit_decor(DecorEdit::Remove(1)).unwrap();
    assert!(again.doc().brushes().is_empty());
    // A missing brush is an error instead of a crash.
    let broken = text.replacen("\"brush\": ", "\"brush\": 9", 1);
    assert!(Document::decode(&broken).is_err());
    // Files without ornaments stay as they were.
    let plain = editor(WAVE).doc().encode().unwrap();
    assert!(!plain.contains("decor") && !plain.contains("brushes"))
}
#[test]
fn the_whole_way_from_a_drawing_to_a_frame() {
    // 1 a curve, 2 an own SVG, 3 along the curve
    let mut e = editor("M200 20C120 10 60 50 40 90S20 160 20 200");
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><g transform="translate(5 5)">
        <path fill="#884400" d="M0 10C0 0 10 0 10 0S10 10 0 10Z"/><circle cx="12" cy="12" r="2" fill="none" stroke="#000"/></g></svg>"##;
    let own = import_brush("Petal", svg).unwrap();
    assert!(own.skipped.is_empty());
    e.add_brush(&own.brush).unwrap();
    let id = e.primary().unwrap();
    // 4 the artwork, 5 one copy
    let brush = layer(&e, 0).brush().unwrap().brush;
    let target = BenchTarget::Brush(brush);
    let (mut child, _) = e.open_bench(target).unwrap();
    let first = child.doc().items().next().map(|i| i.id);
    child.select(first, false);
    child.command(Command::Set(Field::H, 25.));
    e.show_bench(target, &child).unwrap();
    e.close_bench(true);
    let slot = shown(&e).spots[1].slot;
    e.choose_spot(Some((0, slot, 0)));
    e.command(Command::Set(Field::Spot(0, slot, SpotParam::ScaleX), 2.));
    assert_eq!(e.spot_edit().unwrap().scale, Vec2::new(2., 1.));
    // 6 the curve moves
    let end = e.eval(id).path.elements()[0].end_point().unwrap();
    e.press_curve(end, 1., false, false).unwrap();
    e.drag_to(end + Vec2::new(0., -10.), false, 0.);
    e.finish();
    let rail = &Rail::all(e.eval(id).outline(), false)[0];
    assert!(anchors(&e).iter().all(|a| rail.nearest(*a).1 < 0.01));
    // 7 a frame, 8 and 9 again after loading
    e.add_decor(Make::Symmetry(Default::default())).unwrap();
    let all = shown(&e).pieces.len();
    let mut e = Editor::new(Document::decode(&e.doc().encode().unwrap()).unwrap());
    e.select(Some(id), false);
    assert_eq!(shown(&e).pieces.len(), all);
    set(&mut e, 0, DecorParam::Offset, 4.);
    e.undo();
    // 10 SVG and plain shapes, which show the same
    let text = e.svg(None).unwrap();
    assert_eq!(text.matches("<path").count(), all + 4);
    let back = import_svg(&text).unwrap();
    e.expand_decor().unwrap();
    assert_eq!(back.items().count(), e.doc().items().count() + 1);
    let r = e.artwork_bounds(false).unwrap();
    let frame = back.items().next().unwrap().rect;
    assert!((r.width() - frame.width()).abs() < 0.5, "{r} {frame}")
}
#[test]
fn a_mask_cuts_the_ornaments() {
    let mut e = editor("M0 0H200");
    let path = e.primary().unwrap();
    e.add_brush(&preset("dot")).unwrap();
    let all = shown(&e).pieces.len();
    e.insert(
        vec![Item::new(Kind::Ellipse, Rect::new(50., -50., 150., 50.), 0)],
        Vec2::ZERO,
    );
    e.select(Some(path), true);
    e.mask().unwrap();
    let d = e.eval(path).decorated().unwrap();
    assert!(d.pieces.len() < all && !d.pieces.is_empty());
    let r = d
        .pieces
        .iter()
        .map(|p| p.path.bounding_box())
        .reduce(|a, b| a.union(b));
    assert!(r.unwrap().x0 >= 49.9 && r.unwrap().x1 <= 150.1);
    // The mask itself is not in the exported artwork.
    assert!(e.svg(None).unwrap().contains("clipPath"));
    e.release_mask().unwrap();
    assert_eq!(e.eval(path).decorated().unwrap().pieces.len(), all)
}
#[test]
fn copies_and_parts_carry_their_brushes() {
    let mut e = editor(WAVE);
    e.add_brush(&preset("bud")).unwrap();
    e.copy();
    let brush = layer(&e, 0).brush().unwrap().brush;
    e.command(Command::Delete);
    assert!(e.doc().brushes().is_empty());
    e.paste();
    assert!(!shown(&e).pieces.is_empty());
    e.command(Command::Duplicate);
    assert_eq!(e.doc().brushes().len(), 1);
    assert!(e.doc().validate().is_ok());
    let _ = brush;
    // Copies of a part follow each other.
    e.make_part().unwrap();
    e.command(Command::Duplicate);
    let group = e.selected_group().unwrap();
    let twin = e.twins(group)[0];
    e.select_group(group, false);
    let inside = e.primary().unwrap();
    let center = shown(&e).pieces[0].path.bounding_box().center();
    assert!(e.enter_group(center, 1.));
    e.select_item(inside, false);
    set(&mut e, 0, DecorParam::Size, 90.);
    e.select_group(twin, false);
    assert_eq!(layer(&e, 0).get(DecorParam::Size), Some(90.));
}
#[test]
fn hits_and_marquees_find_ornaments() {
    let mut e = editor("M0 0H200");
    let id = e.primary().unwrap();
    e.add_brush(&preset("dot")).unwrap();
    set(&mut e, 0, DecorParam::Size, 20.);
    set(&mut e, 0, DecorParam::Offset, 60.);
    e.select(None, false);
    assert_eq!(e.hit(Point::new(0., -60.), 1.), Some(id));
    assert_eq!(e.hit(Point::new(0., -30.), 1.), None);
    // Without its line, the path can still be taken.
    e.select(Some(id), false);
    e.edit_decor(DecorEdit::Bare).unwrap();
    assert_eq!(e.hit(Point::new(100., 0.), 1.), Some(id));
    assert!(e.eval(id).extent().y0 < -69.)
}
#[test]
fn a_library_survives_files_and_merges_without_doubles() {
    let mut l = Library::default();
    let k = l.add(&preset("leaf"), "Leaves").unwrap();
    assert_eq!(l.add(&preset("leaf"), "").unwrap(), k);
    l.duplicate(k);
    l.rename(1, "Mine");
    l.brushes[1].favorite = true;
    let text = l.encode().unwrap();
    let mut other = Library::decode(&text).unwrap();
    assert_eq!(other, l);
    assert_eq!(other.merge(l), 0);
    assert_eq!(
        other.merge(Library::single(LibraryBrush {
            brush: preset("dot"),
            category: String::new(),
            favorite: false,
        })),
        1
    );
    assert_eq!(other.brushes[1].brush.name, "Mine");
    assert!(Library::decode("{}").is_err() && Library::decode("[1").is_err())
}
#[test]
fn a_branch_is_edited_as_a_path_of_its_own() {
    let mut e = editor(WAVE);
    e.add_decor(Make::Branch(Default::default())).unwrap();
    let id = e.primary().unwrap();
    set(&mut e, 0, DecorParam::Count, 3.);
    let old = shown(&e).pieces.len();
    let target = BenchTarget::Branch { item: id, layer: 0 };
    let (mut child, at) = e.open_bench(target).unwrap();
    let root = child.eval(1).path.elements()[0].end_point().unwrap();
    let rail = &Rail::all(e.eval(id).outline(), false)[0];
    assert!(rail.nearest(at * root).1 < 1e-3);
    child.add_brush(&preset("dot")).unwrap();
    e.show_bench(target, &child).unwrap();
    e.close_bench(true);
    assert!(shown(&e).pieces.len() > old);
    assert_eq!(e.doc().brushes().len(), 1);
    assert!(Document::decode(&e.doc().encode().unwrap()).is_ok());
    e.edit_decor(DecorEdit::Inherit(0)).unwrap();
    e.edit_decor(DecorEdit::Tangent(0)).unwrap();
    assert!(shown(&e).pieces.iter().all(|p| p.path.is_finite()))
}

//! Linked copies of parts.
use k_sg_core::*;
use kurbo::Shape;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn add(e: &mut Editor, kind: Kind, r: Rect) -> Id {
    e.insert(vec![Item::new(kind, r, INK)], Vec2::ZERO);
    e.primary().unwrap()
}
fn choose(e: &mut Editor, ids: &[Id]) {
    e.select(None, false);
    for &id in ids {
        if !e.selected().contains(&id) {
            e.select(Some(id), true)
        }
    }
}
/// A bar with a dot above it, as a part.
fn part(e: &mut Editor) -> [Id; 2] {
    let bar = Rect::new(0., 40., 60., 120.);
    let bar = add(e, Kind::Rectangle { radius: 4. }, bar);
    let dot = add(e, Kind::Ellipse, Rect::new(20., 0., 40., 20.));
    choose(e, &[bar, dot]);
    e.make_part().unwrap();
    [bar, dot]
}
/// Duplicate the selection and move it, as one or two edits.
fn copy(e: &mut Editor, delta: Vec2) -> Vec<Id> {
    e.command(Command::Duplicate);
    e.nudge(delta - Vec2::new(20., 20.), false);
    e.selected().to_vec()
}
fn near(a: Rect, b: Rect) {
    let d = [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1];
    assert!(d.iter().all(|v| v.abs() < 1e-6), "{a:?} {b:?}");
}
fn rect(e: &Editor, id: Id) -> Rect {
    e.eval(id).path.bounding_box()
}
fn drag(e: &mut Editor, from: Point, to: Point) {
    e.press(from, 1., false);
    e.drag_to(from + (to - from) * 0.5, false, 0.);
    e.drag_to(to, false, 0.);
    e.finish();
}
fn valid(e: &Editor) {
    e.doc().validate().unwrap();
    let text = e.doc().encode().unwrap();
    assert_eq!(&Document::decode(&text).unwrap(), e.doc());
}

#[test]
fn a_part_is_made_in_place_and_undone_at_once() {
    let mut e = Editor::default();
    let bar = add(&mut e, Kind::Ellipse, Rect::new(10., 10., 50., 50.));
    let before = e.doc().clone();
    assert!(e.selected_copy().is_none());
    e.make_part().unwrap();
    valid(&e);
    let copy = e.selected_copy().unwrap();
    assert_eq!((copy.uses, copy.entered), (1, false));
    assert_eq!(e.doc().parts()[&copy.part].name, "Part 01");
    assert_eq!(e.selected(), [bar]);
    near(rect(&e, bar), Rect::new(10., 10., 50., 50.));
    // No parts inside of parts.
    assert!(e.make_part().is_err());
    e.undo();
    assert_eq!(e.doc(), &before);
    // Other groups become the copy without another group around them.
    let dot = add(&mut e, Kind::Ellipse, Rect::new(90., 10., 99., 50.));
    choose(&mut e, &[bar, dot]);
    e.group().unwrap();
    let g = e.selected_group();
    e.make_part().unwrap();
    assert_eq!(e.selected_group(), g);
    assert_eq!(e.doc().groups().len(), 1);
}

#[test]
fn editing_inside_changes_all_copies_in_one_step() {
    let mut e = Editor::default();
    let [bar, dot] = part(&mut e);
    let other = copy(&mut e, Vec2::new(200., 0.));
    let third = copy(&mut e, Vec2::new(200., 0.));
    assert_eq!(e.selected_copy().unwrap().uses, 3);
    near(rect(&e, third[0]), Rect::new(400., 40., 460., 120.));
    let before = e.doc().clone();
    // Enter the first copy and move its dot.
    assert!(e.enter_group(p(30., 10.), 1.));
    assert_eq!(e.selected(), [dot]);
    assert!(e.selected_copy().unwrap().entered);
    e.press(p(30., 10.), 1., false);
    e.drag_to(p(35., 5.), false, 0.);
    e.drag_to(p(50., 0.), false, 0.);
    for (id, x) in [(dot, 0.), (other[1], 200.), (third[1], 400.)] {
        near(rect(&e, id), Rect::new(40. + x, -10., 60. + x, 10.));
    }
    near(rect(&e, bar), Rect::new(0., 40., 60., 120.));
    e.cancel();
    assert_eq!(e.doc(), &before);
    near(rect(&e, other[1]), Rect::new(220., 0., 240., 20.));
    drag(&mut e, p(30., 10.), p(50., 0.));
    near(rect(&e, third[1]), Rect::new(440., -10., 460., 10.));
    valid(&e);
    // Numbers stay numbers.
    e.command(Command::Set(Field::W, 30.));
    assert_eq!(e.item(third[1]).kind, Kind::Ellipse);
    assert_eq!(e.eval(third[1]).rect.width(), 30.);
    e.undo();
    e.undo();
    assert_eq!(e.doc(), &before);
    near(rect(&e, third[1]), Rect::new(420., 0., 440., 20.));
    e.redo();
    near(rect(&e, third[1]), Rect::new(440., -10., 460., 10.));
}

#[test]
fn a_drag_that_returns_changes_nothing() {
    let mut e = Editor::default();
    let [_, dot] = part(&mut e);
    let other = copy(&mut e, Vec2::new(200., 0.));
    e.enter_group(p(30., 10.), 1.);
    let (before, rev) = (e.doc().clone(), e.revision());
    e.press(p(30., 10.), 1., false);
    e.drag_to(p(50., 30.), false, 0.);
    e.drag_to(p(30., 10.), false, 0.);
    assert_eq!(e.doc(), &before);
    e.finish();
    assert_eq!((e.doc(), e.revision()), (&before, rev));
    near(rect(&e, dot), Rect::new(20., 0., 40., 20.));
    near(rect(&e, other[1]), Rect::new(220., 0., 240., 20.));
}

#[test]
fn place_and_color_belong_to_one_copy() {
    let mut e = Editor::default();
    let [bar, dot] = part(&mut e);
    let other = copy(&mut e, Vec2::new(200., 0.));
    let content = e.doc().parts().clone();
    // Move, resize and paint the second copy as a whole.
    e.command(Command::Fill(Some(0xff0000)));
    drag(&mut e, p(230., 80.), p(230., 180.));
    drag(&mut e, p(260., 220.), p(320., 340.));
    near(rect(&e, other[0]), Rect::new(200., 180., 320., 340.));
    near(rect(&e, other[1]), Rect::new(240., 100., 280., 140.));
    assert_eq!(e.item(bar).fill, Some(INK));
    assert_eq!(e.doc().parts(), &content);
    assert!(e.selected_copy().unwrap().recolored);
    valid(&e);
    // It still follows the part, in its own size and color.
    e.enter_group(p(30., 10.), 1.);
    e.command(Command::Fill(Some(0x00ff00)));
    drag(&mut e, p(30., 10.), p(20., 10.));
    near(rect(&e, other[1]), Rect::new(220., 100., 260., 140.));
    assert_eq!(e.item(dot).fill, Some(0x00ff00));
    assert_eq!(e.item(other[1]).fill, Some(0xff0000));
    e.select(None, false);
    e.select(Some(other[0]), false);
    e.reset_look().unwrap();
    assert_eq!(e.item(other[1]).fill, Some(0x00ff00));
    assert_eq!(e.item(other[0]).fill, Some(INK));
    assert!(e.reset_look().is_err());
    e.undo();
    assert_eq!(e.item(other[1]).fill, Some(0xff0000));
    // Painting inside lets the edited copy follow again as well.
    e.select(None, false);
    e.enter_group(p(240., 120.), 1.);
    assert_eq!(e.selected(), [other[1]]);
    e.command(Command::Fill(Some(0x0000ff)));
    assert_eq!(e.item(dot).fill, Some(0x0000ff));
    assert_eq!(e.item(other[1]).fill, Some(0x0000ff));
    assert_eq!(e.item(other[0]).fill, Some(0xff0000));
    valid(&e);
}

#[test]
fn turned_and_mirrored_copies_follow() {
    let mut e = Editor::default();
    let [bar, dot] = part(&mut e);
    let turned = copy(&mut e, Vec2::new(300., 0.));
    // The box of the copy is 300..360 by 0..120, so its center is 330, 60.
    let before = e.doc().clone();
    assert!(e.press_turn(p(370., -10.), 1.));
    let arm = p(370., -10.) - p(330., 60.);
    e.drag_to(p(340., 100.), false, 0.);
    e.drag_to(p(330. - arm.y, 60. + arm.x), false, 0.);
    near(rect(&e, turned[0]), Rect::new(270., 30., 350., 90.));
    near(rect(&e, turned[1]), Rect::new(370., 50., 390., 70.));
    e.cancel();
    assert_eq!(e.doc(), &before);
    assert!(e.press_turn(p(370., -10.), 1.));
    e.drag_to(p(330. - arm.y, 60. + arm.x), false, 0.);
    e.finish();
    valid(&e);
    // The part keeps its rectangle, only the turned copy shows a path.
    assert!(matches!(e.item(bar).kind, Kind::Rectangle { .. }));
    assert!(matches!(e.item(turned[0]).kind, Kind::Path(_)));
    e.select(None, false);
    e.enter_group(p(30., 10.), 1.);
    e.nudge(Vec2::new(10., 0.), false);
    // Right in the part is down in the copy.
    near(rect(&e, turned[1]), Rect::new(370., 60., 390., 80.));
    // And the other way around.
    e.select(None, false);
    e.enter_group(p(380., 70.), 1.);
    assert_eq!(e.selected(), [turned[1]]);
    e.nudge(Vec2::new(0., -10.), false);
    near(rect(&e, dot), Rect::new(20., 0., 40., 20.));
    assert_eq!(e.item(dot).kind, Kind::Ellipse);
    assert!(matches!(e.item(bar).kind, Kind::Rectangle { .. }));

    e.undo();
    e.select(None, false);
    e.select(Some(bar), false);
    let mirrored = copy(&mut e, Vec2::new(0., 300.));
    e.flip(true).unwrap();
    near(rect(&e, mirrored[0]), Rect::new(0., 300., 60., 380.));
    near(rect(&e, mirrored[1]), Rect::new(30., 400., 50., 420.));
    e.enter_group(p(40., 10.), 1.);
    e.nudge(Vec2::new(0., -5.), false);
    near(rect(&e, mirrored[1]), Rect::new(30., 405., 50., 425.));
    valid(&e);
}

#[test]
fn points_edit_the_part_through_any_copy() {
    let mut e = Editor::default();
    let mut pen = Pen::default();
    for q in [p(0., 0.), p(100., 0.), p(100., 50.), p(0., 50.)] {
        pen.push(q);
        pen.release();
    }
    let first = e.add_path(&pen, true).unwrap();
    e.make_part().unwrap();
    let other = copy(&mut e, Vec2::new(0., 200.))[0];
    // A press with the direct selection is enough to be inside.
    e.press_points(p(100., 200.), 1., false, false, false);
    e.finish();
    e.press_points(p(100., 200.), 1., false, false, false);
    e.drag_to(p(130., 180.), false, 0.);
    near(rect(&e, first), Rect::new(0., -20., 130., 50.));
    e.finish();
    near(rect(&e, first), Rect::new(0., -20., 130., 50.));
    near(rect(&e, other), Rect::new(0., 180., 130., 250.));
    assert!(e.selected_copy().unwrap().entered);
    e.undo();
    near(rect(&e, first), Rect::new(0., 0., 100., 50.));
    // Arrow keys and new points as well.
    e.press_points(p(50., 200.), 1., true, false, false);
    e.finish();
    let count = |id| e.eval(id).path.elements().len();
    assert_eq!(count(first), count(other));
    assert!(count(first) > 5);
    valid(&e);
}

#[test]
fn content_can_be_added_and_removed() {
    let mut e = Editor::default();
    let [bar, dot] = part(&mut e);
    let other = copy(&mut e, Vec2::new(200., 0.));
    let count = |e: &Editor| e.doc().items().count();
    e.enter_group(p(30., 10.), 1.);
    e.command(Command::Duplicate);
    assert_eq!(count(&e), 6);
    valid(&e);
    assert!(e.selected_copy().unwrap().entered);
    e.command(Command::Delete);
    assert_eq!(count(&e), 4);
    valid(&e);
    // Numbers of the remaining shapes did not change.
    assert!(e.doc().items().any(|i| i.id == other[1]));
    e.select_item(dot, false);
    e.command(Command::Delete);
    let left: Vec<_> = e.doc().items().map(|i| i.id).collect();
    assert_eq!(left, [bar, other[0]]);
    valid(&e);
    e.undo();
    // New artwork joins the part while it is entered.
    e.select_item(bar, false);
    e.create(p(10., 50.), Kind::Ellipse, INK);
    e.drag_to(p(30., 70.), false, 0.);
    e.finish();
    assert_eq!(count(&e), 6);
    let new = e.doc().items().last().unwrap().id;
    near(rect(&e, new), Rect::new(210., 50., 230., 70.));
    valid(&e);
    e.undo();
    assert_eq!(count(&e), 4);
    e.clear_selection();
    let mut pen = Pen::default();
    for q in [p(0., 150.), p(60., 150.)] {
        pen.push(q);
        pen.release()
    }
    e.add_path(&pen, false).unwrap();
    assert_eq!(count(&e), 6);
    valid(&e);
    e.undo();
    // A press on a point does not mean that new shapes belong there.
    e.select(None, false);
    e.press_points(p(0., 80.), 1., false, false, false);
    e.finish();
    assert!(e.selected_copy().unwrap().entered);
    e.add_path(&pen, false).unwrap();
    assert_eq!(count(&e), 5);
    assert!(e.selected_copy().is_none());
    e.undo();
    // From the outside, a copy goes alone. Its part stays.
    e.select(None, false);
    e.select(Some(bar), false);
    e.command(Command::Delete);
    assert_eq!(count(&e), 2);
    e.select(Some(other[0]), false);
    e.command(Command::Delete);
    assert_eq!((count(&e), e.doc().parts().len()), (0, 1));
    valid(&e);
    let (&part, _) = e.doc().parts().iter().next().unwrap();
    assert!(e.insert_part(part, p(500., 500.)));
    e.insert_part(part, p(500., 500.));
    near(e.bounds(true).unwrap(), Rect::new(494., 464., 554., 584.));
    e.undo();
    e.redo();
    e.undo();
    near(e.bounds(true).unwrap(), Rect::new(470., 440., 530., 560.));
    assert!(e.remove_part(part).is_err());
    e.command(Command::Delete);
    e.remove_part(part).unwrap();
    assert!(e.doc().parts().is_empty());
}

#[test]
fn groups_and_combinations_inside_are_shared() {
    let mut e = Editor::default();
    let [bar, dot] = part(&mut e);
    let other = copy(&mut e, Vec2::new(200., 0.));
    e.select_item(bar, false);
    e.select_item(dot, true);
    e.pathfinder(Channel::Fill, Some(Operation::Union)).unwrap();
    assert_eq!(e.effects().len(), 2);
    assert!(e.in_combination(other[0]));
    valid(&e);
    e.pathfinder(Channel::Fill, None).unwrap();
    assert!(e.effects().is_empty());
    e.metaball().unwrap();
    valid(&e);
    let balls = |e: &Editor| {
        let all = e.doc().groups().values();
        all.filter_map(|g| g.metaball).collect::<Vec<_>>()
    };
    assert_eq!(balls(&e).len(), 2);
    e.command(Command::Set(Field::Reach, 33.));
    assert!(balls(&e).iter().all(|m| m.reach == 33.));
    e.release_metaball().unwrap();
    assert!(balls(&e).is_empty());
    valid(&e);
    // Around whole copies they belong to the document only.
    choose(&mut e, &[bar, other[0]]);
    e.metaball().unwrap();
    assert_eq!(balls(&e).len(), 1);
    assert!(e.expand_metaball().is_err());
    valid(&e);
}

#[test]
fn copies_become_unique_or_loose() {
    let mut e = Editor::default();
    let [bar, dot] = part(&mut e);
    assert!(e.make_unique().is_err());
    let other = copy(&mut e, Vec2::new(200., 0.));
    e.make_unique().unwrap();
    assert_eq!(e.doc().parts().len(), 2);
    assert_eq!(e.selected_copy().unwrap().uses, 1);
    e.enter_group(p(230., 10.), 1.);
    e.nudge(Vec2::new(0., -10.), false);
    near(rect(&e, dot), Rect::new(20., 0., 40., 20.));
    near(rect(&e, other[1]), Rect::new(220., -10., 240., 10.));
    e.undo();
    e.undo();
    assert_eq!(e.doc().parts().len(), 1);
    e.select(None, false);
    e.select(Some(other[0]), false);
    e.detach().unwrap();
    assert!(e.selected_copy().is_none());
    assert!(e.selected_group().is_some());
    e.select_item(other[1], false);
    e.nudge(Vec2::new(0., -10.), false);
    near(rect(&e, dot), Rect::new(20., 0., 40., 20.));
    valid(&e);
    e.select(None, false);
    e.select(Some(bar), false);
    e.command(Command::Rename("Stem".into()));
    let copy = e.selected_copy().unwrap();
    assert_eq!(e.doc().parts()[&copy.part].name, "Stem");
    assert_eq!(e.doc().groups()[&copy.group].name, "Stem");
}

#[test]
fn copies_live_in_frames() {
    let mut e = Editor::default();
    let [bar, dot] = part(&mut e);
    e.command(Command::Set(Field::Opacity(Channel::Fill), 0.5));
    let frame = Rect::new(500., 100., 900., 500.);
    add(&mut e, Kind::Frame { clip: true }, frame);
    let frame = e.primary().unwrap();
    e.select(None, false);
    e.select(Some(bar), false);
    // A copy that lands in the frame belongs to it.
    e.press_copy(p(30., 80.), 1.);
    e.drag_copy(p(100., 100.), 1.);
    e.drag_to(p(630., 280.), false, 0.);
    e.finish();
    let inside = e.selected().to_vec();
    assert!(inside.iter().all(|&id| e.item(id).parent == Some(frame)));
    near(rect(&e, inside[1]), Rect::new(620., 200., 640., 220.));
    assert_eq!(e.item(inside[1]).appearance.fill_alpha, 0.5);
    valid(&e);
    // The frame carries it along, and it still follows.
    e.select(Some(frame), false);
    e.command(Command::Duplicate);
    assert_eq!(
        e.doc()
            .copies(e.doc().parts().keys().copied().next().unwrap())
            .count(),
        3
    );
    e.undo();
    e.select(Some(frame), false);
    e.nudge(Vec2::new(10., 10.), false);
    e.enter_group(p(30., 10.), 1.);
    assert_eq!(e.selected(), [dot]);
    e.nudge(Vec2::new(0., 5.), false);
    near(rect(&e, inside[1]), Rect::new(630., 215., 650., 235.));
    valid(&e);
    // Growing the frame to the top left leaves its content in place.
    e.select(Some(frame), false);
    drag(&mut e, p(510., 110.), p(400., 50.));
    near(rect(&e, inside[1]), Rect::new(630., 215., 650., 235.));
    e.select(None, false);
    e.enter_group(p(30., 15.), 1.);
    e.nudge(Vec2::new(0., 5.), false);
    near(rect(&e, inside[1]), Rect::new(630., 220., 650., 240.));
    valid(&e);
}

#[test]
fn a_part_is_dragged_from_the_list() {
    let mut e = Editor::default();
    part(&mut e);
    let (&part, _) = e.doc().parts().iter().next().unwrap();
    let before = e.doc().clone();
    assert!(e.press_part(part, p(300., 60.), 1.));
    e.drag_to(p(400., 160.), false, 0.);
    near(e.bounds(true).unwrap(), Rect::new(370., 100., 430., 220.));
    e.cancel();
    assert_eq!(e.doc(), &before);
    // Even without another movement it stays where it was let go.
    e.press_part(part, p(300., 60.), 1.);
    e.finish();
    assert_eq!(e.doc().copies(part).count(), 2);
    valid(&e);
    e.undo();
    assert_eq!(e.doc(), &before);
}

#[test]
fn hiding_and_clipboard_keep_the_link() {
    let mut e = Editor::default();
    let [bar, dot] = part(&mut e);
    let other = copy(&mut e, Vec2::new(200., 0.));
    let g = e.selected_copy().unwrap().group;
    e.toggle_group_visible(g);
    assert!(e.item(other[0]).hidden && !e.item(bar).hidden);
    e.toggle_group_visible(g);
    assert!(!e.item(other[0]).hidden);
    // One shape inside is hidden everywhere, and still moves along.
    e.toggle_visible(dot);
    assert!(e.item(other[1]).hidden);
    e.select(Some(other[0]), false);
    assert_eq!(e.selected(), [other[0]]);
    e.nudge(Vec2::new(0., 50.), false);
    e.copy();
    e.paste();
    assert_eq!(e.doc().items().count(), 6);
    assert_eq!(e.selected_copy().unwrap().uses, 3);
    valid(&e);
    e.toggle_visible(dot);
    near(rect(&e, other[1]), Rect::new(220., 50., 240., 70.));
    let last = e.doc().items().last().unwrap().id;
    near(rect(&e, last), Rect::new(244., 74., 264., 94.));
    // Deleting takes the hidden shapes of a copy, but not the others.
    e.toggle_visible(dot);
    e.select(None, false);
    e.select(Some(bar), false);
    e.command(Command::Delete);
    assert_eq!(e.doc().items().count(), 4);
    valid(&e);
}

#[test]
fn effects_need_an_entered_copy() {
    let mut e = Editor::default();
    let [bar, dot] = part(&mut e);
    let other = copy(&mut e, Vec2::new(200., 0.));
    let add = || EffectEdit::Add(Effect::corner_pin());
    assert!(e.edit_effects(add()).is_err());
    assert!(e.outline_stroke().is_err());
    assert!(e.toggle_pins().is_err());
    assert!(e.pathfinder(Channel::Fill, Some(Operation::Union)).is_err());
    // Only the corners of the box, no rings or numbers of the shapes.
    assert!(e.sealed() && e.round_grips(1., false).is_empty());
    assert_eq!(e.handles(1.).len(), 4);
    e.select_item(bar, false);
    e.edit_effects(add()).unwrap();
    assert_eq!(e.item(other[0]).deformers().len(), 1);
    assert!(e.item(dot).deformers().is_empty());
    valid(&e);
}

#[test]
fn a_unique_part_is_not_mirrored_onto_its_origin() {
    let mut e = Editor::default();
    let r = Rect::new(0., 0., 60., 100.);
    let shape = BezPath::from_svg("M0 0 L1 0.2 L0.67 1 L0 0.9 Z").unwrap();
    let id = add(&mut e, Kind::Path(shape), r);
    e.make_part().unwrap();
    let other = copy(&mut e, Vec2::new(100., 0.))[0];
    choose(&mut e, &[other]);
    e.flip(false).unwrap();
    let kept = rect(&e, id);
    e.make_unique().unwrap();
    // The first corner is on the other side now.
    let corner = p(rect(&e, other).x1, 0.);
    e.press_points(corner, 1., false, false, false);
    assert!(e.mirroring().is_none());
    e.drag_to(corner + Vec2::new(20., 7.), false, 0.);
    e.finish();
    near(rect(&e, id), kept);
    assert!(rect(&e, other).x1 > corner.x + 10.);
}

/// 三 without its first stroke, as Mincho fonts draw it.
fn letters(e: &mut Editor) -> Id {
    let bar = |y: f64, w: f64| {
        format!(
            "M10 {y} L{} {y} L{} {} L{} {} L{} {} L12 {} Z ",
            w,
            w + 11.,
            y - 12.,
            w + 30.,
            y + 3.,
            w + 27.,
            y + 6.,
            y + 6.,
        )
    };
    let path = BezPath::from_svg(&(bar(60., 90.) + &bar(140., 150.))).unwrap();
    let r = path.bounding_box();
    let unit = Affine::scale_non_uniform(1. / r.width(), 1. / r.height())
        * Affine::translate(-r.origin().to_vec2());
    add(e, Kind::Path(unit * path), r)
}
#[test]
fn separated_ornaments_are_copies_of_one_part() {
    let mut e = Editor::default();
    let id = letters(&mut e);
    let before = e.doc().clone();
    let bounds = e.bounds(true);
    e.separate_uroko().unwrap();
    assert_eq!(e.doc().items().count(), 3);
    let (&part, shown) = e.doc().parts().iter().next().unwrap();
    assert_eq!(
        (e.doc().parts().len(), shown.name.as_str()),
        (1, "Uroko 01")
    );
    assert_eq!(e.doc().copies(part).count(), 2);
    // All of it is one selected group, which looks the same.
    assert!(e.selected_group().is_some());
    assert_eq!(e.bounds(true), bounds);
    assert_eq!(
        Document::decode(&e.doc().encode().unwrap()).unwrap(),
        *e.doc()
    );
    let after = e.doc().clone();
    e.undo();
    assert_eq!(*e.doc(), before);
    assert_eq!(e.primary(), Some(id));
    e.redo();
    assert_eq!(*e.doc(), after);

    // An edit of one ornament changes the other one, too.
    let ids: Vec<_> = e.doc().items().map(|i| i.id).collect();
    let area = |e: &Editor, id| e.eval(id).outline().area().abs();
    let sizes: Vec<_> = ids.iter().map(|&id| area(&e, id)).collect();
    choose(&mut e, &[ids[1]]);
    let peak = e.eval(ids[1]).path.elements()[1].end_point().unwrap();
    e.press_curve(peak, 1., false, false).unwrap();
    e.finish();
    assert!(e.nudge_points(Vec2::new(0., -10.), false));
    let now: Vec<_> = ids.iter().map(|&id| area(&e, id)).collect();
    assert_eq!(now[0], sizes[0]);
    assert!(now[1] > sizes[1] + 1. && (now[2] - now[1]).abs() < 1e-6);
}
#[test]
fn later_ornaments_use_the_same_part() {
    let mut e = Editor::default();
    letters(&mut e);
    e.separate_uroko().unwrap();
    letters(&mut e);
    e.separate_uroko().unwrap();
    assert_eq!(e.doc().parts().len(), 1);
    // Another color needs a part of its own.
    letters(&mut e);
    e.command(Command::Fill(Some(0xff572e)));
    e.separate_uroko().unwrap();
    assert_eq!(e.doc().parts().len(), 2);
    // What was separated has no ornaments left.
    let before = e.doc().clone();
    let plain = e.doc().items().next().unwrap().id;
    choose(&mut e, &[plain]);
    assert!(e.separate_uroko().is_err());
    assert_eq!(*e.doc(), before)
}
#[test]
fn several_letters_separate_at_once() {
    let mut e = Editor::default();
    let a = letters(&mut e);
    let b = letters(&mut e);
    let plain = add(&mut e, Kind::Ellipse, Rect::new(300., 0., 340., 40.));
    choose(&mut e, &[a, b, plain]);
    e.group().unwrap();
    let before = e.doc().clone();
    e.separate_uroko().unwrap();
    // The ellipse stays as it is.
    assert_eq!(e.doc().items().count(), 7);
    assert!(e.doc().items().any(|i| i.id == plain));
    let part = *e.doc().parts().keys().next().unwrap();
    assert_eq!(e.doc().copies(part).count(), 4);
    e.undo();
    assert_eq!(*e.doc(), before)
}
#[test]
fn separating_refuses_what_it_cannot_keep() {
    let mut e = Editor::default();
    assert!(e.separate_uroko().is_err());
    let id = letters(&mut e);
    e.make_part().unwrap();
    let before = e.doc().clone();
    assert!(e.separate_uroko().is_err());
    e.detach().unwrap();
    choose(&mut e, &[id]);
    e.edit_effects(EffectEdit::Add(Effect::corner_pin()))
        .unwrap();
    let bent = e.doc().clone();
    assert!(e.separate_uroko().is_err());
    assert_eq!(*e.doc(), bent);
    assert_ne!(before, bent)
}

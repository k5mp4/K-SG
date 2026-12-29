//! Nested groups and masks.
use k_sg_core::*;
use kurbo::Shape;
use std::collections::HashSet;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn add(e: &mut Editor, kind: Kind, r: Rect) -> Id {
    e.insert(vec![Item::new(kind, r, INK)], Vec2::ZERO);
    e.primary().unwrap()
}
fn square(e: &mut Editor, x: f64, y: f64) -> Id {
    let r = Rect::new(x, y, x + 100., y + 100.);
    add(e, Kind::Rectangle { radius: 0. }, r)
}
fn choose(e: &mut Editor, ids: &[Id]) {
    e.select(None, false);
    for &id in ids {
        if !e.selected().contains(&id) {
            e.select(Some(id), true)
        }
    }
}
fn order(e: &Editor) -> Vec<Id> {
    e.doc().items().map(|i| i.id).collect()
}
fn shown(e: &Editor, id: Id) -> f64 {
    let area = e.eval(id).fill_area.as_ref();
    area.unwrap_or(&e.eval(id).path).area().abs()
}

#[test]
fn groups_nest_and_come_apart_by_level() {
    let mut e = Editor::default();
    let ids: Vec<_> = (0..4)
        .map(|k| square(&mut e, k as f64 * 150., 0.))
        .collect();
    let [a, b, c, d] = ids[..] else { panic!() };
    // Members move together in the stacking order, up to the front one.
    choose(&mut e, &[a, c]);
    e.group().unwrap();
    assert_eq!(order(&e), [b, a, c, d]);
    let inner = e.selected_group().unwrap();
    choose(&mut e, &[a, d]);
    assert_eq!(e.selected().len(), 3);
    e.group().unwrap();
    let outer = e.selected_group().unwrap();
    assert_eq!(e.doc().groups()[&inner].parent, Some(outer));
    e.select(Some(a), false);
    assert_eq!(e.selected(), [a, c, d]);
    let layers = e.layers(None, &HashSet::new());
    use Layer::{Group, Item};
    let expected = [
        (Group(outer), 0),
        (Item(d), 1),
        (Group(inner), 1),
        (Item(c), 2),
        (Item(a), 2),
        (Item(b), 0),
    ];
    assert_eq!(layers, expected);
    assert_eq!(e.layers(None, &[inner].into()).len(), 4);
    assert_eq!(e.selected_layer(), Some(Group(outer)));

    // Double clicks go deeper, and Escape comes back.
    assert!(e.enter_group(p(50., 50.), 1.));
    assert_eq!(e.selected(), [a, c]);
    assert_eq!(e.selected_layer(), Some(Group(inner)));
    assert!(e.enter_group(p(50., 50.), 1.));
    assert_eq!(e.selected(), [a]);
    assert_eq!(e.selected_layer(), Some(Item(a)));
    // A group that is selected in part does not stand for its item.
    e.select_item(b, false);
    e.select_item(a, true);
    assert_eq!(e.selected_layer(), Some(Item(a)));
    e.select(None, false);
    assert_eq!(e.selected_layer(), None);
    assert!(e.enter_group(p(50., 50.), 1.));
    assert!(e.enter_group(p(50., 50.), 1.));
    assert_eq!(e.selected(), [a]);
    assert!(!e.enter_group(p(50., 50.), 1.));
    assert!(e.leave_group());
    assert_eq!(e.selected(), [a, c]);
    assert!(e.leave_group());
    assert_eq!(e.selected(), [a, c, d]);
    assert!(!e.leave_group());

    let doc = e.doc().clone();
    assert_eq!(Document::decode(&doc.encode().unwrap()).unwrap(), doc);
    e.ungroup().unwrap();
    assert_eq!(e.doc().groups().keys().collect::<Vec<_>>(), [&inner]);
    e.select(Some(a), false);
    assert_eq!(e.selected(), [a, c]);
    e.undo();
    assert_eq!(e.doc(), &doc);
    // A group disappears with its last item.
    e.select_group(outer, false);
    e.command(Command::Delete);
    assert!(e.doc().groups().is_empty());
}

#[test]
fn single_parts_move_and_copy_inside_their_group() {
    let mut e = Editor::default();
    let ids: Vec<_> = (0..4)
        .map(|k| square(&mut e, k as f64 * 150., 0.))
        .collect();
    choose(&mut e, &ids[..2]);
    e.group().unwrap();
    let g = e.selected_group().unwrap();
    // Whole groups pass their neighbors.
    e.command(Command::Raise);
    assert_eq!(order(&e), [ids[2], ids[0], ids[1], ids[3]]);
    e.select_item(ids[0], false);
    assert_eq!(e.selected(), [ids[0]]);
    assert_eq!(e.selected_group(), None);
    e.command(Command::Raise);
    assert_eq!(order(&e), [ids[2], ids[1], ids[0], ids[3]]);
    // Already in front within its group.
    e.command(Command::Raise);
    assert_eq!(order(&e), [ids[2], ids[1], ids[0], ids[3]]);
    let old = e.eval(ids[1]).rect;
    e.press(p(50., 50.), 1., false);
    e.drag_to(p(60., 80.), false, 0.);
    e.finish();
    assert_eq!(e.eval(ids[0]).rect.origin(), p(10., 30.));
    assert_eq!(e.eval(ids[1]).rect, old);
    e.command(Command::Duplicate);
    let copy = e.primary().unwrap();
    assert_eq!(e.item(copy).group, Some(g));
    assert_eq!(order(&e), [ids[2], ids[1], ids[0], copy, ids[3]]);
    // A whole group is copied with its own group.
    e.select_group(g, false);
    e.command(Command::Duplicate);
    let new = e.selected_group().unwrap();
    assert_ne!(new, g);
    assert_eq!(e.selected().len(), 3);
    // Pasted elsewhere, a single part stands alone.
    e.select_item(ids[0], false);
    e.copy();
    e.paste();
    assert_eq!(e.item(e.primary().unwrap()).group, None);
}

#[test]
fn a_group_changes_frames_as_one() {
    let mut e = Editor::default();
    let frame = Rect::new(0., 0., 400., 400.);
    let f = add(&mut e, Kind::Frame { clip: true }, frame);
    let a = square(&mut e, 500., 0.);
    let b = square(&mut e, 700., 0.);
    choose(&mut e, &[a, b]);
    e.group().unwrap();
    e.press(p(550., 50.), 1., false);
    e.drag_to(p(150., 50.), false, 0.);
    e.finish();
    // The right half alone would be in the frame, too.
    assert_eq!((e.item(a).parent, e.item(b).parent), (Some(f), Some(f)));
    e.press(p(150., 50.), 1., false);
    e.drag_to(p(280., 50.), false, 0.);
    e.finish();
    assert_eq!(e.item(a).parent, e.item(b).parent);
}

/// A square of 100 with a smaller one in front of its corner.
fn masked() -> (Editor, Id, Id) {
    let mut e = Editor::default();
    let art = square(&mut e, 0., 0.);
    let r = Rect::new(60., 60., 160., 160.);
    let mask = add(&mut e, Kind::Rectangle { radius: 0. }, r);
    choose(&mut e, &[art, mask]);
    e.mask().unwrap();
    (e, art, mask)
}

#[test]
fn a_mask_clips_paint_hits_and_bounds() {
    let (mut e, art, mask) = masked();
    assert!((shown(&e, art) - 1600.).abs() < 1e-3);
    assert_eq!(shown(&e, mask), 0.);
    assert_eq!(e.hit(p(80., 80.), 1.), Some(art));
    assert_eq!(e.hit(p(20., 20.), 1.), None);
    assert_eq!(e.hit(p(140., 140.), 1.), None);
    assert_eq!(e.bounds(true), Some(Rect::new(60., 60., 160., 160.)));
    // The hidden part cannot be swept either.
    e.press(p(-20., -20.), 1., false);
    e.drag_to(p(40., 40.), false, 0.);
    e.finish();
    assert!(e.selected().is_empty());

    // The content moves behind the mask, and back.
    let before = e.doc().clone();
    e.select_item(art, false);
    e.press(p(80., 80.), 1., false);
    e.drag_to(p(100., 80.), false, 0.);
    assert!((shown(&e, art) - 2400.).abs() < 1e-3);
    e.cancel();
    assert_eq!(e.doc(), &before);
    assert!((shown(&e, art) - 1600.).abs() < 1e-3);
    // So does the mask over the content.
    e.select_item(mask, false);
    e.press(p(140., 140.), 1., false);
    e.drag_to(p(120., 140.), false, 0.);
    assert!((shown(&e, art) - 2400.).abs() < 1e-3);
    e.finish();
    e.undo();
    assert_eq!(e.doc(), &before);

    // Without its mask, the whole content shows.
    e.toggle_visible(mask);
    assert!((shown(&e, art) - 10000.).abs() < 1e-3);
    e.toggle_visible(mask);
    assert!((shown(&e, art) - 1600.).abs() < 1e-3);
    e.select_item(mask, false);
    e.command(Command::Delete);
    assert!((shown(&e, art) - 10000.).abs() < 1e-3);
    e.undo();
    e.select_item(art, false);
    e.release_mask().unwrap();
    assert!(e.doc().groups().is_empty());
    assert!((shown(&e, art) - 10000.).abs() < 1e-3);
    assert!((shown(&e, mask) - 10000.).abs() < 1e-3);
    e.undo();
    assert_eq!(e.doc(), &before);
}

#[test]
fn hidden_content_attracts_nothing() {
    for (masking, x) in [(false, 0.), (true, 3.)] {
        let (mut e, art, _) = masked();
        if !masking {
            e.select(Some(art), false);
            e.release_mask().unwrap();
        }
        e.smart = true;
        // Only its left side comes close to anything, the hidden edge at 0.
        let r = Rect::new(300., 400., 337., 500.);
        let other = add(&mut e, Kind::Rectangle { radius: 0. }, r);
        e.press(p(320., 450.), 1., false);
        e.drag_to(p(23., 450.), false, 0.);
        e.finish();
        assert_eq!(e.eval(other).rect.x0, x);
    }
}

#[test]
fn masks_nest_and_clip_lines_and_combined_areas() {
    let (mut e, art, mask) = masked();
    let r = Rect::new(0., 0., 80., 300.);
    let second = add(&mut e, Kind::Rectangle { radius: 0. }, r);
    choose(&mut e, &[art, second]);
    assert_eq!(e.selected(), [art, mask, second]);
    e.mask().unwrap();
    assert!((shown(&e, art) - 800.).abs() < 1e-3);
    // Released from the inside out.
    e.select_item(art, false);
    e.release_mask().unwrap();
    assert!((shown(&e, art) - 8000.).abs() < 1e-3);

    let (mut e, art, _) = masked();
    e.select_item(art, false);
    e.command(Command::Stroke(Some(INK)));
    e.command(Command::Set(Field::Width, 10.));
    // Two arms of the corner, 45 long outside and 35 inside.
    let line = e.eval(art).stroke_area.as_ref().unwrap().area().abs();
    assert!((line - (45. * 45. - 35. * 35.)).abs() < 1e-2, "{line}");

    let mut e = Editor::default();
    let a = square(&mut e, 0., 0.);
    let b = square(&mut e, 50., 0.);
    choose(&mut e, &[a, b]);
    e.pathfinder(Channel::Fill, Some(Operation::Union)).unwrap();
    let r = Rect::new(0., 0., 200., 50.);
    let m = add(&mut e, Kind::Rectangle { radius: 0. }, r);
    choose(&mut e, &[a, b, m]);
    e.mask().unwrap();
    assert!((shown(&e, a) + shown(&e, b) - 7500.).abs() < 1e-3);
}

#[test]
fn invalid_selections_are_refused() {
    let mut e = Editor::default();
    assert!(e.group().is_err() && e.mask().is_err());
    let a = square(&mut e, 0., 0.);
    assert!(e.group().is_err() && e.mask().is_err());
    assert!(e.ungroup().is_err() && e.release_mask().is_err());
    let b = square(&mut e, 50., 0.);
    let c = square(&mut e, 90., 0.);
    choose(&mut e, &[b, c]);
    e.group().unwrap();
    choose(&mut e, &[a, b]);
    // The front of the selection is a group.
    let before = e.doc().clone();
    assert!(e.mask().is_err());
    assert_eq!(e.doc(), &before);
    // Loops and unknown groups never load.
    let text = e.doc().encode().unwrap();
    let g = *e.doc().groups().keys().next().unwrap();
    let name = format!("\"name\": \"Group {g:02}\"");
    assert!(text.contains(&name));
    let bad = text.replace(&name, &format!("{name}, \"parent\": {g}"));
    assert!(Document::decode(&bad).is_err());
    let bad = text.replace(&name, &format!("{name}, \"mask\": {a}"));
    assert!(Document::decode(&bad).is_err());
}

#[test]
fn files_without_group_names_still_open() {
    let mut e = Editor::default();
    let a = square(&mut e, 0., 0.);
    let b = square(&mut e, 200., 0.);
    choose(&mut e, &[a, b]);
    e.group().unwrap();
    let text = e.doc().encode().unwrap();
    let start = text.find(",\n  \"groups\"").unwrap();
    let old = format!("{}\n}}", &text[..start]);
    let mut e = Editor::new(Document::decode(&old).unwrap());
    e.select(Some(a), false);
    assert_eq!(e.selected(), [a, b]);
    assert!(e.selected_group().is_some());
}

#[test]
fn svg_keeps_masks_and_nesting() {
    let (mut e, art, mask) = masked();
    e.select(Some(art), false);
    let svg = e.svg(None).unwrap();
    assert_eq!(svg.matches("<clipPath").count(), 1);
    assert!(svg.contains("width=\"40\""), "{svg}");
    let mut back = Editor::new(import_svg(&svg).unwrap());
    let items = order(&back);
    let [_, new_art, new_mask] = items[..] else {
        panic!("{items:?}")
    };
    assert!(back.is_mask(new_mask));
    assert!((shown(&back, new_art) - 1600.).abs() < 1e-2);
    assert_eq!(back.item(new_mask).rect.size(), e.item(mask).rect.size());
    // Exporting again gives the same picture.
    back.select(Some(new_art), false);
    assert_eq!(back.svg(None).unwrap().matches("<clipPath").count(), 1);

    let nested = r##"<svg viewBox="0 0 100 100"><defs><clipPath id="c"><circle cx="5" cy="5" r="5"/></clipPath></defs>
        <g id="outer"><g id="inner"><rect width="5" height="5"/><rect x="9" width="5" height="5"/></g>
        <path clip-path="url(#c)" d="M0 0 H10 V10 H0 Z"/></g></svg>"##;
    let d = import_svg(&nested.replace("<defs>", "").replace("</defs>", "")).unwrap();
    let names: Vec<_> = d.groups().values().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["outer", "inner", "Mask"]);
    assert!(d.groups().values().filter(|g| g.parent.is_some()).count() == 2);
    assert!(import_svg(&nested.replace("#c)", "#missing)")).is_err());
}

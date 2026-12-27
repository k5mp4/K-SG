//! Shapes that flow into each other as one live effect.
use k_sg_core::*;
use kurbo::Shape;
use std::f64::consts::PI;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn add(e: &mut Editor, kind: Kind, r: Rect, color: u32) -> Id {
    e.insert(vec![Item::new(kind, r, color)], Vec2::ZERO);
    e.primary().unwrap()
}
fn disc(e: &mut Editor, x: f64, y: f64, r: f64) -> Id {
    add(e, Kind::Ellipse, Rect::new(x - r, y - r, x + r, y + r), INK)
}
fn square(e: &mut Editor, r: Rect) -> Id {
    add(e, Kind::Rectangle { radius: 0. }, r, INK)
}
fn choose(e: &mut Editor, ids: &[Id]) {
    e.select(None, false);
    for &id in ids {
        if !e.selected().contains(&id) {
            e.select(Some(id), true)
        }
    }
}
fn result(e: &Editor, ids: &[Id]) -> BezPath {
    let mut all = ids.iter().filter_map(|&id| e.eval(id).fill_area.clone());
    let shown: Vec<_> = all.by_ref().filter(|a| !a.is_empty()).collect();
    assert_eq!(shown.len(), 1);
    shown[0].clone()
}
fn rings(path: &BezPath) -> usize {
    let start = |e: &&PathEl| matches!(e, PathEl::MoveTo(_));
    path.elements().iter().filter(start).count()
}
fn set(e: &mut Editor, reach: f64, soften: f64) {
    e.command(Command::Set(Field::Reach, reach));
    e.command(Command::Set(Field::Soften, soften));
}
/// Two discs of radius 50 with a gap of 20.
fn pair() -> (Editor, [Id; 2]) {
    let mut e = Editor::default();
    let ids = [disc(&mut e, 0., 0., 50.), disc(&mut e, 120., 0., 50.)];
    choose(&mut e, &ids);
    e.metaball().unwrap();
    (e, ids)
}

#[test]
fn discs_connect_with_the_exact_neck() {
    let (mut e, ids) = pair();
    let before = e.doc().clone();
    // Applying it connects at once.
    assert_eq!(rings(&result(&e, &ids)), 1);
    set(&mut e, 9., 0.);
    assert_eq!(rings(&result(&e, &ids)), 2);
    for reach in [12., 30., 80.] {
        set(&mut e, reach, 0.);
        let path = result(&e, &ids);
        assert_eq!(rings(&path), 1);
        // Circles of this radius touch both discs and leave the neck between them.
        let neck = ((50f64 + reach).powi(2) - 3600.).sqrt() - reach;
        assert!(path.contains(p(60., neck - 0.05)), "{reach}");
        assert!(!path.contains(p(60., neck + 0.05)), "{reach}");
        // Far sides stay in place.
        let b = path.bounding_box();
        assert!((b.x0 + 50.).abs() < 0.03 && (b.x1 - 170.).abs() < 0.03);
    }
    assert_eq!(
        Document::decode(&e.doc().encode().unwrap()).unwrap(),
        *e.doc()
    );
    for _ in 0..4 {
        e.undo()
    }
    assert_eq!(e.doc(), &before);
}

#[test]
fn sharp_corners_stay_and_inner_corners_fill() {
    let mut e = Editor::default();
    let a = square(&mut e, Rect::new(0., 0., 100., 300.));
    let b = square(&mut e, Rect::new(0., 200., 300., 300.));
    choose(&mut e, &[a, b]);
    e.metaball().unwrap();
    set(&mut e, 40., 0.);
    let base = 100. * 300. + 200. * 100.;
    let corner = 40. * 40. * (1. - PI / 4.);
    let area = |e: &Editor| result(e, &[a, b]).area().abs();
    assert!((area(&e) - base - corner).abs() < 2., "{}", area(&e));
    let path = result(&e, &[a, b]);
    for q in [p(0., 0.), p(100., 0.), p(300., 300.), p(0., 300.)] {
        let near = path.elements().iter().filter_map(|e| e.end_point());
        assert!(near.map(|v| v.distance(q)).fold(9., f64::min) < 1e-3);
    }
    // The five outer corners in turn. Their inner parts are inside of b and a.
    set(&mut e, 40., 20.);
    let outer = 20. * 20. * (1. - PI / 4.);
    let change = base + corner - area(&e);
    assert!((change - 5. * outer).abs() < 2., "{change} {outer}");
    // A radius beyond the size gives round ends instead of nothing.
    set(&mut e, 0., 500.);
    assert!(area(&e) > 40000.);

    let one = square(&mut e, Rect::new(500., 0., 600., 100.));
    e.metaball().unwrap();
    set(&mut e, 0., 50.);
    let disc = PI * 2500.;
    assert!((result(&e, &[one]).area().abs() - disc).abs() < disc * 2e-3);
}

#[test]
fn members_stay_live_and_editable() {
    let (mut e, [a, b]) = pair();
    set(&mut e, 30., 0.);
    let before = e.doc().clone();
    // The neck belongs to the metaball as well, and a drag moves all of it.
    assert!(e.hit(p(60., 0.), 1.).is_some());
    e.select(None, false);
    e.press(p(60., 0.), 1., false);
    assert_eq!(e.selected().len(), 2);
    e.finish();
    assert!(e.enter_group(p(130., 10.), 1.));
    assert_eq!(e.selected(), [b]);
    let old = result(&e, &[a, b]);
    e.press(p(130., 10.), 1., false);
    e.drag_to(p(130., 40.), false, 0.);
    let moved = result(&e, &[a, b]);
    assert!((moved.bounding_box().y1 - 80.).abs() < 0.03);
    assert_eq!(rings(&moved), 1);
    e.drag_to(p(430., 40.), false, 0.);
    assert_eq!(rings(&result(&e, &[a, b])), 2);
    e.cancel();
    assert_eq!(result(&e, &[a, b]), old);
    e.press(p(130., 10.), 1., false);
    e.drag_to(p(130., 40.), false, 0.);
    e.finish();
    e.undo();
    assert_eq!(e.doc(), &before);
    assert_eq!(result(&e, &[a, b]), old);
    // Hidden members take no part.
    e.toggle_visible(b);
    let left = result(&e, &[a]);
    assert!((left.area().abs() - PI * 2500.).abs() < 10.);
    e.undo();

    e.select(Some(a), false);
    e.release_metaball().unwrap();
    assert!(e.doc().groups().is_empty());
    assert!(e.eval(a).fill_area.is_none() && e.eval(b).fill_area.is_none());
}

#[test]
fn the_reach_is_one_drag_on_the_canvas() {
    let (mut e, ids) = pair();
    set(&mut e, 5., 0.);
    let before = e.doc().clone();
    let at = |e: &Editor| {
        let all = e.handles(1.);
        all.into_iter().find(|h| h.0 == Handle::Reach).unwrap().1
    };
    let start = at(&e);
    for keep in [false, true] {
        e.press(start, 1., false);
        assert!(e.halo().is_some_and(|h| !h.is_empty()));
        e.drag_to(start + Vec2::new(60., 0.), false, 0.);
        e.drag_to(start + Vec2::new(25., 4.), false, 0.);
        assert_eq!(e.selected_metaball().unwrap().1.reach, 30.);
        assert_eq!(rings(&result(&e, &ids)), 1);
        // The outline on the way is larger by the reach.
        assert!((e.halo().unwrap().bounding_box().x0 + 80.).abs() < 0.05);
        if keep {
            e.finish();
            assert!((at(&e).x - start.x - 25.).abs() < 1e-9);
            e.undo();
        } else {
            e.cancel();
        }
        assert_eq!(e.doc(), &before);
        assert_eq!(rings(&result(&e, &ids)), 2);
    }
    e.begin_scrub(Field::Reach, 5.);
    e.drag_to(p(-50., 0.), false, 0.);
    assert_eq!(e.selected_metaball().unwrap().1.reach, 0.);
    e.cancel();
    // A single member has no handle, but its panel still finds the settings.
    e.select_item(ids[0], false);
    assert!(e.selected_metaball().is_some());
    assert!(e.handles(1.).iter().all(|h| h.0 != Handle::Reach));
}

#[test]
fn files_and_shapes_get_few_smooth_curves() {
    let (mut e, ids) = pair();
    let far = disc(&mut e, 60., 110., 35.);
    choose(&mut e, &[ids[0], far]);
    e.metaball().unwrap();
    // A metaball of a metaball.
    set(&mut e, 40., 0.);
    let area = result(&e, &[ids[0], ids[1], far]);
    let svg = e.svg(None).unwrap();
    assert_eq!(svg.matches("<path").count(), 1, "{svg}");
    let back = Editor::new(import_svg(&svg).unwrap());
    let traced = back
        .eval(back.doc().items().last().unwrap().id)
        .path
        .clone();
    let count = anchor_count(&traced);
    assert!((4..=40).contains(&count), "{count}");
    let (a, b) = (area.area().abs(), traced.area().abs());
    assert!((a - b).abs() < a * 1e-3, "{a} {b}");
    for j in junctions(&traced) {
        assert_ne!(j.continuity, Continuity::Corner, "{:?}", j.at);
    }

    let before = e.doc().clone();
    e.expand_metaball().unwrap();
    assert_eq!(e.doc().items().count(), 1);
    assert!(e.doc().groups().is_empty());
    let id = e.primary().unwrap();
    assert!(matches!(e.item(id).kind, Kind::Path(_)));
    assert!((e.eval(id).path.area().abs() - a).abs() < a * 1e-3);
    e.undo();
    assert_eq!(e.doc(), &before);
}

#[test]
fn corners_survive_the_export() {
    let mut e = Editor::default();
    let a = square(&mut e, Rect::new(0., 0., 100., 300.));
    let b = square(&mut e, Rect::new(0., 200., 300., 300.));
    choose(&mut e, &[a, b]);
    e.metaball().unwrap();
    set(&mut e, 40., 0.);
    e.expand_metaball().unwrap();
    let path = &e.eval(e.primary().unwrap()).path;
    assert!(anchor_count(path) <= 9, "{path:?}");
    for q in [p(0., 0.), p(100., 0.), p(300., 200.), p(300., 300.)] {
        let near = path.elements().iter().filter_map(|e| e.end_point());
        assert!(near.map(|v| v.distance(q)).fold(9., f64::min) < 1e-2);
    }
}

#[test]
fn lines_masks_and_combined_shapes_take_part() {
    // Strokes without a fill flow together in their own color.
    let mut e = Editor::default();
    let mut ids = vec![];
    for x in [0., 40.] {
        let id = square(&mut e, Rect::new(x, 0., x + 0.01, 200.));
        e.command(Command::Fill(None));
        e.command(Command::Stroke(Some(0xe03050)));
        e.command(Command::Set(Field::Width, 10.));
        ids.push(id);
    }
    choose(&mut e, &ids);
    e.metaball().unwrap();
    let area = e.eval(ids[0]).stroke_area.clone().unwrap();
    assert!(area.contains(p(20., 100.)));
    assert!(e.svg(None).unwrap().contains("fill=\"#"));

    // A mask inside cuts before the shapes merge, one around cuts the result.
    let (mut e, ids) = pair();
    set(&mut e, 30., 0.);
    let window = square(&mut e, Rect::new(-60., -60., 60., 60.));
    choose(&mut e, &[ids[0], window]);
    e.mask().unwrap();
    let cut = result(&e, &ids);
    assert!((cut.bounding_box().x1 - 60.).abs() < 0.03);
    assert!(e.svg(None).unwrap().contains("clip-path"));
    assert_eq!(e.hit(p(120., 0.), 1.), None);

    let mut e = Editor::default();
    let a = square(&mut e, Rect::new(0., 0., 100., 100.));
    let b = square(&mut e, Rect::new(50., 0., 150., 100.));
    let c = square(&mut e, Rect::new(160., 0., 200., 100.));
    choose(&mut e, &[a, b]);
    e.pathfinder(Channel::Fill, Some(Operation::Intersect))
        .unwrap();
    choose(&mut e, &[a, b, c]);
    e.metaball().unwrap();
    set(&mut e, 35., 0.);
    assert!((result(&e, &[a, b, c]).area().abs() - 150. * 100.).abs() > 1.);
    assert!((result(&e, &[a, b, c]).bounding_box().x0 - 50.).abs() < 0.03);
}

#[test]
fn settings_are_checked() {
    let mut e = Editor::default();
    assert!(e.metaball().is_err());
    assert!(e.release_metaball().is_err() && e.expand_metaball().is_err());
    let (mut e, _) = pair();
    assert!(e.metaball().is_err());
    set(&mut e, -5., f64::NAN);
    let m = e.selected_metaball().unwrap().1;
    assert_eq!((m.reach, m.soften), (0., 0.));
    let text = e.doc().encode().unwrap();
    let bad = text.replace("\"reach\": 0.0", "\"reach\": -1.0");
    assert_ne!(bad, text);
    assert!(Document::decode(&bad).is_err());
}

#[test]
fn drags_use_a_draft_and_end_with_the_exact_outline() {
    let (mut e, ids) = pair();
    set(&mut e, 30., 0.);
    let old = result(&e, &ids);
    e.select_item(ids[1], false);
    e.press(p(130., 10.), 1., false);
    e.drag_to(p(130., 40.), false, 0.);
    let draft = result(&e, &ids);
    assert!(draft.elements().len() < old.elements().len());
    e.finish();
    let exact = result(&e, &ids);
    assert!(draft.elements().len() < exact.elements().len());
    let (a, b) = (draft.area().abs(), exact.area().abs());
    assert!((a - b).abs() < b * 2e-3, "{a} {b}");
    // The same as after opening the file again.
    let fresh = Editor::new(Document::decode(&e.doc().encode().unwrap()).unwrap());
    assert_eq!(result(&fresh, &ids), exact);
    e.press(p(130., 40.), 1., false);
    e.drag_to(p(130., 10.), false, 0.);
    e.cancel();
    assert_eq!(result(&e, &ids), exact);
    e.undo();
    assert_eq!(result(&e, &ids), old);
}

//! Shapes that flow into each other as one live effect.
use k_sg_core::*;
use kurbo::{ParamCurve, Shape};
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

fn smooth(e: &mut Editor, amount: f64) {
    e.command(Command::Set(Field::Smooth, amount))
}
/// Largest change of curvature between neighbors, measured over equal steps.
fn sharpest_change(path: &BezPath, step: f64) -> f64 {
    let mut points: Vec<_> = path
        .elements()
        .iter()
        .filter_map(|e| e.end_point())
        .collect();
    points.push(points[0]);
    let (mut even, mut rest) = (vec![points[0]], step);
    for v in points.windows(2) {
        let length = v[0].distance(v[1]);
        while rest <= length {
            even.push(v[0].lerp(v[1], rest / length));
            rest += step
        }
        rest -= length
    }
    let bends: Vec<_> = even
        .windows(3)
        .map(|v| {
            let (a, b, c) = (v[1] - v[0], v[2] - v[1], v[2] - v[0]);
            2. * a.cross(b) / (a.hypot() * b.hypot() * c.hypot())
        })
        .collect();
    // The seam at the end can be shorter than a step.
    let inner = &bends[..bends.len() - 1];
    inner
        .windows(2)
        .map(|v| (v[1] - v[0]).abs())
        .fold(0., f64::max)
}

#[test]
fn a_squircle_join_begins_gradually() {
    let (mut e, ids) = pair();
    set(&mut e, 40., 0.);
    let round = result(&e, &ids);
    let mut area = round.area().abs();
    let start = area;
    for k in 1..=20 {
        smooth(&mut e, k as f64 / 20.);
        let path = result(&e, &ids);
        assert_eq!(rings(&path), 1);
        // More and more fills up, without a jump.
        let next = path.area().abs();
        assert!(next > area - 40. && next < area + 250., "{k} {area} {next}");
        area = next;
        // The discs stay as they are.
        let b = path.bounding_box();
        assert!((b.x0 + 50.).abs() < 0.03 && (b.x1 - 170.).abs() < 0.03);
        assert!((b.y0 + 50.).abs() < 0.1 && (b.y1 - 50.).abs() < 0.1);
    }
    assert!(area > start + 300.);
    let path = result(&e, &ids);
    // An arc jumps from 1/50 to -1/40.
    let (before, after) = (sharpest_change(&round, 4.), sharpest_change(&path, 4.));
    assert!(after < before * 0.35, "{before} {after}");
    // Both sides of the neck are alike.
    let mirrored = kurbo::Affine::FLIP_Y * &path;
    let samples = (0..60).map(|k| p(30. + k as f64, 30. - (k as f64 - 30.).abs() * 0.2));
    assert!(
        samples
            .into_iter()
            .all(|q| path.contains(q) == mirrored.contains(q))
    );

    let text = e.doc().encode().unwrap();
    assert_eq!(&Document::decode(&text).unwrap(), e.doc());
    // Files from before this setting have circular joins.
    let old = text.replace(",\n        \"smooth\": 1.0", "");
    assert_ne!(old, text);
    let old = Editor::new(Document::decode(&old).unwrap());
    assert_eq!(result(&old, &ids), round);
    assert!(Document::decode(&text.replace("\"smooth\": 1.0", "\"smooth\": 1.5")).is_err());
}

#[test]
fn squircle_joins_stay_calm_while_shapes_move() {
    // Straight sides, corners, a small disc, and all kinds of gaps.
    let mut e = Editor::default();
    let ids = [
        disc(&mut e, 0., 0., 60.),
        square(&mut e, Rect::new(90., -40., 170., 40.)),
        disc(&mut e, 60., 90., 22.),
    ];
    choose(&mut e, &ids);
    e.metaball().unwrap();
    for soften in [0., 15.] {
        let mut last: Option<(usize, f64, f64)> = None;
        for reach in (4..160).step_by(2) {
            set(&mut e, reach as f64 * 0.5, soften);
            smooth(&mut e, 0.);
            let plain = result(&e, &ids);
            smooth(&mut e, 1.);
            let path = result(&e, &ids);
            assert_eq!(rings(&path), rings(&plain));
            // Joins only add to the gaps, softened corners only take away.
            let (a, b) = (plain.area().abs(), path.area().abs());
            assert!(b > a - 200. && b < a + 2500., "{reach} {a} {b}");
            let (r, s) = (plain.bounding_box(), path.bounding_box());
            assert!(
                r.inflate(0.1, 0.1).union(s) == r.inflate(0.1, 0.1),
                "{reach}"
            );
            // No loops: the outline crosses itself nowhere.
            let points: Vec<_> = path
                .elements()
                .iter()
                .filter_map(|e| e.end_point())
                .collect();
            let inside = points
                .iter()
                .filter(|q| path.winding(**q).abs() > 1)
                .count();
            assert_eq!(inside, 0, "{reach}");
            // Steps are not larger than with circular joins.
            if let Some((count, a0, b0)) = last
                && count == rings(&path)
            {
                assert!(((b - b0) - (a - a0)).abs() < 700., "{reach} {soften}");
            }
            last = Some((rings(&path), a, b));
        }
    }
}

#[test]
fn squircle_corners_and_the_export() {
    let mut e = Editor::default();
    let one = square(&mut e, Rect::new(0., 0., 100., 100.));
    e.metaball().unwrap();
    set(&mut e, 0., 25.);
    let round = result(&e, &[one]);
    smooth(&mut e, 1.);
    let path = result(&e, &[one]);
    assert!((path.bounding_box().width() - 100.).abs() < 1e-3);
    assert!(path.area().abs() < round.area().abs());
    assert!(sharpest_change(&path, 3.) < sharpest_change(&round, 3.) * 0.5);
    for (x, y) in [(50., 0.02), (0.02, 50.), (99.98, 50.), (50., 99.98)] {
        assert!(path.contains(p(x, y)));
    }

    let (mut e, ids) = pair();
    set(&mut e, 40., 0.);
    smooth(&mut e, 1.);
    let exact = result(&e, &ids);
    e.select_item(ids[1], false);
    e.press(p(130., 10.), 1., false);
    e.drag_to(p(130., 40.), false, 0.);
    e.drag_to(p(130., 10.), false, 0.);
    let draft = result(&e, &ids).area().abs();
    assert!((draft - exact.area().abs()).abs() < draft * 3e-3);
    e.cancel();
    e.expand_metaball().unwrap();
    let traced = &e.eval(e.primary().unwrap()).path;
    assert!(anchor_count(traced) <= 24, "{}", anchor_count(traced));
    assert!((traced.area().abs() - exact.area().abs()).abs() < 20.);
    let corners = junctions(traced);
    assert!(corners.iter().all(|j| j.continuity != Continuity::Corner));
}

#[test]
fn a_neck_leaves_no_slit() {
    // Rounding once kept the neck and its shape apart at some of these.
    let mut e = Editor::default();
    let ids = [
        disc(&mut e, 0., 0., 60.),
        square(&mut e, Rect::new(90., -40., 170., 40.)),
        disc(&mut e, 60., 90., 22.),
    ];
    choose(&mut e, &ids);
    e.metaball().unwrap();
    for reach in 32..50 {
        set(&mut e, reach as f64 * 0.5, 0.);
        assert!(rings(&result(&e, &ids)) <= 2, "{reach}");
    }
    set(&mut e, 16.5, 0.);
    assert_eq!(rings(&result(&e, &ids)), 1);
}

#[test]
fn squircle_joins_do_not_cut_a_thin_neck() {
    let mut e = Editor::default();
    let ids = [
        disc(&mut e, 0., 0., 65.),
        square(&mut e, Rect::new(25., 145., 155., 275.)),
    ];
    choose(&mut e, &ids);
    e.metaball().unwrap();
    for soften in [0., 40.] {
        for reach in 100..150 {
            set(&mut e, reach as f64 * 0.5, soften);
            smooth(&mut e, 0.);
            let plain = result(&e, &ids);
            smooth(&mut e, 1.);
            let path = result(&e, &ids);
            let lines: Vec<_> = path.segments().map(|s| (s.eval(0.), s.eval(1.))).collect();
            let crossing = lines.iter().enumerate().any(|(i, u)| {
                lines[i + 1..].iter().any(|v| {
                    let apart = |u: &(Point, Point), v: &(Point, Point)| {
                        let side = |r: Point| (u.1 - u.0).cross(r - u.0);
                        side(v.0) * side(v.1) < 0.
                    };
                    apart(u, v) && apart(v, u)
                })
            });
            assert!(!crossing, "{reach} {soften}");
            assert_eq!(rings(&path), rings(&plain));
        }
    }
}

use k_sg_core::*;
use kurbo::{Affine, ParamCurve, ParamCurveNearest, Shape};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn add(e: &mut Editor, kind: Kind, r: Rect) -> Id {
    e.insert(vec![Item::new(kind, r, INK)], Vec2::ZERO);
    e.primary().unwrap()
}
/// Keep the given coordinates as document coordinates.
fn path(e: &mut Editor, data: &str) -> Id {
    let raw = Affine::scale(0.001) * BezPath::from_svg(data).unwrap();
    add(e, Kind::Path(raw), Rect::new(0., 0., 1000., 1000.))
}
fn rect(e: &mut Editor, r: Rect) -> Id {
    add(e, Kind::Rectangle { radius: 0. }, r)
}
fn select(e: &mut Editor, ids: &[Id]) {
    e.select(None, false);
    for &id in ids {
        e.select(Some(id), true)
    }
    e.refresh_regions();
}
/// Even-odd paint of the flattened outline. Kurbo's winding misses some points
/// beside curves, and the editor's own test should not judge itself.
struct Paint(Vec<(Point, Point)>);
impl Paint {
    fn new(path: &BezPath) -> Self {
        let mut points = vec![];
        kurbo::flatten(path, 1e-3, |e| points.push(e));
        let flat: BezPath = points.into_iter().collect();
        Self(flat.segments().map(|s| (s.start(), s.end())).collect())
    }
    fn at(&self, p: Point) -> bool {
        let crossed = |&&(a, b): &&(Point, Point)| {
            (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
        };
        self.0.iter().filter(crossed).count() % 2 != 0
    }
}
fn painted(path: &BezPath, at: Point) -> bool {
    Paint::new(path).at(at)
}
fn samples() -> impl Iterator<Item = Point> {
    (0..70).flat_map(|i| (0..70).map(move |j| p(i as f64 * 14.3 + 0.37, j as f64 * 14.3 + 0.61)))
}
fn tip(e: &Editor, id: Id, k: usize) -> Point {
    e.eval(id).path.elements()[k].end_point().unwrap()
}
fn click(e: &mut Editor, at: Point, erase: bool) {
    assert_eq!(e.press_region(at, 1., erase), Ok(true));
    e.finish();
}

// The blade from the first reference image.
const BLADE: &str = "M342 234 L568 507 L281 507 C290 400 270 370 202 253 C90 87 198 86 342 234 Z";
// Two lobes painted by one contour that crosses itself.
const LOBES: &str = "M473 363 C460 120 60 -60 43 105 C40 220 230 540 290 536 C310 500 260 340 290 338 C340 355 410 365 473 363 C560 360 640 300 690 268 C700 300 680 370 700 410 C720 470 770 490 778 512 L280 600 C400 550 480 470 473 363 Z";

#[test]
fn tip_lands_on_the_sharpest_point_and_keeps_the_outline() {
    let mut e = Editor::default();
    let id = path(&mut e, BLADE);
    let before = e.doc().clone();
    let old = e.eval(id).path.clone();
    let curve = old.get_seg(4).unwrap();
    e.press_curve(p(342., 234.), 2., false, false);
    e.finish();
    assert_eq!(e.add_tips(None), Ok(1));
    let k = e.anchors()[0];
    let at = tip(&e, id, k);
    assert!(at.distance(p(167., 128.)) < 12., "{at:?}");
    for i in 0..=50 {
        let q = curve.eval(i as f64 / 50.);
        let gap = e.eval(id).path.segments();
        let gap = gap
            .map(|s| s.nearest(q, 1e-9).distance_sq)
            .fold(1., f64::min);
        assert!(gap < 1e-9);
    }
    let j = e.selected_junctions();
    assert_eq!(j[0].continuity, Continuity::Smooth);
    // Pressing the key again does not pile up anchors around the tip.
    assert!(e.add_tips(None).is_err());
    e.undo();
    assert_eq!(e.doc(), &before);
}

#[test]
fn tip_scope_follows_anchors_then_pointer_and_ignores_even_arcs() {
    let mut e = Editor::default();
    let id = add(&mut e, Kind::Ellipse, Rect::new(0., 0., 200., 200.));
    let before = e.doc().clone();
    assert!(e.add_tips(None).is_err());
    assert_eq!(e.doc(), &before);
    // An explicit span without a tip uses the middle of its bulge.
    assert_eq!(e.add_tips(Some(1)), Ok(1));
    let at = tip(&e, id, 1);
    let r = 100. + 50. * 2_f64.sqrt();
    assert!(at.distance(p(r, r)) < 0.1, "{at:?}");

    let id = path(
        &mut e,
        "M0 100 C-40 0 140 0 100 100 C60 200 240 200 200 100",
    );
    assert_eq!(e.add_tips(None), Ok(2));
    assert_eq!(e.anchors(), [1, 3]);
    assert!((tip(&e, id, 1).x - 50.).abs() < 1.);
    e.undo();
    // Only the span between both chosen anchors changes.
    e.select(Some(id), false);
    for (at, extend) in [(p(100., 100.), false), (p(200., 100.), true)] {
        e.press_points(at, 1., false, false, extend);
        e.finish();
    }
    assert_eq!(e.add_tips(Some(1)), Ok(1));
    assert_eq!(e.anchors(), [2]);
}

#[test]
fn a_crossing_divides_one_shape_into_exact_lobes() {
    for erase in [false, true] {
        let mut e = Editor::default();
        let id = path(&mut e, LOBES);
        let before = e.doc().clone();
        let old = e.eval(id).path.clone();
        select(&mut e, &[id]);
        assert_eq!(e.regions().len(), 2);
        // Escape leaves the document alone.
        assert_eq!(e.press_region(p(200., 200.), 1., erase), Ok(true));
        e.cancel();
        assert_eq!(e.doc(), &before);
        click(&mut e, p(200., 200.), erase);
        let ids: Vec<_> = e.doc().items().map(|i| i.id).collect();
        assert_eq!(ids.len(), if erase { 1 } else { 2 });
        let was = Paint::new(&old);
        let now: Vec<_> = ids.iter().map(|&i| Paint::new(&e.eval(i).path)).collect();
        let rest = Paint::new(&e.eval(id).path);
        for q in samples() {
            let n = now.iter().filter(|o| o.at(q)).count();
            let kept = was.at(q) && (!erase || rest.at(q));
            assert_eq!(n, usize::from(kept), "{q:?}");
        }
        assert!(!painted(&e.eval(id).path, p(200., 200.)));
        assert!(painted(&e.eval(id).path, p(600., 420.)));
        // The lobes keep the original curves and gain no anchors.
        let count = |id| {
            curve_handles(&e.eval(id).path)
                .iter()
                .filter(|h| h.origin.is_none())
                .count()
        };
        assert_eq!(
            ids.iter().map(|&id| count(id)).sum::<usize>(),
            if erase { 5 } else { 9 }
        );
        e.undo();
        assert_eq!(e.doc(), &before);
    }
}

#[test]
fn crossing_inside_curves_is_found_without_an_anchor() {
    let mut e = Editor::default();
    // A single cubic that crosses itself, and a figure eight of two cubics.
    let teardrop = path(&mut e, "M100 300 C500 0 -100 0 300 300 L200 500 Z");
    select(&mut e, &[teardrop]);
    assert_eq!(e.regions().len(), 2);
    let eight = path(
        &mut e,
        "M100 100 C400 100 400 400 700 400 C700 100 100 400 100 100 Z",
    );
    select(&mut e, &[eight]);
    assert_eq!(e.regions().len(), 2);
    assert_eq!(e.divide(), Ok(2));

    // An S-curve meets its closing chord at both ends and exactly halfway.
    let mut e = Editor::default();
    let wave = path(&mut e, "M400 100 C200 300 600 300 400 500 Z");
    select(&mut e, &[wave]);
    assert_eq!(e.regions().len(), 2);
    assert_eq!(e.pivots().len(), 1);
    // Crossings right beside an anchor of the other outline.
    let mut e = Editor::default();
    let a = add(&mut e, Kind::Ellipse, Rect::new(250., 0., 850., 400.));
    let b = add(&mut e, Kind::Ellipse, Rect::new(200., 200., 650., 650.));
    select(&mut e, &[a, b]);
    assert_eq!(e.regions().len(), 3);
    // A circle touching a shared edge from inside does not cross it.
    let mut e = Editor::default();
    let a = rect(&mut e, Rect::new(0., 0., 400., 400.));
    let b = rect(&mut e, Rect::new(0., 0., 400., 200.));
    let c = add(&mut e, Kind::Ellipse, Rect::new(100., 0., 300., 200.));
    select(&mut e, &[a, b, c]);
    let areas = e.regions().iter().map(|r| r.path.area().abs());
    assert!((areas.sum::<f64>() - 160_000.).abs() < 1e-3);
}

#[test]
fn overlapping_shapes_extract_merge_and_fill_gaps() {
    let mut e = Editor::default();
    let a = rect(&mut e, Rect::new(0., 0., 200., 200.));
    let b = add(&mut e, Kind::Ellipse, Rect::new(100., 50., 300., 250.));
    let c = rect(&mut e, Rect::new(600., 0., 700., 100.));
    let before = e.doc().clone();
    select(&mut e, &[a, b, c]);
    assert_eq!(e.regions().len(), 4);
    // A separate whole shape stays parametric.
    click(&mut e, p(650., 50.), false);
    assert_eq!(e.doc(), &before);
    click(&mut e, p(150., 150.), false);
    let area = |e: &Editor, id| e.eval(id).path.area().abs();
    let ids: Vec<_> = e.doc().items().map(|i| i.id).collect();
    assert_eq!(ids.len(), 4);
    // The new piece sits directly in front of the shape that painted it.
    assert_eq!(ids[1], b);
    let total: f64 = ids.iter().map(|&id| area(&e, id)).sum();
    let union = Kind::Ellipse.path(Rect::new(100., 50., 300., 250.)).area();
    let overlap = area(&e, ids[2]);
    assert!((area(&e, a) + overlap - 40_000.).abs() < 1e-6);
    assert!((area(&e, b) + overlap - union).abs() < 1e-6);
    assert!((total - 10_000. - 40_000. - union + overlap).abs() < 1e-6);
    e.undo();
    assert_eq!(e.doc(), &before);

    // A stroke across all three areas makes one union in one history step.
    select(&mut e, &[a, b, c]);
    e.press_region(p(20., 150.), 1., false).unwrap();
    e.drag_to(p(280., 150.), false, 0.);
    assert_eq!(e.building().unwrap().0.len(), 3);
    e.finish();
    assert_eq!(e.doc().items().count(), 2);
    let id = e.doc().items().next().unwrap().id;
    assert!((area(&e, id) - (40_000. + union - overlap)).abs() < 1e-6);
    e.undo();
    assert_eq!(e.doc(), &before);

    // The enclosed gap of a frame made of four bars can become a shape.
    let mut e = Editor::default();
    let bars = [
        Rect::new(0., 0., 300., 50.),
        Rect::new(0., 250., 300., 300.),
        Rect::new(0., 0., 50., 300.),
        Rect::new(250., 0., 300., 300.),
    ]
    .map(|r| rect(&mut e, r));
    select(&mut e, &bars);
    assert_eq!(e.regions().len(), 9);
    click(&mut e, p(150., 150.), false);
    assert_eq!(e.doc().items().count(), 5);
    assert!((area(&e, e.doc().items().last().unwrap().id) - 40_000.).abs() < 1e-6);
}

#[test]
fn shared_edges_holes_and_dividing_lines() {
    let mut e = Editor::default();
    let a = rect(&mut e, Rect::new(0., 0., 100., 100.));
    let b = rect(&mut e, Rect::new(100., 20., 200., 80.));
    let c = rect(&mut e, Rect::new(0., 0., 100., 100.));
    let inner = rect(&mut e, Rect::new(30., 30., 60., 60.));
    select(&mut e, &[a, b, c, inner]);
    assert_eq!(e.regions().len(), 3);
    e.press_region(p(10., 50.), 1., false).unwrap();
    e.drag_to(p(150., 50.), false, 0.);
    e.finish();
    let e2 = e.doc().items().count();
    assert_eq!(e2, 1);
    let union = &e.eval(e.primary().unwrap()).path;
    assert!((union.area().abs() - 16_000.).abs() < 1e-6);

    // A hole follows its ring. An open line cuts, but stays in place.
    let mut e = Editor::default();
    let ring = path(&mut e, "M0 0 H300 V300 H0 Z M100 100 V200 H200 V100 Z");
    let line = path(&mut e, "M150 -50 V350");
    let mut item = e.item(line).clone();
    item.fill = None;
    item.stroke = Some(INK);
    e.command(Command::Delete);
    e.insert(vec![item], Vec2::ZERO);
    let line = e.primary().unwrap();
    select(&mut e, &[ring, line]);
    assert_eq!(e.regions().len(), 4);
    let drawn = e.eval(line).path.clone();
    assert_eq!(e.divide(), Ok(2));
    assert_eq!(e.doc().items().count(), 3);
    assert_eq!(e.eval(line).path, drawn);
}

#[test]
fn pathfinder_sources_are_refused() {
    let mut e = Editor::default();
    let a = rect(&mut e, Rect::new(0., 0., 100., 100.));
    let b = rect(&mut e, Rect::new(50., 50., 150., 150.));
    select(&mut e, &[a, b]);
    e.pathfinder(Channel::Fill, Some(Operation::Union)).unwrap();
    e.refresh_regions();
    let before = e.doc().clone();
    assert!(e.press_region(p(75., 75.), 1., false).is_err());
    assert!(e.divide().is_err());
    assert_eq!(e.doc(), &before);
}

#[test]
fn a_lobe_turns_around_its_crossing_inside_one_path() {
    let mut e = Editor::default();
    let id = path(&mut e, LOBES);
    select(&mut e, &[id]);
    let at = p(473., 363.);
    assert!(e.pivots().iter().any(|q| q.distance(at) < 1e-6));
    let before = e.doc().clone();
    let old = e.eval(id).path.clone();
    let start = p(200., 200.);
    let turn = |deg: f64| Affine::rotate_about(deg.to_radians(), at);
    for finish in [false, true] {
        assert!(e.press_pivot(start, 1., at));
        e.drag_to(turn(80.) * start, false, 0.);
        e.drag_to(turn(37.) * start, false, 0.);
        assert!((e.pivoting().unwrap().1 - 37.).abs() < 1e-6);
        if finish {
            e.finish()
        } else {
            e.cancel()
        }
        assert_eq!(e.doc() == &before, !finish);
    }
    let new = e.eval(id).path.clone();
    assert_eq!(e.doc().items().count(), 1);
    // Compare the paint near the other lobe, and the turned lobe itself.
    for (a, b) in [(p(600., 420.), p(600., 420.)), (start, turn(37.) * start)] {
        assert!(painted(&old, a) && painted(&new, b));
    }
    let length = |p: &BezPath| p.perimeter(1e-6);
    assert!((length(&old) - length(&new)).abs() < 1e-4);
    // The crossing survives, so the same lobe can turn back.
    let turned = e.doc().clone();
    e.refresh_regions();
    assert!(e.pivots().iter().any(|q| q.distance(at) < 1e-6));
    assert!(e.press_pivot(turn(37.) * start, 1., at));
    e.drag_to(turn(1.) * start, true, 0.);
    // Shift rounds the 36 degrees back to a 15 degree step.
    assert!((e.pivoting().unwrap().1 + 30.).abs() < 1e-6);
    e.drag_to(start, false, 0.);
    e.finish();
    let (was, now) = (Paint::new(&old), Paint::new(&e.eval(id).path));
    for q in samples() {
        let edge = old
            .segments()
            .map(|s| s.nearest(q, 1e-6).distance_sq)
            .fold(1., f64::min);
        if edge >= 1e-3 {
            assert_eq!(was.at(q), now.at(q), "{q:?}")
        }
    }
    e.undo();
    assert_eq!(e.doc(), &turned);
    e.undo();
    assert_eq!(e.doc(), &before);
}

#[test]
fn the_last_selected_shape_turns_around_a_contact() {
    let mut e = Editor::default();
    let a = rect(&mut e, Rect::new(0., 0., 100., 100.));
    let b = rect(&mut e, Rect::new(50., 50., 150., 150.));
    // Crosses both, but its crossing with a is not a contact of b.
    let c = rect(&mut e, Rect::new(-50., 20., 60., 30.));
    select(&mut e, &[a, c, b]);
    assert_eq!(e.turning(), [b]);
    assert_eq!(e.pivots().len(), 2);
    let base = e.eval(a).path.clone();
    let before = e.doc().clone();
    let at = p(100., 50.);
    // The press may be anywhere, also on the other shape.
    let start = p(10., 90.);
    for finish in [false, true] {
        assert!(e.press_pivot(start, 1., at));
        assert!(!e.pivot_moved());
        e.drag_to(start + Vec2::new(1., 0.), false, 0.);
        assert!(!e.pivot_moved());
        assert_eq!(e.doc(), &before);
        for deg in [300_f64, 40.] {
            let q = Affine::rotate_about(deg.to_radians(), at) * start;
            e.drag_to(q, false, 0.);
        }
        assert!((e.pivoting().unwrap().1 - 40.).abs() < 1e-9);
        if finish {
            e.finish()
        } else {
            e.cancel();
            assert_eq!(e.doc(), &before)
        }
    }
    assert_eq!(e.eval(a).path, base);
    assert!((e.eval(b).path.area().abs() - 10_000.).abs() < 1e-6);
    e.refresh_regions();
    assert!(e.pivots().iter().any(|q| q.distance(at) < 1e-6));
    e.undo();
    assert_eq!(e.doc(), &before);
    e.refresh_regions();
    e.turn_instead(a);
    assert_eq!(e.turning(), [a]);
    assert_eq!(e.selected().len(), 3);
    assert_eq!(e.pivots().len(), 4);
}

#[test]
fn touching_corners_and_a_press_on_the_center_work() {
    let mut e = Editor::default();
    let a = rect(&mut e, Rect::new(0., 0., 100., 100.));
    // Corner to corner, corner on an edge, and a shared edge.
    for (r, n) in [
        (Rect::new(100., 100., 200., 200.), 1),
        (Rect::new(100., 30., 200., 60.), 2),
        (Rect::new(300., 0., 400., 100.), 0),
    ] {
        let b = rect(&mut e, r);
        select(&mut e, &[a, b]);
        assert_eq!(e.pivots().len(), n, "{r:?}");
        assert!(!e.press_pivot(r.center(), 1., p(-500., 0.)));
    }
    let b = rect(&mut e, Rect::new(100., 100., 200., 200.));
    select(&mut e, &[a, b]);
    let at = p(100., 100.);
    assert!(e.press_pivot(at, 1., at));
    // The direction in which the pointer leaves the center counts as zero.
    e.drag_to(p(120., 100.), false, 0.);
    assert_eq!(e.pivoting().unwrap().1, 0.);
    e.drag_to(p(100., 140.), false, 0.);
    assert!((e.pivoting().unwrap().1 - 90.).abs() < 1e-9);
    e.finish();
    assert!((e.eval(b).path.bounding_box().center() - p(50., 150.)).hypot() < 1e-6);
}

#[test]
fn a_group_turns_as_one() {
    let mut e = Editor::default();
    let a = rect(&mut e, Rect::new(0., 0., 100., 100.));
    let b = rect(&mut e, Rect::new(50., 50., 150., 150.));
    let c = rect(&mut e, Rect::new(200., 50., 220., 70.));
    select(&mut e, &[b, c]);
    e.command(Command::Group);
    select(&mut e, &[a, b]);
    assert_eq!(e.turning(), [b, c]);
    let at = p(100., 50.);
    let old = e.eval(c).path.bounding_box().center();
    assert!(e.press_pivot(p(150., 50.), 1., at));
    e.drag_to(p(100., 150.), false, 0.);
    e.finish();
    let expected = Affine::rotate_about(std::f64::consts::FRAC_PI_2, at) * old;
    assert!((e.eval(c).path.bounding_box().center() - expected).hypot() < 1e-6);
}

#[test]
fn dividing_random_overlaps_preserves_the_paint() {
    // Deterministic, irregular layouts of every curve type.
    let mut seed = 7u64;
    let mut next = |n: f64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64 * n
    };
    for round in 0..24 {
        let mut e = Editor::default();
        let mut ids = vec![];
        for k in 0..4 {
            let kind = match (round + k) % 4 {
                0 => Kind::Ellipse,
                1 => Kind::Rectangle { radius: next(60.) },
                2 => Kind::Radial(Radial {
                    count: 5,
                    twist: next(3.),
                    ..Default::default()
                }),
                _ => {
                    let mut c = || p(next(1.), next(1.));
                    let mut b = BezPath::new();
                    b.move_to(c());
                    for _ in 0..4 {
                        b.curve_to(c(), c(), c())
                    }
                    b.quad_to(c(), c());
                    b.close_path();
                    Kind::Path(b)
                }
            };
            let (x, y) = (next(500.), next(500.));
            let r = Rect::new(x, y, x + 100. + next(400.), y + 100. + next(400.));
            ids.push(add(&mut e, kind, r));
        }
        let old: Vec<_> = ids.iter().map(|&i| Paint::new(&e.eval(i).path)).collect();
        let before = e.doc().clone();
        select(&mut e, &ids);
        if e.divide().is_err() {
            continue;
        }
        let pieces: Vec<_> = e
            .doc()
            .items()
            .map(|i| Paint::new(&e.eval(i.id).path))
            .collect();
        let mut bad = 0;
        for q in samples() {
            let expected = old.iter().any(|o| o.at(q));
            let n = pieces.iter().filter(|o| o.at(q)).count();
            bad += usize::from(n != usize::from(expected));
        }
        assert_eq!(bad, 0, "round {round}, {} pieces", pieces.len());
        e.undo();
        assert_eq!(e.doc(), &before);
    }
}

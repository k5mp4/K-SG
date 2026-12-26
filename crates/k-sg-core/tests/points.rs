use k_sg_core::*;
use kurbo::{Affine, ParamCurve, ParamCurveNearest, Shape};

fn add(e: &mut Editor, kind: Kind, r: Rect) -> Id {
    e.insert(vec![Item::new(kind, r, INK)], Vec2::ZERO);
    e.primary().unwrap()
}
fn select(e: &mut Editor, ids: &[Id]) {
    e.select(None, false);
    for &id in ids {
        e.select(Some(id), true)
    }
    e.refresh_regions();
}
fn click(e: &mut Editor, at: Point, erase: bool) {
    assert_eq!(e.press_region(at, 1., erase), Ok(true));
    e.finish();
}
/// Largest distance of points on one outline from the other one.
fn gap(a: &BezPath, b: &BezPath) -> f64 {
    a.segments()
        .flat_map(|s| (0..=8).map(move |i| s.eval(i as f64 / 8.)))
        .map(|p| {
            b.segments()
                .map(|s| s.nearest(p, 1e-6).distance_sq)
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0., f64::max)
        .sqrt()
}
fn star_and_band(e: &mut Editor) -> [Id; 2] {
    let star = Kind::Radial(Radial {
        count: 5,
        inner: 0.42,
        roundness: 0.,
        ..Radial::default()
    });
    let band = add(e, Kind::Superellipse(4.), Rect::new(0., 90., 400., 205.));
    let star = add(e, star, Rect::new(50., 0., 350., 300.));
    [star, band]
}
/// The former superellipse, a curve made of many short lines.
fn facets(e: &mut Editor) -> Id {
    let mut path = BezPath::new();
    for i in 0..256 {
        let a = i as f64 * std::f64::consts::TAU / 256.;
        let f = |v: f64| 0.5 + 0.5 * v.signum() * v.abs().powf(0.5);
        let p = Point::new(f(a.cos()), f(a.sin()));
        if i == 0 {
            path.move_to(p)
        } else {
            path.line_to(p)
        }
    }
    path.close_path();
    add(e, Kind::Path(path), Rect::new(0., 0., 400., 300.))
}

#[test]
fn a_removed_center_leaves_independent_parts() {
    let mut e = Editor::default();
    let ids = star_and_band(&mut e);
    select(&mut e, &ids);
    let before = e.doc().clone();
    let areas: f64 = e.regions().iter().map(|r| r.path.area().abs()).sum();
    let center = Point::new(200., 150.);
    let shared = e.regions()[e.region_at(center).unwrap()].path.area().abs();
    for erase in [true, false] {
        select(&mut e, &ids);
        click(&mut e, center, erase);
        let paths: Vec<_> = e.doc().items().map(|i| e.eval(i.id).path.clone()).collect();
        // Star top, star feet, and both ends of the band.
        let expected = if erase { 4 } else { 5 };
        assert_eq!(paths.len(), expected);
        let total: f64 = paths.iter().map(|p| p.area().abs()).sum();
        let kept = if erase { areas - shared } else { areas };
        assert!((total - kept).abs() < 1e-6);
        for p in &paths {
            let contours = p.iter().filter(|e| matches!(e, PathEl::MoveTo(_)));
            assert_eq!(contours.count(), 1);
        }
        assert!(e.point_count().unwrap() < 60, "{:?}", e.point_count());
        assert_eq!(e.selected().len(), expected);
        e.undo();
        assert_eq!(e.doc(), &before);
    }
}

#[test]
fn untouched_contours_stay_in_their_shape() {
    // The stem of an i is cut. Its dot was never connected to it.
    let mut e = Editor::default();
    let i = BezPath::from_svg("M.4 0 H.6 V.2 H.4 Z M.4 .3 H.6 V1 H.4 Z").unwrap();
    let i = add(&mut e, Kind::Path(i), Rect::new(0., 0., 100., 100.));
    let bar = add(
        &mut e,
        Kind::Rectangle { radius: 0. },
        Rect::new(0., 50., 100., 60.),
    );
    select(&mut e, &[i, bar]);
    click(&mut e, Point::new(50., 55.), true);
    // The dot with the longer half, the other half, and both ends of the bar.
    assert_eq!(e.doc().items().count(), 4);
    assert!((e.eval(i).path.area().abs() - (400. + 800.)).abs() < 1e-6);
}

#[test]
fn superellipses_follow_the_formula_with_few_anchors() {
    for n in [1., 1.02, 1.5, 2., 2.5, 4., 7., 12.] {
        let path = Kind::Superellipse(n).path(Rect::new(-1000., -500., 1000., 500.));
        let anchors = anchor_count(&path);
        assert!(anchors <= 72, "{n}: {anchors}");
        if (2.0..=4.).contains(&n) {
            assert!(anchors <= 24, "{n}: {anchors}")
        }
        // Distance along the ray from the center, so no projection is needed.
        for s in path.segments() {
            for i in 0..=20 {
                let p = s.eval(i as f64 / 20.);
                let v = Vec2::new(p.x / 1000., p.y / 500.);
                let radius = (v.x.abs().powf(n) + v.y.abs().powf(n)).powf(1. / n);
                assert!((radius - 1.).abs() < 3e-4, "{n} at {v:?}: {radius}");
            }
        }
    }
}

#[test]
fn the_count_moves_both_ways_and_is_one_undo_step() {
    let mut e = Editor::default();
    let id = facets(&mut e);
    let before = e.doc().clone();
    let source = e.eval(id).path.clone();
    assert_eq!(e.point_count(), Some(256));
    for finish in [false, true] {
        e.begin_scrub(Field::Points, 256.);
        e.drag_to(Point::new(-250., 0.), false, 0.);
        e.drag_to(Point::new(-240., 0.), false, 0.);
        assert_eq!(e.point_count(), Some(16));
        if finish {
            e.finish()
        } else {
            e.cancel()
        }
        assert_eq!(e.doc() == &before, !finish);
    }
    assert!(gap(&source, &e.eval(id).path) < 0.2);
    e.undo();
    assert_eq!(e.doc(), &before);
    e.redo();
    // After moving the shape the original points are still available.
    e.press(Point::new(200., 150.), 1., false);
    e.drag_to(Point::new(230., 160.), false, 0.);
    e.finish();
    e.command(Command::Set(Field::Points, 40.));
    assert_eq!(e.point_count(), Some(40));
    e.command(Command::Set(Field::Points, 999.));
    assert_eq!(e.point_count(), Some(256));
    let back = Affine::translate((-30., -10.)) * e.eval(id).path.clone();
    let d = gap(&source, &back);
    assert!(d < 1e-3, "{d}");
}

#[test]
fn simplify_keeps_corners_and_joins_curves_smoothly() {
    let mut e = Editor::default();
    let id = facets(&mut e);
    let source = e.eval(id).path.clone();
    let (old, new) = e.simplify().unwrap();
    assert!(old == 256 && new <= 24, "{new}");
    let path = &e.eval(id).path;
    assert!(gap(&source, path) < 0.25 && gap(path, &source) < 0.25);
    assert!(
        junctions(path)
            .iter()
            .all(|j| j.continuity != Continuity::Corner)
    );
    assert!(e.simplify().is_err());

    // A polygon has nothing to give away, whatever count is requested.
    let square = BezPath::from_svg("M0 0 H.5 H1 V1 H0 Z").unwrap();
    let id = add(&mut e, Kind::Path(square), Rect::new(0., 0., 100., 100.));
    e.command(Command::Set(Field::Points, 1.));
    assert_eq!(e.point_count(), Some(4));
    assert!((e.eval(id).path.area().abs() - 10_000.).abs() < 1e-6);
    // Parametric shapes keep their parameters.
    add(&mut e, Kind::Ellipse, Rect::new(0., 0., 100., 100.));
    assert_eq!(e.point_count(), None);
    assert!(e.simplify().is_err());
}

#[test]
fn locked_anchors_and_open_ends_remain() {
    let mut e = Editor::default();
    let id = facets(&mut e);
    e.command(Command::Set(Field::Points, 40.));
    let at = e.eval(id).path.elements()[7].end_point().unwrap();
    e.press_points(at, 4., false, false, false);
    e.finish();
    e.toggle_g2().unwrap();
    e.command(Command::Set(Field::Points, 12.));
    let locks = &e.item(id).g2_locks;
    assert_eq!(locks.len(), 1);
    let k = *locks.first().unwrap();
    let now = e.eval(id).path.elements()[k].end_point().unwrap();
    assert!(now.distance(at) < 1e-6);

    let open = BezPath::from_svg("M0 .5 C.1 0 .2 0 .3 .5 C.4 1 .5 1 .6 .5 L1 .5").unwrap();
    let id = add(&mut e, Kind::Path(open), Rect::new(0., 0., 300., 100.));
    let ends = |e: &Editor| {
        let el = e.eval(id).path.elements();
        (el[0].end_point(), el[el.len() - 1].end_point())
    };
    let old = ends(&e);
    e.command(Command::Set(Field::Points, 0.));
    assert_eq!(ends(&e), old);
}

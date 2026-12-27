//! Rings for rounding corners, whatever a shape was made from.
use k_sg_core::*;
use kurbo::Shape;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn add(e: &mut Editor, kind: Kind) -> Id {
    let r = Rect::new(0., 0., 200., 200.);
    e.insert(vec![Item::new(kind, r, INK)], Vec2::ZERO);
    e.primary().unwrap()
}
fn path(e: &mut Editor, data: &str) -> Id {
    let raw = BezPath::from_svg(data).unwrap();
    let b = raw.bounding_box();
    let unit = Affine::scale_non_uniform(1. / b.width(), 1. / b.height())
        * Affine::translate(-b.origin().to_vec2());
    e.insert(vec![Item::new(Kind::Path(unit * raw), b, INK)], Vec2::ZERO);
    e.primary().unwrap()
}
/// Pull a ring by this radius.
fn pull(e: &mut Editor, g: RoundGrip, radius: f64, direct: bool, all: bool) {
    let at = g.position(1.);
    assert!(e.press_grip(at, 1., direct));
    e.drag_to(at + g.axis * (radius * 0.3), all, 0.);
    e.drag_to(at + g.axis * radius, all, 0.);
}
fn near(e: &Editor, at: Point, direct: bool) -> RoundGrip {
    let grips = e.round_grips(1., direct);
    let d = |g: &RoundGrip| g.origin.distance(at);
    let g = grips.into_iter().min_by(|a, b| d(a).total_cmp(&d(b)));
    let g = g.expect("no rings");
    assert!(d(&g) < 1e-3, "{:?} for {at:?}", g.origin);
    g
}

#[test]
fn turned_flipped_and_merged_shapes_keep_their_rings() {
    let mut e = Editor::default();
    let id = add(&mut e, Kind::Rectangle { radius: 0. });
    assert_eq!(e.round_grips(1., true).len(), 4);
    e.press_turn(p(210., 210.), 1.);
    e.drag_to(p(220., 170.), false, 0.);
    e.finish();
    assert!(matches!(e.item(id).kind, Kind::Path(_)));
    for direct in [false, true] {
        assert_eq!(e.round_grips(1., direct).len(), 4);
    }
    let sharp = e.doc().clone();
    let g = e.round_grips(1., false)[1];
    pull(&mut e, g, 30., false, false);
    e.cancel();
    assert_eq!(e.doc(), &sharp);
    pull(&mut e, g, 30., false, false);
    e.finish();
    assert_eq!(e.round_grips(1., false).len(), 4);
    assert!((near(&e, g.origin, false).radius - 30.).abs() < 1e-6);
    assert!(e.anchors().is_empty());
    e.flip(false).unwrap();
    let mut radii: Vec<_> = e.round_grips(1., false).iter().map(|g| g.radius).collect();
    radii.sort_by(f64::total_cmp);
    assert!((radii[3] - 30.).abs() < 1e-6 && radii[2] < 1e-9);
    e.undo();
    // Shift takes all corners, up to round ends.
    let g = near(&e, g.origin, false);
    pull(&mut e, g, -10., false, true);
    e.finish();
    let grips = e.round_grips(1., false);
    assert!(
        grips.iter().all(|g| (g.radius - 20.).abs() < 1e-6),
        "{grips:?}"
    );
    e.command(Command::Set(Field::Radius, 5000.));
    let area = e.eval(id).path.area().abs();
    let disc = std::f64::consts::PI * 100f64.powi(2);
    assert!((area - disc).abs() < disc * 1e-3, "{area}");
    // Everything comes back from the rounded outline alone.
    e.command(Command::Set(Field::Radius, 0.));
    assert!((e.eval(id).path.area().abs() - 40000.).abs() < 1e-3);
    for _ in 0..4 {
        e.undo()
    }
    assert_eq!(e.doc(), &sharp);
}

#[test]
fn corners_between_curves_round_and_come_back() {
    // A leaf, a half disc and a drop with one straight side.
    for data in [
        "M0 100 C50 20 150 20 200 100 C150 180 50 180 0 100 Z",
        "M0 100 C0 45 45 0 100 0 C155 0 200 45 200 100 Z",
        "M0 0 L160 10 C220 60 160 160 100 180 Z",
    ] {
        let mut e = Editor::default();
        let id = path(&mut e, data);
        let sharp = e.doc().clone();
        let source = e.eval(id).path.clone();
        let count = e.round_grips(1., false).len();
        assert!(count >= 2, "{data}");
        for k in 0..count {
            let g = e.round_grips(1., false)[k];
            assert!(g.limit > 5., "{g:?}");
            let radius = g.limit.min(14.);
            pull(&mut e, g, radius, false, false);
            e.finish();
            let round = near(&e, g.origin, false);
            assert!((round.radius - radius).abs() < 1e-3, "{data} {round:?}");
            assert!(e.eval(id).path.area().abs() < source.area().abs());
            // The outline stays smooth at both ends of the arc.
            let RoundCorner::Path(k) = round.corner else {
                panic!()
            };
            for j in junctions(&e.eval(id).path) {
                if j.index == k || j.index == k + 1 {
                    assert_ne!(j.continuity, Continuity::Corner, "{data}")
                }
            }
            pull(&mut e, round, -radius, false, false);
            e.finish();
            let back = e.eval(id).path.clone();
            assert_eq!(back.elements().len(), source.elements().len());
            for (a, b) in back.elements().iter().zip(source.elements()) {
                if let (Some(a), Some(b)) = (a.end_point(), b.end_point()) {
                    assert!(a.distance(b) < 1e-3, "{data}")
                }
            }
        }
        // Too large a radius stops at half of a side.
        let g = e.round_grips(1., false)[0];
        pull(&mut e, g, 9999., false, false);
        assert!((e.round_grip().unwrap().radius - g.limit).abs() < 1e-9);
        e.cancel();
        while e.doc() != &sharp {
            e.undo()
        }
    }
}

#[test]
fn circles_and_tiny_details_offer_no_rings() {
    let mut e = Editor::default();
    let circle = kurbo::Circle::new((0., 0.), 80.).to_path(0.1);
    path(&mut e, &circle.to_svg());
    assert!(e.round_grips(1., false).is_empty());
    add(&mut e, Kind::Ellipse);
    assert!(e.round_grips(1., true).is_empty());
    path(&mut e, "M0 0 L10 0 L10 10 L0 10 Z");
    assert!(e.round_grips(1., false).is_empty());
    assert_eq!(e.round_grips(4., false).len(), 4);
    // Zoomed out, a chosen point still has its ring.
    let at = CurveTarget::Anchor(1);
    assert!(e.curve_at(p(10., 0.), 1.) == Some(at));
    e.press_curve(p(10., 0.), 1., false, false);
    e.finish();
    assert_eq!(e.round_grips(1., true).len(), 1);
}

#[test]
fn stars_groups_and_effects_offer_rings() {
    let mut e = Editor::default();
    let star = Radial {
        roundness: 0.,
        ..Default::default()
    };
    let id = add(&mut e, Kind::Radial(star));
    let grips = e.round_grips(8., false);
    assert_eq!(grips.len(), 2 * star.count as usize);
    let g = grips[2];
    let at = g.position(8.);
    assert!(e.press_grip(at, 8., false));
    e.drag_to(at + g.axis * 5., false, 0.);
    e.finish();
    let amount = e.item(id).corner_overrides[&2];
    assert!(amount > 0.01 && amount <= 1.);
    let moved = e.round_grips(8., false)[2].position(8.);
    assert!(moved.distance(at + g.axis * 5.) < 1e-6 || amount == 1.);

    let square = add(&mut e, Kind::Rectangle { radius: 0. });
    e.select(Some(id), true);
    let rings = |e: &Editor| {
        let grips = e.round_grips(8., false);
        grips.iter().filter(|g| g.id == square).count()
    };
    assert_eq!(rings(&e), 4);
    e.pathfinder(Channel::Fill, Some(Operation::Union)).unwrap();
    assert_eq!(rings(&e), 4);
    e.group().unwrap();
    assert_eq!(rings(&e), 4);
    let g = e
        .round_grips(8., false)
        .into_iter()
        .find(|g| g.id == square)
        .unwrap();
    let star = e.item(id).clone();
    let at = g.position(8.);
    assert!(e.press_grip(at, 8., false));
    e.drag_to(at + g.axis * 20., false, 0.);
    e.finish();
    assert_eq!(e.item(square).corner_overrides.len(), 1);
    assert_eq!(e.item(id), &star);
}

#[test]
fn chosen_points_round_together() {
    let mut e = Editor::default();
    path(&mut e, "M0 0 L200 0 L200 200 L0 200 Z");
    e.press_curve(p(200., 0.), 1., false, false);
    e.finish();
    e.press_points(p(200., 200.), 1., false, false, true);
    e.finish();
    assert_eq!(e.anchors().len(), 2);
    let g = near(&e, p(200., 0.), true);
    pull(&mut e, g, 40., true, false);
    e.finish();
    let radius = |e: &Editor, x, y| near(e, p(x, y), true).radius;
    assert!((radius(&e, 200., 0.) - 40.).abs() < 1e-6);
    assert!((radius(&e, 200., 200.) - 40.).abs() < 1e-6);
    assert!(radius(&e, 0., 0.) < 1e-9 && radius(&e, 0., 200.) < 1e-9);
}

#[test]
fn a_mask_hides_the_rings_outside_of_it() {
    let mut e = Editor::default();
    let square = |r| Item::new(Kind::Rectangle { radius: 0. }, r, INK);
    e.insert(vec![square(Rect::new(0., 0., 200., 200.))], Vec2::ZERO);
    let content = e.primary().unwrap();
    let window = Item::new(Kind::Ellipse, Rect::new(100., 100., 300., 300.), INK);
    e.insert(vec![window], Vec2::ZERO);
    e.select(Some(content), true);
    assert_eq!(e.round_grips(1., false).len(), 4);
    e.mask().unwrap();
    let grips = e.round_grips(1., false);
    assert_eq!(grips.len(), 1);
    assert_eq!(grips[0].origin, Point::new(200., 200.));
    e.select_item(content, false);
    assert_eq!(e.round_grips(1., true).len(), 4);
}

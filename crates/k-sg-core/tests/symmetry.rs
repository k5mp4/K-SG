//! Edits of symmetric artwork repeat on the other side.
use CurveTarget::{Anchor, Control, Segment};
use k_sg_core::*;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn item(path: &str) -> Item {
    // Artwork coordinates inside a box from 0 to 1000.
    let path = Affine::scale(0.001) * BezPath::from_svg(path).unwrap();
    Item::new(Kind::Path(path), Rect::new(0., 0., 1000., 1000.), INK)
}
fn editor(items: Vec<Item>) -> (Editor, Vec<Id>) {
    let mut e = Editor::default();
    e.mirror = true;
    let mut ids = vec![];
    for item in items {
        e.insert(vec![item], Vec2::ZERO);
        ids.extend(e.selected());
    }
    e.select(Some(ids[0]), false);
    (e, ids)
}
fn at(e: &Editor, id: Id, target: CurveTarget) -> Point {
    let handles = curve_handles(&e.eval(id).path);
    handles.iter().find(|h| h.target == target).unwrap().at
}
fn near(a: Point, b: Point) {
    assert!(a.distance(b) < 1e-6, "{a:?} vs {b:?}")
}
/// Every point of the outline has its image on the same or another outline.
fn symmetric(a: &BezPath, b: &BezPath, s: Symmetry) -> bool {
    let points = |p: &BezPath| -> Vec<Point> { curve_handles(p).iter().map(|h| h.at).collect() };
    let (a, b) = (points(a), points(b));
    a.len() == b.len()
        && a.iter()
            .all(|&v| b.iter().any(|q| q.distance(s.affine() * v) < 1e-5))
}
fn drag(e: &mut Editor, from: Point, to: Point, alt: bool) {
    e.press_points(from, 1., false, alt, false);
    e.drag_with_modifiers(from.lerp(to, 0.4), false, 0., true);
    e.drag_with_modifiers(to, false, 0., true);
}
const LEAF: &str = "M100 300 C100 180 180 100 300 120 C260 200 240 280 100 300 Z";
const VASE: &str = "M200 100 L400 100 C500 200 500 300 400 400 L200 400 C100 300 100 200 200 100 Z";

fn mirrored(path: &str, axis: f64) -> Item {
    let flip = Affine::new([-1., 0., 0., 1., 2. * axis, 0.]);
    item(&(flip * BezPath::from_svg(path).unwrap()).to_svg())
}

#[test]
fn a_mirrored_shape_follows_points_and_handles() {
    let (mut e, ids) = editor(vec![item(LEAF), mirrored(LEAF, 350.)]);
    e.refresh_symmetry();
    let m = e.mirroring().unwrap();
    let [(other, axis)] = m.partners[..] else {
        panic!("{m:?}")
    };
    assert_eq!(other, ids[1]);
    assert!(axis.vertical());
    let before = e.doc().clone();
    for (from, to, alt) in [
        (p(100., 300.), p(60., 340.), false),
        (p(100., 180.), p(80., 150.), false),
        (p(180., 100.), p(200., 60.), true),
        (p(300., 120.), p(320., 60.), true),
    ] {
        for finish in [false, true] {
            drag(&mut e, from, to, alt);
            assert_ne!(e.doc(), &before);
            let (a, b) = (e.eval(ids[0]).path.clone(), e.eval(ids[1]).path.clone());
            assert!(symmetric(&a, &b, axis), "{from:?}");
            // Back at the start, nothing has changed on either side.
            e.drag_with_modifiers(from, false, 0., true);
            assert_eq!(e.doc(), &before);
            e.drag_with_modifiers(to, false, 0., true);
            if finish {
                e.finish()
            } else {
                e.cancel()
            }
            if finish {
                e.undo();
            }
            assert_eq!(e.doc(), &before);
        }
    }
    e.mirror = false;
    drag(&mut e, p(100., 300.), p(60., 340.), false);
    e.finish();
    assert_eq!(
        e.item(ids[1]),
        before.items().find(|i| i.id == ids[1]).unwrap()
    );
    // The two are different now, so there is nothing left to follow.
    e.mirror = true;
    e.refresh_symmetry();
    assert!(e.mirroring().is_none());
}

#[test]
fn a_half_turned_shape_follows_from_either_side() {
    let turned = Affine::rotate_about(std::f64::consts::PI, p(400., 300.));
    let other = item(&(turned * BezPath::from_svg(LEAF).unwrap().reverse_subpaths()).to_svg());
    let (mut e, ids) = editor(vec![item(LEAF), other]);
    e.select(Some(ids[1]), false);
    e.refresh_symmetry();
    let m = e.mirroring().unwrap();
    assert!(
        matches!(m.partners[..], [(id, Symmetry::Point(c))] if id == ids[0] && c.distance(p(400., 300.)) < 1e-6)
    );
    drag(&mut e, p(500., 480.), p(540., 520.), false);
    e.finish();
    let moved = curve_handles(&e.eval(ids[0]).path);
    assert!(moved.iter().any(|h| h.at.distance(p(260., 80.)) < 1e-6));
}

#[test]
fn copies_only_link_as_a_single_pair_side_by_side() {
    let link = |offsets: &[(f64, f64)]| {
        let square = |v: Vec2| {
            let r = Rect::new(0., 0., 100., 100.) + v;
            Item::new(Kind::Rectangle { radius: 0. }, r, INK)
        };
        let items = offsets.iter().map(|&(x, y)| square(Vec2::new(x, y)));
        let (mut e, _) = editor(items.collect());
        e.refresh_symmetry();
        e.mirroring().map_or(0, |m| m.partners.len())
    };
    assert_eq!(link(&[(0., 0.), (150., 0.)]), 1);
    assert_eq!(link(&[(0., 0.), (0., 150.)]), 1);
    // Ctrl D, and a row.
    assert_eq!(link(&[(0., 0.), (20., 20.)]), 0);
    assert_eq!(link(&[(0., 0.), (0., 0.)]), 0);
    assert_eq!(link(&[(0., 0.), (150., 0.), (300., 0.)]), 0);
}

#[test]
fn four_quarters_follow_together() {
    let flip = |x: f64, y: f64| {
        let map = Affine::new([x, 0., 0., y, 350. * (1. - x), 350. * (1. - y)]);
        item(&(map * BezPath::from_svg(LEAF).unwrap()).to_svg())
    };
    let (mut e, ids) = editor(vec![
        flip(1., 1.),
        flip(-1., 1.),
        flip(1., -1.),
        flip(-1., -1.),
    ]);
    e.refresh_symmetry();
    assert_eq!(e.mirroring().unwrap().partners.len(), 3);
    drag(&mut e, p(100., 300.), p(60., 320.), false);
    e.finish();
    for (id, x, y) in [(1, 640., 320.), (2, 60., 380.), (3, 640., 380.)] {
        near(at(&e, ids[id], Anchor(0)), p(x, y))
    }
    e.refresh_symmetry();
    assert_eq!(e.mirroring().unwrap().partners.len(), 3);
}

#[test]
fn the_other_side_of_one_shape_follows() {
    let (mut e, ids) = editor(vec![item(VASE)]);
    let id = ids[0];
    e.refresh_symmetry();
    let m = e.mirroring().unwrap();
    // Left and right, top and bottom, and the half turn.
    assert_eq!((m.count, m.index), (3, 0));
    let axis = m.own.unwrap();
    assert!(axis.vertical());
    let before = e.doc().clone();
    let check = |e: &Editor| {
        let path = &e.eval(id).path;
        assert!(symmetric(path, path, axis), "{}", path.to_svg())
    };
    drag(&mut e, p(400., 100.), p(430., 60.), false);
    near(at(&e, id, Anchor(0)), p(170., 60.));
    near(at(&e, id, Control(4, false)), p(100., 300.));
    check(&e);
    e.finish();
    e.undo();
    assert_eq!(e.doc(), &before);
    // Handles, bent spans, and a span across the axis.
    for (from, to, alt) in [
        (p(500., 200.), p(560., 180.), false),
        (p(500., 200.), p(560., 180.), true),
        (p(400., 400.), p(450., 430.), true),
        (p(475., 250.), p(520., 260.), false),
        (p(330., 100.), p(360., 50.), false),
    ] {
        drag(&mut e, from, to, alt);
        assert_ne!(e.doc(), &before, "{from:?}");
        check(&e);
        e.cancel();
        assert_eq!(e.doc(), &before);
    }
    // Both corners at once move as chosen.
    e.press_points(p(200., 100.), 1., false, false, false);
    e.finish();
    e.press_points(p(400., 100.), 1., false, false, true);
    e.drag_with_modifiers(p(420., 100.), false, 0., true);
    e.finish();
    near(at(&e, id, Anchor(0)), p(220., 100.));
    near(at(&e, id, Anchor(1)), p(420., 100.));
    e.undo();
    // The next choice is top and bottom, and it stays for the next edit.
    e.next_symmetry();
    drag(&mut e, p(400., 100.), p(430., 60.), false);
    near(at(&e, id, Anchor(2)), p(430., 440.));
    near(at(&e, id, Anchor(0)), p(200., 100.));
    e.cancel();
}

#[test]
fn points_on_the_axis_stay_on_it() {
    let r = Rect::new(100., 100., 300., 300.);
    let (mut e, ids) = editor(vec![Item::new(Kind::Ellipse, r, INK)]);
    let id = ids[0];
    e.refresh_symmetry();
    let axis = e.mirroring().unwrap().own.unwrap();
    assert!(axis.vertical());
    drag(&mut e, p(200., 100.), p(230., 60.), false);
    let top = curve_handles(&e.eval(id).path)
        .into_iter()
        .filter(|h| h.origin.is_none())
        .min_by(|a, b| a.at.y.total_cmp(&b.at.y))
        .unwrap();
    near(top.at, p(200., 60.));
    e.cancel();
    // Its handles stay in line, and both change their length.
    let handles = curve_handles(&e.eval(id).path);
    let h = handles
        .iter()
        .find(|h| h.origin.is_some_and(|o| o.distance(p(200., 100.)) < 1e-6) && h.at.x > 200.)
        .unwrap();
    drag(&mut e, h.at, h.at + Vec2::new(20., 15.), false);
    let path = e.eval(id).path.clone();
    assert!(symmetric(&path, &path, axis));
    let arm = h.at.x + 20. - 200.;
    let ends = curve_handles(&path);
    for x in [200. - arm, 200. + arm] {
        assert!(ends.iter().any(|h| h.at.distance(p(x, 100.)) < 1e-6));
    }
    // Alt bends it to a symmetric corner.
    e.cancel();
    drag(&mut e, h.at, h.at + Vec2::new(20., 15.), true);
    let path = e.eval(id).path.clone();
    assert!(symmetric(&path, &path, axis));
    let ends = curve_handles(&path);
    for x in [200. - arm, 200. + arm] {
        assert!(ends.iter().any(|h| h.at.distance(p(x, 115.)) < 1e-6));
    }
}

#[test]
fn a_new_handle_also_appears_across_an_implied_closing_line() {
    // The last line of this triangle exists only as the Z.
    let (mut e, ids) = editor(vec![item("M300 100 L500 400 L100 400 Z")]);
    e.refresh_symmetry();
    let axis = e.mirroring().unwrap().own.unwrap();
    for (from, to) in [
        (p(500., 400.), p(540., 360.)),
        (p(100., 400.), p(60., 380.)),
        (p(300., 100.), p(340., 90.)),
    ] {
        let before = e.doc().clone();
        drag(&mut e, from, to, true);
        let path = e.eval(ids[0]).path.clone();
        assert!(symmetric(&path, &path, axis), "{}", path.to_svg());
        assert!(curve_handles(&path).len() > 3);
        e.cancel();
        assert_eq!(e.doc(), &before);
    }
}

#[test]
fn transforms_values_and_keys_link_too() {
    for pair in [false, true] {
        let items = if pair {
            vec![item(LEAF), mirrored(LEAF, 350.)]
        } else {
            vec![item(VASE)]
        };
        let (mut e, ids) = editor(items);
        e.refresh_symmetry();
        let m = e.mirroring().unwrap();
        let axis = m.partners.first().map_or_else(|| m.own.unwrap(), |v| v.1);
        let other = *ids.last().unwrap();
        let before = e.doc().clone();
        let check = |e: &Editor, what: &str| {
            assert_ne!(e.doc(), &before, "{what}");
            let (a, b) = (&e.eval(ids[0]).path, &e.eval(other).path);
            assert!(symmetric(a, b, axis), "{what} {}", a.to_svg());
        };
        let grip = Control(2, false);
        for kind in [Transform::Grab, Transform::Stretch, Transform::Rotate] {
            e.select_handles(vec![grip]);
            let start = at(&e, ids[0], grip);
            e.begin_transform(kind, start, 1.).unwrap();
            e.drag_to(start + Vec2::new(35., 20.), false, 0.);
            check(&e, "transform");
            e.cancel();
            assert_eq!(e.doc(), &before);
            e.begin_transform(kind, start, 1.).unwrap();
            e.drag_to(start + Vec2::new(35., 20.), false, 0.);
            e.finish();
            e.undo();
            assert_eq!(e.doc(), &before);
        }
        for field in [Field::HandleAngle, Field::HandleLength] {
            e.select_handles(vec![grip]);
            e.command(Command::Set(field, 77.));
            check(&e, "value");
            e.undo();
        }
        e.select_handles(vec![grip]);
        e.nudge_points(Vec2::new(3., 4.), false);
        check(&e, "key");
        e.undo();
        // Alt-click takes handles away.
        let corner = at(&e, ids[0], Anchor(1));
        e.press_points(corner, 1., false, true, false);
        e.finish();
        check(&e, "retract");
        e.undo();
        // Double-click adds a point.
        let (k, q) = if pair {
            (1, p(155., 157.5))
        } else {
            (2, p(475., 250.))
        };
        let Some(Segment(i, _)) = e.curve_at(q, 1.) else {
            panic!("no span")
        };
        assert_eq!(i, k);
        e.press_curve(q, 1., true, false);
        check(&e, "split");
        assert_eq!(e.anchors(), [k]);
        near_curve(&e, ids[0], q);
        // A closed outline keeps three points, so the leaf refuses.
        assert_eq!(e.delete_points(), !pair);
        let count = |e: &Editor, id| curve_handles(&e.eval(id).path).len();
        assert_eq!(count(&e, ids[0]), count(&e, other));
        e.undo();
        if !pair {
            e.undo()
        }
        assert_eq!(e.doc(), &before);
        if !pair {
            // Tips on one side get a partner, but only the first is selected.
            assert_eq!(e.add_tips(Some(2)), Ok(1));
            check(&e, "tip");
            e.undo();
        }
    }
}
fn near_curve(e: &Editor, id: Id, q: Point) {
    let [k] = *e.anchors() else { panic!() };
    assert!(at(e, id, Anchor(k)).distance(q) < 8.)
}

#[test]
fn corners_round_alike_even_when_they_share_an_edge() {
    let (mut e, ids) = editor(vec![item("M100 100 L300 100 L300 500 L100 500 Z")]);
    e.refresh_symmetry();
    let axis = e.mirroring().unwrap().own.unwrap();
    for corner in [p(100., 100.), p(300., 100.), p(300., 500.), p(100., 500.)] {
        let before = e.doc().clone();
        e.press_points(corner, 1., false, false, false);
        e.finish();
        // Twice, because an existing arc takes another way. The second time
        // reaches half of the edge that the other arc has left.
        for by in [40., 400.] {
            let grip = e.round_grip().unwrap();
            assert!(e.press_round(grip.position(1.), 1.));
            e.drag_to(grip.position(1.) + grip.axis * by, false, 0.);
            e.finish();
            let path = e.eval(ids[0]).path.clone();
            assert!(symmetric(&path, &path, axis), "{}", path.to_svg());
            let grip = e.round_grip().expect("still selected");
            assert!(grip.origin.distance(corner) < 1e-6);
            assert!((grip.radius - f64::min(by, 80.)).abs() < 1e-6, "{grip:?}");
        }
        // And back to the sharp corners.
        let grip = e.round_grip().unwrap();
        e.press_round(grip.position(1.), 1.);
        e.drag_to(grip.position(1.) - grip.axis * 400., false, 0.);
        e.finish();
        assert_eq!(curve_handles(&e.eval(ids[0]).path).len(), 4);
        assert!(e.round_grip().unwrap().origin.distance(corner) < 1e-6);
        for _ in 0..3 {
            e.undo()
        }
        assert_eq!(e.doc(), &before);
    }
}

#[test]
fn g2_locks_hold_on_both_sides() {
    let (mut e, ids) = editor(vec![item(
        "M300 100 C360 100 420 130 440 200 C470 300 380 400 300 400 C220 400 130 300 160 200 C180 130 240 100 300 100 Z",
    )]);
    let id = ids[0];
    e.press_points(p(440., 200.), 1., false, false, false);
    e.finish();
    e.toggle_g2().unwrap();
    assert_eq!(
        e.item(id).g2_locks.iter().copied().collect::<Vec<_>>(),
        [1, 3]
    );
    let axis = e.mirroring().or_else(|| {
        e.refresh_symmetry();
        e.mirroring()
    });
    let axis = axis.unwrap().own.unwrap();
    let grip = at(&e, id, Control(2, false));
    drag(&mut e, grip, grip + Vec2::new(12., 20.), false);
    e.finish();
    let path = e.eval(id).path.clone();
    assert!(symmetric(&path, &path, axis));
    for j in junctions(&path) {
        assert!(![1, 3].contains(&j.index) || j.continuity == Continuity::Smooth)
    }
    // Alt releases both.
    let grip = at(&e, id, Control(2, false));
    drag(&mut e, grip, grip + Vec2::new(30., 0.), true);
    e.finish();
    assert!(e.item(id).g2_locks.is_empty());
}

#[test]
fn every_point_of_a_star_keeps_every_symmetry() {
    let star = Kind::Radial(Radial {
        count: 6,
        ..Default::default()
    });
    let (mut e, ids) = editor(vec![Item::new(star, Rect::new(0., 0., 400., 400.), INK)]);
    let id = ids[0];
    e.refresh_symmetry();
    assert_eq!(e.mirroring().unwrap().count, 7);
    let before = e.doc().clone();
    for _ in 0..7 {
        let s = e.mirroring().unwrap().own.unwrap();
        for h in curve_handles(&e.eval(id).path) {
            for alt in [false, true] {
                drag(&mut e, h.at, h.at + Vec2::new(7., -11.), alt);
                let path = e.eval(id).path.clone();
                assert!(symmetric(&path, &path, s), "{s:?} {:?} {alt}", h.target);
                e.cancel();
                assert_eq!(e.doc(), &before);
            }
        }
        e.next_symmetry();
    }
}

#[test]
fn plain_shapes_without_symmetry_are_left_alone() {
    let (mut e, _) = editor(vec![item("M100 100 L300 120 L260 400 Z")]);
    e.refresh_symmetry();
    assert!(e.mirroring().is_none());
    // A straight line would only fold onto itself.
    let (mut e, _) = editor(vec![item("M100 100 L300 300")]);
    e.refresh_symmetry();
    assert!(e.mirroring().is_none());
}

#[test]
fn whole_shape_move_shifts_symmetry_axis_during_drag() {
    let mut e = Editor::default();
    e.mirror = true;
    e.insert(
        vec![Item::new(
            Kind::Ellipse,
            Rect::new(100., 100., 220., 220.),
            0xee4422,
        )],
        Vec2::ZERO,
    );
    let id = e.primary().unwrap();
    e.refresh_symmetry();
    let before_axis = e.mirroring().unwrap().own.unwrap();

    // Dragging the face (Gesture::Move) moves the symmetry axis along with the shape.
    let center = p(160., 160.);
    let shift = Vec2::new(105., -47.);
    e.press(center, 1., false);
    e.drag_to(center + shift, false, 0.);
    let moved_axis = e.mirroring().unwrap().own.unwrap();
    assert_ne!(moved_axis, before_axis);
    let path = e.eval(id).path.clone();
    assert!(symmetric(&path, &path, moved_axis));
    e.cancel();
    assert_eq!(e.mirroring().unwrap().own.unwrap(), before_axis);

    // Moving all anchors with modal Grab (G) also moves the symmetry axis along with the shape.
    e.select_all_anchors();
    e.begin_transform(Transform::Grab, center, 1.).unwrap();
    e.drag_to(center + shift, false, 0.);
    let moved_axis = e.mirroring().unwrap().own.unwrap();
    assert_ne!(moved_axis, before_axis);
    let path = e.eval(id).path.clone();
    assert!(symmetric(&path, &path, moved_axis));
    e.cancel();
    assert_eq!(e.mirroring().unwrap().own.unwrap(), before_axis);
}

#[test]
fn proportional_drag_with_symmetry_keeps_axis_and_mirror() {
    let mut e = Editor::default();
    e.mirror = true;
    e.proportional = true;
    e.insert(
        vec![Item::new(
            Kind::Ellipse,
            Rect::new(100., 100., 260., 260.),
            0xee4422,
        )],
        Vec2::ZERO,
    );
    let id = e.primary().unwrap();
    e.refresh_symmetry();
    let axis = e.mirroring().unwrap().own.unwrap();
    // Pick the top anchor (on the vertical symmetry axis) and drag right + up with Proportional.
    let top = p(180., 100.);
    e.press_points(top, 1., false, false, false);
    e.drag_to(top + Vec2::new(35., -25.), false, 0.);
    let path = e.eval(id).path.clone();
    let active_axis = e.mirroring().unwrap().own.unwrap();
    assert!(
        symmetric(&path, &path, active_axis),
        "axis={active_axis:?} old={axis:?} path={}",
        path.to_svg()
    );
    e.finish();
    e.undo();
}

//! Selecting handles, then moving or stretching them as in Blender.
use CurveTarget::{Anchor, Control};
use k_sg_core::*;
use kurbo::Affine;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn curve(data: &str) -> (Editor, Id) {
    let mut e = Editor::default();
    let kind = Kind::Path(Affine::scale(0.001) * BezPath::from_svg(data).unwrap());
    let r = Rect::new(0., 0., 1000., 1000.);
    e.insert(vec![Item::new(kind, r, INK)], Vec2::ZERO);
    let id = e.primary().unwrap();
    (e, id)
}
const ARCH: &str = "M100 300 C100 200 200 120 300 120 C420 120 500 200 620 260";
fn arm(e: &Editor, id: Id, target: CurveTarget) -> Vec2 {
    let handles = curve_handles(&e.eval(id).path);
    let h = handles.iter().find(|h| h.target == target).unwrap();
    h.at - h.origin.unwrap()
}
fn near(a: Vec2, b: Vec2) {
    assert!((a - b).hypot() < 1e-6, "{a:?} vs {b:?}")
}
/// Click with or without Shift, as the canvas does it.
fn pick(e: &mut Editor, at: Point) {
    e.press_points(at, 1., false, false, false);
    e.finish();
}

#[test]
fn stretching_keeps_the_angle() {
    let (mut e, id) = curve(ARCH);
    let before = e.doc().clone();
    let (left, right) = (Control(1, true), Control(2, false));
    pick(&mut e, p(200., 120.));
    assert_eq!(e.selected_handles(), [left]);
    for finish in [false, true] {
        e.begin_transform(Transform::Stretch, p(200., 120.), 1.)
            .unwrap();
        e.drag_to(p(20., 90.), false, 0.);
        // Only the distance from the anchor counts, not the direction.
        e.drag_to(p(300., 270.), false, 0.);
        assert!((e.transforming().unwrap().factor - 1.5).abs() < 1e-9);
        near(arm(&e, id, left), Vec2::new(-150., 0.));
        near(arm(&e, id, right), Vec2::new(120., 0.));
        if finish {
            e.finish()
        } else {
            e.cancel();
            assert_eq!(e.doc(), &before);
            assert_eq!(e.selected_handles(), [left]);
        }
    }
    // One step back, and the handle is still selected for another try.
    e.undo();
    assert_eq!(e.doc(), &before);
    assert_eq!(e.selected_handles(), [left]);
    // Going to the anchor leaves a short handle with the same direction.
    e.begin_transform(Transform::Stretch, p(200., 120.), 1.)
        .unwrap();
    e.drag_to(p(300., 120.), false, 0.);
    near(arm(&e, id, left), Vec2::new(-1., 0.));
    e.cancel();
    // An anchor stretches both of its handles in place.
    pick(&mut e, p(300., 120.));
    assert!(e.selected_handles().is_empty());
    e.begin_transform(Transform::Stretch, p(300., 220.), 1.)
        .unwrap();
    e.drag_to(p(300., 320.), false, 0.);
    near(arm(&e, id, left), Vec2::new(-200., 0.));
    near(arm(&e, id, right), Vec2::new(240., 0.));
}

#[test]
fn stretching_keeps_a_g2_lock() {
    let (mut e, id) = curve(ARCH);
    pick(&mut e, p(300., 120.));
    e.toggle_g2().unwrap();
    let smooth = |e: &Editor| {
        let j = junctions(&e.eval(id).path);
        assert_eq!(j[0].continuity, Continuity::Smooth);
        assert!(e.item(id).g2_locks.contains(&1));
    };
    smooth(&e);
    let (left, right) = (Control(1, true), Control(2, false));
    let old = [arm(&e, id, left), arm(&e, id, right)];
    e.select_handles(vec![left]);
    let start = p(300., 120.) + old[0];
    e.begin_transform(Transform::Stretch, start, 1.).unwrap();
    e.drag_to(p(300., 120.) + old[0] * 1.4, false, 0.);
    e.finish();
    near(arm(&e, id, left), old[0] * 1.4);
    near(arm(&e, id, right), old[1] * 1.4);
    smooth(&e);
}

#[test]
fn grabbing_moves_handles_on_an_axis() {
    let (mut e, id) = curve(ARCH);
    let before = e.doc().clone();
    let (first, end) = (Control(1, false), Control(2, true));
    let old = [arm(&e, id, first), arm(&e, id, end)];
    e.select_handles(vec![first, end, Control(9, true)]);
    assert_eq!(e.selected_handles(), [first, end]);
    e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
    e.drag_to(p(30., 20.), false, 0.);
    let moved = |e: &Editor, v: Vec2| {
        near(arm(e, id, first), old[0] + v);
        near(arm(e, id, end), old[1] + v)
    };
    moved(&e, Vec2::new(30., 20.));
    // X, then Y, then Y again, without moving the pointer.
    e.toggle_axis(0);
    moved(&e, Vec2::new(30., 0.));
    e.toggle_axis(1);
    moved(&e, Vec2::new(0., 20.));
    e.toggle_axis(1);
    moved(&e, Vec2::new(30., 20.));
    e.toggle_axis(1);
    e.finish();
    moved(&e, Vec2::new(0., 20.));
    e.undo();
    assert_eq!(e.doc(), &before);
    // Arrow keys use the same selection.
    assert!(e.nudge_points(Vec2::new(1., 0.), false));
    moved(&e, Vec2::new(1., 0.));
    e.undo();
    // Anchors carry their handles.
    pick(&mut e, p(300., 120.));
    e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
    e.toggle_axis(0);
    e.drag_to(p(25., 80.), false, 0.);
    e.finish();
    let at = e.eval(id).path.elements()[1].end_point().unwrap();
    near(at.to_vec2(), Vec2::new(325., 120.));
    near(arm(&e, id, Control(1, true)), Vec2::new(-100., 0.));
    e.undo();
    assert_eq!(e.doc(), &before);
}

#[test]
fn a_smooth_neighbor_follows_unless_it_is_selected() {
    let (mut e, id) = curve(ARCH);
    let (left, right) = (Control(1, true), Control(2, false));
    e.select_handles(vec![left]);
    e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
    e.drag_to(p(100., 50.), false, 0.);
    near(arm(&e, id, left), Vec2::new(0., 50.));
    near(arm(&e, id, right), Vec2::new(0., -120.));
    e.cancel();
    e.toggle_handle(right);
    e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
    e.drag_to(p(10., 50.), false, 0.);
    near(arm(&e, id, left), Vec2::new(-90., 50.));
    near(arm(&e, id, right), Vec2::new(130., 50.));
}

#[test]
fn a_box_selects_handles_when_it_holds_no_anchor() {
    let (mut e, _) = curve(ARCH);
    let mut sweep = |from: Point, to: Point, extend: bool| {
        assert_eq!(e.press_points(from, 1., false, false, extend), None);
        e.drag_to(to, false, 0.);
        e.finish();
        (e.anchors().to_vec(), e.selected_handles().to_vec())
    };
    let (first, left) = (Control(1, false), Control(1, true));
    assert_eq!(
        sweep(p(80., 90.), p(220., 215.), false),
        (vec![], vec![first, left])
    );
    // Shift adds handles, even if the box also holds an anchor.
    let (anchors, handles) = sweep(p(480., 150.), p(640., 280.), true);
    assert_eq!((anchors.len(), handles.len()), (0, 3));
    assert_eq!(sweep(p(80., 90.), p(320., 215.), false), (vec![1], vec![]));
    assert_eq!(sweep(p(700., 500.), p(720., 520.), false), (vec![], vec![]));
    assert!(e.begin_transform(Transform::Grab, p(0., 0.), 1.).is_err());
    assert_eq!(
        e.press_points(p(300., 120.), 1., false, false, false),
        Some(Anchor(1))
    );
}

#[test]
fn rotating_turns_handles_around_their_anchors() {
    let (mut e, id) = curve(ARCH);
    let before = e.doc().clone();
    let (first, left, right) = (Control(1, false), Control(1, true), Control(2, false));
    e.select_handles(vec![left]);
    let from = p(200., 120.);
    for finish in [false, true] {
        e.begin_transform(Transform::Rotate, from, 1.).unwrap();
        e.drag_to(p(310., 400.), false, 0.);
        // Axis keys do nothing here. The distance from the anchor is ignored.
        e.toggle_axis(0);
        e.drag_to(p(300., 20.), false, 0.);
        assert!((e.transforming().unwrap().angle.to_degrees() - 90.).abs() < 1e-9);
        near(arm(&e, id, left), Vec2::new(0., -100.));
        // The smooth side turns along and keeps its length.
        near(arm(&e, id, right), Vec2::new(0., 120.));
        if finish {
            e.finish()
        } else {
            e.cancel();
            assert_eq!(e.doc(), &before)
        }
    }
    e.undo();
    assert_eq!(e.doc(), &before);
    assert_eq!(e.selected_handles(), [left]);
    // Shift turns in steps of 15 degrees.
    e.begin_transform(Transform::Rotate, from, 1.).unwrap();
    e.drag_to(p(201., 100.), true, 0.);
    assert!((e.transforming().unwrap().angle.to_degrees() - 15.).abs() < 1e-9);
    e.cancel();
    // Handles of different anchors turn by the same angle in place.
    e.select_handles(vec![first, left, right]);
    e.begin_transform(Transform::Rotate, p(300., 180.), 1.)
        .unwrap();
    let pivot = e.transforming().unwrap().pivot;
    let v = p(300., 180.) - pivot;
    e.drag_to(pivot + Vec2::new(-v.y, v.x), false, 0.);
    near(arm(&e, id, first), Vec2::new(100., 0.));
    near(arm(&e, id, left), Vec2::new(0., -100.));
    near(arm(&e, id, right), Vec2::new(0., 120.));
}

#[test]
fn rotating_from_the_anchor_waits_for_a_direction() {
    let (mut e, id) = curve(ARCH);
    let before = e.doc().clone();
    pick(&mut e, p(300., 120.));
    e.begin_transform(Transform::Rotate, p(300., 120.), 1.)
        .unwrap();
    // A tiny movement over the anchor must not turn anything.
    e.drag_to(p(299., 121.), false, 0.);
    assert_eq!(e.doc(), &before);
    e.drag_to(p(320., 120.), false, 0.);
    assert_eq!(e.doc(), &before);
    e.drag_to(p(300., 220.), false, 0.);
    near(arm(&e, id, Control(1, true)), Vec2::new(0., -100.));
    near(arm(&e, id, Control(2, false)), Vec2::new(0., 120.));
    e.cancel();
    assert_eq!(e.doc(), &before);
}

#[test]
fn rotating_several_anchors_is_rigid() {
    let quad = "M100 100 Q200 0 300 100 T500 100";
    let closed = "M100 100 C100 40 300 40 300 100 L300 200 C250 260 150 260 100 200 L100 100 Z";
    for data in [ARCH, quad, closed] {
        let (mut e, id) = curve(data);
        let before = e.doc().clone();
        let old = e.eval(id).path.clone();
        e.select_all_anchors();
        let start = p(700., 100.);
        e.begin_transform(Transform::Rotate, start, 1.).unwrap();
        let pivot = e.transforming().unwrap().pivot;
        let v = start - pivot;
        e.drag_to(pivot + Vec2::new(-v.y, v.x), false, 0.);
        e.finish();
        let turn = Affine::rotate_about(std::f64::consts::FRAC_PI_2, pivot);
        for (a, b) in old.segments().zip(e.eval(id).path.segments()) {
            use kurbo::ParamCurve;
            for t in [0., 0.25, 0.5, 1.] {
                assert!((turn * a.eval(t)).distance(b.eval(t)) < 1e-6, "{data}")
            }
        }
        e.undo();
        assert_eq!(e.doc(), &before);
    }
}

#[test]
fn rotating_releases_a_g2_lock_only_when_it_has_to() {
    let (mut e, id) = curve(ARCH);
    pick(&mut e, p(300., 120.));
    e.toggle_g2().unwrap();
    let before = e.doc().clone();
    let (left, right) = (Control(1, true), Control(2, false));
    let old = [arm(&e, id, left), arm(&e, id, right)];
    let turn = Affine::rotate(0.2);
    let turned = |v: Vec2| (turn * v.to_point()).to_vec2();
    let start = p(300., 120.) + old[0];
    e.select_handles(vec![left]);
    e.begin_transform(Transform::Rotate, start, 1.).unwrap();
    e.drag_to(p(300., 120.) + turned(old[0]), false, 0.);
    near(arm(&e, id, left), turned(old[0]));
    near(arm(&e, id, right), turned(old[1]));
    assert!(e.item(id).g2_locks.is_empty());
    // Back at the start, the lock is there again.
    e.drag_to(start, false, 0.);
    assert_eq!(e.doc(), &before);
    e.drag_to(p(300., 200.), false, 0.);
    e.finish();
    e.undo();
    assert_eq!(e.doc(), &before);
    // A rigid turn of the whole path keeps the curvature and the lock.
    e.select_all_anchors();
    e.begin_transform(Transform::Rotate, p(900., 120.), 1.)
        .unwrap();
    e.drag_to(p(700., 700.), false, 0.);
    e.finish();
    assert!(e.item(id).g2_locks.contains(&1));
    let j = junctions(&e.eval(id).path);
    assert_eq!(j[0].continuity, Continuity::Smooth);
}

#[test]
fn handle_angle_and_length_are_absolute_values() {
    let (mut e, id) = curve(ARCH);
    let before = e.doc().clone();
    let (first, left, right) = (Control(1, false), Control(1, true), Control(2, false));
    let set = |e: &mut Editor, f, v| e.command(Command::Set(f, v));
    assert_eq!(e.handle_value(), None);
    set(&mut e, Field::HandleAngle, 30.);
    assert_eq!(e.doc(), &before);
    e.select_handles(vec![left]);
    assert_eq!(e.handle_value(), Some((180., 100.)));
    // Entering the shown value, in any form, changes nothing.
    for v in [180., -180., 540., f64::NAN] {
        set(&mut e, Field::HandleAngle, v);
        assert_eq!(e.doc(), &before);
    }
    // Not even in the history: one Undo removes the inserted path.
    e.undo();
    assert_eq!(e.doc().items().count(), 0);
    e.redo();
    e.select_handles(vec![left]);
    for (typed, shown) in [(-135., -135.), (270., -90.), (12.34, 12.34), (0., 0.)] {
        set(&mut e, Field::HandleAngle, typed);
        assert_eq!(e.handle_value(), Some((shown, 100.)));
        // The smooth side stays opposite and keeps its length.
        let across = arm(&e, id, right);
        near(across, arm(&e, id, left) * -1.2);
        e.undo();
        assert_eq!(e.doc(), &before);
        assert_eq!(e.selected_handles(), [left]);
    }
    set(&mut e, Field::HandleLength, 62.5);
    assert_eq!(e.handle_value(), Some((180., 62.5)));
    near(arm(&e, id, right), Vec2::new(120., 0.));
    set(&mut e, Field::HandleLength, -5.);
    assert_eq!(e.handle_value(), Some((180., 0.01)));
    e.undo();
    e.undo();
    assert_eq!(e.doc(), &before);

    // A typed angle applies to all. Two sides of a smooth anchor stay opposite.
    e.select_handles(vec![left, right, first]);
    set(&mut e, Field::HandleAngle, 90.);
    near(arm(&e, id, left), Vec2::new(0., 100.));
    near(arm(&e, id, right), Vec2::new(0., -120.));
    near(arm(&e, id, first), Vec2::new(0., 100.));
    e.undo();
    set(&mut e, Field::HandleLength, 50.);
    for t in [first, left, right] {
        assert!((arm(&e, id, t).hypot() - 50.).abs() < 1e-6)
    }
    e.undo();
    assert_eq!(e.doc(), &before);
}

#[test]
fn dragging_the_handle_fields_changes_all_by_the_same_amount() {
    let (mut e, id) = curve(ARCH);
    let before = e.doc().clone();
    let (first, left) = (Control(1, false), Control(1, true));
    e.select_handles(vec![first, left]);
    for (f, a, b) in [
        (
            Field::HandleAngle,
            Vec2::new(100., 0.),
            Vec2::new(0., -100.),
        ),
        (
            Field::HandleLength,
            Vec2::new(0., -190.),
            Vec2::new(-190., 0.),
        ),
    ] {
        for finish in [false, true] {
            e.begin_scrub(f, 0.);
            e.drag_to(p(700., 0.), false, 0.);
            e.drag_to(p(90., 0.), false, 0.);
            near(arm(&e, id, first), a);
            near(arm(&e, id, left), b);
            if finish {
                e.finish();
                assert_eq!(e.selected_handles(), [first, left]);
                e.undo()
            } else {
                e.cancel()
            }
            assert_eq!(e.doc(), &before);
            assert_eq!(e.selected_handles(), [first, left]);
        }
    }
}

#[test]
fn handle_values_release_a_g2_lock_only_when_they_have_to() {
    let (mut e, id) = curve(ARCH);
    pick(&mut e, p(300., 120.));
    e.toggle_g2().unwrap();
    let (left, right) = (Control(1, true), Control(2, false));
    let old = arm(&e, id, right);
    e.select_handles(vec![left]);
    // The other side follows in proportion.
    e.command(Command::Set(Field::HandleLength, 150.));
    assert!((arm(&e, id, right).hypot() / old.hypot() - 1.5).abs() < 1e-6);
    assert!(e.item(id).g2_locks.contains(&1));
    e.undo();
    e.select_handles(vec![left, right]);
    e.command(Command::Set(Field::HandleLength, 150.));
    assert!((arm(&e, id, right).hypot() - 150.).abs() < 1e-6);
    assert!(e.item(id).g2_locks.is_empty());
    e.undo();
    e.select_handles(vec![left]);
    e.command(Command::Set(Field::HandleAngle, -160.));
    assert_eq!(e.handle_value().unwrap().0, -160.);
    assert!(e.item(id).g2_locks.is_empty());
}

fn anchor(e: &Editor, id: Id, k: usize) -> Point {
    e.eval(id).path.elements()[k].end_point().unwrap()
}
/// How far samples of one outline lie from the other.
fn gap(a: &BezPath, b: &BezPath) -> f64 {
    use kurbo::{ParamCurve, ParamCurveNearest};
    let far = |s: kurbo::PathSeg| {
        (0..=20).map(move |i| s.eval(i as f64 / 20.)).map(|q| {
            let all = b.segments().map(|s| s.nearest(q, 1e-6).distance_sq);
            all.fold(f64::INFINITY, f64::min).sqrt()
        })
    };
    a.segments().flat_map(far).fold(0., f64::max)
}

#[test]
fn an_anchor_slides_along_the_side_near_the_pointer() {
    // With and without a line back to the start.
    for data in ["M100 100H300V200H100Z", "M100 100H300V200H100V100Z"] {
        let (mut e, id) = curve(data);
        let before = e.doc().clone();
        pick(&mut e, p(100., 100.));
        assert_eq!(e.anchors(), [0]);
        e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
        assert_eq!(e.transforming().unwrap().sliding, Some(false));
        e.drag_to(p(50., 10.), false, 0.);
        near(anchor(&e, id, 0) - p(150., 110.), Vec2::ZERO);
        // The second G works without another movement.
        e.toggle_sliding().unwrap();
        near(anchor(&e, id, 0) - p(150., 100.), Vec2::ZERO);
        assert!((e.slide_along().unwrap().1 - 0.25).abs() < 1e-6);
        // Always from the start, so the other side is just as close.
        e.drag_to(p(10., 40.), false, 0.);
        near(anchor(&e, id, 0) - p(100., 140.), Vec2::ZERO);
        e.drag_to(p(-50., -30.), false, 0.);
        near(anchor(&e, id, 0) - p(100., 100.), Vec2::ZERO);
        // It never reaches the neighbor.
        e.drag_to(p(900., 0.), false, 0.);
        near(anchor(&e, id, 0) - p(296., 100.), Vec2::ZERO);
        // An axis ends the slide, and G begins it again without the axis.
        e.drag_to(p(50., 10.), false, 0.);
        e.toggle_axis(1);
        near(anchor(&e, id, 0) - p(100., 110.), Vec2::ZERO);
        e.toggle_sliding().unwrap();
        assert_eq!(e.transforming().unwrap().axis, None);
        near(anchor(&e, id, 0) - p(150., 100.), Vec2::ZERO);
        for k in 1..4 {
            let old = Editor::new(before.clone());
            near(anchor(&e, id, k) - anchor(&old, id, k), Vec2::ZERO);
        }
        e.cancel();
        assert_eq!(e.doc(), &before);
        e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
        e.toggle_sliding().unwrap();
        e.drag_to(p(50., 10.), false, 0.);
        e.finish();
        assert_ne!(e.doc(), &before);
        e.undo();
        assert_eq!(e.doc(), &before);
    }
}

#[test]
fn sliding_on_a_curve_keeps_the_outline() {
    let (mut e, id) = curve(ARCH);
    let old = e.eval(id).path.clone();
    pick(&mut e, p(300., 120.));
    e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
    e.toggle_sliding().unwrap();
    for x in [-90., -20., 0.5, 30., 120.] {
        e.drag_to(p(x, 15.), false, 0.);
        let new = &e.eval(id).path;
        assert!((anchor(&e, id, 1).x - 300. - x).abs() < 20., "{x}");
        assert_eq!(new.elements().len(), old.elements().len());
        // The outline stays, and the anchor is still smooth.
        // One curve can only cover so much of its neighbor.
        let most = if x > 100. { 5. } else { 1.5 };
        assert!(gap(new, &old) < most, "{x}: {}", gap(new, &old));
        assert!(junctions(new)[0].angle.unwrap() < 0.1);
    }
    e.cancel();
    // Beside a corner, the side that is used keeps its form exactly.
    let (mut e, id) = curve("M100 100C200 100 300 200 300 300L100 300Z");
    let old = e.eval(id).path.clone();
    pick(&mut e, p(300., 300.));
    e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
    e.toggle_sliding().unwrap();
    e.drag_to(p(-10., -80.), false, 0.);
    let new = e.eval(id).path.clone();
    let first = BezPath::from_path_segments(new.segments().take(1));
    assert!(gap(&first, &old) < 1e-3);
    assert!(anchor(&e, id, 1).y < 240.);
}

#[test]
fn several_anchors_slide_together() {
    // The end of a bar gets shorter, with a point in its middle.
    let (mut e, id) = curve("M100 100H400V150V200H100Z");
    e.press_points(p(400., 100.), 1., false, false, false);
    e.finish();
    for y in [150., 200.] {
        e.press_points(p(400., y), 1., false, false, true);
        e.finish()
    }
    assert_eq!(e.anchors(), [1, 2, 3]);
    let before = e.doc().clone();
    e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
    e.toggle_sliding().unwrap();
    e.drag_to(p(-60., 25.), false, 0.);
    for (k, y) in [(1, 100.), (2, 150.), (3, 200.)] {
        near(anchor(&e, id, k) - p(340., y), Vec2::ZERO)
    }
    e.finish();
    e.undo();
    assert_eq!(e.doc(), &before);
    // Without a neighbor that stays there is nothing to slide along.
    e.select_all_anchors();
    e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
    assert_eq!(e.transforming().unwrap().sliding, None);
    assert!(e.toggle_sliding().is_err());
    e.drag_to(p(5., 5.), false, 0.);
    near(anchor(&e, id, 0) - p(105., 105.), Vec2::ZERO);
    e.cancel();
    // Handles are not on the outline.
    let (mut e, _) = curve(ARCH);
    e.select_handles(vec![Control(1, true)]);
    e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
    assert!(e.toggle_sliding().is_err());
}

#[test]
fn a_slide_leaves_other_anchors_alone_and_follows_symmetry() {
    let (mut e, id) = curve("M100 100H300V200H100Z");
    e.proportional = true;
    pick(&mut e, p(100., 100.));
    e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
    assert!(e.proportional_drag());
    e.toggle_sliding().unwrap();
    assert!(!e.proportional_drag() && e.influence(None).is_none());
    e.drag_to(p(40., 0.), false, 0.);
    near(anchor(&e, id, 0) - p(140., 100.), Vec2::ZERO);
    near(anchor(&e, id, 1) - p(300., 100.), Vec2::ZERO);
    e.cancel();
    e.proportional = false;
    // A trapezoid mirrors the slide on its other side.
    let (mut e, id) = curve("M150 100H250L300 200H100Z");
    e.mirror = true;
    pick(&mut e, p(150., 100.));
    e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
    e.toggle_sliding().unwrap();
    e.drag_to(p(-20., 40.), false, 0.);
    let (a, b) = (anchor(&e, id, 0), anchor(&e, id, 1));
    near(a - p(130., 140.), Vec2::ZERO);
    near(b - p(270., 140.), Vec2::ZERO);
}

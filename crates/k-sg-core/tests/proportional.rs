//! Neighbors follow a moved point along the outline.
use k_sg_core::*;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn editor(svg: &str) -> Editor {
    let path = Affine::scale(0.001) * BezPath::from_svg(svg).unwrap();
    let mut e = Editor::default();
    let r = Rect::new(0., 0., 1000., 1000.);
    e.insert(vec![Item::new(Kind::Path(path), r, INK)], Vec2::ZERO);
    e.proportional = true;
    e
}
fn anchors(e: &Editor) -> Vec<Point> {
    let handles = curve_handles(&e.eval(e.primary().unwrap()).path);
    let anchors = handles.iter().filter(|h| h.origin.is_none());
    anchors.map(|h| h.at).collect()
}
fn near(a: Point, b: Point) {
    assert!(a.distance(b) < 1e-6, "{a:?} vs {b:?}")
}
/// Points 100 apart on a line.
const LINE: &str = "M100 500 L200 500 L300 500 L400 500 L500 500 L600 500 L700 500";

fn drag(e: &mut Editor, from: Point, to: Point) {
    e.press_points(from, 1., false, false, false);
    e.drag_with_modifiers(from.lerp(to, 0.3), false, 0., true);
    e.drag_with_modifiers(to, false, 0., true);
}
fn heights(e: &Editor) -> Vec<f64> {
    let y = |v: Point| ((500. - v.y) * 1e6).round() / 1e6 + 0.;
    anchors(e).into_iter().map(y).collect()
}

#[test]
fn neighbors_follow_less_with_distance() {
    let mut e = editor(LINE);
    let before = e.doc().clone();
    drag(&mut e, p(400., 500.), p(400., 400.));
    // Automatically, half the movement reaches the direct neighbors.
    assert_eq!(heights(&e), [0., 0., 50., 100., 50., 0., 0.]);
    e.cancel();
    assert_eq!(e.doc(), &before);
    e.range = Some(400.);
    drag(&mut e, p(400., 500.), p(400., 400.));
    assert_eq!(
        heights(&e),
        [15.625, 50., 84.375, 100., 84.375, 50., 15.625]
    );
    // The range can change on the way, and going back restores everything.
    e.scale_range(0.5);
    e.drag_with_modifiers(p(400., 400.), false, 0., true);
    assert_eq!(heights(&e), [0., 0., 50., 100., 50., 0., 0.]);
    e.drag_with_modifiers(p(400., 500.), false, 0., true);
    assert_eq!(e.doc(), &before);
    e.drag_with_modifiers(p(400., 400.), false, 0., true);
    e.finish();
    assert_eq!(e.anchors(), [3]);
    e.undo();
    assert_eq!(e.doc(), &before);
    e.proportional = false;
    drag(&mut e, p(400., 500.), p(400., 400.));
    assert_eq!(heights(&e), [0., 0., 0., 100., 0., 0., 0.]);
}

#[test]
fn grabbing_and_arrow_keys_take_neighbors_along() {
    let mut e = editor(LINE);
    let before = e.doc().clone();
    let pick = |e: &mut Editor| {
        e.press_points(p(400., 500.), 1., false, false, false);
        e.finish();
    };
    let expected = [0., 0., 5., 10., 5., 0., 0.];
    pick(&mut e);
    e.nudge_points(Vec2::new(0., -10.), false);
    assert_eq!(heights(&e), expected);
    e.undo();
    assert_eq!(e.doc(), &before);
    pick(&mut e);
    for finish in [false, true] {
        e.begin_transform(Transform::Grab, p(0., 0.), 1.).unwrap();
        assert!(e.proportional_drag());
        e.drag_to(p(0., -10.), false, 0.);
        assert_eq!(heights(&e), expected);
        if finish {
            e.finish();
            e.undo()
        } else {
            e.cancel()
        }
        assert_eq!(e.doc(), &before);
    }
}

#[test]
fn closed_outlines_wrap_and_other_contours_stay() {
    // With and without a line back to the start.
    for end in ["Z", "L100 100 Z"] {
        let square = "M100 100 L300 100 L300 300 L100 300";
        let mut e = editor(&format!("{square} {end} M120 120 L180 120 L180 180 Z"));
        e.proportional_mode = ProportionalMode::Connected;
        drag(&mut e, p(100., 100.), p(80., 80.));
        let now = anchors(&e);
        near(now[0], p(80., 80.));
        near(now[1], p(290., 90.));
        near(now[2], p(300., 300.));
        near(now[3], p(90., 290.));
        near(now[4], p(120., 120.));
        let shown = e.influence(None).unwrap();
        assert_eq!(shown.anchors.len(), 2);
        assert!((shown.range - 400.).abs() < 1e-6);
        e.finish();
    }
}

#[test]
fn handles_move_with_their_anchors() {
    let mut e = editor("M100 500 C150 400 250 400 300 500 C350 600 450 600 500 500");
    drag(&mut e, p(100., 500.), p(100., 400.));
    let path = e.eval(e.primary().unwrap()).path.clone();
    let shift = anchors(&e)[1].y - 500.;
    assert!(shift < -10.);
    let PathEl::CurveTo(a, b, _) = path.elements()[1] else {
        panic!()
    };
    near(a, p(150., 300.));
    near(b, p(250., 400. + shift));
}

#[test]
fn a_symmetric_outline_stays_symmetric() {
    let mut e = editor("M400 100 L600 100 L700 300 L600 500 L400 500 L300 300 Z");
    e.mirror = true;
    let before = e.doc().clone();
    // Even when the range covers both sides.
    for range in [None, Some(600.), Some(5000.)] {
        e.range = range;
        drag(&mut e, p(600., 100.), p(640., 60.));
        let now = anchors(&e);
        near(now[1], p(640., 60.));
        for (a, b) in [(1, 0), (2, 5), (3, 4)] {
            near(p(1000. - now[a].x, now[a].y), now[b])
        }
        assert!(now[2].distance(p(700., 300.)) > 1.);
        e.finish();
        e.undo();
        assert_eq!(e.doc(), &before);
    }
}

#[test]
fn distance_mode_moves_nearby_points_across_opposite_sides_and_contours() {
    // A thin horizontal strip where the bottom edge sits 40 units below the top edge,
    // plus a second contour right next to the dragged vertex.
    let strip =
        "M100 100 L300 100 L500 100 L500 140 L300 140 L100 140 Z M310 160 L350 160 L350 200 Z";
    let mut e = editor(strip);
    assert_eq!(e.proportional_mode, ProportionalMode::Distance);
    e.range = Some(120.);
    let before = e.doc().clone();

    // Drag the top-middle point (300, 100) upward by 50.
    drag(&mut e, p(300., 100.), p(300., 50.));
    let now = anchors(&e);
    // Moved anchor itself moves by 50.
    near(now[1], p(300., 50.));
    // Opposite bottom-middle anchor (300, 140) is 40 away (< 120), so it follows strongly!
    assert!(
        now[4].y < 140. - 30.,
        "opposite side did not follow in Distance mode: {:?}",
        now[4]
    );
    // Nearby point on the second contour (310, 160) is ~60.8 away (< 120), so it follows too!
    assert!(
        now[6].y < 160. - 15.,
        "nearby contour did not follow in Distance mode: {:?}",
        now[6]
    );
    // Far anchors (100, 100) are 200 away (> 120), so they stay put.
    near(now[0], p(100., 100.));
    let inf = e.influence(None).unwrap();
    assert_eq!(inf.mode, ProportionalMode::Distance);
    assert_eq!(inf.centers.len(), 1);

    // Escape restores everything.
    e.cancel();
    assert_eq!(e.doc(), &before);

    // Switching to Connected mode leaves the opposite side and other contour untouched.
    e.proportional_mode = ProportionalMode::Connected;
    drag(&mut e, p(300., 100.), p(300., 50.));
    let conn = anchors(&e);
    near(conn[4], p(300., 140.));
    near(conn[6], p(310., 160.));
    e.finish();
    e.undo();
    assert_eq!(e.doc(), &before);
}

use k_sg_core::*;
use kurbo::Affine;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn near(a: Point, b: Point) {
    assert!(a.distance(b) < 1e-6, "{a:?} vs {b:?}")
}
fn shape(kind: Kind) -> (Editor, Id) {
    let mut e = Editor::default();
    e.insert(
        vec![Item::new(kind, Rect::new(0., 0., 200., 200.), INK)],
        Vec2::ZERO,
    );
    let id = e.primary().unwrap();
    (e, id)
}
fn path(data: &str) -> (Editor, Id) {
    shape(Kind::Path(
        Affine::scale(0.005) * BezPath::from_svg(data).unwrap(),
    ))
}
fn arms(path: &BezPath, origin: Point) -> Vec<Point> {
    curve_handles(path)
        .into_iter()
        .filter_map(|h| h.origin.filter(|o| o.distance(origin) < 1e-6).map(|_| h.at))
        .collect()
}
fn pull(e: &mut Editor, at: Point, v: Vec2) {
    assert!(matches!(
        e.press_curve(at, 3., false, true),
        Some(CurveTarget::Anchor(_))
    ));
    assert_eq!(e.tangent_drag().unwrap().0, TangentMode::Pull);
    e.drag_to(at + v, false, 0.);
}
#[test]
fn base_shape_pull_keeps_vertex_and_undo_restores_parameters() {
    for kind in [
        Kind::Rectangle { radius: 0. },
        Kind::Radial(Radial {
            roundness: 0.,
            ..Default::default()
        }),
        Kind::Radial(Radial::default()),
        Kind::Ellipse,
    ] {
        let (mut e, id) = shape(kind);
        let before = e.doc().clone();
        let anchor = e.eval(id).path.elements()[0].end_point().unwrap();
        let v = Vec2::new(16., -21.);
        pull(&mut e, anchor, Vec2::new(0.4, 0.));
        assert_eq!(e.doc(), &before);
        e.cancel();
        assert_eq!(e.doc(), &before);
        for cancel in [true, false] {
            pull(&mut e, anchor, v * 2.);
            e.drag_to(anchor + v, false, 0.);
            let data = &e.eval(id).path;
            assert!(matches!(e.item(id).kind, Kind::Path(_)));
            let controls = arms(data, anchor);
            assert_eq!(controls.len(), 2, "{data:?}");
            near(controls[0], anchor + v);
            near(controls[1], anchor - v);
            assert_eq!(data.elements().last(), Some(&PathEl::ClosePath));
            if cancel {
                e.cancel()
            } else {
                e.finish();
                e.undo()
            }
            assert_eq!(e.doc(), &before);
        }
    }
}
#[test]
fn alt_makes_a_corner_and_smooth_relinks_at_old_length() {
    let (mut e, id) = path("M0 90 L100 60 L180 140");
    let a = p(100., 60.);
    pull(&mut e, a, Vec2::new(30., 0.));
    e.finish();
    let before = e.doc().clone();
    for cancel in [true, false] {
        assert_eq!(
            e.press_curve(p(130., 60.), 2., false, true),
            Some(CurveTarget::Control(2, false))
        );
        e.drag_to(p(120., 90.), false, 0.);
        let controls = arms(&e.eval(id).path, a);
        near(controls[0], p(70., 60.));
        near(controls[1], p(120., 90.));
        if cancel {
            e.cancel();
            assert_eq!(e.doc(), &before)
        } else {
            e.finish()
        }
    }
    // The corner stays, so an ordinary drag also moves one side only.
    assert_eq!(e.item(id).anchor_kinds[&1], AnchorKind::Corner);
    e.press_curve(p(70., 60.), 2., false, false);
    assert_eq!(e.tangent_drag().unwrap().0, TangentMode::Independent);
    e.drag_to(p(80., 59.), false, 0.);
    near(arms(&e.eval(id).path, a)[1], p(120., 90.));
    e.cancel();
    let bent = e.doc().clone();
    e.press_curve(a, 2., false, false);
    e.finish();
    e.set_anchor_kind(AnchorKind::Smooth).unwrap();
    e.press_curve(arms(&e.eval(id).path, a)[0], 2., false, false);
    assert_eq!(e.tangent_drag().unwrap().0, TangentMode::Linked);
    e.cancel();
    e.undo();
    assert_eq!(e.doc(), &bent);
    // Without a chosen kind, the handles link again.
    e.undo();
    e.press_curve(p(70., 60.), 2., false, false);
    e.drag_to(p(80., 59.), true, 0.);
    e.finish();
    let controls = arms(&e.eval(id).path, a);
    near(controls[0], p(100. - 20_f64.hypot(1.), 60.));
    near(controls[1], p(130., 60.));
    e.undo();
    assert_eq!(e.doc(), &before);
}
#[test]
fn implicit_return_edges_are_local_and_open_endpoints_stay_single() {
    let (mut e, id) = path("M0 0 L100 0 L100 100 Z M120 0 L180 10");
    let v = Vec2::new(-10., 23.);
    let a = p(100., 100.);
    pull(&mut e, a, v);
    e.finish();
    let data = &e.eval(id).path;
    assert_eq!(data.elements()[4], PathEl::ClosePath);
    assert!(matches!(data.elements()[5], PathEl::MoveTo(_)));
    let controls = arms(data, a);
    near(controls[0], a - v);
    near(controls[1], a + v);
    for a in [p(120., 0.), p(180., 10.)] {
        pull(&mut e, a, v);
        e.finish();
        let handles = arms(&e.eval(id).path, a);
        assert_eq!(handles.len(), 1);
        near(handles[0], a + v);
    }
    let restored = Editor::new(Document::decode(&e.doc().encode().unwrap()).unwrap());
    assert_eq!(restored.eval(id).path, e.eval(id).path);
}
#[test]
fn quadratic_grips_are_independent_cubic_equivalents() {
    let (mut e, id) = path("M0 0 Q60 90 120 0");
    let original = e.doc().clone();
    let at = p(80., 60.);
    assert_eq!(
        e.press_curve(at, 2., false, true),
        Some(CurveTarget::Control(1, true))
    );
    e.drag_to(p(90., 60.), false, 0.);
    e.finish();
    let PathEl::CurveTo(a, b, end) = e.eval(id).path.elements()[1] else {
        panic!()
    };
    near(a, p(40., 60.));
    near(b, p(90., 60.));
    near(end, p(120., 0.));
    e.undo();
    assert_eq!(e.doc(), &original);
}
#[test]
fn neighboring_g2_cannot_overwrite_an_independent_control() {
    let (mut e, id) = path("M0 0 L50 0 C70 0 90 0 120 60 L180 70");
    e.press_curve(p(50., 0.), 2., false, false);
    e.finish();
    e.toggle_g2().unwrap();
    e.press_curve(p(90., 0.), 2., false, true);
    e.drag_to(p(80., 50.), false, 0.);
    e.finish();
    let PathEl::CurveTo(a, b, _) = e.eval(id).path.elements()[2] else {
        panic!()
    };
    near(a, p(70., 0.));
    near(b, p(80., 50.));
    assert!(e.item(id).g2_locks.contains(&1));
    assert_eq!(
        junctions(&e.eval(id).path)[0].continuity,
        Continuity::Tangent
    );
}

#[test]
fn alt_releases_only_the_edited_lock_and_cancel_restores_it() {
    let (mut e, id) = path("M0 30 C10 30 30 30 50 30 C70 30 80 30 100 30 C120 30 150 30 180 30");
    e.select_all_anchors();
    e.toggle_g2().unwrap();
    let locked = e.doc().clone();
    for cancel in [true, false] {
        e.press_curve(p(30., 30.), 2., false, true);
        e.drag_to(p(30., 50.), false, 0.);
        assert_eq!(e.item(id).g2_locks.iter().copied().collect::<Vec<_>>(), [2]);
        near(arms(&e.eval(id).path, p(50., 30.))[1], p(70., 30.));
        if cancel {
            e.cancel()
        } else {
            e.finish();
            e.undo()
        }
        assert_eq!(e.doc(), &locked);
    }
}

use k_sg_core::*;
use kurbo::Affine;
fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn artwork(data: &str) -> (Editor, Id) {
    let mut ed = Editor::default();
    let path = BezPath::from_svg(data).unwrap();
    let item = Item::new(
        Kind::Path(Affine::scale(0.005) * path),
        Rect::new(0., 0., 200., 200.),
        INK,
    );
    ed.insert(vec![item], Vec2::ZERO);
    let id = ed.primary().unwrap();
    (ed, id)
}
fn near(a: Point, b: Point) {
    assert!(a.distance(b) < 1e-6, "{a:?} != {b:?}")
}
fn select(e: &mut Editor, p: Point) {
    assert!(matches!(
        e.press_curve(p, 3., false, false),
        Some(CurveTarget::Anchor(_))
    ));
    e.finish();
}
fn grade(path: &str) -> Continuity {
    junctions(&BezPath::from_svg(path).unwrap())[0].continuity
}
#[test]
fn signed_curvature_not_just_handle_length() {
    assert_eq!(
        grade("M0 0 C15 30 40 0 50 0 C70 0 95 120 110 0"),
        Continuity::Smooth
    );
    assert_eq!(
        grade("M0 0 C15 30 40 0 50 0 C60 0 95 -30 110 0"),
        Continuity::Tangent
    );
    assert_eq!(
        grade("M0 0 C15 30 40 0 50 0 C40 0 95 30 110 0"),
        Continuity::Corner
    );
    assert_eq!(grade("M0 0 Q50 0 50 0 L100 0"), Continuity::Singular);
    assert_eq!(grade("M0 0 L50 0 C60 0 70 0 90 35"), Continuity::Smooth);
    assert_eq!(grade("M0 0 L50 0 Q80 0 90 35"), Continuity::Tangent);
    let path = BezPath::from_svg("M0 0 L20 0 L10 10 Z M100 0 L200 0").unwrap();
    let j = junctions(&path);
    assert_eq!(j.len(), 3);
    assert!(
        j.iter()
            .all(|j| j.continuity == Continuity::Corner && !j.lockable)
    );
}

#[test]
fn local_lock_survives_drag_nudge_save_and_release() {
    let (mut ed, id) = artwork("M0 0 C15 30 40 0 50 0 C70 0 95 -30 110 0 C125 30 150 40 180 20");
    let a = p(50., 0.);
    let before = ed.doc().clone();
    let original = ed.eval(id).path.clone();
    select(&mut ed, a);
    ed.toggle_g2().unwrap();
    assert!(ed.selection_locked());
    assert_eq!(ed.selected_junctions()[0].continuity, Continuity::Smooth);
    let locked = ed.doc().clone();
    let restored = Editor::new(Document::decode(&locked.encode().unwrap()).unwrap());
    assert!(restored.item(id).g2_locks.contains(&1));
    assert_eq!(restored.eval(id).path, ed.eval(id).path);
    for cancel in [true, false] {
        ed.press_curve(a, 3., false, false);
        ed.drag_to(p(63., 21.), false, 0.);
        ed.drag_to(p(70., 32.), false, 0.);
        let path = &ed.eval(id).path;
        let j = junctions(path);
        near(j[0].at, p(70., 32.));
        assert_eq!(j[0].continuity, Continuity::Smooth);
        for index in [0, 2, 3] {
            near(
                path.elements()[index].end_point().unwrap(),
                original.elements()[index].end_point().unwrap(),
            );
        }
        let PathEl::CurveTo(c, d, _) = path.elements()[3] else {
            panic!()
        };
        near(c, p(125., 30.));
        near(d, p(150., 40.));
        if cancel {
            ed.cancel();
            assert_eq!(*ed.doc(), locked)
        } else {
            ed.finish()
        }
    }
    ed.undo();
    assert_eq!(*ed.doc(), locked);
    ed.undo();
    assert_eq!(*ed.doc(), before);
    ed.redo();
    select(&mut ed, a);
    assert!(ed.nudge_points(Vec2::new(3., 10.), false));
    assert_eq!(ed.selected_junctions()[0].continuity, Continuity::Smooth);
    let locked_path = ed.eval(id).path.clone();
    ed.toggle_g2().unwrap();
    assert!(!ed.selection_locked());
    assert_eq!(locked_path, ed.eval(id).path);
    ed.nudge_points(Vec2::new(6., 12.), false);
    assert_eq!(ed.selected_junctions()[0].continuity, Continuity::Tangent);
}
#[test]
fn closure_and_multiple_locks() {
    let (mut ed, id) =
        artwork("M0 40 C0 10 20 0 50 0 C90 0 100 20 100 40 C100 80 70 90 50 90 C20 90 0 70 0 40 Z");
    assert_eq!(junctions(&ed.eval(id).path).len(), 4);
    ed.select_all_anchors();
    ed.toggle_g2().unwrap();
    assert_eq!(ed.item(id).g2_locks.len(), 4);
    ed.clear_anchors();
    select(&mut ed, p(0., 40.));
    ed.nudge_points(Vec2::new(9., -7.), false);
    let js = junctions(&ed.eval(id).path);
    assert!(
        js.iter().all(|j| j.continuity == Continuity::Smooth),
        "{js:?}"
    );
    near(js.iter().find(|j| j.index == 0).unwrap().at, p(9., 33.));
}

#[test]
fn line_to_quadratic_lock_and_split() {
    let (mut ed, id) = artwork("M0 10 L60 10 Q90 40 120 60");
    select(&mut ed, p(60., 10.));
    ed.toggle_g2().unwrap();
    assert_eq!(ed.selected_junctions()[0].continuity, Continuity::Smooth);
    ed.press_curve(p(30., 10.), 2., true, false);
    assert_eq!(
        ed.item(id).g2_locks.iter().copied().collect::<Vec<_>>(),
        [2]
    );
    ed.undo();
    assert!(ed.item(id).g2_locks.contains(&1));
}
#[test]
fn conflicting_locks_preserve_input_and_independent_solution() {
    let (mut e, id) = artwork("M0 0 L30 0 C40 0 60 60 70 60 L100 60 Q120 90 140 80");
    let original = e.eval(id).path.clone();
    e.select_all_anchors();
    e.toggle_g2().unwrap();
    assert_eq!(e.item(id).g2_locks.len(), 3);
    let fitted = &e.eval(id).path;
    let j = junctions(fitted);
    assert_eq!(j[0].continuity, Continuity::Tangent);
    assert_eq!(j[1].continuity, Continuity::Tangent);
    assert_eq!(j[2].continuity, Continuity::Smooth);
    let PathEl::CurveTo(a, b, _) = original.elements()[2] else {
        panic!()
    };
    let PathEl::CurveTo(c, d, _) = fitted.elements()[2] else {
        panic!()
    };
    near(a, c);
    near(b, d);
}

#[test]
fn adjacent_rounds_keep_the_first_grip_editable() {
    let (mut e, _) = artwork("M0 0 L100 0 L100 100 L0 100");
    for (point, radius) in [
        (p(100., 0.), 50.),
        (p(100., 100.), 25.),
        (p(100., 50.), 18.),
    ] {
        select(&mut e, point);
        let g = e.round_grip().unwrap();
        let down = g.position(1.);
        assert!(e.press_round(down, 1.));
        e.drag_to(down + g.axis * (radius - g.radius), false, 0.);
        e.finish();
        assert!((e.round_grip().unwrap().radius - radius).abs() < 1e-6);
    }
}

#[test]
fn round_grip_reusable_and_cancelable() {
    let (mut e, id) = artwork("M0 0 L100 0 L100 100");
    select(&mut e, p(100., 100.));
    assert!(e.round_grip().is_none());
    select(&mut e, p(100., 0.));
    let sharp = e.doc().clone();
    let z = 2.;
    for (radius, abort) in [(20., true), (20., false), (36., false), (0., false)] {
        let grip = e.round_grip().expect("missing radius control");
        let down = grip.position(z);
        assert!(e.press_round(down, z));
        e.drag_to(down + grip.axis * 12., false, 0.);
        e.drag_to(down + grip.axis * (radius - grip.radius), false, 0.);
        assert!((e.round_grip().unwrap().radius - radius).abs() < 1e-7);
        if abort {
            e.cancel();
            assert_eq!(*e.doc(), sharp);
            continue;
        }
        e.finish();
        let after = e.round_grip().unwrap_or_else(|| {
            panic!(
                "lost control at {radius}, {:?} {:?}",
                e.anchors(),
                e.eval(id).path
            )
        });
        assert!((after.radius - radius).abs() < 1e-7);
        near(
            e.eval(id).path.elements()[1].end_point().unwrap(),
            p(100. - radius, 0.),
        );
    }
    assert_eq!(e.eval(id).path.elements().len(), 3);
    e.undo();
    assert_eq!(e.eval(id).path.elements().len(), 4);
    e.undo();
    e.undo();
    assert_eq!(*e.doc(), sharp);
}

use k_sg_core::*;
use kurbo::Shape;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn polygon(e: &mut Editor, points: &[(f64, f64)]) -> Id {
    let mut pen = Pen::default();
    for &pt in points {
        pen.push(pt.into());
        pen.release()
    }
    e.add_path(&pen, false).unwrap()
}
fn square(e: &mut Editor, x: f64) -> Id {
    e.create(p(x, 0.), Kind::Rectangle { radius: 0. }, BLUE);
    e.drag_to(p(x + 100., 100.), false, 0.);
    e.finish();
    e.primary().unwrap()
}
fn close(a: Point, b: Point) {
    assert!(a.distance(b) < 1e-6, "{a:?} {b:?}")
}
fn at(e: &Editor, id: Id, k: usize) -> Point {
    e.eval(id).path.elements()[k].end_point().unwrap()
}

#[test]
fn multi_anchor_shift_toggle_marquee_and_cancel() {
    let mut e = Editor::default();
    let id = polygon(&mut e, &[(0., 0.), (50., 60.), (100., 50.), (150., 0.)]);
    let before = e.doc().clone();
    e.press_points(p(50., 60.), 1., false, false, false);
    e.finish();
    e.press_points(p(100., 50.), 1., false, false, true);
    e.finish();
    assert_eq!(e.anchors(), [1, 2]);
    e.press_points(p(100., 50.), 1., false, false, false);
    e.drag_to(p(138., 60.), true, 0.);
    close(at(&e, id, 1), p(88., 60.));
    close(at(&e, id, 2), p(138., 50.));
    close(at(&e, id, 3), p(150., 0.));
    e.cancel();
    assert_eq!(*e.doc(), before);
    e.press_points(p(100., 50.), 1., false, false, true);
    e.finish();
    assert_eq!(e.anchors(), [1]);
    e.press_points(p(40., 20.), 1., false, false, false);
    e.drag_to(p(120., 80.), false, 0.);
    assert!(e.marquee().is_some());
    e.finish();
    assert_eq!(e.anchors(), [1, 2]);
    assert!(e.delete_points());
    assert_eq!(e.eval(id).path.elements().len(), 2);
    e.undo();
    assert_eq!(*e.doc(), before);
    e.select_all_anchors();
    assert!(!e.delete_points());
    assert_eq!(*e.doc(), before);
}

#[test]
fn guide_alignment_is_zoom_relative_and_bypassable() {
    let mut e = Editor::default();
    e.smart = true;
    let id = polygon(&mut e, &[(0., 0.), (50., 60.), (100., 50.), (150., 0.)]);
    e.press_points(p(50., 60.), 2., false, false, false);
    e.drag_to(p(70., 52.), false, 0.);
    close(at(&e, id, 1), p(70., 50.));
    assert!(
        e.guides()
            .iter()
            .any(|g| g.axis == 1 && (g.at - 50.).abs() < 1e-6)
    );
    e.drag_with_modifiers(p(70., 52.), false, 0., true);
    close(at(&e, id, 1), p(70., 52.));
    assert!(e.guides().is_empty());
    e.drag_to(p(70., 54.), false, 0.);
    close(at(&e, id, 1), p(70., 54.));
    e.drag_to(p(98., 57.), true, 0.);
    close(at(&e, id, 1), p(100., 60.));
    e.finish();
    assert!(e.guides().is_empty());
}

#[test]
fn object_edges_exclude_hidden_shapes() {
    let mut e = Editor::default();
    e.smart = true;
    let a = square(&mut e, 0.);
    let b = square(&mut e, 200.);
    e.press(p(250., 50.), 1., false);
    e.drag_to(p(154., 63.), false, 0.);
    close(e.eval(b).rect.origin(), p(100., 13.));
    e.cancel();
    e.toggle_visible(a);
    e.press(p(250., 50.), 1., false);
    e.drag_to(p(154., 63.), false, 0.);
    close(e.eval(b).rect.origin(), p(104., 13.));
}

#[test]
fn join_reverses_curves_and_preserves_undo() {
    let mut e = Editor::default();
    let a = polygon(&mut e, &[(0., 0.), (100., 0.)]);
    let mut pen = Pen::default();
    pen.push(p(200., 100.));
    pen.drag(p(220., 110.), 1., false);
    pen.release();
    pen.push(p(100., 0.));
    pen.release();
    let b = e.add_path(&pen, false).unwrap();
    let old = e.doc().clone();
    e.select(Some(a), false);
    e.select(Some(b), true);
    e.join_paths().unwrap();
    assert_eq!(e.doc().items().count(), 1);
    let el = e.eval(a).path.elements();
    assert_eq!(el.len(), 3);
    let PathEl::CurveTo(_, ctrl, end) = el[2] else {
        panic!()
    };
    close(end, p(200., 100.));
    close(ctrl, p(220., 110.));
    e.join_paths().unwrap();
    assert_eq!(e.eval(a).path.elements().last(), Some(&PathEl::ClosePath));
    e.undo();
    e.undo();
    assert_eq!(*e.doc(), old)
}

#[test]
fn curvature_handles_lines_inflections_and_cusps() {
    let path = BezPath::from_svg("M0 0 L5 5").unwrap();
    assert!(curvature_comb(&path, 1., 1.).0.is_empty());
    let path = BezPath::from_svg("M0 0 C0 0 60 80 100 0 Q120 -80 150 0").unwrap();
    for z in [0.01, 1., 256.] {
        let (teeth, outline) = curvature_comb(&path, z, 1.);
        assert!(!teeth.is_empty() && !outline.is_empty());
        assert!(teeth.is_finite() && outline.is_finite());
        assert!(teeth.elements().len() <= 8192);
    }
}

#[test]
fn pathfinder_channels_are_independent_live_and_reversible() {
    let mut e = Editor::default();
    let a = square(&mut e, 0.);
    let b = square(&mut e, 50.);
    e.select(Some(a), true);
    e.command(Command::Stroke(Some(INK)));
    e.command(Command::Set(Field::Width, 12.));
    let originals = e.doc().clone();
    for (op, expected) in [
        (Operation::Union, 15000.),
        (Operation::Subtract, 5000.),
        (Operation::Intersect, 5000.),
        (Operation::Xor, 10000.),
    ] {
        e.pathfinder(Channel::Fill, Some(op)).unwrap();
        let area = e.eval(a).fill_area.as_ref().unwrap().area().abs();
        assert!((area - expected).abs() < 0.02, "{op:?} {area}");
        assert!(e.eval(b).fill_area.as_ref().unwrap().is_empty());
        assert!(e.eval(b).stroke_area.is_none());
    }
    e.pathfinder(Channel::Stroke, Some(Operation::Intersect))
        .unwrap();
    let stroke = e.eval(a).stroke_area.as_ref().unwrap();
    assert!(stroke.winding(p(75., 0.)) != 0 && stroke.winding(p(20., 0.)) == 0);
    assert_eq!(e.effects().len(), 2);
    assert!(matches!(e.item(b).kind, Kind::Rectangle { .. }));
    let stored = e.doc().encode().unwrap();
    let restored = Editor::new(Document::decode(&stored).unwrap());
    assert_eq!(restored.eval(a).fill_area, e.eval(a).fill_area);
    assert_eq!(restored.eval(a).stroke_area, e.eval(a).stroke_area);
    assert!(import_svg(&e.svg(None).unwrap()).is_ok());
    e.select(Some(b), false);
    e.press(p(75., 50.), 1., false);
    e.drag_to(p(100., 50.), false, 0.);
    assert_eq!(e.primary(), Some(b));
    assert!((e.eval(b).rect.x0 - 75.).abs() < 1e-8);
    e.cancel();
    e.begin_scrub(Field::X, 50.);
    e.drag_to(p(25., 0.), false, 0.);
    assert!(e.eval(a).fill_area.as_ref().unwrap().winding(p(65., 30.)) != 0);
    e.cancel();
    assert_eq!(e.doc().encode().unwrap(), stored);
    e.pathfinder(Channel::Fill, None).unwrap();
    assert!(e.eval(a).fill_area.is_none() && e.eval(a).stroke_area.is_some());
    e.pathfinder(Channel::Stroke, None).unwrap();
    assert_eq!(*e.doc(), originals);
    e.undo();
    e.undo();
    assert_eq!(e.doc().encode().unwrap(), stored);
    e.command(Command::Delete);
    assert!(e.effects().is_empty());
    e.undo();
    assert_eq!(e.effects().len(), 2);
    e.select(Some(a), true);
    e.command(Command::Duplicate);
    assert_eq!(e.effects().len(), 4);
    assert!(e.doc().validate().is_ok());
}

#[test]
fn stroke_style_and_opacity_roundtrip() {
    let mut e = Editor::default();
    let a = polygon(&mut e, &[(0., 0.), (50., 0.), (50., 50.)]);
    e.command(Command::Set(Field::Width, 12.));
    e.command(Command::LineCap(Cap::Round));
    e.command(Command::LineJoin(Join::Bevel));
    e.command(Command::Set(Field::Opacity(Channel::Stroke), 0.42));
    assert!(e.eval(a).stroke_area.as_ref().unwrap().winding(p(-4., 0.)) != 0);
    let svg = e.svg(None).unwrap();
    let d = import_svg(&svg).unwrap();
    assert_eq!(d.items().last().unwrap().appearance, e.item(a).appearance);
    assert!(e.pathfinder(Channel::Fill, Some(Operation::Union)).is_err());
}

#[test]
fn join_selected_ends_overrides_nearest_pair() {
    let mut e = Editor::default();
    let a = polygon(&mut e, &[(0., 0.), (100., 0.)]);
    polygon(&mut e, &[(110., 0.), (180., 100.)]);
    e.select(Some(a), false);
    e.press_points(p(0., 0.), 1., false, false, false);
    e.finish();
    e.press_points(p(180., 100.), 1., false, false, true);
    assert!(e.join_target().is_some());
    e.join_paths().unwrap();
    for (k, pt) in [(100., 0.), (0., 0.), (180., 100.), (110., 0.)]
        .into_iter()
        .enumerate()
    {
        close(at(&e, a, k), pt.into());
    }
    e.select_all_anchors();
    assert!(e.nudge_points(Vec2::new(10., 1.), false));
    close(at(&e, a, 0), p(110., 1.));
    e.undo();
    close(at(&e, a, 0), p(100., 0.));
}

#[test]
fn rectangle_has_four_editable_corners_and_resizes_to_neighbor() {
    let mut e = Editor::default();
    square(&mut e, 0.);
    let b = square(&mut e, 200.);
    e.select_all_anchors();
    assert_eq!(e.anchors().len(), 4);
    e.smart = true;
    e.press(p(200., 0.), 1., false);
    e.drag_to(p(104., -50.), false, 0.);
    assert!((e.eval(b).rect.x0 - 100.).abs() < 1e-8);
    e.cancel();
}

#[test]
fn stroke_only_unions_do_not_fill_the_center() {
    let mut e = Editor::default();
    let a = square(&mut e, 0.);
    square(&mut e, 50.);
    e.select(Some(a), true);
    e.command(Command::Fill(None));
    e.command(Command::Stroke(Some(ORANGE)));
    e.command(Command::Set(Field::Width, 10.));
    e.pathfinder(Channel::Stroke, Some(Operation::Union))
        .unwrap();
    assert!(e.eval(a).fill_area.is_none());
    let area = e.eval(a).stroke_area.as_ref().unwrap();
    assert_eq!(area.winding(p(25., 50.)), 0);
    assert_ne!(area.winding(p(50., 50.)), 0);
    assert_eq!(e.hit(p(25., 50.), 1.), None);
    assert_eq!(e.hit(p(150., 50.), 1.), Some(a));
    assert!(import_svg(&e.svg(None).unwrap()).is_ok())
}

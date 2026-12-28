use k_sg_core::*;
use kurbo::ParamCurve;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn near(a: Point, b: Point) {
    assert!(a.distance(b) < 1e-6, "{a:?} != {b:?}")
}
fn draft() -> Pen {
    let mut pen = Pen::default();
    pen.push(p(40., 70.));
    pen.drag(p(70., 20.), 1., false);
    pen.release();
    pen.push(p(140., 70.));
    pen.drag(p(160., 110.), 1., false);
    pen.release();
    pen.push(p(240., 120.));
    pen.release();
    pen
}
#[test]
fn pen_preview_undo_close_and_round_trip() {
    let mut pen = draft();
    let mut e = Editor::default();
    assert!(e.doc().items().next().is_none());
    let path = pen.path(false, None);
    assert!(pen.undo());
    assert_eq!(pen.nodes().len(), 2);
    assert!(pen.redo());
    assert_eq!(pen.path(false, None), path);
    assert!(pen.closes(p(42., 72.), 2.));
    let id = e.add_path(&pen, true).unwrap();
    assert!(matches!(
        e.eval(id).path.elements().last(),
        Some(PathEl::ClosePath)
    ));
    assert_eq!(e.item(id).stroke, None);
    assert_eq!(
        Document::decode(&e.doc().encode().unwrap()).unwrap(),
        *e.doc()
    );
    let svg = e.svg(None).unwrap();
    assert!(svg.contains('C') && svg.contains('Z'));
    e.undo();
    assert!(e.doc().items().next().is_none());
    e.redo();
    assert_eq!(e.primary(), Some(id));
}
#[test]
fn anchor_and_tangents_use_one_transaction() {
    let mut e = Editor::default();
    let id = e.add_path(&draft(), false).unwrap();
    let before = e.doc().clone();
    let start = p(142., 70.);
    assert_eq!(
        e.press_curve(start, 1., false, false),
        Some(CurveTarget::Anchor(1))
    );
    for i in 0..31 {
        e.drag_to(start + Vec2::new(i as f64, 10.), false, 0.)
    }
    e.finish();
    let PathEl::CurveTo(_, b, end) = e.eval(id).path.elements()[1] else {
        panic!()
    };
    near(end, p(170., 80.));
    near(b, p(150., 40.));
    let PathEl::CurveTo(a, _, _) = e.eval(id).path.elements()[2] else {
        panic!()
    };
    near(a, p(190., 120.));
    e.undo();
    assert_eq!(*e.doc(), before);
    e.press_curve(p(160., 110.), 1., false, false);
    e.drag_to(p(180., 70.), false, 0.);
    e.finish();
    let PathEl::CurveTo(_, b, _) = e.eval(id).path.elements()[1] else {
        panic!()
    };
    near(b, p(140. - 20_f64.hypot(40.), 70.));
    e.undo();
    e.press_curve(p(160., 110.), 1., false, true);
    e.drag_to(p(180., 70.), false, 0.);
    e.finish();
    let PathEl::CurveTo(_, b, _) = e.eval(id).path.elements()[1] else {
        panic!()
    };
    near(b, p(120., 30.))
}
#[test]
fn segment_drag_split_and_cancel() {
    let mut e = Editor::default();
    let id = e.add_path(&draft(), false).unwrap();
    let old = e.eval(id).path.get_seg(1).unwrap();
    let mid = old.eval(0.5);
    let before = e.doc().clone();
    assert!(matches!(
        e.press_curve(mid, 1., false, false),
        Some(CurveTarget::Segment(1, _))
    ));
    let dst = mid + Vec2::new(10., -25.);
    e.drag_to(dst, false, 0.);
    near(e.eval(id).path.get_seg(1).unwrap().eval(0.5), dst);
    e.cancel();
    assert_eq!(*e.doc(), before);
    assert_eq!(
        e.press_curve(mid, 1., true, false),
        Some(CurveTarget::Anchor(1))
    );
    for j in 0..=20 {
        let t = j as f64 / 20.;
        let seg = e
            .eval(id)
            .path
            .get_seg(if t <= 0.5 { 1 } else { 2 })
            .unwrap();
        near(
            seg.eval(if t <= 0.5 { 2. * t } else { 2. * t - 1. }),
            old.eval(t),
        )
    }
    assert!(e.delete_anchor(1));
    e.undo();
    e.undo();
    assert_eq!(*e.doc(), before)
}
#[test]
fn lines_and_frame_local_curve_edits() {
    let mut e = Editor::default();
    e.create(p(20., 50.), Kind::Frame { clip: true }, 0xffffff);
    e.drag_to(p(400., 250.), false, 0.);
    e.finish();
    let frame = e.primary().unwrap();
    let mut pen = Pen::default();
    pen.push(p(40., 80.));
    pen.push(p(200., 80.));
    let id = e.add_path(&pen, false).unwrap();
    assert_eq!(e.item(id).parent, Some(frame));
    near(e.item(id).rect.origin(), p(20., 30.));
    assert_eq!(e.item(id).fill, None);
    e.press_curve(p(120., 80.), 1., false, true); // Alt bends the line.
    e.drag_to(p(120., 110.), false, 0.);
    e.finish();
    near(e.eval(id).path.get_seg(1).unwrap().eval(0.5), p(120., 110.));
    let svg = e.svg(Some(frame)).unwrap();
    assert!(svg.contains("stroke=\"#1b1c21\"") && svg.contains('C'));
}
#[test]
fn generated_shapes_only_convert_on_change() {
    let mut e = Editor::new(Document::sample());
    e.select(Some(3), false);
    let at = e.eval(3).path.elements()[0].end_point().unwrap();
    e.press_curve(at, 4., false, false);
    e.finish();
    assert!(!e.dirty());
    e.press_curve(at, 4., false, false);
    e.drag_to(at + Vec2::new(8., 4.), false, 0.);
    e.finish();
    assert!(matches!(e.item(3).kind, Kind::Path(_)));
    e.undo();
    assert!(matches!(e.item(3).kind, Kind::Radial(_)))
}
#[test]
fn visibility_is_inherited_saved_and_undoable() {
    let mut e = Editor::new(Document::sample());
    e.select(Some(3), false);
    e.toggle_visible(3);
    assert_eq!(e.hit(p(420., 164.), 1.), Some(1));
    assert!(e.selected().is_empty());
    assert_eq!(e.svg(Some(1)).unwrap().matches("<path").count(), 12);
    let restored = Editor::new(Document::decode(&e.doc().encode().unwrap()).unwrap());
    assert!(restored.hidden(3));
    e.undo();
    assert_eq!(e.hit(p(420., 164.), 1.), Some(3));
    e.toggle_visible(1);
    assert!(e.hidden(3));
    assert_eq!(e.hit(p(420., 164.), 1.), None);
    e.undo();
    assert!(!e.hidden(3))
}

#[test]
fn straight_edge_stays_open_but_two_point_lens_can_close() {
    let mut e = Editor::default();
    let mut pen = Pen::default();
    pen.push(p(20., 10.));
    pen.push(p(60., 10.));
    assert!(!pen.can_close());
    assert!(e.add_path(&pen, true).is_none());
    assert!(!e.dirty());
    assert!(e.add_path(&pen, false).is_some());
    pen.drag(p(60., 35.), 1., false);
    assert!(pen.can_close());
    let id = e.add_path(&pen, true).unwrap();
    assert!(e.eval(id).rect.height() > 1.);
}

#[test]
fn export_fallback_uses_only_visible_frames() {
    let mut e = Editor::new(Document::sample());
    e.select(Some(1), false);
    e.command(Command::Duplicate);
    let second = e.primary().unwrap();
    e.select(None, false);
    assert_eq!(e.frame_for_export(), None);
    e.toggle_visible(1);
    assert_eq!(e.frame_for_export(), Some(second));
    e.toggle_visible(second);
    assert_eq!(e.frame_for_export(), None);
}

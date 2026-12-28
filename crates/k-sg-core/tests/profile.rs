use k_sg_core::*;
use kurbo::Shape;

fn bar_editor() -> (Editor, Id) {
    let json = r#"{
        "version": 1,
        "next": 2,
        "items": [{
            "id": 1,
            "name": "Bar",
            "parent": null,
            "group": null,
            "rect": { "x0": 100.0, "y0": 100.0, "x1": 300.0, "y1": 140.0 },
            "kind": { "Rectangle": { "radius": 0.0 } },
            "fill": 3488066,
            "stroke": null,
            "width": 2.0
        }]
    }"#;
    let doc = Document::decode(json).unwrap();
    let mut ed = Editor::new(doc);
    ed.select(Some(1), false);
    (ed, 1)
}

#[test]
fn click_and_drag_select_width_region_and_undo() {
    let (mut ed, id) = bar_editor();
    let rev0 = ed.revision();
    // Click inside the bar -> selects full branch width region.
    assert!(ed.press_width(Point::new(200., 120.), 10., false));
    assert!(ed.width_preview().is_some());
    ed.finish();
    assert_eq!(ed.item(id).widths().len(), 1);
    assert_eq!(ed.selected_width_region(), Some((id, 0)));
    assert_eq!(ed.revision(), rev0 + 1);

    // One undo removes the added width region.
    ed.undo();
    assert_eq!(ed.item(id).widths().len(), 0);

    // Drag across a sub-region -> selects that segment.
    assert!(ed.press_width(Point::new(150., 120.), 10., false));
    ed.drag_to(Point::new(250., 120.), false, 0.);
    assert!(ed.width_preview().is_some());
    ed.finish();
    assert_eq!(ed.item(id).widths().len(), 1);
    let reg = &ed.item(id).widths()[0];
    assert!(!reg.open_ends[0] && !reg.open_ends[1]);
}

#[test]
fn drag_width_handle_symmetric_and_asymmetric_escape_and_undo() {
    let (mut ed, id) = bar_editor();
    assert!(ed.press_width(Point::new(200., 120.), 10., false));
    ed.finish();

    let overlays = ed.width_overlays();
    assert_eq!(overlays.len(), 1);
    let mid_left = overlays[0]
        .handles
        .iter()
        .find(|h| h.stop == 1 && h.part == WidthPart::Left)
        .copied()
        .unwrap();

    // Drag symmetrically outward, then Escape -> restores original state.
    let before_doc = ed.doc().clone();
    let target = mid_left.center + mid_left.normal * (mid_left.half * 2.0);
    assert!(ed.press_width(mid_left.at, 10., false));
    ed.drag_to(target, false, 0.);
    let stop_mid = ed.item(id).widths()[0].stops[1];
    assert!((stop_mid.left - 2.0).abs() < 0.05 && (stop_mid.right - 2.0).abs() < 0.05);
    ed.cancel();
    assert_eq!(ed.doc(), &before_doc);

    // Drag symmetrically and commit -> 1 undo restores.
    assert!(ed.press_width(mid_left.at, 10., false));
    ed.drag_to(target, false, 0.);
    ed.finish();
    assert!(ed.eval(id).is_deformed());
    let wide_h = ed.eval(id).outline().bounding_box().height();
    assert!(wide_h > 70., "wide_h={wide_h}");
    ed.undo();
    assert_eq!(ed.doc(), &before_doc);

    // Alt + drag -> only the dragged side moves.
    assert!(ed.press_width(mid_left.at, 10., true));
    ed.drag_to(target, false, 0.);
    ed.finish();
    let stop = ed.item(id).widths()[0].stops[1];
    assert!((stop.left - 2.0).abs() < 0.05, "left={}", stop.left);
    assert!((stop.right - 1.0).abs() < 0.05, "right={}", stop.right);
}

#[test]
fn add_slide_remove_stop_serialize_and_expand() {
    let (mut ed, id) = bar_editor();
    assert!(ed.press_width(Point::new(200., 120.), 10., false));
    ed.finish();

    // Add stop via button helper.
    ed.add_width_stop().unwrap();
    assert_eq!(ed.item(id).widths()[0].stops.len(), 4);

    // Set width via Field command.
    ed.command(Command::Set(Field::WidthLeft, 1.8));
    ed.command(Command::Set(Field::WidthRight, 0.5));
    let s = ed.selected_width_stop().unwrap();
    let stop = ed.item(id).widths()[0].stops[s];
    assert!((stop.left - 1.8).abs() < 1e-6);
    assert!((stop.right - 0.5).abs() < 1e-6);

    // Roundtrip through .ksg JSON.
    let encoded = ed.doc().encode().unwrap();
    let decoded = Document::decode(&encoded).unwrap();
    assert_eq!(decoded, *ed.doc());

    // Expand bakes the width profile into a plain path and clears `widths`.
    ed.edit_effects(EffectEdit::Expand).unwrap();
    assert!(ed.item(id).widths().is_empty());
    assert!(matches!(ed.item(id).kind, Kind::Path(_)));
}

#[test]
fn width_spine_follows_vertex_move_and_rotation() {
    let (mut ed, id) = bar_editor();
    // Create a width region and bulge its middle to 200%.
    assert!(ed.press_width(Point::new(200., 120.), 10., false));
    ed.finish();
    ed.command(Command::Set(Field::WidthLeft, 2.0));
    ed.command(Command::Set(Field::WidthRight, 2.0));
    assert!(!ed.item(id).widths()[0].binds.is_empty());

    let before_mid = ed.width_overlays()[0]
        .handles
        .iter()
        .find(|h| h.stop == 1 && h.part == WidthPart::Center)
        .unwrap()
        .at;

    // Move the top-right vertex upward by 80 units -> spine should follow upward.
    ed.press_points(Point::new(300., 100.), 1., false, false, false);
    ed.drag_to(Point::new(300., 20.), false, 0.);
    ed.finish();
    let after_move_mid = ed.width_overlays()[0]
        .handles
        .iter()
        .find(|h| h.stop == 1 && h.part == WidthPart::Center)
        .unwrap()
        .at;
    assert!(
        after_move_mid.y < before_mid.y - 10.,
        "spine did not follow vertex move: before={before_mid:?} after={after_move_mid:?}"
    );

    // Select all vertices and rotate them 90 degrees -> spine should rotate along.
    ed.select_all_anchors();
    let before_rot = ed.doc().clone();
    ed.begin_transform(Transform::Rotate, Point::new(300., 120.), 1.)
        .unwrap();
    ed.drag_to(Point::new(200., 220.), false, 0.);
    ed.finish();
    let rotated = &ed.width_overlays()[0];
    let first = rotated
        .handles
        .iter()
        .find(|h| h.stop == 0 && h.part == WidthPart::Center)
        .unwrap()
        .at;
    let last = rotated
        .handles
        .iter()
        .find(|h| h.stop == 2 && h.part == WidthPart::Center)
        .unwrap()
        .at;
    assert!(
        (last.y - first.y).abs() > 80.,
        "spine did not follow vertex rotation: first={first:?} last={last:?}"
    );
    // One undo restores before rotation.
    ed.undo();
    assert_eq!(ed.doc(), &before_rot);
}

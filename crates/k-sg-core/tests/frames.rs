use k_sg_core::*;

#[test]
fn batch_export_isolated_and_unique() {
    let mut e = Editor::new(Document::sample());
    let d = tempfile::tempdir().unwrap();
    e.select(Some(1), false);
    e.command(Command::Duplicate);
    let dup = e.primary().unwrap();
    e.command(Command::Fill(None));
    e.command(Command::Rename("../unsafe:name".into()));
    let first = e.export_frames(d.path()).unwrap();
    let second = e.export_frames(d.path()).unwrap();
    assert_ne!(first, second);
    for dir in [first, second] {
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        let svg = std::fs::read_to_string(dir.join(format!("frame-02-{dup}.svg"))).unwrap();
        assert_eq!(svg, e.svg(Some(dup)).unwrap());
        assert_eq!(
            svg.matches("<path").count() + 1,
            e.svg(Some(1)).unwrap().matches("<path").count()
        )
    }
    e.select(None, false);
    assert_eq!(e.frame_for_export(), None);
}

#[test]
fn corner_and_power_handles_use_screen_tolerance() {
    let mut e = Editor::default();
    for k in [Kind::Rectangle { radius: 0. }, Kind::Superellipse(4.)] {
        e.create(Point::new(0., 0.), k, BLUE);
        e.drag_to(Point::new(200., 200.), false, 0.);
        e.finish();
        let before = e.doc().clone();
        for z in [0.5, 2., 64.] {
            let (h, p) = e.handles(z)[0];
            let near = p + Vec2::new(5. / z, 0.);
            assert_eq!(e.handle_at(near, z), Some(h));
            e.press(near, z, false);
            e.drag_to(near + Vec2::new(12., 10.), false, 0.);
            assert_ne!(&before, e.doc());
            e.cancel();
            assert_eq!(&before, e.doc())
        }
    }
}

#[test]
fn clipping_and_grid() {
    let mut e = Editor::default();
    e.create(Point::ZERO, Kind::Frame { clip: true }, 0xffffff);
    e.drag_to(Point::new(100., 100.), false, 0.);
    e.finish();
    let f = e.primary().unwrap();
    e.snap = true;
    e.create(Point::new(48., 48.), Kind::Rectangle { radius: 0. }, INK);
    e.drag_to(Point::new(141., 141.), false, 16.);
    e.finish();
    let k = e.primary().unwrap();
    assert_eq!(e.eval(k).rect.x1, 144.);
    assert_eq!(e.hit(Point::new(105., 95.), 1.), None);
    e.select(Some(f), false);
    e.command(Command::Clip);
    assert_eq!(e.hit(Point::new(105., 95.), 1.), Some(k));
}

/// A name lies above the frame, where a press on the canvas would find nothing.
#[test]
fn a_frame_moves_and_copies_by_its_name() {
    let mut e = Editor::new(Document::sample());
    let frame = e.doc().items().find(|i| i.kind.frame()).unwrap().id;
    let child = e.children(frame)[0];
    let (home, inside) = (e.eval(frame).rect, e.eval(child).rect);
    let name = home.origin() + Vec2::new(20., -14.);
    let step = Vec2::new(300., 120.);
    e.select(Some(child), false);
    let before = e.doc().clone();
    assert_eq!(e.hit(name, 1.), None);

    // A click only selects.
    e.press_frame(frame, name, 1.);
    assert!(e.moving());
    e.finish();
    assert_eq!(e.selected(), [frame]);
    assert_eq!(e.doc(), &before);
    assert!(!e.can_undo());

    // Escape brings the previous selection back as well.
    e.select(Some(child), false);
    e.press_frame(frame, name, 1.);
    e.drag_with_modifiers(name + step, false, 0., true);
    assert_eq!(e.eval(child).rect, inside + step);
    e.cancel();
    assert_eq!(e.doc(), &before);
    assert_eq!(e.selected(), [child]);

    e.press_frame(frame, name, 1.);
    e.drag_with_modifiers(name + step, false, 0., true);
    e.finish();
    assert_eq!(e.eval(frame).rect, home + step);
    assert_eq!(e.eval(child).rect, inside + step);
    e.undo();
    assert_eq!(e.doc(), &before);
    assert!(!e.can_undo());

    // A copy brings its content along, and the original stays.
    e.press_frame(frame, name, 1.);
    assert!(!e.drag_copy(name + step, 1.));
    e.drag_with_modifiers(name + step, false, 0., true);
    assert!(e.copying());
    e.finish();
    let copy = e.primary().unwrap();
    assert_ne!(copy, frame);
    assert_eq!(e.eval(frame).rect, home);
    assert_eq!(e.eval(copy).rect, home + step);
    assert_eq!(e.children(copy).len(), e.children(frame).len());
    e.undo();
    assert_eq!(e.doc(), &before);

    // Only frames can be taken like this.
    e.press_frame(child, name, 1.);
    assert!(!e.dragging());
}
/// The interface tells from this which way the pointer may go.
#[test]
fn a_pulled_handle_is_known_until_it_is_released() {
    let mut e = Editor::new(Document::sample());
    let frame = e.doc().items().find(|i| i.kind.frame()).unwrap().id;
    e.select(Some(frame), false);
    let corner = e.eval(frame).rect.origin();
    assert_eq!(e.pulling(), None);
    e.press(corner, 1., false);
    assert_eq!(e.pulling(), Some(Handle::Corner(0)));
    assert!(!e.moving());
    e.cancel();
    assert_eq!(e.pulling(), None);
}

use k_sg_core::*;
use kurbo::Shape;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn draw(e: &mut Editor, k: Kind, a: Point, b: Point) -> Id {
    e.create(a, k, INK);
    e.drag_to(b, false, 1.);
    e.finish();
    e.primary().unwrap()
}
fn frame(e: &mut Editor) -> Id {
    draw(e, Kind::Frame { clip: true }, p(100., 100.), p(400., 400.))
}
#[test]
fn camera_preserves_cursor_and_precision() {
    let mut c = Camera {
        center: p(1e9, -1e9),
        zoom: 1.,
    };
    let q = p(35.25, 80.);
    let anchor = c.world(q);
    for f in [0.00001, 2.5, 30., 1e8, 0.1, f64::NAN, f64::INFINITY] {
        c.zoom_at(q, f);
        assert!(c.world(q).distance(anchor) < 1e-5);
        assert!(c.world(c.screen(anchor)).distance(anchor) < 1e-5);
        assert!((16.0..=32.).contains(&(c.grid() * c.zoom)))
    }
}
#[test]
fn local_coordinates_and_frame_variants() {
    let mut e = Editor::default();
    let f = frame(&mut e);
    let k = draw(&mut e, Kind::Ellipse, p(150., 150.), p(250., 250.));
    assert_eq!(e.item(k).parent, Some(f));
    assert_eq!(e.item(k).rect.origin(), p(50., 50.));
    assert_eq!(e.hit(p(151., 151.), 1.), Some(f));
    assert_eq!(e.hit(p(200., 200.), 1.), Some(k));
    e.select(Some(f), false);
    e.press(p(110., 110.), 1., false);
    e.drag_to(p(130., 170.), false, 1.);
    e.finish();
    assert_eq!(e.eval(k).rect.origin(), p(170., 210.));
    e.command(Command::Duplicate);
    let copy = e.primary().unwrap();
    assert_ne!(copy, f);
    let child = e.doc().items().find(|i| i.parent == Some(copy)).unwrap().id;
    assert_eq!(e.item(child).rect, e.item(k).rect);
    assert_eq!(e.eval(child).rect.origin(), p(518., 210.));
    e.press(p(220., 260.), 1., false);
    e.drag_to(p(590., 260.), false, 1.);
    e.finish();
    assert_eq!(e.item(k).parent, Some(copy));
    assert_eq!(e.eval(k).rect.center(), p(590., 260.));
    e.undo();
    assert_eq!(e.item(k).parent, Some(f));
}
#[test]
fn resize_keeps_frame_children_stationary() {
    let mut e = Editor::default();
    let f = frame(&mut e);
    let k = draw(&mut e, Kind::Ellipse, p(150., 150.), p(250., 250.));
    let before = e.eval(k).rect;
    e.select(Some(f), false);
    e.press(p(102., 103.), 1., false);
    e.drag_to(p(92., 83.), false, 1.);
    e.finish();
    assert_eq!(e.eval(f).rect.origin(), p(90., 80.));
    assert_eq!(e.eval(k).rect, before);
    e.command(Command::FitContent);
    assert_eq!(e.eval(f).rect, before);
    assert_eq!(e.eval(k).rect, before)
}
#[test]
fn transaction_cancel_and_branch() {
    let mut e = Editor::default();
    let f = frame(&mut e);
    e.mark_saved();
    let initial = e.doc().clone();
    e.press(p(399., 397.), 1., false);
    for i in 0..100 {
        e.drag_to(p(399. + i as f64, 397.), false, 1.)
    }
    assert_eq!(e.eval(f).rect.width(), 399.);
    e.cancel();
    assert_eq!(*e.doc(), initial);
    e.press(p(400., 400.), 1., false);
    for i in 0..100 {
        e.drag_to(p(400. + i as f64, 500.), false, 1.)
    }
    e.finish();
    assert!(e.dirty());
    e.undo();
    assert!(!e.dirty());
    assert_eq!(*e.doc(), initial);
    e.redo();
    assert_eq!(e.eval(f).rect.height(), 400.);
    e.undo();
    e.command(Command::Delete);
    assert!(!e.can_redo());
    assert!(e.dirty())
}
#[test]
fn radial_edit_and_parameters() {
    let mut e = Editor::default();
    let k = draw(
        &mut e,
        Kind::Radial(Radial::default()),
        p(0., 0.),
        p(200., 180.),
    );
    let (h, point) = e.handles(2.)[0];
    assert_eq!(h, Handle::Inner);
    let start = point + Vec2::new(1., 1.);
    e.press(start, 2., false);
    e.drag_to(start, false, 0.);
    e.finish();
    assert_eq!(e.item(k).kind, Kind::Radial(Radial::default()));
    e.press(point, 2., false);
    e.drag_to(point.lerp(p(100., 100.), 0.5), false, 0.);
    e.finish();
    let Kind::Radial(s) = e.item(k).kind else {
        panic!()
    };
    assert!((s.inner - 0.25).abs() < 1e-9);
    for (f, v) in [
        (Field::Count, 1000.),
        (Field::Rotation, -555.),
        (Field::Twist, 3.),
        (Field::Inner, 0.),
        (Field::Outer, f64::NAN),
    ] {
        e.command(Command::Set(f, v));
        assert!(e.eval(k).path.is_finite());
        assert!(e.item(k).valid());
    }
    let bb = e.eval(k).path.bounding_box();
    assert!(bb.width() > 0. && bb.width() <= 200.);
}
#[test]
fn persistence_and_svg_preserve_curves() {
    let d = Document::sample();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("図形.ksg");
    save_atomic(&file, "old").unwrap();
    save_atomic(&file, &d.encode().unwrap()).unwrap();
    let loaded = Document::decode(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(d, loaded);
    let mut e = Editor::new(loaded);
    e.select(Some(3), false);
    let svg = e.svg(e.frame_for_export()).unwrap();
    assert!(svg.contains("viewBox=\"0 0 840 580\"") && svg.contains('C'));
    let roundtrip = import_svg(&svg).unwrap();
    assert_eq!(roundtrip.items().count(), d.items().count() + 1);
    assert_eq!(*e.doc(), d);
    assert_eq!(e.svg(None).unwrap().matches("<path").count(), 1)
}
#[test]
fn svg_transform_and_errors() {
    let d=import_svg(r#"<svg viewBox="10 20 100 80"><g transform="translate(10 20)" fill="red"><path d="M0 0 Q50 80 100 0Z"/><rect x="0" y="0" width="5" height="6"/></g></svg>"#).unwrap();
    let i = d.items().nth(1).unwrap();
    assert_eq!(i.fill, Some(0xff0000));
    assert_eq!(i.rect, Rect::new(0., 0., 100., 40.));
    assert!(import_svg("<svg><text>no</text></svg>").is_err());
    assert!(import_svg("<svg><rect x='NaN'/></svg>").is_err());
    assert!(
        Document::decode(
            &d.encode()
                .unwrap()
                .replace("\"version\": 1", "\"version\": 8")
        )
        .is_err()
    );
    assert!(
        Document::decode(
            &d.encode()
                .unwrap()
                .replace("\"parent\": 4", "\"parent\": 999")
        )
        .is_err()
    );
}
#[test]
fn group_clipboard_order_and_culling() {
    let mut e = Editor::default();
    let f = frame(&mut e);
    let a = draw(
        &mut e,
        Kind::Rectangle { radius: 0. },
        p(120., 120.),
        p(220., 220.),
    );
    let b = draw(&mut e, Kind::Ellipse, p(140., 140.), p(240., 240.));
    assert_eq!(e.hit(p(180., 180.), 1.), Some(b));
    e.command(Command::Lower);
    assert_eq!(e.hit(p(180., 180.), 1.), Some(a));
    e.select(Some(a), true);
    e.command(Command::Group);
    e.select(Some(b), false);
    assert_eq!(e.selected().len(), 2);
    e.copy();
    e.paste();
    assert_eq!(e.selected().len(), 2);
    assert_ne!(e.item(a).group, e.item(e.primary().unwrap()).group);
    assert!(e.visible(Rect::new(600., 600., 800., 800.)).is_empty());
    e.select(Some(f), false);
    e.command(Command::Delete);
    assert_eq!(e.doc().items().count(), 0)
}

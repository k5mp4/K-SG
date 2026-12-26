use k_sg_core::*;
use kurbo::Shape;

fn make(kind: Kind) -> Editor {
    let mut e = Editor::default();
    e.create(Point::ZERO, kind, BLUE);
    e.drag_to(Point::new(200., 200.), false, 0.);
    e.finish();
    e
}

fn handle(e: &Editor, which: Handle, zoom: f64) -> Point {
    e.handles(zoom)
        .into_iter()
        .find(|(h, _)| *h == which)
        .unwrap()
        .1
}

#[test]
fn independent_radii_agree_with_hit_svg_and_history() {
    let mut e = make(Kind::Rectangle { radius: 0. });
    let id = e.primary().unwrap();
    let old = e.doc().encode().unwrap();
    assert!(!old.contains("corner_overrides"));
    assert_eq!(Document::decode(&old).unwrap(), *e.doc());
    let initial = e.eval(id).path.clone();
    let p = handle(&e, Handle::Radius(1), 1.);
    for cancel in [true, false] {
        e.press(p, 1., false);
        for d in [10., 20., 60.] {
            e.drag_to(p + Vec2::new(-d, d), false, 0.);
        }
        assert_eq!(e.item(id).corner_overrides[&1], 60.);
        if cancel {
            e.cancel();
            assert_eq!(e.eval(id).path, initial);
        } else {
            e.finish();
        }
    }
    assert_eq!(e.hit(Point::new(196., 4.), 1.), None);
    for (x, y) in [(4., 4.), (196., 196.), (4., 196.)] {
        assert_eq!(e.hit(Point::new(x, y), 1.), Some(id));
    }
    let edited = e.doc().encode().unwrap();
    assert_eq!(Document::decode(&edited).unwrap(), *e.doc());
    let svg = e.svg(None).unwrap();
    let imported = Editor::new(import_svg(&svg).unwrap());
    let path = &e.eval(id).path;
    let actual = &imported
        .eval(imported.doc().items().last().unwrap().id)
        .path;

    assert_eq!(path.segments().count(), actual.segments().count());
    for (a, b) in path.segments().zip(actual.segments()) {
        use kurbo::ParamCurve;
        for t in [0., 0.25, 0.5, 0.75, 1.] {
            assert!(a.eval(t).distance(b.eval(t)) < 1e-7);
        }
    }
    e.undo();
    assert_eq!(old, e.doc().encode().unwrap());
    e.redo();
    assert_eq!(edited, e.doc().encode().unwrap());
    let p = handle(&e, Handle::Radius(3), 1.);
    e.press(p, 1., false);
    e.drag_to(p + Vec2::new(45., -45.), true, 0.);
    e.finish();
    assert!(e.item(id).corner_overrides.is_empty());
    assert_eq!(e.item(id).kind, Kind::Rectangle { radius: 45. });
}

#[test]
fn radial_rounding_is_local_and_respects_screen_zoom() {
    let mut e = make(Kind::Radial(Radial {
        roundness: 0.,
        ..Default::default()
    }));
    let id = e.primary().unwrap();
    let before = e.doc().clone();
    e.edit_radial_corner(Some(0));
    let p = handle(&e, Handle::Round(3), 2.);
    e.press(p, 2., false);
    assert_eq!(e.radial_corner(), Some(3));
    e.drag_to(p + Vec2::new(75., 0.), false, 0.);
    e.finish();
    assert_eq!(e.item(id).corner_overrides[&3], 1.5);
    assert_eq!(
        e.eval(id)
            .path
            .iter()
            .filter(|el| matches!(el, PathEl::CurveTo(..)))
            .count(),
        1
    );
    e.undo();
    assert_eq!(*e.doc(), before);
    e.redo();
    e.command(Command::Set(Field::CornerRound(16), -0.5));
    e.command(Command::Set(Field::Count, 4.));
    assert_eq!(e.item(id).corner_overrides.len(), 1);
    e.undo();
    e.command(Command::Set(Field::Round, 0.8));
    assert_eq!(e.item(id).corner_overrides.len(), 2);
    let restored = Editor::new(Document::decode(&e.doc().encode().unwrap()).unwrap());
    assert_eq!(restored.eval(id).path, e.eval(id).path);
    e.command(Command::ResetCorners);
    assert!(e.item(id).corner_overrides.is_empty());
    e.undo();
    let p = e.eval(id).path.elements()[0].end_point().unwrap();
    e.press_curve(p, 10., false, false);
    e.drag_to(p + Vec2::new(10., 0.), false, 0.);
    e.finish();
    assert!(matches!(e.item(id).kind, Kind::Path(_)));
    assert!(e.item(id).corner_overrides.is_empty());
    e.undo();
    assert_eq!(e.item(id).corner_overrides.len(), 2);
}

#[test]
fn extreme_radial_parameters_remain_editable_and_exportable() {
    let mut e = make(Kind::Radial(Radial::default()));
    let id = e.primary().unwrap();
    for (f, v) in [
        (Field::Twist, -6.5),
        (Field::Round, -2.5),
        (Field::Tip, 3.),
        (Field::Valley, -1.25),
        (Field::Count, 150.),
        (Field::Inner, 1.4),
        (Field::Outer, 1.8),
    ] {
        e.command(Command::Set(f, v));
    }
    let Kind::Radial(s) = e.item(id).kind else {
        panic!()
    };
    assert_eq!(
        (s.twist, s.roundness, s.outer_tension, s.inner_tension),
        (-6.5, -2.5, 3., -1.25)
    );
    assert_eq!((s.count, s.inner, s.outer), (150, 1.4, 1.8));
    let path = &e.eval(id).path;
    assert!(path.is_finite());
    let bounds = path.bounding_box();
    assert!(bounds.width() > 200.);
    assert_eq!(
        e.artwork_bounds(true).unwrap().union(bounds),
        e.artwork_bounds(true).unwrap()
    );
    assert!(import_svg(&e.svg(None).unwrap()).is_ok());
    let old = e.doc().clone();
    e.begin_scrub(Field::Round, s.roundness);
    e.drag_to(Point::new(20., 0.), false, 0.);
    assert!(matches!(e.item(id).kind,Kind::Radial(s) if s.roundness==Radial::ROUND));
    e.cancel();
    assert_eq!(*e.doc(), old);
    e.command(Command::Set(Field::Inner, 0.));
    let center = handle(&e, Handle::Inner, 1.);
    e.press(center, 1., false);
    e.drag_to(s.vertex(e.eval(id).rect, 1), false, 0.);
    e.finish();
    assert!(matches!(e.item(id).kind,Kind::Radial(s) if (s.inner-1.4).abs()<1e-7));
}

#[test]
fn round_one_pen_corner_and_undo() {
    let mut e = Editor::default();
    let mut pen = Pen::default();
    for p in [(0., 0.), (120., 0.), (120., 80.), (0., 80.)] {
        pen.push(p.into());
    }
    let id = e.add_path(&pen, false).unwrap();
    assert_eq!(e.fillet_value(0), None);
    assert_eq!(e.fillet_value(3), None);
    let before = e.doc().clone();
    e.begin_scrub(Field::Fillet(1), 0.);
    e.drag_to(Point::new(300., 0.), false, 0.);
    assert!((e.fillet_value(1).unwrap() - 40.).abs() < 1e-6);
    e.drag_to(Point::new(20., 0.), false, 0.);
    assert_eq!(e.fillet_value(1), Some(20.));
    e.cancel();
    assert_eq!(*e.doc(), before);
    e.command(Command::Set(Field::Fillet(1), 20.));
    let el = e.eval(id).path.elements();
    assert!(matches!(el[1],PathEl::LineTo(p) if p.distance((100.,0.).into())<1e-6));
    assert!(
        matches!(el[2],PathEl::CurveTo(a,b,p) if a.y.abs()<1e-6 && (b.x-120.).abs()<1e-6 && p.distance((120.,20.).into())<1e-6)
    );
    assert_eq!(e.fillet_value(2), None);
    e.undo();
    assert_eq!(*e.doc(), before);
    let id = e.add_path(&pen, true).unwrap();
    for k in [0, 3] {
        assert_eq!(e.fillet_value(k), Some(0.));
        e.command(Command::Set(Field::Fillet(k), 15.));
        let path = &e.eval(id).path;
        assert!(matches!(path.elements()[k + 1], PathEl::CurveTo(..)));
        assert!(matches!(path.elements().last(), Some(PathEl::ClosePath)));
        assert!(e.svg(None).unwrap().contains('C'));
        e.undo();
    }
}

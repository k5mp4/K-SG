//! Mirroring shapes in place.
use k_sg_core::*;

fn points(p: &BezPath) -> Vec<Point> {
    curve_handles(p).iter().map(|h| h.at).collect()
}
fn mirrored(a: &BezPath, b: &BezPath, c: Point, vertical: bool) {
    let (a, b) = (points(a), points(b));
    assert_eq!(a.len(), b.len());
    for v in a {
        let v = if vertical {
            Point::new(v.x, 2. * c.y - v.y)
        } else {
            Point::new(2. * c.x - v.x, v.y)
        };
        assert!(b.iter().any(|q| q.distance(v) < 1e-6), "{v:?}")
    }
}
fn shapes() -> Vec<Item> {
    let r = Rect::new(10., 20., 210., 120.);
    let mut rect = Item::new(Kind::Rectangle { radius: 0. }, r, INK);
    rect.corner_overrides.extend([(0, 30.), (1, 10.)]);
    let star = Radial {
        count: 5,
        twist: 0.4,
        rotation: 350.,
        ..Default::default()
    };
    let mut radial = Item::new(Kind::Radial(star), r + Vec2::new(300., 40.), INK);
    radial.corner_overrides.extend([(0, 0.2), (3, 1.)]);
    let path = BezPath::from_svg("M0 0 C.5 0 1 .2 1 .6 L.3 1 Z").unwrap();
    let mut all = vec![
        rect,
        radial,
        Item::new(Kind::Path(path), r + Vec2::new(0., 200.), INK),
        Item::new(Kind::Ellipse, r + Vec2::new(300., 260.), INK),
    ];
    for (k, item) in all.iter_mut().enumerate() {
        item.id = k as Id + 1
    }
    all
}

#[test]
fn flipping_mirrors_outlines_and_keeps_settings() {
    for vertical in [false, true] {
        let all = shapes();
        for items in all.iter().map(|i| vec![i.clone()]).chain([all.clone()]) {
            let mut e = Editor::default();
            e.insert(items, Vec2::ZERO);
            let before = e.doc().clone();
            let c = e.bounds(true).unwrap().center();
            let ids = e.selected().to_vec();
            let old: Vec<_> = ids.iter().map(|&id| e.eval(id).path.clone()).collect();
            e.flip(vertical).unwrap();
            for (&id, old) in ids.iter().zip(&old) {
                mirrored(old, &e.eval(id).path, c, vertical);
                let source = before.items().find(|i| i.id == id).unwrap();
                assert_eq!(e.item(id).kind.name(), source.kind.name());
            }
            // An ellipse alone looks the same, and leaves no history entry.
            if e.doc() != &before {
                e.undo()
            }
            assert_eq!(e.doc(), &before);
            assert!(e.selected() == ids);
        }
    }
}

#[test]
fn a_frame_mirrors_its_content() {
    let mut e = Editor::default();
    assert!(e.flip(false).is_err());
    let r = Rect::new(100., 100., 500., 500.);
    e.insert(
        vec![Item::new(Kind::Frame { clip: true }, r, INK)],
        Vec2::ZERO,
    );
    let frame = e.primary().unwrap();
    assert!(e.flip(false).is_err());
    let r = Rect::new(120., 150., 220., 200.);
    e.insert(vec![Item::new(Kind::Ellipse, r, INK)], Vec2::ZERO);
    let child = e.primary().unwrap();
    assert_eq!(e.item(child).parent, Some(frame));
    e.select(Some(frame), false);
    let old = e.eval(frame).rect;
    e.flip(false).unwrap();
    assert_eq!(e.eval(frame).rect, old);
    assert_eq!(e.eval(child).rect, Rect::new(380., 150., 480., 200.));
}

#[test]
fn selected_points_of_a_path_stay_selected() {
    let mut e = Editor::default();
    e.insert(vec![shapes().remove(2)], Vec2::ZERO);
    e.select_all_anchors();
    let n = e.anchors().len();
    assert!(n > 0);
    e.flip(true).unwrap();
    assert_eq!(e.anchors().len(), n);
}

#[test]
fn the_side_of_the_pointer_chooses_the_direction() {
    let mut e = Editor::default();
    assert!(!e.flips_vertically(Point::ZERO));
    // A wide box: its diagonals, not the angles, divide the sides.
    let item = Item::new(Kind::Ellipse, Rect::new(0., 0., 400., 100.), INK);
    e.insert(vec![item], Vec2::ZERO);
    for (x, y, vertical) in [
        (500., 60., false),
        (-10., 0., false),
        (200., -30., true),
        (300., 130., true),
        (200., 50., false),
    ] {
        assert_eq!(e.flips_vertically(Point::new(x, y)), vertical, "{x} {y}");
    }
}

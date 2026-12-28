use k_sg_core::*;
use std::{hint::black_box, time::Instant};
fn main() {
    measure_parts();
    measure_relations();
    for n in [100, 1000, 10000] {
        let d = Document::scene(n);
        let now = Instant::now();
        let mut e = Editor::new(d);
        let index = now.elapsed();
        let viewport = Rect::new(0., 0., 960., 600.);
        let now = Instant::now();
        for _ in 0..2000 {
            black_box(e.visible(black_box(viewport)));
        }
        let query = now.elapsed() / 2000;
        let now = Instant::now();
        for _ in 0..2000 {
            black_box(e.hit(black_box(Point::new(20., 20.)), 1.));
        }
        let hit = now.elapsed() / 2000;
        e.press(Point::new(20., 20.), 1., false);
        let now = Instant::now();
        for i in 0..2000 {
            e.drag_to(Point::new(20. + (i % 25) as f64, 20.), false, 0.);
            black_box(e.eval(1));
        }
        let drag = now.elapsed() / 2000;
        println!(
            "{n} index {index:?} visible {} query {query:?} hit {hit:?} drag {drag:?}",
            e.visible(viewport).len()
        );
    }
    for n in [100, 1000, 10000] {
        let mut e = Editor::new(Document::scene(n));
        e.mirror = true;
        let mut total = std::time::Duration::ZERO;
        for id in 1..=20 {
            e.select(Some(id), false);
            let now = Instant::now();
            e.refresh_symmetry();
            total += now.elapsed();
        }
        println!("{n} find symmetry {:?}", total / 20);
    }
    let mut e = Editor::new(Document::sample());
    e.mirror = true;
    e.select(Some(3), false);
    e.command(Command::Set(Field::Count, 96.));
    let now = Instant::now();
    e.refresh_symmetry();
    println!("96 lobes find symmetry {:?}", now.elapsed());
    let start = curve_handles(&e.eval(3).path)[0].at;
    e.press_curve(start, 1., false, false);
    let now = Instant::now();
    for i in 0..200 {
        e.drag_to(start + Vec2::new(1. + (i % 25) as f64, 1.), false, 0.);
    }
    println!("96 lobes linked point {:?}", now.elapsed() / 200);
    e.cancel();
    let mut e = Editor::new(Document::sample());
    e.select(Some(3), false);
    e.command(Command::Set(Field::Count, 96.));
    e.begin_scrub(Field::Twist, 0.);
    let now = Instant::now();
    for i in 0..2000 {
        e.drag_to(Point::new((i % 90) as f64 / 100., 0.), false, 0.);
        black_box(e.eval(3));
    }
    println!("96 lobes preview {:?}", now.elapsed() / 2000);

    // Unequal handle lengths require a new tangent as the anchor moves.
    let mut e = Editor::default();
    let curve = BezPath::from_svg("M0 0 C15 30 40 0 50 0 C70 0 95 -30 110 0").unwrap();
    let item = Item::new(
        Kind::Path(kurbo::Affine::scale(0.005) * curve),
        Rect::new(0., 0., 200., 200.),
        INK,
    );
    e.insert(vec![item], Vec2::ZERO);
    let id = e.primary().unwrap();
    let p = junctions(&e.eval(id).path)[0].at;
    e.select_all_anchors();
    e.toggle_g2().unwrap();
    e.clear_anchors();
    e.press_curve(p, 1., false, false);
    assert!(e.selection_locked());
    let now = Instant::now();
    for i in 0..2000 {
        e.drag_to(p + Vec2::new(12., (i % 90) as f64 - 45.), false, 0.);
        black_box(e.eval(id));
    }
    println!("G2 anchor preview {:?}", now.elapsed() / 2000);
    assert_eq!(e.selected_junctions()[0].continuity, Continuity::Smooth);

    // Two shifted 96-lobe shapes cross each other many times.
    let mut e = Editor::default();
    let shape = Kind::Radial(Radial {
        count: 96,
        ..Radial::default()
    });
    for x in [0., 30.] {
        let rect = Rect::new(x, 0., x + 400., 400.);
        e.insert(vec![Item::new(shape.clone(), rect, INK)], Vec2::ZERO);
    }
    let ids: Vec<_> = e.doc().items().map(|i| i.id).collect();
    let mut total = std::time::Duration::ZERO;
    for _ in 0..20 {
        e.select(None, false);
        e.refresh_regions();
        for &id in &ids {
            e.select(Some(id), true)
        }
        let now = Instant::now();
        e.refresh_regions();
        total += now.elapsed();
    }
    let now = Instant::now();
    for i in 0..1000 {
        black_box(e.region_at(Point::new(200. + i as f64 * 0.1, 30.)));
    }
    let area = now.elapsed() / 1000;
    let now = Instant::now();
    for _ in 0..1000 {
        black_box(e.pivots());
    }
    println!(
        "{} regions {:?} area lookup {area:?} pivot lookup {:?}",
        e.regions().len(),
        total / 20,
        now.elapsed() / 1000
    );

    // A curve of 256 short lines, reduced by dragging the point count.
    let mut facets = BezPath::new();
    for i in 0..256 {
        let a = i as f64 * std::f64::consts::TAU / 256.;
        let f = |v: f64| 0.5 + 0.5 * v.signum() * v.abs().sqrt();
        let p = Point::new(f(a.cos()), f(a.sin()));
        if i == 0 {
            facets.move_to(p)
        } else {
            facets.line_to(p)
        }
    }
    facets.close_path();
    let mut e = Editor::default();
    let item = Item::new(Kind::Path(facets), Rect::new(0., 0., 400., 300.), INK);
    e.insert(vec![item], Vec2::ZERO);
    let now = Instant::now();
    e.begin_scrub(Field::Points, 256.);
    let start = now.elapsed();
    let now = Instant::now();
    for i in 0..200 {
        e.drag_to(Point::new(-50. - i as f64, 0.), false, 0.);
        black_box(e.point_count());
    }
    println!("256 points start {start:?} drag {:?}", now.elapsed() / 200);
    let shape = Kind::Superellipse(4.);
    let now = Instant::now();
    for _ in 0..1000 {
        black_box(black_box(&shape).path(Rect::new(0., 0., 400., 300.)));
    }
    println!("superellipse path {:?}", now.elapsed() / 1000);

    // Shapes that flow together, while one of them moves and as the reach grows.
    for count in [5, 20, 60] {
        let mut e = Editor::default();
        for k in 0..count {
            let at = Point::new((k % 8) as f64 * 110., (k / 8) as f64 * 110.);
            let item = Item::new(Kind::Ellipse, Rect::from_center_size(at, (90., 90.)), INK);
            e.insert(vec![item], Vec2::ZERO);
        }
        let ids: Vec<_> = e.doc().items().map(|i| i.id).collect();
        e.select(None, false);
        ids.iter().for_each(|&id| e.select(Some(id), true));
        e.metaball().unwrap();
        let run = |e: &mut Editor| {
            let now = Instant::now();
            for i in 0..50 {
                e.drag_to(Point::new(1. + i as f64 * 0.5, 0.), false, 0.);
            }
            now.elapsed() / 50
        };
        e.begin_scrub(Field::Reach, 0.);
        let reach = run(&mut e);
        e.cancel();
        e.select_item(ids[0], false);
        e.press(Point::ZERO, 1., false);
        let drag = run(&mut e);
        e.cancel();
        println!("metaball of {count}: reach {reach:?} move one {drag:?}");
        e.command(Command::Set(Field::Smooth, 1.));
        e.press(Point::ZERO, 1., false);
        println!("  with squircle joins, move one {:?}", run(&mut e));
        e.cancel();
    }
}

/// Linked copies of a curved shape with eight points and a dot.
fn measure_parts() {
    for count in [10, 100, 1000] {
        let mut e = Editor::default();
        let mut path = String::from("M1 0.5");
        for k in 1..=8 {
            let at = |t: f64, r: f64| {
                let a = t * std::f64::consts::TAU / 8.;
                format!("{} {}", 0.5 + r * a.cos(), 0.5 + r * a.sin())
            };
            let k = f64::from(k);
            path += &format!("C{} {} {}", at(k - 0.7, 0.6), at(k - 0.3, 0.4), at(k, 0.5));
        }
        let path = BezPath::from_svg(&(path + "Z")).unwrap();
        let items = [
            Item::new(Kind::Path(path), Rect::new(0., 0., 80., 80.), INK),
            Item::new(Kind::Ellipse, Rect::new(30., 30., 50., 50.), INK),
        ];
        for item in items {
            e.insert(vec![item], Vec2::ZERO)
        }
        let ids: Vec<_> = e.doc().items().map(|i| i.id).collect();
        e.select(None, false);
        ids.iter().for_each(|&id| e.select(Some(id), true));
        e.make_part().unwrap();
        let part = e.selected_copy().unwrap().part;
        for k in 1..count {
            e.insert_part(
                part,
                Point::new(
                    40. + 100. * f64::from(k % 40),
                    40. + 100. * f64::from(k / 40),
                ),
            );
        }
        let first = e.doc().items().next().unwrap().rect;
        let mean = |e: &mut Editor, from: Point, frames: u32| {
            let start = Instant::now();
            for k in 1..=frames {
                let d = Vec2::new(f64::from(k) * 0.1, f64::from(k % 7));
                e.drag_to(from + d, false, 0.);
            }
            let each = start.elapsed().as_secs_f64() * 1000. / f64::from(frames);
            let start = Instant::now();
            e.finish();
            (each, start.elapsed().as_secs_f64() * 1000.)
        };
        // The point on the right side of the first copy.
        let corner = Point::new(first.x1, first.center().y);
        e.clear_selection();
        e.press_points(corner, 1., false, false, false);
        e.press_points(corner, 1., false, false, false);
        let point = mean(&mut e, corner, 50);
        assert!(e.selected_copy().is_some());
        e.undo();
        e.clear_selection();
        e.select(None, false);
        let grip = first.origin() + Vec2::new(20., 40.);
        e.press(grip, 1., false);
        let place = mean(&mut e, grip, 50);
        println!(
            "parts copies={count} point_ms={:.2} finish_ms={:.2} place_ms={:.2} finish_ms={:.2}",
            point.0, point.1, place.0, place.1
        );
    }
}

/// Pull the width of one bar while others keep to it.
fn measure_relations() {
    for (many, bars) in [(1000, 3), (1000, 12), (1000, 30), (10000, 3)] {
        let mut e = Editor::new(Document::scene(many));
        (e.snap, e.smart, e.mirror) = (false, false, false);
        let ids: Vec<_> = (0..bars)
            .map(|k| {
                let x = k as f64 * 100.;
                let r = Rect::new(x, -900., x + 40., -600.);
                let bar = Item::new(Kind::Rectangle { radius: 0. }, r, 0x4a55e0);
                e.insert(vec![bar], Vec2::ZERO);
                e.primary().unwrap()
            })
            .collect();
        for (k, id) in ids.iter().enumerate() {
            e.select(Some(*id), k > 0)
        }
        e.relate(RelationKind::EqualWidth).unwrap();
        e.relate(RelationKind::EqualSpacing).unwrap();
        e.select(Some(ids[1]), false);
        let r = e.eval(ids[1]).rect;
        let corner = Point::new(r.x1, r.y1);
        e.press(corner, 1., false);
        let now = Instant::now();
        for i in 0..200 {
            e.drag_to(corner + Vec2::new(1. + (i % 25) as f64, 0.), false, 0.);
        }
        let drag = now.elapsed() / 200;
        assert!(e.eval(ids[0]).rect.width() > 40.1);
        let now = Instant::now();
        e.finish();
        println!(
            "{many} shapes, {bars} related: drag {drag:?}, end {:?}",
            now.elapsed()
        );
    }
}

use k_sg_core::*;
use std::{hint::black_box, time::Instant};
fn main() {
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
}

//! Effects that reshape items without touching their source.
use k_sg_core::*;
use kurbo::Shape;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn add(e: &mut Editor, kind: Kind, r: Rect) -> Id {
    e.insert(vec![Item::new(kind, r, INK)], Vec2::ZERO);
    e.primary().unwrap()
}
fn square(e: &mut Editor, x: f64, y: f64) -> Id {
    let r = Rect::new(x, y, x + 100., y + 100.);
    add(e, Kind::Rectangle { radius: 0. }, r)
}
fn pin(e: &mut Editor) {
    e.edit_effects(EffectEdit::Add(Effect::corner_pin()))
        .unwrap()
}
fn drag(e: &mut Editor, from: Point, to: Point, shift: bool) {
    e.press(from, 1., false);
    e.drag_to(to, shift, 0.);
}
fn points(path: &BezPath) -> Vec<Point> {
    path.elements()
        .iter()
        .filter_map(|e| e.end_point())
        .collect()
}
fn near(a: &BezPath, b: &BezPath, limit: f64) -> bool {
    let (a, b) = (points(a), points(b));
    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| a.distance(*b) < limit)
}

#[test]
fn pins_make_a_trapezoid_and_keep_the_source() {
    let mut e = Editor::new(Document::default());
    let id = square(&mut e, 0., 0.);
    pin(&mut e);
    assert_eq!(e.handles(1.).len(), 4);
    let before = e.doc().clone();
    // Shift moves the other end of the side the opposite way.
    drag(&mut e, p(0., 0.), p(25., 4.), true);
    let expected = [p(25., 0.), p(75., 0.), p(100., 100.), p(0., 100.)];
    for (a, b) in points(e.eval(id).outline()).into_iter().zip(expected) {
        assert!(a.distance(b) < 1e-9, "{a:?}")
    }
    assert!(matches!(e.item(id).kind, Kind::Rectangle { .. }));
    // Every step starts from the beginning, and Escape goes back there.
    e.drag_to(p(300., -80.), false, 0.);
    e.drag_to(p(10., 10.), false, 0.);
    assert!(e.pins().unwrap()[0].distance(p(10., 10.)) < 1e-9);
    e.cancel();
    assert_eq!(e.doc(), &before);
    drag(&mut e, p(0., 0.), p(10., 10.), false);
    e.finish();
    assert_ne!(e.doc(), &before);
    e.undo();
    assert_eq!(e.doc(), &before);
    // Coming back to the start changes nothing.
    drag(&mut e, p(0., 0.), p(10., 10.), false);
    e.drag_to(p(0., 0.), false, 0.);
    e.finish();
    assert_eq!(e.doc(), &before);
}
#[test]
fn hits_and_exports_follow_the_visible_shape() {
    let mut e = Editor::new(Document::default());
    let id = square(&mut e, 0., 0.);
    pin(&mut e);
    drag(&mut e, p(0., 0.), p(60., 60.), false);
    e.finish();
    assert_eq!(e.hit(p(20., 20.), 1.), None);
    assert_eq!(e.hit(p(80., 80.), 1.), Some(id));
    assert!(e.svg(None).unwrap().contains("M60,60"));
    // Artwork that reaches out of the box can be found there.
    drag(&mut e, p(100., 0.), p(300., -50.), false);
    e.finish();
    assert_eq!(e.hit(p(250., -20.), 1.), Some(id));
}
#[test]
fn order_matters_and_hidden_effects_rest() {
    let mut e = Editor::new(Document::default());
    let id = square(&mut e, 0., 0.);
    let plain = e.eval(id).outline().clone();
    pin(&mut e);
    drag(&mut e, p(0., 0.), p(30., 0.), false);
    e.finish();
    let pinned = e.eval(id).outline().clone();
    e.edit_effects(EffectEdit::Add(Effect::Twist { angle: 90. }))
        .unwrap();
    let first = e.eval(id).outline().clone();
    e.edit_effects(EffectEdit::Later(0)).unwrap();
    assert_eq!(e.effect_list().unwrap()[0].effect.name(), "Twist");
    assert!(!near(e.eval(id).outline(), &first, 1.));
    e.edit_effects(EffectEdit::Earlier(1)).unwrap();
    assert_eq!(e.eval(id).outline(), &first);
    e.edit_effects(EffectEdit::Toggle(1)).unwrap();
    assert_eq!(e.eval(id).outline(), &pinned);
    e.edit_effects(EffectEdit::Toggle(0)).unwrap();
    assert_eq!(e.eval(id).outline(), &plain);
    assert!(e.edit_effects(EffectEdit::Earlier(0)).is_err());
    assert!(e.edit_effects(EffectEdit::Remove(2)).is_err());
    // Files keep the list, with its order and what is hidden.
    let again = Document::decode(&e.doc().encode().unwrap()).unwrap();
    assert_eq!(&again, e.doc());
    e.edit_effects(EffectEdit::Remove(0)).unwrap();
    e.edit_effects(EffectEdit::Remove(0)).unwrap();
    assert!(!e.doc().encode().unwrap().contains("deformers"));
    e.undo();
    assert_eq!(e.item(id).deformers().len(), 1);
}
#[test]
fn several_shapes_share_one_frame() {
    let mut e = Editor::new(Document::default());
    let a = square(&mut e, 0., 0.);
    let b = square(&mut e, 200., 0.);
    e.select(Some(a), true);
    pin(&mut e);
    let pins = e.pins().unwrap();
    assert!(pins[1].distance(p(300., 0.)) < 1e-9);
    drag(&mut e, p(0., 0.), p(60., 0.), true);
    e.finish();
    // Both stay under one straight, slanted side each.
    let (left, right) = (points(e.eval(a).outline()), points(e.eval(b).outline()));
    assert!(left[0].distance(p(60., 0.)) < 1e-9);
    assert!(right[1].distance(p(240., 0.)) < 1e-9);
    // Moved apart, each one keeps its shape and has pins of its own.
    e.select(Some(b), false);
    let shape = e.eval(b).outline().clone();
    e.nudge(Vec2::new(10., 50.), false);
    let moved = Affine::translate((10., 50.)) * shape;
    assert!(near(e.eval(b).outline(), &moved, 1e-9));
    e.select(Some(a), true);
    e.show_pins(Some(0));
    let resting = e.eval(b).outline().clone();
    let corner = e.pins().unwrap()[0];
    drag(&mut e, corner, corner + Vec2::new(9., 9.), false);
    e.finish();
    assert_eq!(e.eval(b).outline(), &resting);
}
#[test]
fn turning_and_flipping_carry_the_visible_shape() {
    for kind in [
        Kind::Rectangle { radius: 0. },
        Kind::Ellipse,
        Kind::Radial(Radial::default()),
    ] {
        let mut e = Editor::new(Document::default());
        let id = add(&mut e, kind, Rect::new(0., 0., 100., 100.));
        pin(&mut e);
        let at = e.pins().unwrap()[0];
        drag(&mut e, at, at + Vec2::new(25., 10.), false);
        e.finish();
        e.edit_effects(EffectEdit::Add(Effect::Twist { angle: 60. }))
            .unwrap();
        let shape = e.eval(id).outline().clone();
        let area = shape.area().abs();
        let box_of = |path: &BezPath| path.bounding_box();
        e.show_pins(None);
        assert!(e.press_turn(p(110., 110.), 1.));
        e.drag_to(p(-10., 110.), false, 0.);
        e.finish();
        let turned = Affine::rotate_about(std::f64::consts::FRAC_PI_2, p(50., 50.)) * &shape;
        let now = e.eval(id).outline().clone();
        assert!((now.area().abs() - area).abs() < 0.5);
        let (a, b) = (box_of(&now), box_of(&turned));
        assert!((a.origin() - b.origin()).hypot() < 0.1, "{a:?} {b:?}");
        e.undo();
        let c = e.bounds(true).unwrap().center();
        e.flip(false).unwrap();
        let mirrored = Affine::new([-1., 0., 0., 1., 2. * c.x, 0.]) * &shape;
        let (a, b) = (box_of(e.eval(id).outline()), box_of(&mirrored));
        assert!((a.origin() - b.origin()).hypot() < 0.1, "{a:?} {b:?}");
        assert!((a.x1 - b.x1).abs() + (a.y1 - b.y1).abs() < 0.1);
    }
}
#[test]
fn editing_a_point_leaves_the_rest_in_place() {
    let mut e = Editor::new(Document::default());
    let id = square(&mut e, 0., 0.);
    pin(&mut e);
    drag(&mut e, p(0., 0.), p(30., 0.), true);
    e.finish();
    let before = points(e.eval(id).outline());
    e.press_points(p(100., 100.), 1., false, false, false);
    e.drag_to(p(160., 130.), false, 0.);
    e.finish();
    let after = points(e.eval(id).outline());
    for k in [0, 1, 3] {
        assert!(before[k].distance(after[k]) < 1e-9)
    }
    assert!(before[2].distance(after[2]) > 20.);
}
#[test]
fn expand_keeps_the_look_as_a_plain_path() {
    let mut e = Editor::new(Document::default());
    let id = add(&mut e, Kind::Ellipse, Rect::new(0., 0., 100., 60.));
    assert!(e.edit_effects(EffectEdit::Expand).is_err());
    e.edit_effects(EffectEdit::Add(Effect::Bevel {
        size: 0.,
        round: 0.,
    }))
    .unwrap();
    e.edit_effects(EffectEdit::Add(Effect::Twist { angle: 200. }))
        .unwrap();
    let shape = e.eval(id).outline().clone();
    e.edit_effects(EffectEdit::Expand).unwrap();
    assert!(e.item(id).deformers().is_empty());
    assert!(matches!(e.item(id).kind, Kind::Path(_)));
    assert!(near(&e.eval(id).path, &shape, 1e-9));
    e.undo();
    assert!(matches!(e.item(id).kind, Kind::Ellipse));
    assert_eq!(e.item(id).deformers().len(), 2);
}
#[test]
fn numbers_change_with_one_step_of_history() {
    let mut e = Editor::new(Document::default());
    let id = square(&mut e, 0., 0.);
    e.edit_effects(EffectEdit::Add(Effect::Bevel {
        size: 0.,
        round: 0.,
    }))
    .unwrap();
    assert_eq!(
        e.item(id).deformers()[0].effect,
        Effect::Bevel {
            size: 15.,
            round: 0.
        }
    );
    let before = e.doc().clone();
    e.begin_scrub(Field::Effect(0, Param::Size), 15.);
    e.drag_to(p(5., 0.), false, 0.);
    e.drag_to(p(15., 0.), false, 0.);
    assert!((e.eval(id).outline().area() - (10_000. - 4. * 450.)).abs() < 1e-6);
    e.finish();
    e.undo();
    assert_eq!(e.doc(), &before);
    e.begin_scrub(Field::Effect(0, Param::Size), 15.);
    e.drag_to(p(5., 0.), false, 0.);
    e.cancel();
    assert_eq!(e.doc(), &before);
}
#[test]
fn masks_metaballs_and_pathfinder_use_the_visible_shape() {
    let mut e = Editor::new(Document::default());
    let back = square(&mut e, 0., 0.);
    let front = square(&mut e, 0., 0.);
    pin(&mut e);
    drag(&mut e, p(0., 0.), p(50., 0.), true);
    e.finish();
    e.select(Some(back), true);
    e.pathfinder(Channel::Fill, Some(Operation::Intersect))
        .unwrap();
    let area = |e: &Editor| e.eval(back).fill_area.as_ref().unwrap().area().abs();
    assert!((area(&e) - 5_000.).abs() < 1.);
    e.pathfinder(Channel::Fill, None).unwrap();
    e.mask().unwrap();
    assert!((area(&e) - 5_000.).abs() < 1., "{}", area(&e));
    e.release_mask().unwrap();
    // Cutting the source would not match what the canvas shows.
    e.refresh_regions();
    assert!(e.divide().is_err());
    e.select(Some(front), false);
    e.edit_effects(EffectEdit::Expand).unwrap();
    e.select(Some(back), true);
    assert!(e.divide().is_ok());
}
#[test]
fn a_straight_line_can_be_pinned() {
    let mut e = Editor::new(Document::default());
    let mut item = Item::new(
        Kind::Path(BezPath::from_svg("M0 0L1 0").unwrap()),
        Rect::new(0., 0., 100., 0.001),
        INK,
    );
    item.fill = None;
    item.stroke = Some(INK);
    e.insert(vec![item], Vec2::ZERO);
    pin(&mut e);
    let at = e.pins().unwrap()[1];
    drag(&mut e, at, at + Vec2::new(0., 300.), false);
    e.finish();
    assert!(
        e.eval(e.primary().unwrap())
            .outline()
            .bounding_box()
            .height()
            > 50.
    );
}
#[test]
fn frames_have_no_effects() {
    let mut e = Editor::new(Document::default());
    add(
        &mut e,
        Kind::Frame { clip: true },
        Rect::new(0., 0., 100., 100.),
    );
    assert!(
        e.edit_effects(EffectEdit::Add(Effect::corner_pin()))
            .is_err()
    );
}
fn put(e: &mut Editor, effect: Effect) {
    e.edit_effects(EffectEdit::Add(effect)).unwrap()
}
fn anchors(path: &BezPath) -> usize {
    use kurbo::PathEl::*;
    let sides = path.elements().iter();
    sides
        .filter(|e| matches!(e, LineTo(_) | CurveTo(..) | QuadTo(..)))
        .count()
}
/// The largest distance from points along one outline to another.
fn apart(a: &BezPath, b: &BezPath) -> f64 {
    use kurbo::{ParamCurve, ParamCurveNearest};
    let mut most = 0f64;
    for s in a.segments() {
        for k in 0..8 {
            let at = s.eval(k as f64 / 8.);
            let far = b.segments().map(|o| o.nearest(at, 1e-6).distance_sq);
            most = most.max(far.fold(f64::MAX, f64::min))
        }
    }
    most.sqrt()
}
fn star(e: &mut Editor) -> Id {
    let d = "M50 0L62 38L100 38L69 61L81 100L50 76L19 100L31 61L0 38L38 38Z";
    let path = Affine::scale(0.01) * BezPath::from_svg(d).unwrap();
    add(e, Kind::Path(path), Rect::new(0., 0., 100., 100.))
}

#[test]
fn bend_makes_an_arc() {
    let mut e = Editor::new(Document::default());
    let r = Rect::new(0., 0., 400., 50.);
    let id = add(&mut e, Kind::Rectangle { radius: 0. }, r);
    let bend = |vertical| Effect::Bend {
        angle: 180.,
        vertical,
    };
    put(&mut e, bend(false));
    let b = e.eval(id).outline().bounding_box();
    // The middle line is half a circle, and the band keeps its thickness.
    let radius = 400. / std::f64::consts::PI;
    assert!((b.width() - 2. * (radius + 25.)).abs() < 0.05, "{b:?}");
    assert!((b.height() - (radius + 25.)).abs() < 0.05, "{b:?}");
    let area = e.eval(id).outline().area().abs();
    assert!((area - 20_000.).abs() < 5., "{area}");
    // The ends point down, and up for a negative angle.
    let ends = |e: &Editor| points(e.eval(id).outline())[0].y;
    let down = ends(&e);
    e.command(Command::Set(Field::Effect(0, Param::Angle), -180.));
    assert!(ends(&e) < down);
    e.edit_effects(EffectEdit::Mode(0, true)).unwrap();
    assert!(e.item(id).deformers()[0].effect.mode().unwrap().1);
    assert!(e.eval(id).outline().is_finite());
}
#[test]
fn waves_follow_a_sine_on_every_side() {
    use kurbo::ParamCurve;
    let mut e = Editor::new(Document::default());
    let r = Rect::new(0., 0., 400., 100.);
    let id = add(&mut e, Kind::Rectangle { radius: 0. }, r);
    // Waves in step with the sampling must not look like a straight line.
    for count in [1., 2., 4., 8., 32.] {
        e.edit_effects(EffectEdit::Add(Effect::Wave {
            amount: 0.2,
            count,
            phase: 0.,
            vertical: false,
        }))
        .unwrap();
        for s in e.eval(id).outline().segments() {
            for k in 0..=4 {
                let q = s.eval(k as f64 / 4.);
                let push = 20. * (std::f64::consts::TAU * count * (q.x / 400. - 0.5)).sin();
                if q.x < 0.1 || q.x > 399.9 {
                    continue;
                }
                let off = (q.y - push).abs().min((q.y - push - 100.).abs());
                assert!(off < 0.05, "{count} {q:?} {off}")
            }
        }
        e.edit_effects(EffectEdit::Remove(0)).unwrap();
    }
}
#[test]
fn bulge_keeps_the_corners_and_moves_the_middle() {
    let mut e = Editor::new(Document::default());
    let id = square(&mut e, 0., 0.);
    for (amount, bigger) in [(1., true), (-1., false)] {
        put(&mut e, Effect::Bulge { amount });
        let path = e.eval(id).outline().clone();
        for c in [p(0., 0.), p(100., 0.), p(100., 100.), p(0., 100.)] {
            assert!(points(&path).iter().any(|q| q.distance(c) < 1e-6))
        }
        assert_eq!(path.area().abs() > 10_000., bigger);
        e.edit_effects(EffectEdit::Remove(0)).unwrap();
    }
}
#[test]
fn offset_keeps_tips_and_few_points() {
    let mut e = Editor::new(Document::default());
    let id = square(&mut e, 0., 0.);
    put(
        &mut e,
        Effect::Offset {
            distance: 0.,
            round: false,
        },
    );
    let effect = e.item(id).deformers()[0].effect;
    assert_eq!(effect.numbers(), [(Param::Distance, 10.)]);
    let grown = e.eval(id).outline().clone();
    assert!((grown.area().abs() - 14_400.).abs() < 0.5);
    assert!(points(&grown).len() <= 5, "{grown:?}");
    e.edit_effects(EffectEdit::Mode(0, true)).unwrap();
    let round = e.eval(id).outline().area().abs();
    assert!(
        (round - 14_000. - 100. * std::f64::consts::PI).abs() < 2.,
        "{round}"
    );
    // More than half of the width leaves a last trace instead of the whole.
    e.command(Command::Set(Field::Effect(0, Param::Distance), -80.));
    assert!(e.eval(id).outline().area().abs() < 100.);

    e.select(None, false);
    let id = star(&mut e);
    put(
        &mut e,
        Effect::Offset {
            distance: 10.,
            round: false,
        },
    );
    let grown = e.eval(id).outline();
    // Nine sides and the closing one.
    assert_eq!(anchors(grown), 9, "{grown:?}");
    assert!(grown.bounding_box().y0 < -25.);
    // A circle stays a circle.
    let r = Rect::new(0., 0., 100., 100.);
    let id = add(&mut e, Kind::Ellipse, r);
    put(
        &mut e,
        Effect::Offset {
            distance: 20.,
            round: false,
        },
    );
    let wide = Kind::Ellipse.path(r.inflate(20., 20.));
    let grown = e.eval(id).outline();
    assert!(apart(grown, &wide) < 0.1, "{}", apart(grown, &wide));
    assert!(anchors(grown) < 20, "{}", anchors(grown));
}
#[test]
fn pucker_moves_middles_between_original_anchors_only() {
    let mut e = Editor::new(Document::default());
    let id = square(&mut e, 0., 0.);
    put(&mut e, Effect::Pucker { amount: -1. });
    let near = |e: &Editor, q: Point| {
        let line = BezPath::from_vec(vec![
            kurbo::PathEl::MoveTo(q),
            kurbo::PathEl::LineTo(q + Vec2::new(1e-3, 0.)),
        ]);
        apart(&line, e.eval(id).outline())
    };
    // The middle of a side goes three quarters of the way to the center.
    assert!(near(&e, p(50., 37.5)) < 0.02);
    assert!(near(&e, p(0., 0.)) < 2e-3);
    let alone = e.eval(id).outline().clone();
    // A bend in front splits the sides, but adds no anchors.
    let bend = Effect::Bend {
        angle: 0.01,
        vertical: false,
    };
    put(&mut e, bend);
    e.edit_effects(EffectEdit::Earlier(1)).unwrap();
    let both = e.eval(id).outline();
    assert!(apart(both, &alone) < 0.05, "{}", apart(both, &alone));
}
#[test]
fn repeat_places_copies_and_joins_overlaps() {
    let mut e = Editor::new(Document::default());
    let id = square(&mut e, 0., 0.);
    let row = |x| Effect::Repeat {
        count: 4,
        radial: false,
        radius: 1.,
        angle: 360.,
        x,
        y: 0.,
    };
    put(&mut e, row(1.5));
    let path = e.eval(id).outline();
    assert_eq!(path.bounding_box(), Rect::new(0., 0., 550., 100.));
    assert!((path.area().abs() - 40_000.).abs() < 1e-6);
    e.edit_effects(EffectEdit::Remove(0)).unwrap();
    // Overlaps are filled, not cut out.
    put(&mut e, row(0.5));
    let area = e.eval(id).outline().area().abs();
    assert!((area - 25_000.).abs() < 1., "{area}");
    assert!(e.eval(id).hit(e.item(id), p(75., 50.), 0.));
    e.edit_effects(EffectEdit::Remove(0)).unwrap();
    // Around a circle, with a radius that keeps the copies apart.
    let Some(radial) = Effect::all().into_iter().find(|e| e.name() == "Repeat") else {
        panic!()
    };
    put(&mut e, radial);
    let whole = e.eval(id).outline().area().abs();
    assert!((whole - 60_000.).abs() < 1e-6, "{whole}");
    e.command(Command::Set(Field::Effect(0, Param::Count), 9999.));
    assert_eq!(e.item(id).deformers()[0].effect.numbers()[0].1, 64.);
}
#[test]
fn extrude_adds_a_side_that_everything_respects() {
    let mut e = Editor::new(Document::default());
    let id = square(&mut e, 0., 0.);
    let block = Effect::Extrude {
        depth: 50.,
        angle: 0.,
        shade: 0.5,
    };
    put(&mut e, block);
    let e1 = e.eval(id);
    assert!(near(e1.outline(), &e1.path, 1e-9));
    let [side] = e1.sides() else { panic!() };
    let b = side.area.bounding_box();
    assert!((b.x1 - 150.).abs() < 0.1 && b.x0 > 0. && b.x0 < 2., "{b:?}");
    assert_eq!(side.color(0xff8040), 0x804020);
    // Clicks, the marquee and SVG include it.
    assert!(e1.hit(e.item(id), p(130., 50.), 0.));
    assert!(!e1.hit(e.item(id), p(170., 50.), 0.));
    assert!((e1.extent().x1 - 150.).abs() < 0.1);
    let svg = e.svg(None).unwrap();
    assert_eq!(svg.matches("<path").count(), 2);
    assert!(svg.contains("width=\"150"), "{svg}");
    // A see-through front does not show what lies behind it.
    e.command(Command::Set(Field::Opacity(Channel::Fill), 0.5));
    let x0 = e.eval(id).sides()[0].area.bounding_box().x0;
    assert!((x0 - 100.).abs() < 0.1, "{x0}");
    e.undo();
    // Without a fill there is nothing to shade.
    e.command(Command::Fill(None));
    assert!(e.eval(id).sides().is_empty());
    e.undo();
    let before = e.doc().clone();
    e.edit_effects(EffectEdit::Expand).unwrap();
    assert_eq!(e.doc().items().count(), 2);
    let back = e.doc().items().next().unwrap();
    assert_eq!(back.name, format!("{} side", e.item(id).name));
    assert_eq!(e.selected().len(), 2);
    assert!(e.doc().validate().is_ok());
    e.undo();
    assert_eq!(e.doc(), &before);
}
#[test]
fn a_mask_cuts_the_sides() {
    let mut e = Editor::new(Document::default());
    let id = square(&mut e, 0., 0.);
    let block = Effect::Extrude {
        depth: 50.,
        angle: 0.,
        shade: 0.5,
    };
    put(&mut e, block);
    let r = Rect::new(50., 0., 120., 100.);
    add(&mut e, Kind::Rectangle { radius: 0. }, r);
    e.select(Some(id), true);
    e.mask().unwrap();
    let b = e.eval(id).sides()[0].area.bounding_box();
    assert!((b.x1 - 120.).abs() < 0.01, "{b:?}");
    assert!(!e.eval(id).hit(e.item(id), p(135., 50.), 0.));
    assert!(e.svg(None).unwrap().contains("clipPath"));
    e.release_mask().unwrap();
    assert!((e.eval(id).sides()[0].area.bounding_box().x1 - 150.).abs() < 0.1);
}
#[test]
fn every_effect_turns_with_its_item_and_survives_a_file() {
    for effect in Effect::all().into_iter().skip(1) {
        let mut e = Editor::new(Document::default());
        let id = star(&mut e);
        put(&mut e, effect);
        let name = effect.name();
        assert!(e.doc().validate().is_ok(), "{name}");
        let text = serde_json::to_string(e.doc()).unwrap();
        let again: Document = serde_json::from_str(&text).unwrap();
        assert_eq!(&again, e.doc(), "{name}");
        // Two flips are half a turn.
        let shape = e.eval(id).outline().clone();
        let c = e.eval(id).rect.center();
        e.flip(false).unwrap();
        e.flip(true).unwrap();
        let half = Affine::rotate_about(std::f64::consts::PI, c) * shape;
        let turned = e.eval(id).outline();
        let shift = turned.bounding_box().center() - half.bounding_box().center();
        let far = apart(&(Affine::translate(shift) * half), turned);
        assert!(far < 0.1, "{name} {far}");
        e.edit_effects(EffectEdit::Expand).unwrap();
        assert!(e.doc().validate().is_ok(), "{name}");
    }
}
#[test]
fn numbers_of_new_effects_can_be_dragged_and_cancelled() {
    for effect in Effect::all() {
        let mut e = Editor::new(Document::default());
        let id = star(&mut e);
        put(&mut e, effect);
        let before = e.doc().clone();
        let effect = e.item(id).deformers()[0].effect;
        for (param, v) in effect.numbers() {
            let step = if param.relative() { 0.1 } else { 2. };
            e.begin_scrub(Field::Effect(0, param), v);
            e.drag_to(p(step * 3., 0.), false, 0.);
            e.drag_to(p(-step, 0.), false, 0.);
            assert_ne!(e.doc(), &before, "{} {param:?}", effect.name());
            e.cancel();
            assert_eq!(e.doc(), &before);
            e.begin_scrub(Field::Effect(0, param), v);
            e.drag_to(p(-step, 0.), false, 0.);
            e.finish();
            e.undo();
            assert_eq!(e.doc(), &before);
        }
    }
}
/// Distances from an outline to points along another one.
fn gaps(from: &BezPath, to: &BezPath) -> (f64, f64) {
    use kurbo::{ParamCurve, ParamCurveNearest};
    let (mut least, mut most) = (f64::MAX, 0f64);
    for s in to.segments() {
        for k in 0..8 {
            let at = s.eval(k as f64 / 8.);
            let far = from.segments().map(|o| o.nearest(at, 1e-6).distance_sq);
            let far = far.fold(f64::MAX, f64::min).sqrt();
            (least, most) = (least.min(far), most.max(far))
        }
    }
    (least, most)
}
#[test]
fn rounded_offsets_keep_their_distance_everywhere() {
    let flower = Kind::Radial(Radial::default());
    let ring = Affine::scale(0.01)
        * BezPath::from_svg("M0 0H100V100H0ZM30 20L30 80L80 70C80 40 60 20 30 20Z").unwrap();
    for kind in [flower, Kind::Path(ring)] {
        for distance in [-6., -2., 5., 25.] {
            let mut e = Editor::new(Document::default());
            let r = Rect::new(0., 0., 300., 200.);
            let id = add(&mut e, kind.clone(), r);
            let effect = Effect::Offset {
                distance,
                round: true,
            };
            put(&mut e, effect);
            let eval = e.eval(id);
            let (least, most) = gaps(&eval.path, eval.outline());
            assert!(
                least > distance.abs() - 0.1 && most < distance.abs() + 0.1,
                "{distance} {least} {most}"
            );
            assert_eq!(
                eval.outline().area().abs() > eval.path.area().abs(),
                distance > 0.
            );
        }
    }
}
#[test]
fn crowded_copies_become_one_area() {
    let mut e = Editor::new(Document::default());
    let id = add(&mut e, Kind::Ellipse, Rect::new(0., 0., 20., 100.));
    let repeat = Effect::Repeat {
        count: 64,
        radial: true,
        radius: 0.4,
        angle: 360.,
        x: 0.,
        y: 0.,
    };
    put(&mut e, repeat);
    // All points up to the inner ends are inside.
    let i = e.item(id);
    for k in 0..200 {
        let a = k as f64 * 0.1;
        let c = p(10., 90.) + Vec2::new(a.cos(), a.sin()) * (12. + k as f64 * 0.3);
        assert!(e.eval(id).hit(i, c, 0.), "{c:?}")
    }
}

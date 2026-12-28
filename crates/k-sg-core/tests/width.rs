//! The least width of strokes.
use k_sg_core::*;
use kurbo::Shape;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn bar(w: f64, h: f64) -> (Editor, Id) {
    let mut e = Editor::new(Document::default());
    let r = Rect::new(0., 0., w, h);
    e.insert(
        vec![Item::new(Kind::Rectangle { radius: 0. }, r, INK)],
        Vec2::ZERO,
    );
    e.snap = false;
    let id = e.primary().unwrap();
    (e, id)
}
fn least(e: &mut Editor, v: f64) {
    e.command(Command::Set(Field::MinWidth, v))
}
fn bounds(e: &Editor, id: Id) -> Rect {
    e.eval(id).outline().bounding_box()
}
/// How far the outline reaches across at a height.
fn across(e: &Editor, id: Id, y: f64) -> f64 {
    let line = kurbo::Line::new((-500., y), (500., y));
    let hits = e.eval(id).outline().segments();
    let all: Vec<f64> = hits
        .flat_map(|s| s.intersect_line(line).to_vec())
        .map(|h| h.line_t * 1000.)
        .collect();
    let end = |f: fn(f64, f64) -> f64, v| all.iter().copied().fold(v, f);
    end(f64::max, f64::MIN) - end(f64::min, f64::MAX)
}

#[test]
fn a_thin_stroke_grows_without_changing_its_source() {
    let (mut e, id) = bar(4., 200.);
    let before = e.doc().clone();
    least(&mut e, 12.);
    let b = bounds(&e, id);
    assert!((b.width() - 12.).abs() < 0.01 && (b.height() - 200.).abs() < 0.01);
    assert_eq!(e.item(id).rect.width(), 4.);
    assert!(matches!(e.item(id).kind, Kind::Rectangle { .. }));
    assert_eq!(e.hit(p(-3., 100.), 0.01), Some(id));
    e.undo();
    assert_eq!(e.doc(), &before);
}
#[test]
fn dragging_the_number_can_be_cancelled_and_undone() {
    let (mut e, id) = bar(4., 200.);
    let before = e.doc().clone();
    e.begin_scrub(Field::MinWidth, 0.);
    e.drag_to(p(40., 0.), false, 0.);
    e.drag_to(p(10., 0.), false, 0.);
    assert!((bounds(&e, id).width() - 10.).abs() < 0.01);
    e.cancel();
    assert_eq!(e.doc(), &before);
    e.begin_scrub(Field::MinWidth, 0.);
    e.drag_to(p(10., 0.), false, 0.);
    e.finish();
    e.undo();
    assert_eq!(e.doc(), &before);
}
#[test]
fn tips_of_endings_become_blunt_and_the_side_stays_straight() {
    let (mut e, id) = bar(40., 300.);
    for style in SerifStyle::ALL {
        e.clear_serif_edges();
        e.press_serif(p(20., 0.), 1., false, false).unwrap();
        e.finish();
        e.set_serif_style(style).unwrap();
        least(&mut e, 0.);
        let sharp = bounds(&e, id);
        least(&mut e, 8.);
        let blunt = bounds(&e, id);
        assert!(e.eval(id).outline().area().abs() > 0.);
        // The ending keeps its reach.
        let limit = if style == SerifStyle::Harai { 4.5 } else { 0.7 };
        let far = [
            sharp.x0 - blunt.x0,
            sharp.x1 - blunt.x1,
            sharp.y0 - blunt.y0,
            sharp.y1 - blunt.y1,
        ];
        // Curl holds the inner radius fixed and grows outward by the
        // difference between Min width and the preset width.
        let expected = if style == SerifStyle::Curl {
            let growth = 8. - 40. * 0.095;
            [0., -growth, growth, 0.]
        } else {
            [0.; 4]
        };
        assert!(
            far.iter().zip(expected).all(|(v, w)| (v - w).abs() < limit),
            "{} {far:?}",
            style.name()
        );
        // Nothing across is thinner, even close to the end.
        // The blunt end of a sweep is slanted.
        let first = if style == SerifStyle::Harai { 5 } else { 1 };
        for k in first..40 {
            let y = blunt.y0 + k as f64 * 2.;
            assert!(across(&e, id, y) > 7.5, "{} {y}", style.name());
        }
    }
}
#[test]
fn it_is_applied_after_other_effects_and_can_be_expanded() {
    let (mut e, id) = bar(30., 200.);
    e.edit_effects(EffectEdit::Add(Effect::Offset {
        distance: -13.,
        round: false,
    }))
    .unwrap();
    assert!((bounds(&e, id).width() - 4.).abs() < 0.01);
    least(&mut e, 10.);
    assert!((bounds(&e, id).width() - 10.).abs() < 0.01);
    let shown = bounds(&e, id);
    e.edit_effects(EffectEdit::Expand).unwrap();
    assert_eq!(e.item(id).min_width, 0.);
    assert!((e.eval(id).path.bounding_box().width() - shown.width()).abs() < 1e-6);
}
#[test]
fn only_filled_shapes_and_valid_numbers() {
    let (mut e, id) = bar(4., 200.);
    let plain = e.doc().encode().unwrap();
    assert!(!plain.contains("min_width"));
    least(&mut e, -5.);
    assert_eq!(e.item(id).min_width, 0.);
    least(&mut e, 12.);
    let text = e.doc().encode().unwrap();
    assert_eq!(&Document::decode(&text).unwrap(), e.doc());
    assert!(Document::decode(&text.replace("\"min_width\": 12", "\"min_width\": -12")).is_err());
    e.command(Command::Fill(None));
    assert!((bounds(&e, id).width() - 4.).abs() < 1e-9);
}

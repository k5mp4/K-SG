//! The side of a line, and turning lines into shapes.
use k_sg_core::*;
use kurbo::{ParamCurve, ParamCurveNearest};

fn item(kind: Kind, r: Rect, width: f64, align: Align, fill: Option<u32>) -> Item {
    let mut i = Item::new(kind, r, 0);
    i.fill = fill;
    i.stroke = Some(ORANGE);
    i.width = width;
    i.appearance.align = align;
    i.appearance.join = Join::Round;
    i
}
fn editor(i: Item) -> (Editor, Id) {
    let mut e = Editor::default();
    e.insert(vec![i], Vec2::ZERO);
    let id = e.primary().unwrap();
    (e, id)
}
fn kinds() -> Vec<(&'static str, Kind, Rect)> {
    let mut loop_ = BezPath::new();
    loop_.move_to((0., 0.));
    loop_.curve_to((1.4, 1.), (-0.4, 1.), (1., 0.));
    loop_.curve_to((1., 0.4), (0., 0.4), (0., 0.));
    loop_.close_path();
    let flower = Radial {
        count: 6,
        ..Radial::default()
    };
    let star = Radial {
        count: 5,
        inner: 0.4,
        roundness: 0.,
        ..Radial::default()
    };
    let r = Rect::new(20., 30., 220., 230.);
    vec![
        ("rectangle", Kind::Rectangle { radius: 0. }, r),
        ("rounded", Kind::Rectangle { radius: 30. }, r),
        ("circle", Kind::Ellipse, r),
        ("ellipse", Kind::Ellipse, Rect::new(20., 30., 320., 130.)),
        ("super", Kind::Superellipse(4.), r),
        ("flower", Kind::Radial(flower), r),
        ("star", Kind::Radial(star), r),
        ("loop", Kind::Path(loop_), r),
    ]
}
/// Even-odd containment on straight pieces, independent of the editor's own test.
fn flat(path: &BezPath) -> Vec<(Point, Point)> {
    let mut lines = vec![];
    let mut fine = BezPath::new();
    kurbo::flatten(path, 0.01, |el| fine.push(el));
    for s in fine.segments() {
        lines.push((s.start(), s.end()))
    }
    lines
}
fn odd(lines: &[(Point, Point)], q: Point) -> bool {
    lines
        .iter()
        .filter(|(a, b)| {
            (a.y > q.y) != (b.y > q.y) && a.x + (b.x - a.x) * (q.y - a.y) / (b.y - a.y) > q.x
        })
        .count()
        % 2
        == 1
}

/// Compare paint with its definition: distance from the outline and side.
#[test]
fn every_side_covers_what_it_should() {
    let mut bad = vec![];
    for (name, kind, r) in kinds() {
        for align in [Align::Inside, Align::Center, Align::Outside] {
            for width in [3., 24., 130.] {
                let (mut e, id) = editor(item(kind.clone(), r, width, align, None));
                let source = e.eval(id).path.clone();
                let drawn = e.eval(id).stroke_area.clone().unwrap();
                e.outline_stroke().unwrap();
                let shape = e.eval(id).path.clone();
                let mut wrong = [0, 0];
                let (inner, area, outline) = (flat(&source), flat(&drawn), flat(&shape));
                for ix in 0..40 {
                    for iy in 0..40 {
                        let q = Point::new(-130. + ix as f64 * 12.13, -120. + iy as f64 * 11.91);
                        let d = source
                            .segments()
                            .map(|s| s.nearest(q, 1e-3).distance_sq)
                            .fold(f64::INFINITY, f64::min)
                            .sqrt();
                        let reach = if align == Align::Center {
                            width / 2.
                        } else {
                            width
                        };
                        if d < 0.2 || (d - reach).abs() < 0.2 {
                            continue;
                        }
                        let inside = odd(&inner, q);
                        let want = d < reach
                            && match align {
                                Align::Center => true,
                                Align::Inside => inside,
                                Align::Outside => !inside,
                            };
                        wrong[0] += (odd(&area, q) != want) as usize;
                        wrong[1] += (odd(&outline, q) != want) as usize;
                    }
                }
                let anchors = anchor_count(&shape);
                assert!(
                    anchors <= 6 * anchor_count(&source) || name == "loop",
                    "{name} {align:?} {width}: {anchors} anchors"
                );
                if wrong != [0, 0] {
                    bad.push((name, align, width, wrong));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn outlining_keeps_the_fill_and_takes_one_step() {
    let r = Rect::new(20., 30., 220., 130.);
    let mut source = item(
        Kind::Rectangle { radius: 0. },
        r,
        10.,
        Align::Inside,
        Some(INK),
    );
    source.appearance.join = Join::Miter;
    source.appearance.stroke_alpha = 0.5;
    let (mut e, id) = editor(source);
    let before = e.doc().clone();
    assert_eq!(e.outline_stroke(), Ok(1));
    let line = e.primary().unwrap();
    assert_ne!(line, id);
    assert_eq!(
        e.doc().items().map(|i| i.id).collect::<Vec<_>>(),
        [id, line]
    );
    let (fill, shape) = (e.item(id), e.item(line));
    assert_eq!((fill.fill, fill.stroke), (Some(INK), None));
    assert_eq!((shape.fill, shape.stroke), (Some(ORANGE), None));
    assert_eq!(shape.appearance.fill_alpha, 0.5);
    assert_eq!(shape.rect, r);
    // Two rectangles, each with four corners.
    assert_eq!(anchor_count(&e.eval(line).path), 8);
    e.undo();
    assert_eq!(*e.doc(), before);
    e.redo();
    assert_eq!(e.doc().items().count(), 2);
}

#[test]
fn outlining_replaces_line_only_artwork_in_place() {
    let mut e = Editor::default();
    let mut path = BezPath::new();
    path.move_to((0., 0.));
    path.line_to((1., 0.));
    let mut frame = Item::new(Kind::Frame { clip: true }, Rect::new(0., 0., 500., 500.), 0);
    frame.stroke = Some(INK);
    e.insert(vec![frame], Vec2::new(40., 60.));
    let mut lines = vec![];
    for y in [100., 200.] {
        let mut i = item(
            Kind::Path(path.clone()),
            Rect::new(100., y, 300., y + 0.001),
            20.,
            Align::Outside,
            None,
        );
        i.appearance.join = Join::Miter;
        e.insert(vec![i], Vec2::ZERO);
        lines.push(e.primary().unwrap());
    }
    e.select(Some(lines[0]), false);
    e.select(Some(lines[1]), true);
    let boxes: Vec<_> = lines.iter().map(|&id| e.eval(id).rect).collect();
    assert_eq!(e.outline_stroke(), Ok(2));
    for (id, r) in lines.iter().zip(boxes) {
        // An open path has no outside, so its line stays centered.
        let now = e.eval(*id).rect;
        assert!((now.y0 - (r.y0 - 10.)).abs() < 0.01 && (now.y1 - (r.y0 + 10.)).abs() < 0.01);
        assert!((now.x0 - r.x0).abs() < 1e-6 && (now.x1 - r.x1).abs() < 1e-6);
        assert!(e.item(*id).parent.is_some());
    }
    e.undo();
    assert_eq!(e.item(lines[0]).stroke, Some(ORANGE));
    assert!(e.item(lines[0]).fill.is_none());
}

#[test]
fn outlining_needs_a_free_line() {
    let r = Rect::new(0., 0., 100., 100.);
    let mut plain = Item::new(Kind::Ellipse, r, INK);
    let mut e = Editor::default();
    assert!(e.outline_stroke().is_err());
    e.insert(vec![plain.clone()], Vec2::ZERO);
    assert!(e.outline_stroke().is_err());
    plain.stroke = Some(INK);
    e.insert(vec![plain.clone()], Vec2::ZERO);
    let first = e.primary();
    e.insert(vec![plain], Vec2::ZERO);
    e.select(first, true);
    e.pathfinder(Channel::Stroke, Some(Operation::Union))
        .unwrap();
    let before = e.doc().clone();
    assert!(e.outline_stroke().is_err());
    assert_eq!(*e.doc(), before);
}

#[test]
fn the_side_is_saved_exported_and_optional_in_files() {
    let r = Rect::new(0., 0., 100., 100.);
    let kind = Kind::Rectangle { radius: 0. };
    let (mut e, id) = editor(Item::new(kind, r, INK));
    e.command(Command::Stroke(Some(ORANGE)));
    e.command(Command::Set(Field::Width, 10.));
    assert!(!e.doc().encode().unwrap().contains("align"));
    assert!(e.svg(None).unwrap().contains("stroke-width=\"10\""));
    for (align, size) in [(Align::Outside, 120.), (Align::Inside, 100.)] {
        e.command(Command::LineAlign(align));
        assert_eq!(e.eval(id).extent().width().round(), size);
        let text = e.doc().encode().unwrap();
        assert!(text.contains("align"));
        assert_eq!(Document::decode(&text).unwrap(), *e.doc());
        let svg = e.svg(None).unwrap();
        assert!(svg.contains(&format!("width=\"{size}\"")), "{svg}");
        assert_eq!(svg.matches("<path").count(), 2);
        assert_eq!(svg.matches("stroke=\"none\"").count(), 2);
    }
    // Inside only, the line cannot be picked beyond the outline.
    e.command(Command::Fill(None));
    let hit = |e: &Editor, x: f64| e.hit(Point::new(x, 50.), 100.).is_some();
    assert!(hit(&e, 5.) && !hit(&e, -5.));
    e.command(Command::LineAlign(Align::Outside));
    assert!(hit(&e, -5.) && !hit(&e, 5.));
    e.undo();
    assert_eq!(e.item(id).appearance.align, Align::Inside);
}

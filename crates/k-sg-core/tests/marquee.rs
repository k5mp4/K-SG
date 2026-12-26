use k_sg_core::*;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
fn draw(e: &mut Editor, kind: Kind, r: Rect) -> Id {
    e.create(r.origin(), kind, INK);
    e.drag_to(p(r.x1, r.y1), false, 0.);
    e.finish();
    e.primary().unwrap()
}
fn sweep(e: &mut Editor, from: Point, to: Point, shift: bool) {
    e.press(from, 1., shift);
    e.drag_to(from.midpoint(to), shift, 0.);
    e.drag_to(to, shift, 0.);
    assert_eq!(e.marquee(), Some(Rect::from_points(from, to)));
}
const BOX: Kind = Kind::Rectangle { radius: 0. };

#[test]
fn a_marquee_selects_what_it_touches() {
    let mut e = Editor::default();
    let a = draw(&mut e, BOX, Rect::new(0., 0., 100., 100.));
    let b = draw(&mut e, Kind::Ellipse, Rect::new(200., 0., 300., 100.));
    let c = draw(&mut e, BOX, Rect::new(400., 0., 500., 100.));
    let before = e.doc().clone();
    e.mark_saved();
    e.select(None, false);
    sweep(&mut e, p(-20., -20.), p(250., 20.), false);
    e.finish();
    assert_eq!(e.selected(), [a, b]);
    // The bounding box of the ellipse is not enough.
    sweep(&mut e, p(150., -20.), p(205., 5.), false);
    assert!(e.selected().is_empty());
    // It shrinks again while dragging, and Escape restores the old selection.
    e.drag_to(p(450., 50.), false, 0.);
    assert_eq!(e.selected(), [b, c]);
    e.drag_to(p(250., 50.), false, 0.);
    assert_eq!(e.selected(), [b]);
    e.cancel();
    assert_eq!(e.selected(), [a, b]);
    // Shift adds.
    sweep(&mut e, p(350., 50.), p(420., 60.), true);
    e.finish();
    assert_eq!(e.selected(), [a, b, c]);
    // A click on nothing clears the selection.
    e.press(p(350., 200.), 1., false);
    e.finish();
    assert!(e.selected().is_empty());
    assert_eq!(e.doc(), &before);
    assert!(!e.dirty());
}

#[test]
fn a_marquee_starts_inside_an_unselected_frame() {
    let mut e = Editor::default();
    let f = draw(
        &mut e,
        Kind::Frame { clip: true },
        Rect::new(0., 0., 300., 300.),
    );
    let a = draw(&mut e, BOX, Rect::new(100., 100., 200., 200.));
    // Reaches out of the frame, where it is clipped.
    let b = draw(&mut e, BOX, Rect::new(250., 250., 400., 290.));
    assert_eq!(e.item(b).parent, Some(f));
    let before = e.doc().clone();
    e.select(None, false);
    sweep(&mut e, p(50., 50.), p(150., 150.), false);
    e.finish();
    assert_eq!(e.selected(), [a]);
    sweep(&mut e, p(320., 200.), p(380., 320.), false);
    e.finish();
    assert!(e.selected().is_empty());
    // A click selects the frame, and then a drag moves it.
    e.press(p(50., 50.), 1., false);
    e.drag_to(p(51., 50.), false, 0.);
    e.finish();
    assert_eq!(e.selected(), [f]);
    assert_eq!(e.doc(), &before);
    e.press(p(50., 50.), 1., false);
    e.drag_to(p(60., 50.), false, 0.);
    e.finish();
    assert_eq!(e.eval(f).rect.x0, 10.);
    e.undo();
    assert_eq!(e.doc(), &before);
}

#[test]
fn groups_and_hidden_shapes() {
    let mut e = Editor::default();
    let a = draw(&mut e, BOX, Rect::new(0., 0., 100., 100.));
    let b = draw(&mut e, BOX, Rect::new(300., 0., 400., 100.));
    let c = draw(&mut e, BOX, Rect::new(0., 200., 100., 300.));
    e.select(Some(a), false);
    e.select(Some(b), true);
    e.command(Command::Group);
    e.toggle_visible(c);
    e.select(None, false);
    sweep(&mut e, p(-20., -20.), p(50., 250.), false);
    e.finish();
    assert_eq!(e.selected(), [a, b]);
}

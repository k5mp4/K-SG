mod font;
use k_sg_core::*;
use kurbo::Shape;

fn editor() -> Editor {
    font::add();
    let mut e = Editor::new(Document::default());
    e.set_letters(&TextEdit::Font {
        family: "Test".into(),
        style: "Regular".into(),
    })
    .unwrap();
    e.command(Command::Set(Field::FontSize, 100.));
    e
}
fn typed(content: &str) -> (Editor, Id) {
    let mut e = editor();
    e.type_at(Point::new(10., 200.)).unwrap();
    e.type_text(None, content, false, None).unwrap();
    assert!(e.finish_typing());
    let id = e.primary().unwrap();
    (e, id)
}
fn near(a: Rect, b: [f64; 4]) {
    let b = Rect::new(b[0], b[1], b[2], b[3]);
    let off = (a.origin() - b.origin()).hypot() + (a.x1 - b.x1).abs() + (a.y1 - b.y1).abs();
    assert!(off < 1e-6, "{a:?} {b:?}")
}
fn content(e: &Editor, id: Id) -> &str {
    &e.item(id).text().unwrap().content
}

#[test]
fn typing_is_one_step_and_makes_an_outline() {
    let (mut e, id) = typed("Aあ");
    assert_eq!(e.item(id).name, "Aあ");
    near(e.eval(id).rect, [20., 120., 200., 210.]);
    assert!(e.hit(Point::new(50., 170.), 1.).is_some());
    e.undo();
    assert_eq!(e.doc().items().count(), 0);
    e.redo();
    assert_eq!(content(&e, id), "Aあ");
    // Nothing typed leaves nothing behind.
    let kept = e.doc().clone();
    e.type_at(Point::ZERO).unwrap();
    e.type_text(None, " ", false, None).unwrap();
    e.finish_typing();
    assert_eq!(*e.doc(), kept);
    e.undo();
    assert_eq!(e.doc().items().count(), 0);
}
#[test]
fn overlapping_strokes_and_letters_have_no_holes() {
    let (mut e, id) = typed("xo");
    let covered =
        |e: &Editor, x: f64, y: f64| e.eval(id).outline().winding(Point::new(x, y)) % 2 != 0;
    // Where both squares of x lie, and the hole of o.
    assert!(covered(&e, 60., 165.));
    assert!(!covered(&e, 160., 165.));
    // Close letters cover each other.
    e.command(Command::Set(Field::Tracking, -300.));
    near(e.eval(id).rect, [20., 130., 170., 200.]);
    assert!(covered(&e, 95., 165.));
    assert!(!covered(&e, 130., 165.));
}
#[test]
fn numbers_change_the_setting() {
    let (mut e, id) = typed("AA\nB");
    // The font moves both A together.
    near(e.eval(id).rect, [20., 130., 180., 350.]);
    e.set_letters(&TextEdit::Kerning(false)).unwrap();
    near(e.eval(id).rect, [20., 130., 200., 350.]);
    e.command(Command::Set(Field::Leading, 1.));
    e.command(Command::Set(Field::Tracking, 100.));
    near(e.eval(id).rect, [20., 130., 210., 300.]);
    e.set_letters(&TextEdit::Align(TextAlign::Right)).unwrap();
    near(e.eval(id).rect, [-190., 130., 0., 300.]);
    e.set_letters(&TextEdit::Align(TextAlign::Center)).unwrap();
    near(e.eval(id).rect, [-85., 130., 105., 300.]);
    // The size grows around the start of the first line.
    e.command(Command::Set(Field::FontSize, 200.));
    near(e.eval(id).rect, [-180., 60., 200., 400.]);
    assert_eq!(e.item(id).font_size(), Some(200.));
    for _ in 0..6 {
        e.undo()
    }
    near(e.eval(id).rect, [20., 130., 180., 350.]);
}
#[test]
fn scrubbing_a_number_can_be_cancelled_and_undone() {
    let (mut e, id) = typed("AB");
    for (field, start) in [
        (Field::FontSize, 100.),
        (Field::Tracking, 0.),
        (Field::Leading, 1.5),
    ] {
        let before = e.doc().clone();
        e.begin_scrub(field, start);
        e.drag_to(Point::new(30., 0.), false, 0.);
        e.drag_to(Point::new(50., 0.), false, 0.);
        assert_ne!(*e.doc(), before, "{field:?}");
        e.cancel();
        assert_eq!(*e.doc(), before);
        e.begin_scrub(field, start);
        e.drag_to(Point::new(50., 0.), false, 0.);
        e.finish();
        assert_ne!(*e.doc(), before);
        e.undo();
        assert_eq!(*e.doc(), before);
        e.redo();
    }
    assert!(e.item(id).text().is_some());
}
#[test]
fn moved_turned_and_stretched_text_can_be_typed_on() {
    let (mut e, id) = typed("A");
    e.command(Command::Set(Field::X, 120.));
    e.command(Command::Set(Field::W, 40.));
    e.type_in(id, None).unwrap();
    e.type_text(None, "A", false, None).unwrap();
    e.finish_typing();
    // The second letter keeps the place and the width of the first.
    near(e.eval(id).rect, [120., 130., 200., 200.]);
    assert_eq!(content(&e, id), "AA");
    e.set_letters(&TextEdit::Kerning(false)).unwrap();
    near(e.eval(id).rect, [120., 130., 210., 200.]);
    // Mirrored, it grows to the left.
    e.flip(false).unwrap();
    let r = e.eval(id).rect;
    e.type_in(id, None).unwrap();
    e.type_text(None, "A", false, None).unwrap();
    e.finish_typing();
    let after = e.eval(id).rect;
    assert!(
        (after.x1 - r.x1).abs() < 1e-6 && (after.x0 - r.x0 + 50.).abs() < 1e-6,
        "{r:?} {after:?}"
    );
}
#[test]
fn an_input_method_converts_marked_letters() {
    let mut e = editor();
    e.type_at(Point::new(0., 100.)).unwrap();
    e.type_text(None, "A", false, None).unwrap();
    e.type_text(None, "あ", true, None).unwrap();
    assert_eq!(e.typing().unwrap().marked(), Some(1..2));
    assert_eq!(e.typing_view().unwrap().marked.len(), 1);
    // The letters show up before they are converted.
    near(e.eval(e.primary().unwrap()).rect, [10., 20., 190., 110.]);
    e.type_text(None, "ああ", true, Some(1..1)).unwrap();
    assert_eq!(e.typing().unwrap().content(), "Aああ");
    assert_eq!(e.typing().unwrap().caret(), 2);
    e.type_text(None, "字", false, None).unwrap();
    let t = e.typing().unwrap();
    assert_eq!((t.content(), t.marked(), t.caret()), ("A字", None, 2));
    // The conversion is one step, and an ended one leaves nothing.
    e.type_text(None, "あ", true, None).unwrap();
    e.type_text(None, "", false, None).unwrap();
    assert_eq!(e.typing().unwrap().content(), "A字");
    assert!(e.type_undo(false));
    assert_eq!(e.typing().unwrap().content(), "A");
    assert!(e.type_undo(true));
    assert_eq!(e.typing().unwrap().content(), "A字");
    e.finish_typing();
    e.undo();
    assert_eq!(e.doc().items().count(), 0);
}
#[test]
fn keys_move_the_caret() {
    let mut e = editor();
    e.type_at(Point::ZERO).unwrap();
    e.type_text(None, "AB\r\n字ああ", false, None).unwrap();
    let mut key = |k, extend, word| {
        e.type_key(k, extend, word).unwrap();
        let t = e.typing().unwrap();
        (t.caret(), t.range())
    };
    use TextKey::*;
    assert_eq!(key(Left, false, true).0, 4);
    assert_eq!(key(Up, false, false).0, 1);
    assert_eq!(key(Up, false, false).0, 0);
    assert_eq!(key(End, true, false), (2, 0..2));
    assert_eq!(key(Left, false, false).0, 0);
    assert_eq!(key(Down, false, false).0, 3);
    assert_eq!(key(End, false, true).0, 6);
    key(Backspace, false, false);
    key(Home, false, false);
    key(Backspace, false, false);
    let t = e.typing().unwrap();
    assert_eq!((t.content(), t.caret()), ("AB字あ", 2));
    // The pointer finds gaps, and a double click finds words.
    assert_eq!(e.type_index(Point::new(160., -40.)), Some(2));
    e.type_word(Point::new(110., -40.));
    assert_eq!(e.typing().unwrap().range(), 0..2);
    assert!(e.type_hit(Point::new(390., 0.), 1.));
    assert!(!e.type_hit(Point::new(450., 0.), 1.));
}
#[test]
fn spaces_follow_their_letters() {
    let mut e = editor();
    e.type_at(Point::ZERO).unwrap();
    e.type_text(None, "BBB", false, None).unwrap();
    e.type_select(1, 1);
    e.type_space(50.).unwrap();
    e.type_space(50.).unwrap();
    let id = e.primary().unwrap();
    near(e.eval(id).rect, [10., -80., 300., 0.]);
    // Letters in front do not take over the space.
    e.type_text(Some(0..0), "AB", false, None).unwrap();
    e.type_select(3, 3);
    e.type_space(-100.).unwrap();
    near(e.eval(id).rect, [10., -80., 490., 0.]);
    e.type_select(5, 5);
    assert!(e.type_space(10.).is_err());
    assert!(e.type_undo(false));
    near(e.eval(id).rect, [10., -80., 500., 0.]);
}
#[test]
fn edited_points_make_a_plain_path() {
    let (mut e, id) = typed("A");
    e.select_all_anchors();
    assert!(e.nudge_points(Vec2::new(1., 0.), false));
    assert!(e.item(id).text().is_none());
    e.undo();
    assert!(e.item(id).text().is_some());
    e.text_to_path().unwrap();
    assert!(e.item(id).text().is_none());
    e.undo();
    e.type_in(id, None).unwrap();
    e.finish_typing();
    assert!(e.can_redo(), "looking at a text is no change")
}
#[test]
fn letters_split_into_a_group() {
    let (mut e, id) = typed("A字\nB");
    let whole = e.eval(id).rect;
    e.split_text().unwrap();
    assert_eq!(e.doc().items().count(), 3);
    assert_eq!(e.bounds(true), Some(whole));
    let names: Vec<_> = e.doc().items().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["A", "字", "B"]);
    assert!(e.selected_group().is_some());
    e.undo();
    assert_eq!(e.eval(id).rect, whole);
}
#[test]
fn a_file_opens_without_the_font() {
    let (mut e, id) = typed("A");
    e.command(Command::Set(Field::Tracking, 20.));
    let data = e.doc().encode().unwrap();
    let doc = Document::decode(&data).unwrap();
    assert_eq!(doc, *e.doc());
    let doc = Document::decode(&data.replace("\"Test\"", "\"Gone\"")).unwrap();
    let mut other = Editor::new(doc);
    assert_eq!(other.eval(id).rect, e.eval(id).rect);
    other.select(Some(id), false);
    assert_eq!(other.wanted_fonts(), [("Gone".into(), "Regular".into())]);
    assert!(other.type_in(id, None).is_err());
    let kept = other.doc().clone();
    other.command(Command::Set(Field::Tracking, 90.));
    assert_eq!(*other.doc(), kept);
    // A size needs no font, and another font brings the letters back.
    other.command(Command::Set(Field::FontSize, 50.));
    other
        .set_letters(&TextEdit::Font {
            family: "Test".into(),
            style: "Regular".into(),
        })
        .unwrap();
    assert!(other.type_in(id, None).is_ok());
    // Broken numbers are refused.
    assert!(Document::decode(&data.replace("\"leading\": 1.5", "\"leading\": 99.0")).is_err());
}
#[test]
fn unknown_letters_are_reported() {
    let (e, _) = typed("A猫Z猫");
    assert_eq!(e.missing_letters(), ['猫', 'Z']);
    let mut e = editor();
    e.type_at(Point::ZERO).unwrap();
    let long = "A".repeat(Text::MANY + 1);
    assert!(e.type_text(None, &long, false, None).is_err());
    assert_eq!(e.typing().unwrap().content(), "");
    assert!(add_font("Broken", "Regular", vec![0; 64], 0).is_err());
}
#[test]
fn texts_in_frames_and_copies_can_be_changed() {
    let mut e = editor();
    e.create(Point::new(1000., 0.), Kind::Frame { clip: true }, 0xffffff);
    e.drag_to(Point::new(1500., 500.), false, 0.);
    e.finish();
    e.type_at(Point::new(1100., 200.)).unwrap();
    e.type_text(None, "A", false, None).unwrap();
    e.finish_typing();
    let id = e.primary().unwrap();
    assert!(e.item(id).parent.is_some());
    near(e.eval(id).rect, [1110., 130., 1190., 200.]);
    assert_eq!(e.text_at(Point::new(1150., 150.), 1.), Some(id));
    // Every copy of a part changes along.
    e.make_part().unwrap();
    e.command(Command::Duplicate);
    let copy = e.primary().unwrap();
    assert_ne!(copy, id);
    let member = e.selected()[0];
    e.type_in(member, None).unwrap();
    e.type_text(None, "B", false, None).unwrap();
    e.finish_typing();
    let all: Vec<_> = e.doc().items().filter_map(|i| i.text()).collect();
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|t| t.content == "AB"), "{all:?}");
    e.undo();
    let mut all = e.doc().items().filter_map(|i| i.text());
    assert!(all.all(|t| t.content == "A"))
}

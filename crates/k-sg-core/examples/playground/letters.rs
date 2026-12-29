//! Browser adapters for the Text tool. Places go in and out in UTF-16 units,
//! as the browser counts them. Fonts come from the page.
use super::{studio::point, *};

thread_local! {
    static FONT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}
/// Room for the file of a font. `addFont` takes it.
#[unsafe(no_mangle)]
pub extern "C" fn font(len: usize) -> *mut u8 {
    FONT.with_borrow_mut(|v| {
        *v = vec![0; len];
        v.as_mut_ptr()
    })
}

/// How letters are set, also while nothing is selected.
pub fn numbers(e: &Editor) -> Vec<studio::Number> {
    let (text, size) = e.letters();
    let mut out = vec![
        (Field::FontSize, "Text", "Size", size, 0.5),
        (Field::Leading, "Text", "Leading", text.leading, 0.01),
        (
            Field::Tracking,
            "Text",
            "Tracking",
            text.tracking * 1000.,
            1.,
        ),
    ];
    for (k, axis) in font_axes(&text.family, &text.style).iter().enumerate() {
        let value = text.axes.get(&axis.tag).copied().unwrap_or(axis.default);
        let name = match axis.label() {
            "Weight" => "Weight",
            "Width" => "Width",
            _ => "Axis",
        };
        let step = ((axis.max - axis.min) / 200.).max(0.011);
        out.push((Field::FontAxis(k), "Text", name, value, step))
    }
    out
}
pub fn panel(e: &Editor) -> Value {
    let (text, _) = e.letters();
    let lettered = |&id: &Id| e.item(id).text().is_some();
    let typing = e.typing().zip(e.typing_view()).map(|(t, view)| {
        let range = t.range();
        let from = t.marked().map_or(t.caret(), |m| m.start);
        json!({
            "content":t.content(),"range":[t.to_utf16(range.start),t.to_utf16(range.end)],
            "backward":!range.is_empty()&&t.caret()==range.start,
            "caret":view.caret.map(point),
            "selected":view.selected.iter().map(|q|q.map(point)).collect::<Vec<_>>(),
            "marked":view.marked.iter().map(|l|l.map(point)).collect::<Vec<_>>(),
            // Where the candidates of an input method belong.
            "start":e.caret_at(from).map(|l|l.map(point)),
        })
    });
    json!({
        "chosen":e.selected().iter().any(lettered),
        "family":text.family,"style":text.style,"align":format!("{:?}",text.align),
        "kerning":text.kerning,"proportional":text.proportional,"ligatures":text.ligatures,
        "missing":e.missing_letters().iter().take(12).collect::<String>(),
        "ready":has_font(&text.family,&text.style),"wanted":e.wanted_fonts(),"typing":typing,
    })
}

/// The font that is not there yet, before a text can be typed.
fn wait(text: &Text, fresh: bool) -> Option<Value> {
    (!has_font(&text.family, &text.style))
        .then(|| json!({"wait":[text.family,text.style],"fresh":fresh}))
}
fn enter(e: &mut Editor, id: Id, at: Option<Point>) -> Result<Value, String> {
    let Some(text) = e.item(id).text() else {
        return Err("文字を選択してください".into());
    };
    if let Some(wait) = wait(text, false) {
        return Ok(wait);
    }
    e.type_in(id, at)?;
    Ok(json!({"drag":at.is_some()}))
}
/// A click with the Text tool, as in the native editor.
fn press(e: &mut Editor, at: Point, z: f64, clicks: usize, shift: bool) -> Result<Value, String> {
    if e.type_hit(at, z) {
        match clicks {
            0 | 1 => e.type_press(at, shift),
            2 => e.type_word(at),
            _ => {
                let count = e.typing().map_or(0, Typing::count);
                e.type_select(0, count)
            }
        }
        return Ok(json!({"drag":clicks<2}));
    }
    let done = e.typing().is_some_and(|t| !t.content().trim().is_empty());
    e.finish_typing();
    if let Some(id) = e.text_at(at, z) {
        return enter(e, id, Some(at));
    }
    if !done {
        if let Some(wait) = wait(&e.letters().0, true) {
            return Ok(wait);
        }
        e.type_at(at)?
    }
    Ok(json!({"drag":false}))
}
fn key(name: &str) -> Option<TextKey> {
    Some(match name {
        "arrowleft" => TextKey::Left,
        "arrowright" => TextKey::Right,
        "arrowup" => TextKey::Up,
        "arrowdown" => TextKey::Down,
        "home" => TextKey::Home,
        "end" => TextKey::End,
        "backspace" => TextKey::Backspace,
        "delete" => TextKey::Delete,
        _ => return None,
    })
}
/// Commands of the Text tool. None if it is not one of them.
pub fn run(e: &mut Editor, op: &str, args: &Value) -> Option<Result<Value, String>> {
    let word = |k: usize| args[k].as_str().unwrap_or_default();
    let number = |k: usize| args[k].as_f64().unwrap_or_default();
    let flag = |k: usize| args[k] == true;
    let count = args[1].as_u64().unwrap_or_default() as usize;
    let at = Point::new(number(2), number(3));
    let z = args[4].as_f64().unwrap_or(1.);
    let place = |e: &Editor, k: usize| {
        let at = args[k].as_u64()? as usize;
        Some(e.typing()?.from_utf16(at))
    };
    let result = match op {
        "addFont" => {
            let data = FONT.take();
            add_font(word(1), word(2), data, 0)
        }
        "content" => return Some(Ok(json!(e.letters().0.content))),
        "typePress" => return Some(press(e, at, z, count, flag(5))),
        "typeIn" => return Some(enter(e, count as Id, None)),
        "typeOver" => {
            let id = e.text_at(at, z);
            return Some(id.map_or(Ok(Value::Null), |id| enter(e, id, Some(at))));
        }
        "typeDrag" => {
            e.type_press(at, true);
            Ok(())
        }
        // Text, whether it is marked, the caret in it, and the range to replace.
        "typeText" => {
            let text = word(1);
            let inside = |k: usize| {
                let mut at = 0;
                let end = args[k].as_u64()? as usize;
                let fits = |c: &char| {
                    at += c.len_utf16();
                    at <= end
                };
                Some(text.chars().take_while(fits).count())
            };
            let caret = inside(3).zip(inside(4)).map(|(a, b)| a..b);
            let range = place(e, 5).zip(place(e, 6)).map(|(a, b)| a..b);
            e.type_text(range, text, flag(2), caret)
        }
        "typeSelect" => {
            if let Some((anchor, caret)) = place(e, 1).zip(place(e, 2)) {
                e.type_select(anchor, caret)
            }
            Ok(())
        }
        "typeAll" => {
            let all = e.typing().map_or(0, Typing::count);
            e.type_select(0, all);
            Ok(())
        }
        "typeKey" => match key(word(1)) {
            Some(key) => e.type_key(key, flag(2), flag(3)),
            None => Ok(()),
        },
        "typeSpace" => e.type_space(args[1].as_f64().unwrap_or_default()),
        "typeUndo" => return Some(Ok(json!(e.type_undo(flag(1))))),
        "typeEnd" => return Some(Ok(json!(e.finish_typing()))),
        "font" => e.set_letters(&TextEdit::Font {
            family: word(1).into(),
            style: word(2).into(),
        }),
        "letters" => {
            let on = flag(2);
            let edit = match word(1) {
                "Left" => TextEdit::Align(TextAlign::Left),
                "Center" => TextEdit::Align(TextAlign::Center),
                "Right" => TextEdit::Align(TextAlign::Right),
                "Kerning" => TextEdit::Kerning(on),
                "Tight kana" => TextEdit::Proportional(on),
                _ => TextEdit::Ligatures(on),
            };
            e.set_letters(&edit)
        }
        "textToPath" => e.text_to_path(),
        "splitText" => e.split_text(),
        "skeleton" => e.skeleton(),
        "separate" => e.separate_uroko(),
        _ => return None,
    };
    Some(result.map(|()| json!(true)).map_err(Into::into))
}

#[cfg(test)]
#[path = "../../tests/font/mod.rs"]
mod font_file;
#[cfg(test)]
mod tests {
    use super::*;

    fn send(e: &mut Editor, args: Value) -> Value {
        run(e, args[0].as_str().unwrap(), &args).unwrap().unwrap()
    }
    #[test]
    fn typing_waits_for_the_font_and_is_one_step() {
        let mut e = Editor::default();
        let press = json!(["typePress", 1, 40, 90, 1]);
        send(&mut e, json!(["font", "Later", "Regular"]));
        assert_eq!(
            send(&mut e, press.clone()),
            json!({"wait":["Later","Regular"],"fresh":true})
        );
        assert!(e.typing().is_none());
        let data = font_file::build();
        font(data.len());
        FONT.with_borrow_mut(|v| v.copy_from_slice(&data));
        send(&mut e, json!(["addFont", "Later", "Regular"]));
        assert_eq!(send(&mut e, press), json!({"drag":false}));
        send(&mut e, json!(["typeText", "あ", true, 1, 1]));
        assert_eq!(panel(&e)["typing"]["marked"].as_array().unwrap().len(), 1);
        send(&mut e, json!(["typeText", "字", false]));
        // One character of two units comes before the replaced one.
        send(&mut e, json!(["typeText", "😀B", false, null, null, 0, 0]));
        send(&mut e, json!(["typeText", "A", false, null, null, 2, 3]));
        let state = panel(&e);
        assert_eq!(state["typing"]["content"], "😀A字");
        assert_eq!(state["typing"]["range"], json!([3, 3]));
        assert_eq!(state["missing"], "😀");
        send(&mut e, json!(["typeKey", "backspace", false, false]));
        assert_eq!(e.typing().unwrap().content(), "😀字");
        assert_eq!(send(&mut e, json!(["typeUndo", false])), true);
        assert_eq!(e.typing().unwrap().content(), "😀A字");
        send(&mut e, json!(["typeEnd"]));
        assert_eq!(panel(&e)["chosen"], true);
        e.undo();
        assert_eq!(e.doc(), &Document::default());
        assert!(!e.can_undo());
    }
    #[test]
    fn numbers_reach_texts_to_come_and_selected_ones() {
        font_file::add();
        let mut e = Editor::default();
        send(&mut e, json!(["font", "Test", "Regular"]));
        let size = |e: &Editor| {
            let all = studio::numbers(e);
            let k = all.iter().position(|n| n.0 == Field::FontSize).unwrap();
            (k, all[k].3)
        };
        for value in [30., 50.] {
            let set = json!(["set", size(&e).0, value]);
            studio::run(&mut e, &set).unwrap();
            assert_eq!(size(&e).1, value);
            if e.selected().is_empty() {
                send(&mut e, json!(["typePress", 1, 40, 90, 1]));
                send(&mut e, json!(["typeText", "AB", false]));
                send(&mut e, json!(["typeEnd"]));
            }
        }
        assert_eq!(e.item(e.primary().unwrap()).font_size(), Some(50.));
        send(&mut e, json!(["splitText"]));
        assert_eq!(e.selected().len(), 2);
    }
}

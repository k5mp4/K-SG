//! The Text tool: installed fonts, typing with an input method, and its panel.
use super::*;
use crate::workspace::tip;
use fontdb::{Database, ID, Language, Stretch, Style};
use gpui::{
    ClipboardItem, Div, ElementInputHandler, EntityInputHandler, Stateful, UTF16Selection,
    UniformListScrollHandle, div, rgb, rgba, uniform_list,
};
use std::{
    collections::{BTreeMap, HashSet},
    ops::Range,
    sync::OnceLock,
};

/// One step of the spaces between letters, in thousandths of the size.
const SPACE: f64 = 10.;
/// Fonts for new texts, the first one that is installed.
const FIRST: [&str; 6] = [
    "Yu Gothic",
    "Noto Sans JP",
    "Meiryo",
    "BIZ UDPGothic",
    "Segoe UI",
    "Arial",
];

#[derive(Clone, Debug, PartialEq)]
pub enum LetterStep {
    /// Show or hide the list of fonts.
    Pick,
    Family(String),
    Style(String),
    Set(TextEdit),
    MakePath,
    Split,
    Skeleton,
    Separate,
}
pub struct Family {
    /// How texts and the system call it.
    pub name: String,
    /// How the list calls it.
    pub label: String,
    /// Names of the styles, from light to heavy.
    pub styles: Vec<(String, ID)>,
}
impl Family {
    /// The style of the same name, or else the plainest one.
    fn like(&self, style: &str) -> &str {
        let named = |n: &str| self.styles.iter().find(|s| s.0 == n);
        let found = [style, "Regular", "Medium", "Light"]
            .into_iter()
            .find_map(named);
        &found.unwrap_or(&self.styles[0]).0
    }
}
pub struct Book {
    db: Database,
    pub families: Vec<Family>,
}
static BOOK: OnceLock<Book> = OnceLock::new();

/// The installed fonts. Reading them all takes a moment, once.
pub fn book() -> &'static Book {
    BOOK.get_or_init(|| {
        let mut db = Database::new();
        db.load_system_fonts();
        let mut all: BTreeMap<String, (String, Vec<_>)> = BTreeMap::new();
        for face in db.faces() {
            let Some((name, _)) = face.families.first() else {
                continue;
            };
            let local = face
                .families
                .iter()
                .find(|f| f.1 == Language::Japanese_Japan);
            let entry = all.entry(name.clone()).or_default();
            entry.0 = local.map_or(name, |f| &f.0).clone();
            let italic = face.style != Style::Normal;
            let order = (face.stretch.to_number(), face.weight.0, italic);
            let style = style_name(face.weight.0, face.stretch, italic);
            entry.1.push((order, style, face.id))
        }
        let mut families: Vec<_> = all
            .into_iter()
            .map(|(name, (label, mut styles))| {
                styles.sort_by_key(|s| s.0);
                // The same style may be installed twice.
                styles.dedup_by(|a, b| a.1 == b.1);
                Family {
                    name,
                    label,
                    styles: styles.into_iter().map(|(_, s, id)| (s, id)).collect(),
                }
            })
            .collect();
        // Japanese names first.
        families.sort_by_key(|f| (f.label == f.name, f.label.to_lowercase()));
        Book { db, families }
    })
}
fn style_name(weight: u16, stretch: Stretch, italic: bool) -> String {
    let weight = match weight {
        100 => "Thin",
        200 => "ExtraLight",
        300 => "Light",
        350 => "DemiLight",
        400 => "Regular",
        500 => "Medium",
        600 => "SemiBold",
        700 => "Bold",
        800 => "ExtraBold",
        900 => "Black",
        other => return format!("W{other}{}", if italic { " Italic" } else { "" }),
    };
    let stretch = match stretch {
        Stretch::Normal => "",
        Stretch::UltraCondensed | Stretch::ExtraCondensed => "ExtraCondensed",
        Stretch::Condensed => "Condensed",
        Stretch::SemiCondensed => "SemiCondensed",
        Stretch::SemiExpanded => "SemiExpanded",
        _ => "Expanded",
    };
    let slope = if italic { "Italic" } else { "" };
    let words: Vec<_> = [stretch, weight, slope]
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect();
    match words[..] {
        [_, _] | [_, _, _] if weight == "Regular" => {
            let rest: Vec<_> = words.into_iter().filter(|w| *w != weight).collect();
            rest.join(" ")
        }
        _ => words.join(" "),
    }
}
impl Book {
    pub fn family(&self, name: &str) -> Option<&Family> {
        self.families.iter().find(|f| f.name == name)
    }
    /// Give a font to the core, if it is installed.
    fn load(&self, family: &str, style: &str) -> Result<(), &'static str> {
        const GONE: &str = "この書体はインストールされていません";
        if has_font(family, style) {
            return Ok(());
        }
        let known = self.family(family).ok_or(GONE)?;
        let id = known.styles.iter().find(|s| s.0 == style).ok_or(GONE)?.1;
        let read = |data: &[u8], index| add_font(family, style, data.to_vec(), index);
        self.db.with_face_data(id, read).ok_or(GONE)?
    }
}

/// One line of input in a panel or for a name. Letters before the caret may
/// still be converted.
#[derive(Default)]
pub struct Entry {
    pub text: String,
    /// All places are counted in bytes.
    marked: usize,
    caret: usize,
    /// The other end of what is selected.
    anchor: usize,
}
#[derive(Default)]
pub struct Letters {
    /// The list of fonts is open, and keys go to its search.
    search: Option<Entry>,
    list: UniformListScrollHandle,
    /// A drag selects typed letters.
    pub selecting: bool,
    /// Fonts that are not installed.
    gone: HashSet<(String, String)>,
}
impl From<String> for Entry {
    fn from(text: String) -> Self {
        let end = text.len();
        Self {
            text,
            marked: 0,
            caret: end,
            anchor: end,
        }
    }
}
impl Entry {
    pub(crate) fn put(&mut self, text: &str, marked: bool) {
        if self.marked > 0 {
            self.anchor = self.caret - self.marked
        }
        self.erase();
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        self.text.insert_str(self.caret, &text);
        self.caret += text.len();
        self.anchor = self.caret;
        self.marked = if marked { text.len() } else { 0 }
    }
    /// Remove what is selected. False if that is nothing.
    fn erase(&mut self) -> bool {
        let chosen = self.chosen();
        self.text.replace_range(chosen.clone(), "");
        (self.caret, self.anchor) = (chosen.start, chosen.start);
        !chosen.is_empty()
    }
    pub fn pop(&mut self) {
        let left = self.marked;
        if !self.erase()
            && let Some(c) = self.text[..self.caret].chars().next_back()
        {
            self.anchor = self.caret - c.len_utf8();
            self.erase();
            self.marked = left.saturating_sub(c.len_utf8())
        }
    }
    pub fn caret(&self) -> usize {
        self.caret
    }
    pub fn chosen(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }
    pub fn marked(&self) -> Range<usize> {
        self.caret - self.marked..self.caret
    }
    pub fn choose_all(&mut self) {
        self.marked = 0;
        (self.anchor, self.caret) = (0, self.text.len())
    }
    pub fn go(&mut self, at: usize, extend: bool) {
        self.marked = 0;
        self.caret = at.min(self.text.len());
        if !extend {
            self.anchor = self.caret
        }
    }
    /// Keys that move the caret or remove what follows it.
    pub fn key(&mut self, key: &str, extend: bool) -> bool {
        let chosen = self.chosen();
        let step = !extend && !chosen.is_empty();
        let next = self.text[self.caret..].chars().next();
        let after = self.caret + next.map_or(0, char::len_utf8);
        let to = match key {
            "left" if step => chosen.start,
            "right" if step => chosen.end,
            "left" => {
                let last = self.text[..self.caret].chars().next_back();
                self.caret - last.map_or(0, char::len_utf8)
            }
            "right" => after,
            "home" | "up" => 0,
            "end" | "down" => self.text.len(),
            "delete" => {
                if chosen.is_empty() {
                    self.anchor = after
                }
                self.erase();
                return true;
            }
            _ => return false,
        };
        self.go(to, extend);
        true
    }
    /// The text with its caret, for lines that show nothing else.
    pub fn shown(&self) -> String {
        let (a, b) = self.text.split_at(self.caret);
        format!("{a}│{b}")
    }
    /// Whole characters within a length in bytes.
    pub(crate) fn shorten(&mut self, most: usize) {
        while self.text.len() > most {
            self.pop();
        }
    }
    fn found(&self) -> Vec<&'static Family> {
        let key = self.text.trim().to_lowercase();
        let hit = |f: &&Family| {
            f.name.to_lowercase().contains(&key) || f.label.to_lowercase().contains(&key)
        };
        book().families.iter().filter(hit).collect()
    }
}
/// Read the installed fonts in the background, so that the tool opens at once.
pub fn read_ahead() {
    std::thread::spawn(book);
}
impl Studio {
    /// Fonts for texts that may change now. Missing ones are looked up once.
    pub(crate) fn load_fonts(&mut self) {
        for (family, style) in self.editor.wanted_fonts() {
            let key = (family, style);
            if !self.letters.gone.contains(&key) && book().load(&key.0, &key.1).is_err() {
                self.letters.gone.insert(key);
            }
        }
    }
    pub(crate) fn prepare_letters(&mut self) {
        let (text, _) = self.editor.letters();
        if text.family.is_empty()
            && let Some(family) = FIRST
                .iter()
                .find_map(|n| book().family(n))
                .or(book().families.first())
        {
            let _ = self.set_font(family, "Regular");
        }
        self.load_fonts()
    }
    fn set_font(&mut self, family: &Family, style: &str) -> Result<(), &'static str> {
        let style = family.like(style);
        book().load(&family.name, style)?;
        // Numbers of other texts that change along need their font too.
        self.editor.set_letters(&TextEdit::Font {
            family: family.name.clone(),
            style: style.into(),
        })
    }
    pub(crate) fn letter_step(&mut self, step: LetterStep) -> Result<(), &'static str> {
        self.load_fonts();
        let now = self.editor.letters().0;
        match step {
            LetterStep::Pick => {
                let open = self.letters.search.is_none();
                self.letters.search = open.then(Entry::default);
                let families = &book().families;
                if let Some(k) = families.iter().position(|f| f.name == now.family) {
                    let middle = gpui::ScrollStrategy::Center;
                    self.letters.list.scroll_to_item(k, middle)
                }
                Ok(())
            }
            LetterStep::Family(name) => {
                let family = book().family(&name).ok_or("この書体は使えません")?;
                self.set_font(family, &now.style)
            }
            LetterStep::Style(style) => {
                let family = book().family(&now.family).ok_or("この書体は使えません")?;
                self.set_font(family, &style)
            }
            LetterStep::Set(edit) => self.editor.set_letters(&edit),
            LetterStep::MakePath => self.editor.text_to_path(),
            LetterStep::Split => self.editor.split_text(),
            LetterStep::Skeleton => self.editor.skeleton(),
            LetterStep::Separate => self.editor.separate_uroko(),
        }
    }
    /// Whether a command leaves the caret where it is.
    pub(crate) fn goes_on_typing(&self, a: &Action) -> bool {
        self.editor.typing().is_some()
            && matches!(
                a,
                Action::Letters(
                    LetterStep::Pick
                        | LetterStep::Family(_)
                        | LetterStep::Style(_)
                        | LetterStep::Set(_)
                ) | Action::Zoom(_)
                    | Action::Fit(_)
                    | Action::Palette
                    | Action::Grid
                    | Action::Theme
            )
    }
    /// While typing, Undo takes back single steps of it first.
    pub(crate) fn typing_undo(&mut self, a: &Action) -> bool {
        match a {
            Action::Undo => self.editor.type_undo(false),
            Action::Redo => self.editor.type_undo(true),
            _ => false,
        }
    }
    pub(crate) fn type_in(&mut self, id: Id, at: Option<Point>) {
        if let Some(text) = self.editor.item(id).text() {
            let _ = book().load(&text.family, &text.style);
        }
        self.hover = None;
        self.hot = None;
        match self.editor.type_in(id, at) {
            Ok(()) => {
                self.tool = Tool::Text;
                self.note.clear()
            }
            Err(msg) => self.note = msg.into(),
        }
    }
    /// The panel's line that takes the characters of the keyboard.
    fn entry(&self) -> Option<&Entry> {
        self.rename.as_ref().or(self.letters.search.as_ref())
    }
    /// Drop what is typed into a panel, before that is closed.
    pub(crate) fn leave_fields(&mut self) {
        self.number = None;
        self.letters.search = None;
        if self.ornaments.naming.take().is_some() {
            self.rename = None
        }
    }
    /// Give characters to that line. False if there is none.
    fn put_entry(&mut self, text: &str, marked: bool) -> bool {
        if let Some(name) = &mut self.rename {
            name.put(text, marked);
            name.shorten(120)
        } else if let Some(search) = &mut self.letters.search {
            search.put(text, marked);
            let top = gpui::ScrollStrategy::Top;
            self.letters.list.scroll_to_item(0, top)
        } else {
            return false;
        }
        true
    }
    pub(crate) fn press_letters(&mut self, q: Point, e: &MouseDownEvent, cx: &mut Context<Self>) {
        if self.editor.typing().is_some_and(|t| t.marked().is_some()) {
            // What is shown stays, and must not come again at the new place.
            self.editor.type_unmark();
            cx.spawn(async |_, _| ime::cancel()).detach()
        }
        self.letters.search = None;
        let z = self.camera.zoom;
        if self.editor.type_hit(q, z) {
            match e.click_count {
                1 => {
                    self.editor.type_press(q, e.modifiers.shift);
                    self.letters.selecting = true
                }
                2 => self.editor.type_word(q),
                _ => self.select_letters(),
            }
            return;
        }
        let typed = |t: &Typing| !t.content().trim().is_empty();
        let done = self.editor.typing().is_some_and(typed);
        self.editor.finish_typing();
        if let Some(id) = self.editor.text_at(q, z) {
            self.type_in(id, Some(q));
            self.letters.selecting = self.editor.typing().is_some()
        } else if !done {
            self.prepare_letters();
            if let Err(msg) = self.editor.type_at(q) {
                self.note = msg.into()
            }
        }
    }
    fn select_letters(&mut self) {
        let count = self.editor.typing().map_or(0, Typing::count);
        self.editor.type_select(0, count)
    }
    fn letters_done(&mut self, result: Result<(), &'static str>) {
        match result {
            Ok(()) => self.note.clear(),
            Err(msg) => self.note = msg.into(),
        }
    }
    /// What an input method does, for scripts.
    pub(crate) fn type_scripted(&mut self, text: &str, marked: bool) {
        if !self.put_entry(text, marked) {
            let result = self.editor.type_text(None, text, marked, None);
            self.letters_done(result)
        }
    }
    /// A font for scripts, which must look alike on every computer.
    pub(crate) fn script_font(&mut self, serif: bool, style: &str) -> Result<(), &'static str> {
        let names = if serif {
            ["Yu Mincho", "BIZ UDPMincho", "MS PMincho"]
        } else {
            ["Yu Gothic", "BIZ UDPGothic", "Meiryo"]
        };
        let family = names.iter().find_map(|n| book().family(n));
        self.set_font(family.ok_or("日本語の書体がありません")?, style)
    }
    fn search_key(&mut self, key: &str) -> bool {
        let Some(search) = &mut self.letters.search else {
            return false;
        };
        match key {
            "escape" => self.letters.search = None,
            "backspace" => {
                search.pop();
            }
            "enter" | "up" | "down" => {
                let now = self.editor.letters().0.family;
                let found = search.found();
                let at = found.iter().position(|f| f.name == now);
                let next = match (key, at) {
                    ("enter", _) | (_, None) => 0,
                    ("up", Some(k)) => k.saturating_sub(1),
                    (_, Some(k)) => (k + 1).min(found.len().saturating_sub(1)),
                };
                if let Some(family) = found.get(next) {
                    let result = self.letter_step(LetterStep::Family(family.name.clone()));
                    self.letters_done(result);
                    let place = gpui::ScrollStrategy::Center;
                    self.letters.list.scroll_to_item(next, place);
                    if key == "enter" {
                        self.letters.search = None
                    }
                }
            }
            _ => return false,
        }
        true
    }
    /// Keys while typing. Plain characters go on to the input method, which
    /// hands them back to `replace_text_in_range`.
    pub(crate) fn letter_key(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let searching = self.letters.search.is_some();
        if self.editor.typing().is_none() && !searching {
            return false;
        }
        let key = e.keystroke.key.as_str();
        let m = e.keystroke.modifiers;
        // Both together make characters on many keyboards.
        let ctrl = (m.control || m.platform) && !m.alt;
        if searching && !ctrl {
            if self.search_key(key) {
                cx.stop_propagation();
                cx.notify()
            }
            return true;
        }
        let arrow = |key: &str| {
            Some(match key {
                "left" => TextKey::Left,
                "right" => TextKey::Right,
                "up" => TextKey::Up,
                "down" => TextKey::Down,
                "home" => TextKey::Home,
                "end" => TextKey::End,
                "backspace" => TextKey::Backspace,
                "delete" => TextKey::Delete,
                _ => return None,
            })
        };
        let result = match key {
            "escape" => {
                self.editor.finish_typing();
                self.tool = Tool::Select;
                self.leave_tools();
                Ok(())
            }
            "enter" if ctrl => {
                self.editor.finish_typing();
                self.tool = Tool::Select;
                self.leave_tools();
                Ok(())
            }
            "enter" => self.editor.type_text(None, "\n", false, None),
            "left" | "right" if m.alt => {
                let step = if m.shift { 5. * SPACE } else { SPACE };
                let sign = if key == "left" { -1. } else { 1. };
                self.editor.type_space(sign * step)
            }
            "tab" => Ok(()),
            "a" if ctrl => {
                self.select_letters();
                Ok(())
            }
            "c" | "x" if ctrl => {
                let Some(t) = self.editor.typing() else {
                    return true;
                };
                let range = t.range();
                if !range.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(t.slice(range)));
                    if key == "x" {
                        let _ = self.editor.type_text(None, "", false, None);
                    }
                }
                Ok(())
            }
            "v" if ctrl => {
                let text = cx.read_from_clipboard().and_then(|c| c.text());
                let text = text.unwrap_or_default();
                self.editor.type_text(None, &text, false, None)
            }
            "z" | "y" if ctrl => {
                let redo = key == "y" || m.shift;
                cx.stop_propagation();
                self.act(if redo { Action::Redo } else { Action::Undo }, w, cx);
                return true;
            }
            "s" | "e" | "o" | "n" if ctrl => {
                // Commands for the whole file end typing first.
                self.letters.search = None;
                return false;
            }
            _ => match arrow(key) {
                Some(k) => self.editor.type_key(k, m.shift, ctrl),
                None if ctrl => Ok(()),
                None => return true,
            },
        };
        self.letters_done(result);
        cx.stop_propagation();
        cx.notify();
        true
    }
    pub(crate) fn on_window(&self, p: Point) -> Point {
        self.view.center() + self.camera.screen(p).to_vec2()
    }
    pub(crate) fn accepts_text(&self) -> bool {
        self.hex.is_none()
            && self.number.is_none()
            && (self.editor.typing().is_some() || self.entry().is_some())
    }
    /// Listen to the input method in this frame.
    pub(crate) fn listen(&self, b: Bounds<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        if self.accepts_text() {
            let handler = ElementInputHandler::new(b, cx.entity());
            w.handle_input(&self.focus, handler, cx)
        }
    }
    pub(crate) fn draw_letters(&self, w: &mut Window, map: impl Fn(Point) -> Point + Copy) {
        let accent = self.theme().accent;
        let Some(view) = self.editor.typing_view() else {
            for &id in self.editor.selected() {
                let path = self.editor.eval(id).outline();
                paint::path(w, path, map, Some(1.35), accent)
            }
            return;
        };
        for corners in view.selected {
            let mut area = BezPath::new();
            area.move_to(corners[0]);
            corners[1..].iter().for_each(|&p| area.line_to(p));
            area.close_path();
            if let Some(shape) = paint::build(&area, map, None) {
                w.paint_path(shape, rgba((accent << 8) | 60))
            }
        }
        let line = |[a, b]: [Point; 2]| {
            let mut line = BezPath::new();
            line.move_to(a);
            line.line_to(b);
            line
        };
        for mark in view.marked {
            paint::path(w, &line(mark), map, Some(2.), accent)
        }
        paint::path(w, &line(view.caret), map, Some(1.75), accent)
    }
}

/// A place in bytes as the input method counts it.
fn utf16(text: &str, at: usize) -> usize {
    text[..at].encode_utf16().count()
}
impl EntityInputHandler for Studio {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        if self.entry().is_some() {
            return None;
        }
        let t = self.editor.typing()?;
        let range = t.from_utf16(range.start)..t.from_utf16(range.end);
        *adjusted = Some(t.to_utf16(range.start)..t.to_utf16(range.end));
        Some(t.slice(range))
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        if let Some(s) = self.entry() {
            let chosen = s.chosen();
            return Some(UTF16Selection {
                range: utf16(&s.text, chosen.start)..utf16(&s.text, chosen.end),
                reversed: s.caret < s.anchor,
            });
        }
        let t = self.editor.typing()?;
        let range = t.range();
        Some(UTF16Selection {
            range: t.to_utf16(range.start)..t.to_utf16(range.end),
            reversed: !range.is_empty() && t.caret() == range.start,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        if let Some(s) = self.entry() {
            let open = s.marked();
            let range = || utf16(&s.text, open.start)..utf16(&s.text, open.end);
            return (s.marked > 0).then(range);
        }
        let t = self.editor.typing()?;
        t.marked().map(|r| t.to_utf16(r.start)..t.to_utf16(r.end))
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        for s in [&mut self.rename, &mut self.letters.search]
            .into_iter()
            .flatten()
        {
            s.marked = 0
        }
        self.editor.type_unmark();
        cx.notify()
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.scripted() {
            return;
        }
        if self.put_entry(text, false) {
            cx.notify();
            return;
        }
        if let Some(t) = self.editor.typing() {
            let range = range.map(|r| t.from_utf16(r.start)..t.from_utf16(r.end));
            let result = self.editor.type_text(range, text, false, None);
            self.letters_done(result)
        }
        cx.notify()
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.scripted() {
            return;
        }
        if self.put_entry(text, true) {
            cx.notify();
            return;
        }
        if let Some(t) = self.editor.typing() {
            let range = range.map(|r| t.from_utf16(r.start)..t.from_utf16(r.end));
            // The caret inside of the new letters, in characters.
            let place = |n: usize| {
                let mut at = 0;
                let fits = |c: &char| {
                    at += c.len_utf16();
                    at <= n
                };
                text.chars().take_while(fits).count()
            };
            let caret = selected.map(|r| place(r.start)..place(r.end));
            let result = self.editor.type_text(range, text, true, caret);
            self.letters_done(result)
        }
        cx.notify()
    }
    /// Where the candidates of the input method appear.
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        w: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if self.entry().is_some() {
            // Names of frames are typed on the canvas, other names in the
            // inspector, and everything else in a panel.
            if let Some(r) = self.name_caret(w) {
                return Some(paint::bounds(r));
            }
            let named = self.rename.is_some() && self.ornaments.naming.is_none();
            let kind = if self.tool == Tool::Select || self.tool == Tool::Direct {
                PanelKind::Shape
            } else {
                PanelKind::Tool
            };
            let at = match self.panel_area(kind).filter(|_| !named) {
                Some(r) => Point::new(r.x0 + 20., (r.y0 + 90.).min(self.view.y1)),
                None => {
                    let x = f64::from(f32::from(w.viewport_size().width)) - RIGHT + 24.;
                    Point::new(x, TOP + 12.)
                }
            };
            return Some(paint::bounds(Rect::from_origin_size(at, (2., 24.))));
        }
        let t = self.editor.typing()?;
        let [a, b] = self.editor.caret_at(t.from_utf16(range.start))?;
        let area = Rect::from_points(self.on_window(a), self.on_window(b));
        // GPUI puts the candidates at half of the height. Keep the letters free.
        let below = Vec2::new(0., area.height() / 2.);
        Some(paint::bounds(area + below))
    }
    fn character_index_for_point(
        &mut self,
        at: gpui::Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let k = self.editor.type_index(self.world(pt(at)))?;
        Some(self.editor.typing()?.to_utf16(k))
    }
}

impl Studio {
    /// Whether a panel shows how letters are set.
    pub(crate) fn shows_letters(&self) -> bool {
        let ed = &self.editor;
        let text = |&id: &Id| ed.item(id).text().is_some();
        self.tool == Tool::Text || ed.selected().iter().any(text) && !ed.sealed()
    }
    pub(crate) fn letters_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme();
        let (text, size) = self.editor.letters();
        let step = |s| Action::Letters(s);
        let line = || div().flex().items_center().gap(px(4.));
        let family = book().family(&text.family);
        let label = family.map_or(text.family.as_str(), |f| &f.label).to_owned();
        let open = self.letters.search.is_some();
        // In the panel of the tool, its name is already there.
        let panel = if self.tool == Tool::Text {
            self.bare("Text")
        } else {
            self.part("Text")
        };
        let mut panel = panel.child(
            self.button(cx, "font", step(LetterStep::Pick))
                .justify_between()
                .bg(rgb(if open { t.selected } else { t.field }))
                .child(
                    div()
                        .truncate()
                        .font_family(text.family.clone())
                        .child(label),
                )
                .child(icons::icon(
                    if open { icons::UP } else { icons::DOWN },
                    t.muted,
                    12.,
                )),
        );
        if let Some(search) = &self.letters.search {
            panel = panel.child(self.font_list(search, &text.family, cx))
        }
        if let Some(family) = family {
            for styles in family.styles.chunks(2).filter(|_| family.styles.len() > 1) {
                panel = panel.child(line().children(styles.iter().map(|(name, _)| {
                    let on = *name == text.style;
                    let pick = step(LetterStep::Style(name.clone()));
                    self.button(cx, format!("style-{name}"), pick)
                        .flex_1()
                        .min_w_0()
                        .px(px(4.))
                        .text_size(px(12.))
                        .bg(rgb(if on { t.selected } else { t.field }))
                        .when(on, |b| {
                            b.text_color(rgb(if self.dark { 0xc9ccff } else { t.accent }))
                        })
                        .child(div().truncate().child(name.clone()))
                })))
            }
        }
        panel = panel
            .child(
                line()
                    .child(self.field(cx, "Size", Field::FontSize, size, 0.5))
                    .child(
                        self.field(cx, "Leading", Field::Leading, text.leading, 0.01)
                            .tooltip(tip("行の間隔です。Size に対する比率で指定します")),
                    ),
            )
            .child(
                line().child(
                    self.field(cx, "Tracking", Field::Tracking, text.tracking * 1000., 1.)
                        .tooltip(tip("全体の字間です。Size の 1/1000 が単位です")),
                ),
            );
        for (k, axis) in font_axes(&text.family, &text.style).iter().enumerate() {
            let value = text.axes.get(&axis.tag).copied().unwrap_or(axis.default);
            let speed = ((axis.max - axis.min) / 200.).max(0.11);
            // Names of rare axes are only known at run time.
            let name = match axis.label() {
                "Weight" => "Weight",
                "Width" => "Width",
                "Optical size" => "Optical size",
                "Slant" => "Slant",
                "Italic" => "Italic",
                _ => "Axis",
            };
            panel = panel.child(
                line().child(
                    self.field(cx, name, Field::FontAxis(k), value, speed)
                        .tooltip(tip(format!("可変フォントの軸   {}", axis.tag))),
                ),
            )
        }
        let aligns = [
            ("Left", TextAlign::Left),
            ("Center", TextAlign::Center),
            ("Right", TextAlign::Right),
        ];
        let set = |edit| step(LetterStep::Set(edit));
        let missing = self.editor.missing_letters();
        let gone = !text.family.is_empty() && !has_font(&text.family, &text.style);
        let chosen = self.editor.typing().is_none() && self.editor.primary().is_some();
        panel
            .child(line().id("text-align").children(aligns.map(|(name, v)| {
                self.choice(cx, name, text.align == v, "", set(TextEdit::Align(v)))
            })))
            .child(
                line()
                    .child(self.choice(
                        cx,
                        "Kerning",
                        text.kerning,
                        "文字の組み合わせごとに、書体が持つ詰め幅を使います",
                        set(TextEdit::Kerning(!text.kerning)),
                    ))
                    .child(self.choice(
                        cx,
                        "Tight kana",
                        text.proportional,
                        "仮名や約物を、文字の形に合わせて詰めます (palt)",
                        set(TextEdit::Proportional(!text.proportional)),
                    )),
            )
            .child(line().child(self.choice(
                cx,
                "Ligatures",
                text.ligatures,
                "fi などをつながった形にします。Tracking が 0 のときだけ働きます",
                set(TextEdit::Ligatures(!text.ligatures)),
            )))
            .when(gone, |b| {
                b.child(self.error(format!(
                    "{} {} が見つかりません。形はそのまま使えます。文字を変えるには、別の書体を選んでください。",
                    text.family, text.style
                )))
            })
            .when(!missing.is_empty(), |b| {
                let shown: String = missing.iter().take(12).collect();
                b.child(self.error(format!("この書体にない文字: {shown}")))
            })
            .when(chosen, |b| {
                b.child(
                    line()
                        .child(self.tile(
                            cx,
                            "Skeleton",
                            "見た目を変えずに、文字を変形できる骨格を付けます",
                            step(LetterStep::Skeleton),
                        ))
                        .child(self.separate_tile(cx)),
                )
                .child(
                    line()
                        .child(self.tile(
                            cx,
                            "Make path",
                            "形はそのままで、普通のパスに変換します",
                            step(LetterStep::MakePath),
                        ))
                        .child(self.tile(
                            cx,
                            "Split letters",
                            "1文字ずつ別のパスに分け、グループにします",
                            step(LetterStep::Split),
                        )),
                )
            })
    }
    pub(crate) fn separate_tile(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        self.tile(
            cx,
            "Separate uroko",
            "明朝体のうろこを画から切り離し、同じ形どうしが連動する Part にします",
            Action::Letters(LetterStep::Separate),
        )
    }
    fn font_list(&self, search: &Entry, now: &str, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        let count = search.found().len();
        let now = now.to_owned();
        let (selected, field, ink) = (t.selected, t.field, t.ink);
        let rows = uniform_list(
            "fonts",
            count,
            cx.processor(move |s, range: Range<usize>, _, cx| {
                let found = s.letters.search.as_ref().map_or(vec![], Entry::found);
                let rows = range.filter_map(|k| {
                    let family = *found.get(k)?;
                    let pick = Action::Letters(LetterStep::Family(family.name.clone()));
                    let on = family.name == now;
                    Some(
                        s.button(cx, format!("font-{}", family.name), pick)
                            .w_full()
                            .justify_start()
                            .text_size(px(14.))
                            .text_color(rgb(ink))
                            .when(on, |b| b.bg(rgb(selected)))
                            // Its own letters show what it looks like.
                            .font_family(family.name.clone())
                            .child(div().truncate().child(family.label.clone()))
                            // Fonts of symbols cannot spell their own name.
                            .tooltip(tip(family.label.clone())),
                    )
                });
                rows.collect()
            }),
        )
        .track_scroll(self.letters.list.clone())
        .h_full()
        .w_full();
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .h(px(28.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(t.accent))
                    .bg(rgb(t.panel))
                    .text_size(px(12.))
                    .child(if search.text.is_empty() {
                        div().text_color(rgb(t.muted)).child("│書体名で検索")
                    } else {
                        div().truncate().child(format!("{}│", search.text))
                    }),
            )
            .child(if count == 0 {
                self.hint("一致する書体がありません")
            } else {
                div()
                    .h(px((count.min(8) * 30) as f32))
                    .bg(rgb(field))
                    .rounded(px(5.))
                    .overflow_hidden()
                    .child(rows)
            })
    }
    /// What to do next with the Text tool.
    pub(crate) fn letters_hint(&self) -> &'static str {
        if self.letters.search.is_some() {
            "書体名で検索   ·   ↑ ↓ で切り替え   ·   Enter で決定   ·   Esc で閉じる"
        } else if self.editor.typing().is_some() {
            "Enter で改行   ·   Alt ← → で字間を調整   ·   Esc で確定"
        } else {
            "クリックで文字を入力   ·   既存の文字はクリックで編集   ·   Esc で終了"
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn styles_have_common_names() {
        let name = |w, s, i| style_name(w, s, i);
        assert_eq!(name(400, Stretch::Normal, false), "Regular");
        assert_eq!(name(400, Stretch::Normal, true), "Italic");
        assert_eq!(name(700, Stretch::Condensed, true), "Condensed Bold Italic");
        assert_eq!(name(400, Stretch::Condensed, false), "Condensed");
        assert_eq!(name(250, Stretch::Normal, false), "W250");
    }
    #[test]
    fn truncating_composition_preserves_the_committed_prefix() {
        let mut s = Entry::default();
        s.put(&"字".repeat(39), false);
        s.put("かんじ", true);
        s.shorten(120);
        assert_eq!(s.marked, 3);
        s.put("漢", false);
        assert_eq!(s.text, "字".repeat(39) + "漢");
    }
    #[test]
    fn a_search_keeps_its_converted_end() {
        let mut s = Entry::default();
        s.put("Y", false);
        s.put("ゆう", true);
        s.put("游", true);
        assert_eq!((s.text.as_str(), s.marked), ("Y游", 3));
        s.put("游", false);
        s.put("明", true);
        s.put("", false);
        assert_eq!((s.text.as_str(), s.marked), ("Y游", 0));
    }
}

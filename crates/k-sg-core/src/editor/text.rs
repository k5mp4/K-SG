//! Typing on the canvas, and changing how letters are set.
use super::*;
use crate::text::{self, BLANK, LONG, Layout, NO_FONT};
use std::ops::Range;

const SIZE: f64 = 72.;
/// Steps of typing that can be taken back one by one.
const STEPS: usize = 200;

/// A change of how letters are set that is not a number.
#[derive(Clone, Debug, PartialEq)]
pub enum TextEdit {
    Font { family: String, style: String },
    Align(TextAlign),
    Kerning(bool),
    Proportional(bool),
    Ligatures(bool),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextKey {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Backspace,
    Delete,
}
/// A text that is being typed. Places are counted in characters.
pub struct Typing {
    id: Id,
    /// The item did not exist before.
    fresh: bool,
    join: bool,
    before: State,
    /// The item without letters, for its paint and effects.
    base: Item,
    place: Affine,
    text: Text,
    layout: Layout,
    caret: usize,
    anchor: usize,
    marked: Option<Range<usize>>,
    undo: Vec<(Text, usize)>,
    redo: Vec<(Text, usize)>,
}
impl Typing {
    pub fn content(&self) -> &str {
        &self.text.content
    }
    pub fn caret(&self) -> usize {
        self.caret
    }
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    /// Characters that an input method may still convert.
    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }
    pub fn count(&self) -> usize {
        self.text.content.chars().count()
    }
    pub fn slice(&self, range: Range<usize>) -> String {
        let chars = self.text.content.chars();
        chars.skip(range.start).take(range.len()).collect()
    }
    pub fn to_utf16(&self, index: usize) -> usize {
        let chars = self.text.content.chars();
        chars.take(index).map(char::len_utf16).sum()
    }
    pub fn from_utf16(&self, index: usize) -> usize {
        let mut at = 0;
        let chars = self.text.content.chars();
        chars
            .take_while(|c| {
                at += c.len_utf16();
                at <= index
            })
            .count()
    }
    fn blank(&self) -> bool {
        self.layout.glyphs.is_empty()
    }
    /// The neighbor of a gap, without stopping inside of a letter.
    fn step(&self, from: usize, forward: bool, word: bool) -> usize {
        let chars: Vec<char> = self.text.content.chars().collect();
        let extends = |c: char| {
            matches!(c, '\u{300}'..='\u{36f}' | '\u{3099}' | '\u{309a}' | '\u{200d}'
                | '\u{fe00}'..='\u{fe0f}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0100}'..='\u{e01ef}')
        };
        let inside = |k: usize| k > 0 && chars.get(k).is_some_and(|&c| extends(c));
        let mut at = from;
        loop {
            let next = if forward {
                (at < chars.len()).then(|| at + 1)
            } else {
                at.checked_sub(1)
            };
            let Some(next) = next else { return at };
            at = next;
            let same = |k: usize| {
                let around = (k.checked_sub(1).and_then(|j| chars.get(j)), chars.get(k));
                matches!(around, (Some(&a), Some(&b)) if class(a) == class(b))
            };
            if !inside(at) && !(word && same(at)) {
                return at;
            }
        }
    }
}
/// Characters of one class belong to one word.
fn class(c: char) -> u8 {
    match c {
        '\n' => 0,
        c if c.is_whitespace() => 1,
        'ぁ'..='ゟ' => 2,
        'ァ'..='ヿ' => 3,
        '\u{3400}'..='\u{9fff}' | '々' | '\u{20000}'..='\u{3ffff}' => 4,
        c if c.is_alphanumeric() => 5,
        _ => 6,
    }
}
/// What the canvas shows while typing, in world coordinates.
pub struct TypingView {
    pub caret: [Point; 2],
    pub selected: Vec<[Point; 4]>,
    /// Lines below the characters that can still be converted.
    pub marked: Vec<[Point; 2]>,
}
impl Field {
    /// Whether this number belongs to letters.
    pub(super) fn letters(self) -> bool {
        matches!(
            self,
            Self::FontSize | Self::Tracking | Self::Leading | Self::FontAxis(_)
        )
    }
}
/// Change a number of letters except for the size.
fn set_number(text: &mut Text, f: Field, v: f64) {
    match f {
        Field::Tracking => text.tracking = (v / 1000.).clamp(-1., Text::SPACE),
        Field::Leading => text.leading = v.clamp(0., Text::SPACE),
        Field::FontAxis(k) => {
            if let Some(axis) = font_axes(&text.family, &text.style).get(k) {
                let v = v.clamp(axis.min, axis.max);
                if v == axis.default {
                    text.axes.remove(&axis.tag);
                } else {
                    text.axes.insert(axis.tag.clone(), v);
                }
            }
        }
        _ => (),
    }
}
fn apply(text: &mut Text, edit: &TextEdit) {
    match edit {
        TextEdit::Font { family, style } => {
            text.family.clone_from(family);
            text.style.clone_from(style);
            text.axes.clear()
        }
        TextEdit::Align(v) => text.align = *v,
        TextEdit::Kerning(v) => text.kerning = *v,
        TextEdit::Proportional(v) => text.proportional = *v,
        TextEdit::Ligatures(v) => text.ligatures = *v,
    }
}
impl Item {
    pub(super) fn change_letters(&mut self, f: Field, v: f64) {
        if f == Field::FontSize {
            self.set_font_size(v)
        } else {
            // A text whose font is missing stays as it is.
            let _ = self.retype(|t| set_number(t, f, v));
        }
    }
}
impl Editor {
    pub fn typing(&self) -> Option<&Typing> {
        self.typing.as_deref()
    }
    /// How the current text is set, or the next one will be, and its size.
    pub fn letters(&self) -> (Text, f64) {
        let size = |place: Affine| {
            let [_, _, x, y, ..] = place.as_coeffs();
            x.hypot(y)
        };
        if let Some(t) = &self.typing {
            return (t.text.clone(), size(t.place));
        }
        let mut chosen = self.selected().iter().rev().map(|&id| self.item(id));
        if let Some(i) = chosen.find(|i| i.text.is_some()) {
            return (i.text().unwrap().clone(), i.font_size().unwrap());
        }
        let size = self.letter_size.unwrap_or(SIZE);
        (self.letters.clone(), size)
    }
    /// Characters that the font of the current text does not have.
    pub fn missing_letters(&self) -> Vec<char> {
        if let Some(t) = &self.typing {
            return t.layout.missing.clone();
        }
        let text = self.primary().and_then(|id| self.item(id).text());
        let layout = text.and_then(|t| t.layout().ok());
        layout.map_or(vec![], |l| l.missing)
    }
    /// Fonts that changes of the current texts need and that are not there yet.
    pub fn wanted_fonts(&self) -> Vec<(String, String)> {
        let typed = self.typing.as_ref().map_or(&self.letters, |t| &t.text);
        let chosen = self
            .selected()
            .iter()
            .filter_map(|&id| self.item(id).text());
        let mut fonts: Vec<_> = chosen
            .chain([typed])
            .filter(|t| !t.family.is_empty() && t.font().is_none())
            .map(|t| (t.family.clone(), t.style.clone()))
            .collect();
        fonts.sort();
        fonts.dedup();
        fonts
    }
    fn keep_letters(&mut self) {
        let (text, size) = self.letters();
        self.letters = text.style_of();
        self.letter_size = Some(size)
    }
    /// Start a new text whose first baseline begins at a point.
    pub fn type_at(&mut self, p: Point) -> Result<(), &'static str> {
        self.cancel();
        if !p.is_finite() {
            return Ok(());
        }
        self.keep_letters();
        let text = self.letters.clone();
        let layout = text.layout()?;
        let host = self.host();
        let parent = match host {
            Some(g) => self.frame_of(g),
            None => self.frame_at(p),
        };
        self.clear_anchors();
        let before = self.state.clone();
        self.state.selection.clear();
        // Ink would vanish outside of frames when the theme is dark.
        let color = if parent.is_some() { INK } else { BLUE };
        let mut base = Item::new(Kind::Ellipse, Rect::ZERO, color);
        base.parent = parent;
        let at = p - self.index.offset(self.doc(), parent);
        self.typing = Some(Box::new(Typing {
            id: self.doc().next,
            fresh: true,
            join: host.is_some(),
            before,
            base,
            place: Affine::translate(at.to_vec2())
                * Affine::scale(self.letter_size.unwrap_or(SIZE)),
            text,
            layout,
            caret: 0,
            anchor: 0,
            marked: None,
            undo: vec![],
            redo: vec![],
        }));
        Ok(())
    }
    /// The text under a point, if one is there.
    pub fn text_at(&self, p: Point, z: f64) -> Option<Id> {
        let over = |id: &Id| {
            let i = self.item(*id);
            let (Some(text), Some(place)) = (i.text(), i.text_place()) else {
                return false;
            };
            // Between the strokes of a letter counts too.
            let at =
                (Affine::translate(self.index.offset(self.doc(), i.parent)) * place).inverse() * p;
            let rect = place.inverse().transform_rect_bbox(i.rect);
            rect.contains(at)
                && !text.content.is_empty()
                && self.clip(*id).is_none_or(|c| c.contains(p))
        };
        let near = self.hit(p, z).filter(|&id| self.item(id).text.is_some());
        near.or_else(|| {
            let r = Rect::from_center_size(p, (2. / z, 2. / z));
            self.visible(r).into_iter().rev().find(over)
        })
    }
    /// Continue a text, with the caret at a point.
    pub fn type_in(&mut self, id: Id, p: Option<Point>) -> Result<(), &'static str> {
        self.cancel();
        if !self.index.slots.contains_key(&id) {
            return Ok(());
        }
        let Some(text) = self.item(id).text().cloned() else {
            return Err("文字を選択してください");
        };
        let layout = text.layout()?;
        self.select_item(id, false);
        self.unsealed(&[id])?;
        let item = self.item(id);
        let place = item.text_place().ok_or(NO_FONT)?;
        let count = text.content.chars().count();
        self.typing = Some(Box::new(Typing {
            id,
            fresh: false,
            join: false,
            before: self.state.clone(),
            base: item.clone(),
            place,
            text,
            layout,
            caret: count,
            anchor: count,
            marked: None,
            undo: vec![],
            redo: vec![],
        }));
        if let Some(p) = p {
            self.type_press(p, false)
        }
        self.keep_letters();
        Ok(())
    }
    /// Show a new state of the typed text. The history waits for the end.
    fn retyped(&mut self, text: Text, caret: usize, anchor: usize) -> Result<(), &'static str> {
        let Some(mut t) = self.typing.take() else {
            return Ok(());
        };
        let result = self.put_letters(&mut t, text);
        if result.is_ok() {
            let count = t.count();
            (t.caret, t.anchor) = (caret.min(count), anchor.min(count))
        }
        self.typing = Some(t);
        result
    }
    fn put_letters(&mut self, t: &mut Typing, text: Text) -> Result<(), &'static str> {
        if text.content.chars().count() > Text::MANY {
            return Err(LONG);
        }
        let layout = text.layout()?;
        let mut item = t.base.clone();
        if t.fresh {
            item.name = text.title()
        }
        let made = item.set_text(text.clone(), &layout, t.place);
        let shown = self.index.slots.contains_key(&t.id);
        match made {
            Ok(()) if shown => {
                item.id = t.id;
                // Its place in groups and copies stays as it is.
                item.group = self.item(t.id).group;
                *self.edit(t.id) = item;
                self.index.update(&self.state.doc, t.id);
                if self.derived(t.id) {
                    self.index.refresh_effects(&self.state.doc)
                }
            }
            Ok(()) => {
                self.state.doc = t.before.doc.clone();
                if t.fresh {
                    let id = self.state.doc.push(item);
                    self.join_scope(t.join, id)
                } else {
                    let found = self.state.doc.items.iter_mut().find(|i| i.id == t.id);
                    if let Some(found) = found {
                        *Arc::make_mut(found) = item
                    }
                }
                self.state.selection = vec![t.id];
                self.rebuild()
            }
            Err(BLANK) => {
                if shown {
                    self.remove_text(t.id);
                    self.rebuild()
                }
            }
            Err(e) => return Err(e),
        }
        t.text = text;
        t.layout = layout;
        Ok(())
    }
    fn remove_text(&mut self, id: Id) {
        let ids = HashSet::from([id]);
        self.state.doc.unlink(&ids);
        self.state.doc.items.retain(|i| i.id != id);
        self.state.selection.clear()
    }
    /// End typing with a single step of the history.
    pub fn finish_typing(&mut self) -> bool {
        let Some(t) = self.typing.take() else {
            return false;
        };
        let original = t.base.text().filter(|_| !t.fresh);
        let same = original == Some(&t.text) && t.base.text_place() == Some(t.place);
        if t.fresh && t.blank() || same {
            self.state = t.before;
            if t.fresh {
                self.state.selection.clear()
            }
            self.rebuild();
            return true;
        }
        if !t.blank() {
            let old = original.map(Text::title);
            let item = self.edit(t.id);
            if old.is_none_or(|old| item.name == old) {
                item.name = t.text.title()
            }
            self.letters = t.text.style_of()
        }
        self.commit(t.before);
        self.rebuild();
        true
    }
    /// Replace characters, by default the selected ones. The marked ones are not
    /// converted yet, and the next input replaces them.
    pub fn type_text(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        marked: bool,
        caret: Option<Range<usize>>,
    ) -> Result<(), &'static str> {
        let Some(t) = &mut self.typing else {
            return Ok(());
        };
        let new = text::clean(new);
        let count = t.count();
        let range = range
            .or_else(|| t.marked.clone())
            .unwrap_or_else(|| t.range());
        let range = range.start.min(count)..range.end.min(count).max(range.start.min(count));
        let added = new.chars().count();
        let next_mark = (marked && added > 0).then(|| range.start..range.start + added);
        if range.is_empty() && added == 0 {
            t.marked = None;
            return Ok(());
        }
        let mut text = t.text.clone();
        text.replace(range.clone(), &new);
        let step = t.marked.is_none().then(|| (t.text.clone(), t.caret));
        let caret = caret.unwrap_or(added..added);
        let [a, b] = [caret.start, caret.end].map(|k| range.start + k.min(added));
        self.retyped(text, b, a)?;
        if let Some(t) = &mut self.typing {
            t.marked = next_mark;
            if let Some(step) = step {
                t.redo.clear();
                t.undo.push(step);
                if t.undo.len() > STEPS {
                    t.undo.remove(0);
                }
            }
        }
        Ok(())
    }
    /// Keep the characters that could still be converted as they are.
    pub fn type_unmark(&mut self) {
        if let Some(t) = &mut self.typing {
            t.marked = None
        }
    }
    pub fn type_select(&mut self, anchor: usize, caret: usize) {
        if let Some(t) = &mut self.typing {
            let count = t.count();
            (t.anchor, t.caret) = (anchor.min(count), caret.min(count))
        }
    }
    pub fn type_key(&mut self, key: TextKey, extend: bool, word: bool) -> Result<(), &'static str> {
        let Some(t) = &self.typing else {
            return Ok(());
        };
        let range = t.range();
        let (caret, line) = (t.caret, &t.layout.lines[t.layout.line_of(t.caret)]);
        use TextKey::*;
        if matches!(key, Backspace | Delete) {
            let range = if range.is_empty() {
                let other = t.step(caret, key == Delete, word);
                caret.min(other)..caret.max(other)
            } else {
                range
            };
            if range.is_empty() {
                return Ok(());
            }
            return self.type_text(Some(range), "", false, None);
        }
        let to = match key {
            Left if !extend && !range.is_empty() => range.start,
            Right if !extend && !range.is_empty() => range.end,
            Left | Right => t.step(caret, key == Right, word),
            Up => t.layout.beside(caret, false).unwrap_or(0),
            Down => t.layout.beside(caret, true).unwrap_or(t.count()),
            Home if word => 0,
            End if word => t.count(),
            Home => line.chars.start,
            _ => line.chars.end,
        };
        let anchor = if extend { t.anchor } else { to };
        self.type_select(anchor, to);
        Ok(())
    }
    fn type_place(&self) -> Option<Affine> {
        let t = self.typing.as_ref()?;
        Some(Affine::translate(self.index.offset(self.doc(), t.base.parent)) * t.place)
    }
    /// The gap between characters under a point.
    pub fn type_index(&self, p: Point) -> Option<usize> {
        let t = self.typing.as_ref()?;
        Some(t.layout.index_at(self.type_place()?.inverse() * p))
    }
    /// Put the caret at a point, or select up to it.
    pub fn type_press(&mut self, p: Point, extend: bool) {
        if let Some(to) = self.type_index(p) {
            let anchor = self.typing.as_ref().map_or(to, |t| t.anchor);
            self.type_select(if extend { anchor } else { to }, to)
        }
    }
    /// Select the word around a point.
    pub fn type_word(&mut self, p: Point) {
        let (Some(at), Some(t)) = (self.type_index(p), &self.typing) else {
            return;
        };
        let end = t.step(at, true, true);
        let start = t.step(end, false, true);
        self.type_select(start, end)
    }
    /// Whether a point is on the lines that are being typed.
    pub fn type_hit(&self, p: Point, z: f64) -> bool {
        let (Some(t), Some(place)) = (&self.typing, self.type_place()) else {
            return false;
        };
        let at = place.inverse() * p;
        let [_, _, x, y, ..] = place.as_coeffs();
        let slack = 6. / z / x.hypot(y);
        t.layout.lines.iter().any(|l| {
            let [top, bottom] = Layout::BODY;
            let body = Rect::new(
                l.stops[0],
                l.y + top,
                *l.stops.last().unwrap(),
                l.y + bottom,
            );
            body.inflate(slack, slack).contains(at)
        })
    }
    /// Take back a step of typing. False if there is none.
    pub fn type_undo(&mut self, redo: bool) -> bool {
        loop {
            let Some(t) = &mut self.typing else {
                return false;
            };
            let from = if redo { &mut t.redo } else { &mut t.undo };
            let Some((text, caret)) = from.pop() else {
                return false;
            };
            if text == t.text {
                continue;
            }
            let now = (t.text.clone(), t.caret);
            let to = if redo { &mut t.undo } else { &mut t.redo };
            to.push(now);
            t.marked = None;
            let _ = self.retyped(text, caret, caret);
            return true;
        }
    }
    /// Move the letters at the caret apart, in thousandths of the size. With a
    /// selection all gaps inside of it change.
    pub fn type_space(&mut self, delta: f64) -> Result<(), &'static str> {
        let Some(t) = &mut self.typing else {
            return Ok(());
        };
        let range = t.range();
        let gaps = if range.is_empty() {
            range.start.saturating_sub(1)..range.start
        } else {
            range.start..range.end - 1
        };
        let mut text = t.text.clone();
        let chars: Vec<char> = text.content.chars().collect();
        // Nothing follows the last character of a line.
        let inner = |k: &usize| chars[*k] != '\n' && chars.get(k + 1).is_some_and(|&c| c != '\n');
        for k in gaps.filter(inner) {
            let space = text.spaces.entry(k as u32).or_insert(0.);
            let sum = ((*space * 1000. + delta) * 1e6).round() / 1e9;
            *space = sum.clamp(-1., Text::SPACE)
        }
        text.spaces.retain(|_, v| *v != 0.);
        if text == t.text {
            return Err("文字と文字の間に文字カーソルを置いてください");
        }
        let step = (t.text.clone(), t.caret);
        let (caret, anchor) = (t.caret, t.anchor);
        self.retyped(text, caret, anchor)?;
        if let Some(t) = &mut self.typing {
            t.redo.clear();
            t.undo.push(step)
        }
        Ok(())
    }
    /// The line of the caret before a character.
    pub fn caret_at(&self, index: usize) -> Option<[Point; 2]> {
        let at = self.typing.as_ref()?.layout.stop(index);
        let place = self.type_place()?;
        Some(Layout::BODY.map(|y| place * (at + Vec2::new(0., y))))
    }
    pub fn typing_view(&self) -> Option<TypingView> {
        let t = self.typing.as_ref()?;
        let place = self.type_place()?;
        let [top, bottom] = Layout::BODY;
        let spans = |range: Range<usize>| {
            let lines = t.layout.lines.iter().filter_map(move |l| {
                let (a, b) = (range.start.max(l.chars.start), range.end.min(l.chars.end));
                (a < b).then(|| {
                    let stop = |k: usize| l.stops[k - l.chars.start];
                    (stop(a), stop(b), l.y)
                })
            });
            lines.collect::<Vec<_>>()
        };
        let marked = t.marked.clone().map_or(vec![], spans);
        Some(TypingView {
            caret: self.caret_at(t.caret)?,
            selected: spans(t.range())
                .into_iter()
                .map(|(a, b, y)| {
                    [(a, top), (b, top), (b, bottom), (a, bottom)]
                        .map(|(x, d)| place * Point::new(x, y + d))
                })
                .collect(),
            marked: marked
                .into_iter()
                .map(|(a, b, y)| [a, b].map(|x| place * Point::new(x, y + bottom)))
                .collect(),
        })
    }

    // How letters are set

    /// Change a number of the typed text, or of the texts to come.
    pub(super) fn set_letter_number(&mut self, f: Field, v: f64) {
        if !v.is_finite() {
            return;
        }
        if let Some(t) = &mut self.typing {
            let (mut text, caret, anchor) = (t.text.clone(), t.caret, t.anchor);
            if f == Field::FontSize {
                let [_, _, x, y, ..] = t.place.as_coeffs();
                t.place *= Affine::scale(v.clamp(0.1, 1e5) / x.hypot(y))
            } else {
                set_number(&mut text, f, v)
            }
            let _ = self.retyped(text, caret, anchor);
            self.keep_letters()
        } else if f == Field::FontSize {
            self.letter_size = Some(v.clamp(0.1, 1e5))
        } else {
            set_number(&mut self.letters, f, v)
        }
    }
    /// Change the typed text, all selected texts, or the texts to come.
    pub fn set_letters(&mut self, edit: &TextEdit) -> Result<(), &'static str> {
        if let Some(t) = &self.typing {
            let (mut text, caret, anchor) = (t.text.clone(), t.caret, t.anchor);
            apply(&mut text, edit);
            self.retyped(text, caret, anchor)?;
            self.keep_letters();
            return Ok(());
        }
        self.cancel();
        let ids = self.chosen_texts();
        if ids.is_empty() {
            apply(&mut self.letters, edit);
            return Ok(());
        }
        self.unsealed(&ids)?;
        let before = self.state.clone();
        for id in ids {
            if let Err(e) = self.edit(id).retype(|t| apply(t, edit)) {
                self.state = before;
                return Err(e);
            }
        }
        self.clear_anchors();
        self.commit(before);
        self.rebuild();
        self.keep_letters();
        Ok(())
    }
    fn chosen_texts(&self) -> Vec<Id> {
        let all = self.selected().iter().copied();
        all.filter(|&id| self.item(id).text.is_some()).collect()
    }
    /// Keep only the outlines of the selected texts.
    pub fn text_to_path(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let ids = self.chosen_texts();
        if ids.is_empty() {
            return Err("文字を選択してください");
        }
        self.unsealed(&ids)?;
        let before = self.state.clone();
        for id in ids {
            self.edit(id).text = None
        }
        self.commit(before);
        Ok(())
    }
    fn single_text(&mut self) -> Result<Id, &'static str> {
        self.cancel();
        let ids = self.chosen_texts();
        let [id] = ids[..] else {
            return Err("文字を1つ選択してください");
        };
        self.unsealed(&ids)?;
        if self.in_combination(id) {
            return Err("先に Pathfinder を Release してください");
        }
        if self.doc().groups.values().any(|g| g.mask == Some(id)) {
            return Err("先に Release mask でマスクを外してください");
        }
        if self.has_effects(id) {
            return Err("先に Effects、Serif、Min width を Expand してください");
        }
        Ok(id)
    }
    /// Put the centerlines of its letters under a text. It looks the same, but
    /// follows these lines and has numbers for its strokes.
    pub fn skeleton(&mut self) -> Result<(), &'static str> {
        let id = self.single_text()?;
        let source = self.item(id);
        let layout = source.text().unwrap().layout()?;
        if !layout.missing.is_empty() {
            return Err("すべての文字を表示できる書体を選択してください");
        }
        if layout.glyphs.len() > 16 {
            return Err("Skeleton は一度に16字形までです");
        }
        let glyphs: Vec<&BezPath> = layout.glyphs.iter().map(|g| &g.path).collect();
        let place = source.text_place().unwrap();
        let (mut skeleton, lines) = Skeleton::analyze(&glyphs);
        let (kind, rect) = normalize_path(&(place * lines)).ok_or("骨格を抽出できませんでした")?;
        skeleton.frame = crate::deform::unit(rect).inverse() * place;
        self.clear_anchors();
        let before = self.state.clone();
        let item = self.edit(id);
        item.plain();
        item.point_ids.clear();
        item.kind = kind;
        item.rect = rect;
        item.skeleton = Some(Box::new(skeleton));
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    /// Make every letter a path of its own, together in a group.
    pub fn split_text(&mut self) -> Result<(), &'static str> {
        let id = self.single_text()?;
        let source = self.item(id).clone();
        let (text, place) = (source.text().unwrap(), source.text_place().unwrap());
        let layout = text.layout()?;
        let chars: Vec<char> = text.content.chars().collect();
        let mut letters: Vec<Item> = Vec::new();
        for glyph in &layout.glyphs {
            let path = place * &glyph.path;
            let Some((kind, rect)) = normalize_path(&path) else {
                continue;
            };
            let mut letter = source.clone();
            letter.plain();
            letter.point_ids.clear();
            letter.kind = kind;
            letter.rect = rect;
            letter.name = chars[glyph.chars.clone()].iter().collect();
            letters.push(letter)
        }
        if letters.len() < 2 {
            return Err("2文字以上の文字を選択してください");
        }
        self.clear_anchors();
        let before = self.state.clone();
        let doc = &mut self.state.doc;
        let group = doc.alloc();
        doc.groups.insert(
            group,
            Group {
                name: text.title(),
                parent: source.group,
                ..Default::default()
            },
        );
        let at = doc.items.iter().position(|i| i.id == id).unwrap();
        for letter in &mut letters {
            letter.id = doc.alloc();
            letter.group = Some(group)
        }
        self.state.selection = letters.iter().map(|i| i.id).collect();
        let doc = &mut self.state.doc;
        doc.unlink(&HashSet::from([id]));
        doc.items.splice(at..=at, letters.into_iter().map(Arc::new));
        self.commit(before);
        self.rebuild();
        Ok(())
    }
}

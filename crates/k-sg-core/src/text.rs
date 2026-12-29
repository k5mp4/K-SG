//! Letters as outlines. A text keeps what was typed next to the path that came
//! of it, so a file looks the same where its font is missing.
use super::*;
use kurbo::Shape;
use rustybuzz::ttf_parser::{self, GlyphId, OutlineBuilder, Tag};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    ops::Range,
    sync::{Arc, Mutex, RwLock},
};

pub(crate) const NO_FONT: &str =
    "この文字の書体が見つかりません。別の書体を選ぶと編集できます。形はそのまま使えます";
pub(crate) const BLANK: &str = "この文字には形がありません";
pub(crate) const LONG: &str = "文字が多すぎます。いくつかに分けてください";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}
/// What was typed, and how it is set. Lengths are in units of the font size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Text {
    pub content: String,
    pub family: String,
    pub style: String,
    /// Chosen places on the axes of a variable font.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub axes: BTreeMap<String, f64>,
    #[serde(default)]
    pub tracking: f64,
    /// Distance of the baselines.
    #[serde(default = "Text::leading")]
    pub leading: f64,
    #[serde(default)]
    pub align: TextAlign,
    /// Pairs of letters move together as the font asks for.
    #[serde(default = "yes")]
    pub kerning: bool,
    /// Kana and punctuation take only the width that they need (palt).
    #[serde(default)]
    pub proportional: bool,
    #[serde(default = "yes")]
    pub ligatures: bool,
    /// Extra space behind single characters, by their number.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) spaces: BTreeMap<u32, f64>,
    /// From the layout, whose first baseline starts at zero, to the unit box.
    pub(crate) frame: Affine,
}
fn yes() -> bool {
    true
}
impl Default for Text {
    fn default() -> Self {
        Self {
            content: String::new(),
            family: String::new(),
            style: String::new(),
            axes: BTreeMap::new(),
            tracking: 0.,
            leading: Self::leading(),
            align: TextAlign::Left,
            kerning: true,
            proportional: false,
            ligatures: true,
            spaces: BTreeMap::new(),
            frame: Affine::IDENTITY,
        }
    }
}
impl Text {
    /// Characters of one text.
    pub const MANY: usize = 2000;
    pub(crate) const SPACE: f64 = 10.;
    fn leading() -> f64 {
        1.5
    }
    pub(crate) fn valid(&self) -> bool {
        let count = self.content.chars().count();
        let short = |s: &str| s.len() <= 256;
        let space = |v: &f64| v.abs() <= Self::SPACE;
        count <= Self::MANY
            && short(&self.family)
            && short(&self.style)
            && self.axes.len() <= 64
            && self.axes.iter().all(|(k, v)| short(k) && v.is_finite())
            && space(&self.tracking)
            && (0.0..=Self::SPACE).contains(&self.leading)
            && self.spaces.len() <= Self::MANY
            && self.spaces.values().all(space)
            && self.frame.is_finite()
            && self.frame.determinant().abs() > 1e-18
    }
    /// Everything but the content and its place.
    pub(crate) fn style_of(&self) -> Self {
        Self {
            content: String::new(),
            spaces: BTreeMap::new(),
            frame: Affine::IDENTITY,
            ..self.clone()
        }
    }
    pub(crate) fn font(&self) -> Option<Arc<Font>> {
        find(&self.family, &self.style)
    }
    /// Replace characters. Spaces that were set by hand stay with theirs.
    pub(crate) fn replace(&mut self, range: Range<usize>, new: &str) {
        let chars: Vec<char> = self.content.chars().collect();
        let count = new.chars().count();
        self.content = chars[..range.start]
            .iter()
            .copied()
            .chain(new.chars())
            .chain(chars[range.end..].iter().copied())
            .collect();
        self.spaces = std::mem::take(&mut self.spaces)
            .into_iter()
            .filter_map(|(k, v)| match k as usize {
                k if k < range.start => Some((k as u32, v)),
                k if k >= range.end => Some(((k - range.end + range.start + count) as u32, v)),
                _ => None,
            })
            .collect()
    }
    /// A short name for the list of layers.
    pub(crate) fn title(&self) -> String {
        let line = self.content.lines().find(|l| !l.trim().is_empty());
        line.unwrap_or_default().trim().chars().take(24).collect()
    }
    pub(crate) fn layout(&self) -> Result<Layout, &'static str> {
        self.font().ok_or(NO_FONT)?.layout(self).ok_or(NO_FONT)
    }
}
/// Line breaks as single characters, and no other control characters.
pub(crate) fn clean(text: &str) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .filter_map(|c| match c {
            '\r' | '\u{2028}' | '\u{2029}' => Some('\n'),
            '\t' => Some(' '),
            '\n' => Some(c),
            c => (!c.is_control()).then_some(c),
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct FontAxis {
    pub tag: String,
    pub min: f64,
    pub default: f64,
    pub max: f64,
}
impl FontAxis {
    pub fn label(&self) -> &str {
        match self.tag.as_str() {
            "wght" => "Weight",
            "wdth" => "Width",
            "opsz" => "Optical size",
            "slnt" => "Slant",
            "ital" => "Italic",
            other => other,
        }
    }
}
pub(crate) struct Font {
    data: Vec<u8>,
    index: u32,
    axes: Vec<FontAxis>,
    /// Outlines by glyph, for one place on the axes.
    glyphs: Mutex<Glyphs>,
}
type Glyphs = (BTreeMap<String, f64>, HashMap<u16, Arc<BezPath>>);
type Fonts = BTreeMap<(String, String), Arc<Font>>;
static FONTS: RwLock<Fonts> = RwLock::new(BTreeMap::new());

fn find(family: &str, style: &str) -> Option<Arc<Font>> {
    let fonts = FONTS.read().unwrap_or_else(|e| e.into_inner());
    fonts.get(&(family.into(), style.into())).cloned()
}
/// Make a font usable for texts. The index counts the fonts in one file.
pub fn add_font(family: &str, style: &str, data: Vec<u8>, index: u32) -> Result<(), &'static str> {
    const BROKEN: &str = "この書体は読み込めません";
    let face = ttf_parser::Face::parse(&data, index).map_err(|_| BROKEN)?;
    let tables = face.tables();
    if tables.glyf.is_none() && tables.cff.is_none() && tables.cff2.is_none() {
        return Err("輪郭のない書体は使えません");
    }
    let axes = face
        .variation_axes()
        .into_iter()
        .filter(|a| !a.hidden && a.min_value < a.max_value)
        .map(|a| FontAxis {
            tag: a.tag.to_string(),
            min: a.min_value.into(),
            default: a.def_value.into(),
            max: a.max_value.into(),
        })
        .collect();
    let font = Font {
        data,
        index,
        axes,
        glyphs: Default::default(),
    };
    let mut fonts = FONTS.write().unwrap_or_else(|e| e.into_inner());
    fonts.insert((family.into(), style.into()), Arc::new(font));
    Ok(())
}
pub fn has_font(family: &str, style: &str) -> bool {
    find(family, style).is_some()
}
pub fn font_axes(family: &str, style: &str) -> Vec<FontAxis> {
    find(family, style).map_or(vec![], |f| f.axes.clone())
}

struct Pen {
    path: BezPath,
    start: Point,
    last: Point,
    scale: f64,
}
impl Pen {
    fn at(&self, x: f32, y: f32) -> Point {
        Point::new(f64::from(x) * self.scale, -f64::from(y) * self.scale)
    }
}
impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = self.at(x, y);
        self.last = self.start;
        self.path.move_to(self.start)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.at(x, y);
        if p != self.last {
            self.path.line_to(p);
            self.last = p
        }
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        // Handles on both sides, like everything that is drawn here.
        let (p, end) = (self.at(x1, y1), self.at(x, y));
        let c = kurbo::QuadBez::new(self.last, p, end).raise();
        self.path.curve_to(c.p1, c.p2, c.p3);
        self.last = end
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let end = self.at(x, y);
        self.path.curve_to(self.at(x1, y1), self.at(x2, y2), end);
        self.last = end
    }
    fn close(&mut self) {
        // Closing draws the last straight side.
        if self.last == self.start && matches!(self.path.elements().last(), Some(PathEl::LineTo(_)))
        {
            self.path.pop();
        }
        self.path.close_path()
    }
}

pub(crate) struct Glyph {
    pub path: BezPath,
    /// The characters that it stands for.
    pub chars: Range<usize>,
}
pub(crate) struct Line {
    /// Without the line break.
    pub chars: Range<usize>,
    /// Places before each character and behind the last.
    pub stops: Vec<f64>,
    pub y: f64,
}
/// Letters in units of the font size, with y down.
pub(crate) struct Layout {
    pub glyphs: Vec<Glyph>,
    pub lines: Vec<Line>,
    pub missing: Vec<char>,
}
/// Whether letters whose boxes meet really share an area.
fn overlap(letters: &[&BezPath]) -> bool {
    let inside = |k: usize| {
        let start = letters[k].elements().first().and_then(|e| e.end_point());
        let mut others = letters.iter().enumerate().filter(|o| o.0 != k);
        start.is_some_and(|p| others.any(|o| o.1.winding(p) != 0))
    };
    letters.len() > 1 && (planar::touches(letters, 1e-3) || (0..letters.len()).any(inside))
}
/// Letters as one outline for the even-odd rule, also where they overlap.
pub(crate) fn join(letters: &[&BezPath]) -> BezPath {
    let boxes: Vec<_> = letters.iter().map(|p| p.bounding_box()).collect();
    let mut done = vec![false; boxes.len()];
    let mut all = BezPath::new();
    for first in 0..boxes.len() {
        if std::mem::replace(&mut done[first], true) {
            continue;
        }
        let mut cluster = vec![first];
        let mut at = 0;
        while let Some(&k) = cluster.get(at) {
            at += 1;
            for j in first + 1..boxes.len() {
                if !done[j] && boxes[j].overlaps(boxes[k]) {
                    done[j] = true;
                    cluster.push(j)
                }
            }
        }
        cluster.sort_unstable();
        let pieces: Vec<_> = cluster.iter().map(|&k| letters[k]).collect();
        match overlap(&pieces).then(|| planar::even(&pieces)).flatten() {
            Some(joined) => all.extend(joined),
            None => pieces.into_iter().for_each(|p| all.extend(p)),
        }
    }
    all
}
impl Layout {
    /// Top and bottom of a line around its baseline.
    pub const BODY: [f64; 2] = [-0.88, 0.12];
    /// All letters as one outline for the even-odd rule.
    pub fn outline(&self) -> BezPath {
        join(&self.glyphs.iter().map(|g| &g.path).collect::<Vec<_>>())
    }
    pub fn line_of(&self, index: usize) -> usize {
        self.lines
            .iter()
            .position(|l| index <= l.chars.end)
            .unwrap_or(self.lines.len() - 1)
    }
    /// The place before a character on the baseline.
    pub fn stop(&self, index: usize) -> Point {
        let line = &self.lines[self.line_of(index)];
        let k = index.saturating_sub(line.chars.start);
        Point::new(line.stops[k.min(line.stops.len() - 1)], line.y)
    }
    fn nearest(line: &Line, x: f64) -> usize {
        let gap = |k: &usize| (line.stops[*k] - x).abs();
        let best = (0..line.stops.len()).min_by(|a, b| gap(a).total_cmp(&gap(b)));
        line.chars.start + best.unwrap_or(0)
    }
    /// The gap between characters that is closest to a point.
    pub fn index_at(&self, p: Point) -> usize {
        let middle = (Self::BODY[0] + Self::BODY[1]) / 2.;
        let off = |l: &Line| (l.y + middle - p.y).abs();
        let line = self.lines.iter().min_by(|a, b| off(a).total_cmp(&off(b)));
        line.map_or(0, |l| Self::nearest(l, p.x))
    }
    /// The gap in the line above or below, if there is one.
    pub fn beside(&self, index: usize, down: bool) -> Option<usize> {
        let at = self.line_of(index);
        let next = if down { at + 1 } else { at.checked_sub(1)? };
        Some(Self::nearest(self.lines.get(next)?, self.stop(index).x))
    }
}
impl Font {
    fn glyph(&self, face: &rustybuzz::Face, id: u16, axes: &BTreeMap<String, f64>) -> Arc<BezPath> {
        let mut cache = self.glyphs.lock().unwrap_or_else(|e| e.into_inner());
        if cache.0 != *axes || cache.1.len() > 4000 {
            *cache = (axes.clone(), HashMap::new())
        }
        let known = cache.1.entry(id);
        let make = || {
            let mut pen = Pen {
                path: BezPath::new(),
                start: Point::ZERO,
                last: Point::ZERO,
                scale: 1. / f64::from(face.units_per_em()),
            };
            face.outline_glyph(GlyphId(id), &mut pen);
            // Fonts may build a letter of overlapping strokes.
            Arc::new(planar::even(&[&pen.path]).unwrap_or(pen.path))
        };
        known.or_insert_with(make).clone()
    }
    fn layout(&self, text: &Text) -> Option<Layout> {
        let mut face = rustybuzz::Face::from_slice(&self.data, self.index)?;
        let tag = |s: &str| {
            let b: [u8; 4] = s.as_bytes().try_into().ok()?;
            Some(Tag::from_bytes(&b))
        };
        // Other fonts may not know the axes that were chosen for this text.
        let mut axes = BTreeMap::new();
        for axis in &self.axes {
            if let (Some(&v), Some(t)) = (text.axes.get(&axis.tag), tag(&axis.tag)) {
                let v = v.clamp(axis.min, axis.max);
                axes.insert(axis.tag.clone(), v);
                face.set_variations(&[rustybuzz::Variation {
                    tag: t,
                    value: v as f32,
                }]);
            }
        }
        let ligatures = text.ligatures && text.tracking == 0.;
        let features: Vec<_> = [
            ("kern", text.kerning),
            ("palt", text.proportional),
            ("liga", ligatures),
            ("clig", ligatures),
        ]
        .iter()
        .filter_map(|&(t, on)| Some(rustybuzz::Feature::new(tag(t)?, on.into(), ..)))
        .collect();
        let em = f64::from(face.units_per_em());
        let mut layout = Layout {
            glyphs: vec![],
            lines: vec![],
            missing: vec![],
        };
        let mut start = 0;
        for (row, line) in text.content.split('\n').enumerate() {
            let y = row as f64 * text.leading;
            let chars: Vec<char> = line.chars().collect();
            let mut buffer = rustybuzz::UnicodeBuffer::new();
            for (k, &c) in chars.iter().enumerate() {
                buffer.add(c, k as u32)
            }
            buffer.guess_segment_properties();
            buffer.set_direction(rustybuzz::Direction::LeftToRight);
            let shaped = rustybuzz::shape(&face, &features, buffer);
            let (infos, places) = (shaped.glyph_infos(), shaped.glyph_positions());
            let mut stops = vec![0.; chars.len() + 1];
            // The place of the pen, and without the space behind the last one.
            let (mut x, mut end) = (0., 0.);
            let first = layout.glyphs.len();
            let mut k = 0;
            while k < infos.len() {
                let from = infos[k].cluster as usize;
                let same = infos[k..].iter().take_while(|i| i.cluster as usize == from);
                let count = same.count();
                let next = infos.get(k + count);
                let to = next.map_or(chars.len(), |i| i.cluster as usize);
                let mut width = 0.;
                for (info, at) in infos[k..k + count].iter().zip(&places[k..]) {
                    if info.glyph_id == 0 {
                        for &c in &chars[from..to] {
                            if !layout.missing.contains(&c) {
                                layout.missing.push(c)
                            }
                        }
                    } else {
                        let path = self.glyph(&face, info.glyph_id as u16, &axes);
                        if !path.is_empty() {
                            let shift = Vec2::new(
                                x + width + f64::from(at.x_offset) / em,
                                y - f64::from(at.y_offset) / em,
                            );
                            layout.glyphs.push(Glyph {
                                path: Affine::translate(shift) * &*path,
                                chars: start + from..start + to,
                            })
                        }
                    }
                    width += f64::from(at.x_advance) / em
                }
                for (k, stop) in stops[from..to].iter_mut().enumerate() {
                    *stop = x + width * k as f64 / (to - from) as f64
                }
                end = x + width;
                x = end + text.tracking;
                for c in from..to {
                    x += text.spaces.get(&((start + c) as u32)).unwrap_or(&0.)
                }
                k += count
            }
            stops[chars.len()] = end;
            let shift = match text.align {
                TextAlign::Left => 0.,
                TextAlign::Center => -end / 2.,
                TextAlign::Right => -end,
            };
            for s in &mut stops {
                *s += shift
            }
            for g in &mut layout.glyphs[first..] {
                g.path.apply_affine(Affine::translate((shift, 0.)))
            }
            layout.lines.push(Line {
                chars: start..start + chars.len(),
                stops,
                y,
            });
            start += chars.len() + 1
        }
        Some(layout)
    }
}

impl Item {
    /// What this path was typed as.
    pub fn text(&self) -> Option<&Text> {
        self.text.as_deref()
    }
    /// From the layout of the letters to the coordinates of the item.
    pub(crate) fn text_place(&self) -> Option<Affine> {
        Some(deform::unit(self.rect) * self.text.as_ref()?.frame)
    }
    /// The height of one em, as it is painted.
    pub fn font_size(&self) -> Option<f64> {
        let [_, _, x, y, ..] = self.text_place()?.as_coeffs();
        Some(x.hypot(y))
    }
    /// Scale around the start of the first line.
    pub(crate) fn set_font_size(&mut self, size: f64) {
        let (Some(place), Some(old)) = (self.text_place(), self.font_size()) else {
            return;
        };
        let origin = place * Point::ZERO;
        let by = size.clamp(0.1, 1e5) / old;
        let turn = |p: Point| origin + (p - origin) * by;
        let rect = Rect::from_points(
            turn(self.rect.origin()),
            turn(Point::new(self.rect.x1, self.rect.y1)),
        );
        if valid_rect(rect) {
            self.rect = rect
        }
    }
    /// Take over a text whose layout starts at this place. The effects of the
    /// item stretch with it, but notes about single points end.
    pub(crate) fn set_text(
        &mut self,
        mut text: Text,
        layout: &Layout,
        place: Affine,
    ) -> Result<(), &'static str> {
        let outline = layout.outline();
        if outline.elements().len() > Kind::ELEMENTS {
            return Err(LONG);
        }
        let (kind, rect) = normalize_path(&(place * outline)).ok_or(BLANK)?;
        text.frame = deform::unit(rect).inverse() * place;
        if !text.valid() {
            return Err(LONG);
        }
        self.plain();
        self.serifs.clear();
        self.widths.clear();
        self.kind = kind;
        self.rect = rect;
        self.text = Some(Box::new(text));
        Ok(())
    }
    /// Set the same letters differently.
    pub(crate) fn retype(&mut self, change: impl FnOnce(&mut Text)) -> Result<(), &'static str> {
        let (Some(text), Some(place)) = (&self.text, self.text_place()) else {
            return Ok(());
        };
        let mut next = (**text).clone();
        change(&mut next);
        if next == **text {
            return Ok(());
        }
        let layout = next.layout()?;
        self.set_text(next, &layout, place)
    }
}

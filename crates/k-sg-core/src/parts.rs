//! Parts: artwork that is stored once and shown by any number of linked copies.
use super::*;
use kurbo::Shape;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

/// Artwork in coordinates of its own. It is never shown itself, only by copies.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    pub(crate) items: Vec<Arc<Item>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) combinations: Vec<Combination>,
    #[serde(default, skip_serializing_if = "Groups::is_empty")]
    pub(crate) groups: Groups,
}
pub type Parts = BTreeMap<Id, Arc<Part>>;

/// A color of one copy, where no paint at all is a choice, too.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Paint {
    None,
    Color(u32),
}
impl From<Option<u32>> for Paint {
    fn from(v: Option<u32>) -> Self {
        v.map_or(Self::None, Self::Color)
    }
}
impl From<Paint> for Option<u32> {
    fn from(v: Paint) -> Self {
        match v {
            Paint::None => None,
            Paint::Color(c) => Some(c),
        }
    }
}
/// How one copy paints one shape differently from the part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Look {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fill: Option<Paint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stroke: Option<Paint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    appearance: Option<Appearance>,
}
impl Look {
    /// Remember what an edit changed.
    pub fn note(&mut self, old: &Item, new: &Item) {
        if old.fill != new.fill {
            self.fill = Some(new.fill.into())
        }
        if old.stroke != new.stroke {
            self.stroke = Some(new.stroke.into())
        }
        if old.width != new.width {
            self.width = Some(new.width)
        }
        if old.appearance != new.appearance {
            self.appearance = Some(new.appearance)
        }
    }
    /// Follow the part again in what an edit changed there.
    pub fn forget(&mut self, old: &Item, new: &Item) {
        if old.fill != new.fill {
            self.fill = None
        }
        if old.stroke != new.stroke {
            self.stroke = None
        }
        if old.width != new.width {
            self.width = None
        }
        if old.appearance != new.appearance {
            self.appearance = None
        }
    }
    pub fn apply(&self, item: &mut Item) {
        item.fill = self.fill.map_or(item.fill, Into::into);
        item.stroke = self.stroke.map_or(item.stroke, Into::into);
        item.width = self.width.unwrap_or(item.width);
        item.appearance = self.appearance.unwrap_or(item.appearance);
    }
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Makes a group a copy of a part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub part: Id,
    /// From the part to the coordinates that the members use.
    pub(crate) at: Affine,
    /// Shapes and groups of the part, with what stands for them in this copy.
    pub(crate) ids: BTreeMap<Id, Id>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) looks: BTreeMap<Id, Look>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) hidden: bool,
}
impl Placed {
    pub(crate) fn new(part: Id, at: Affine) -> Self {
        Self {
            part,
            at,
            ids: BTreeMap::new(),
            looks: BTreeMap::new(),
            hidden: false,
        }
    }
    /// Whether this copy has colors or lines of its own.
    pub fn recolored(&self) -> bool {
        !self.looks.is_empty()
    }
}

/// A painted area of a part, for a small picture of it.
#[derive(Clone, Debug)]
pub struct Swatch {
    pub path: BezPath,
    pub bounds: Rect,
    pub color: u32,
    pub alpha: f64,
}
impl Part {
    pub(crate) fn bounds(&self) -> Option<Rect> {
        let shown = self.items.iter().filter(|i| !i.hidden).map(|i| i.rect);
        let all = self.items.iter().map(|i| i.rect);
        shown
            .reduce(|a, b| a.union(b))
            .or_else(|| all.reduce(|a, b| a.union(b)))
    }
    /// What the part looks like, from the back to the front.
    pub fn picture(&self, brushes: &Brushes) -> Vec<Swatch> {
        self.areas(brushes, false)
    }
    /// The same with exact outlines of lines, for further use.
    pub(crate) fn shapes(&self) -> Vec<Swatch> {
        self.areas(&Brushes::new(), true)
    }
    fn areas(&self, brushes: &Brushes, exact: bool) -> Vec<Swatch> {
        let mut doc = Document::default();
        doc.items = self.items.clone();
        doc.combinations = self.combinations.clone();
        doc.groups = self.groups.clone();
        doc.brushes = brushes.clone();
        let index = document::Index::new(&doc);
        let mut result = Vec::new();
        for i in doc.items().filter(|i| !i.hidden) {
            let e = &index.cache[&i.id];
            let bare = i.decor().is_some_and(|d| d.bare);
            let mut add = |path: BezPath, color, alpha| {
                let bounds = path.bounding_box();
                if !path.is_empty() && alpha > 0. && bounds.is_finite() {
                    result.push(Swatch {
                        path,
                        bounds,
                        color,
                        alpha,
                    })
                }
            };
            if let Some(color) = i.fill.filter(|_| !bare) {
                for s in e.sides() {
                    add(s.area.clone(), s.color(color), i.appearance.fill_alpha)
                }
                let area = e.fill_area.as_ref().unwrap_or(e.outline());
                add(area.clone(), color, i.appearance.fill_alpha)
            }
            if let Some(color) = i.stroke.filter(|_| i.width > 0. && !bare) {
                let plain = e.fill_area.is_none() && e.merged.is_none() && !e.combined;
                let line = if exact && plain {
                    stroke_shape(i, e.outline())
                } else {
                    let line = e.stroke_area.clone();
                    line.unwrap_or_else(|| stroke_outline(i, e.outline()))
                };
                add(line, color, i.appearance.stroke_alpha)
            }
            for b in e.ornaments(i) {
                add(b.area(), b.color, b.alpha)
            }
        }
        result
    }
    pub(crate) fn valid(&self, next: Id) -> bool {
        let mut ids = HashSet::new();
        let known = |id: Id| id != 0 && id < next;
        let items = self.items.iter().all(|i| {
            i.valid()
                && known(i.id)
                && !i.kind.frame()
                && i.parent.is_none()
                && i.group.is_none_or(|g| self.groups.contains_key(&g))
                && ids.insert(i.id)
        });
        let homes: BTreeMap<_, _> = self.items.iter().map(|i| (i.id, i.group)).collect();
        self.name.len() <= 256
            && !self.items.is_empty()
            && items
            && self.groups.iter().all(|(&id, g)| {
                known(id)
                    && g.part.is_none()
                    && ids.insert(id)
                    && g.parent.is_none_or(|p| self.groups.contains_key(&p))
                    && g.mask.is_none_or(|m| homes.get(&m) == Some(&Some(id)))
            })
            && self
                .combinations
                .iter()
                .all(|fx| fx.sources.iter().all(|id| homes.contains_key(id)))
    }
}

/// Everything inside of one copy, as it is in the document.
#[derive(Clone, Default)]
pub(crate) struct Shot {
    pub items: Vec<Arc<Item>>,
    pub groups: Groups,
    pub combinations: Vec<Combination>,
}
impl Shot {
    pub fn same(&self, other: &Self) -> bool {
        self.items.len() == other.items.len()
            && self.pairs(other).all(|(a, b)| same(a, b))
            && self.groups == other.groups
            && self.combinations == other.combinations
    }
    /// Whether both hold the same shapes, no matter what these look like.
    pub fn alike(&self, other: &Self) -> bool {
        self.items.len() == other.items.len()
            && self
                .pairs(other)
                .all(|(a, b)| a.id == b.id && a.group == b.group)
            && self.groups == other.groups
            && self.combinations == other.combinations
    }
    pub fn pairs<'a>(
        &'a self,
        other: &'a Self,
    ) -> impl Iterator<Item = (&'a Arc<Item>, &'a Arc<Item>)> {
        self.items.iter().zip(&other.items)
    }
}
pub(crate) fn same(a: &Arc<Item>, b: &Arc<Item>) -> bool {
    Arc::ptr_eq(a, b) || a == b
}

impl Document {
    pub fn parts(&self) -> &Parts {
        &self.parts
    }
    /// The copy around a group, or the group itself.
    pub fn copy_around(&self, group: Option<Id>) -> Option<Id> {
        std::iter::successors(group, |g| self.groups.get(g)?.parent)
            .filter(|g| self.groups.get(g).is_some_and(|g| g.part.is_some()))
            .last()
    }
    /// The copy that an item belongs to.
    pub fn copy_of(&self, item: &Item) -> Option<Id> {
        self.copy_around(item.group)
    }
    /// Groups that show a part.
    pub fn copies(&self, part: Id) -> impl Iterator<Item = Id> {
        self.groups
            .iter()
            .filter(move |(_, g)| g.part.as_ref().is_some_and(|p| p.part == part))
            .map(|(&id, _)| id)
    }
    pub(crate) fn shots(&self) -> BTreeMap<Id, Shot> {
        let homes: BTreeMap<Id, Id> = self
            .groups
            .keys()
            .filter_map(|&g| Some((g, self.copy_around(Some(g))?)))
            .collect();
        let mut result: BTreeMap<Id, Shot> = BTreeMap::new();
        if homes.is_empty() {
            return result;
        }
        let mut places = BTreeMap::new();
        for i in &self.items {
            if let Some(home) = i.group.and_then(|g| homes.get(&g)) {
                result.entry(*home).or_default().items.push(i.clone());
                places.insert(i.id, *home);
            }
        }
        for (g, home) in homes {
            if g != home
                && let Some(shot) = result.get_mut(&home)
            {
                shot.groups.insert(g, self.groups[&g].clone());
            }
        }
        for fx in &self.combinations {
            let home = fx.sources.first().and_then(|id| places.get(id));
            if let Some(home) = home
                && fx.sources.iter().all(|id| places.get(id) == Some(home))
                && let Some(shot) = result.get_mut(home)
            {
                shot.combinations.push(fx.clone())
            }
        }
        result
    }
    pub(crate) fn validate_parts(&self) -> Result<(), String> {
        let ids: HashSet<_> = self.items().map(|i| i.id).collect();
        let whole = self.parts.iter().all(|(&id, part)| {
            id != 0
                && id < self.next
                && !ids.contains(&id)
                && !self.groups.contains_key(&id)
                && part.valid(self.next)
        });
        let shots = self.shots();
        let linked = self.groups.iter().all(|(id, g)| {
            let Some(placed) = &g.part else { return true };
            let (Some(part), Some(shot)) = (self.parts.get(&placed.part), shots.get(id)) else {
                return false;
            };
            let members = shot.items.iter().map(|i| i.id);
            let members: HashSet<_> = members.chain(shot.groups.keys().copied()).collect();
            let content = part.items.iter().map(|i| i.id);
            placed.at.is_finite()
                && placed.at.determinant() != 0.
                && placed.ids.len() == part.items.len() + part.groups.len()
                && members == placed.ids.values().copied().collect()
                && members.len() == placed.ids.len()
                && content
                    .chain(part.groups.keys().copied())
                    .all(|id| placed.ids.contains_key(&id))
                && shot.items.iter().all(|i| i.parent == shot.items[0].parent)
        });
        if whole && linked {
            Ok(())
        } else {
            Err("Part のデータが正しくありません".into())
        }
    }
}

impl Item {
    /// The same shape after a motion. It keeps its kind and numbers as long as
    /// they can describe the result, and becomes a path otherwise.
    pub(crate) fn mapped(&self, m: Affine) -> Option<Self> {
        let [a, _, _, d, e, f] = m.as_coeffs();
        let r = self.rect;
        let mut i = self.clone();
        if straight(m) {
            i.rect = Rect::from_points((a * r.x0 + e, d * r.y0 + f), (a * r.x1 + e, d * r.y1 + f));
            if a < 0. {
                i.flip(false)
            }
            if d < 0. {
                i.flip(true)
            }
            if a < 0. || d < 0. {
                i.carry(r, Affine::new([a, 0., 0., d, e, f]))
            }
        } else if !i.turn(m) {
            let path = m * self.kind.path_with_corners(r, &self.corner_overrides);
            (i.kind, i.rect) = normalize_path(&path)?;
            i.corner_overrides.clear();
            i.carry(r, m)
        }
        i.valid().then_some(i)
    }
    /// Turn shapes that have an angle of their own, or need none.
    fn turn(&mut self, m: Affine) -> bool {
        let [a, b, c, d, ..] = m.as_coeffs();
        let r = self.rect;
        let (s, t) = (a.hypot(b), c.hypot(d));
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(1.);
        if !near(r.width(), r.height()) || !near(s, t) || (a * c + b * d).abs() > 1e-9 * s * t {
            return false;
        }
        match self.kind {
            Kind::Ellipse => (),
            Kind::Radial(_) => {
                if m.determinant() < 0. {
                    self.flip(true)
                }
                if let Kind::Radial(v) = &mut self.kind {
                    v.rotation = (v.rotation + b.atan2(a).to_degrees()) % 360.
                }
            }
            _ => return false,
        }
        self.rect = Rect::from_center_size(m * r.center(), (r.width() * s, r.height() * s));
        self.carry(r, m);
        true
    }
    /// Whether nothing but place, size and paint differ.
    pub(crate) fn same_shape(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.corner_overrides == other.corner_overrides
            && self.g2_locks == other.g2_locks
            && self.same_points(other)
            && self.same_details(other)
            && self.min_width == other.min_width
            && self.name == other.name
            && self.hidden == other.hidden
            && self.group == other.group
    }
    /// Notes about single anchors, and the numbers under them.
    fn same_points(&self, other: &Self) -> bool {
        self.anchor_kinds == other.anchor_kinds
            && self.recipe == other.recipe
            && self.text == other.text
            && self.skeleton == other.skeleton
            && self.kept == other.kept
    }
    fn same_details(&self, other: &Self) -> bool {
        self.serifs == other.serifs
            && self.widths == other.widths
            && self.deformers == other.deformers
            && self.decor == other.decor
    }
    pub(crate) fn same_paint(&self, other: &Self) -> bool {
        self.fill == other.fill
            && self.stroke == other.stroke
            && self.width == other.width
            && self.appearance == other.appearance
    }
    /// Repeat an edit of a copy, from old to new, on the shape of the part.
    pub(crate) fn follow(&self, old: &Self, new: &Self, at: Affine) -> Option<Self> {
        let mut i = self.clone();
        if new.name != old.name {
            i.name = new.name.clone()
        }
        if new.hidden != old.hidden {
            i.hidden = new.hidden
        }
        if new.fill != old.fill {
            i.fill = new.fill
        }
        if new.stroke != old.stroke {
            i.stroke = new.stroke
        }
        if new.width != old.width {
            i.width = new.width
        }
        if new.appearance != old.appearance {
            i.appearance = new.appearance
        }
        if new.min_width != old.min_width {
            i.min_width = new.min_width
        }
        let form = new.kind != old.kind
            || new.corner_overrides != old.corner_overrides
            || new.g2_locks != old.g2_locks
            || !new.same_points(old);
        if !form && new.rect == old.rect && new.same_details(old) {
            return i.valid().then_some(i);
        }
        let back = at.inverse();
        let shift = new.rect.origin() - old.rect.origin();
        if !form && new.same_details(old) && moved(old.rect, new.rect, Affine::translate(shift)) {
            let zero = back * Point::ZERO;
            i.rect = i.rect + (back * shift.to_point() - zero);
            return i.valid().then_some(i);
        }
        let new_here = new.mapped(back)?;
        let alike = std::mem::discriminant(&i.kind) == std::mem::discriminant(&new_here.kind);
        let resized = new.rect != old.rect;
        if straight(at) || (alike && !form && !resized) {
            // Leave numbers alone that did not change.
            if form {
                i.kind = new_here.kind;
                i.corner_overrides = new_here.corner_overrides;
                i.g2_locks = new_here.g2_locks;
                i.anchor_kinds = new_here.anchor_kinds;
                i.recipe = new_here.recipe;
                i.text = new_here.text;
                i.skeleton = new_here.skeleton;
                i.kept = new_here.kept
            }
            if resized {
                i.rect = new_here.rect
            }
        } else {
            i.kind = new_here.kind;
            i.corner_overrides = new_here.corner_overrides;
            i.g2_locks = new_here.g2_locks;
            i.anchor_kinds = new_here.anchor_kinds;
            i.recipe = new_here.recipe;
            i.text = new_here.text;
            i.skeleton = new_here.skeleton;
            i.kept = new_here.kept;
            i.rect = new_here.rect
        }
        i.serifs = new_here.serifs;
        i.widths = new_here.widths;
        i.deformers = new_here.deformers;
        i.decor = new_here.decor;
        i.valid().then_some(i)
    }
}
/// Whether a motion keeps horizontal and vertical lines.
fn straight(m: Affine) -> bool {
    let [a, b, c, d, ..] = m.as_coeffs();
    b.abs().max(c.abs()) <= 1e-9 * a.abs().max(d.abs())
}
/// Whether a motion along the axes takes one box to the other.
pub(crate) fn moved(old: Rect, new: Rect, m: Affine) -> bool {
    let near = |a: Point, b: Point| {
        let slack = 1e-7 * (1. + a.x.abs().max(a.y.abs()));
        (a.x - b.x).abs() <= slack && (a.y - b.y).abs() <= slack
    };
    near(m * old.origin(), new.origin())
        && near(m * Point::new(old.x1, old.y1), Point::new(new.x1, new.y1))
}

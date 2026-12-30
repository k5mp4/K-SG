use super::*;
use kurbo::{ParamCurveNearest, Shape};
use rstar::{AABB, RTree, RTreeObject};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::Write,
    path::Path,
    sync::Arc,
};

pub type Id = u64;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: Id,
    pub name: String,
    pub parent: Option<Id>,
    pub group: Option<Id>,
    pub rect: Rect,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub corner_overrides: BTreeMap<u32, f64>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub g2_locks: BTreeSet<usize>,
    /// What single anchors keep while they are edited, by their element.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub anchor_kinds: BTreeMap<usize, AnchorKind>,
    /// The generated shape under a path whose points were edited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) recipe: Option<Box<recipe::Recipe>>,
    /// What a path of letters was typed as. Edited points make it a plain path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) text: Option<Box<Text>>,
    /// Letters around this path, which holds their centerlines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) skeleton: Option<Box<Skeleton>>,
    /// Lasting numbers of the anchors by element, once they differ from the
    /// numbers of the elements.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) point_ids: Vec<u32>,
    /// The outline stays symmetric to this axis or center, in its unit box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) symmetry: Option<Axis>,
    /// Places that an inspection must not report again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) kept: Vec<diagnose::Kept>,
    pub fill: Option<u32>,
    pub stroke: Option<u32>,
    pub width: f64,
    /// Endings of sides. They come before the effects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) serifs: Vec<Serif>,
    /// Smooth width profiles along selected regions of the shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) widths: Vec<WidthRegion>,
    /// Strokes of the filled area never get thinner than this. 0 leaves them.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min_width: f64,
    /// Applied in this order to the outline.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) deformers: Vec<Deformer>,
    /// Lines, brushes and reflections that follow the finished outline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) decor: Option<Box<Decor>>,
    #[serde(default, skip_serializing_if = "Appearance::is_default")]
    pub appearance: Appearance,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}
fn is_zero(v: &f64) -> bool {
    *v == 0.
}
impl Item {
    pub(crate) const WIDEST: f64 = 1e5;
    /// A line without a fill has a width of its own.
    pub(crate) fn least_width(&self) -> f64 {
        if self.fill.is_some() {
            self.min_width
        } else {
            0.
        }
    }
    pub fn new(kind: Kind, rect: Rect, fill: u32) -> Self {
        Self {
            id: 0,
            hidden: false,
            corner_overrides: BTreeMap::new(),
            g2_locks: BTreeSet::new(),
            anchor_kinds: BTreeMap::new(),
            recipe: None,
            text: None,
            skeleton: None,
            point_ids: vec![],
            symmetry: None,
            kept: vec![],
            name: kind.name().into(),
            parent: None,
            group: None,
            rect,
            kind,
            fill: Some(fill),
            stroke: None,
            width: 2.,
            serifs: vec![],
            widths: vec![],
            min_width: 0.,
            deformers: vec![],
            decor: None,
            appearance: Default::default(),
        }
    }
    pub fn valid(&self) -> bool {
        valid_rect(self.rect)
            && self.kind.valid()
            && self.deformers.len() <= Deformer::MANY
            && (self.deformers.is_empty() || !self.kind.frame())
            && self.deformers.iter().all(Deformer::valid)
            && self
                .decor
                .as_ref()
                .is_none_or(|d| !self.kind.frame() && d.valid())
            && (0.0..=Self::WIDEST).contains(&self.min_width)
            && (self.min_width == 0. || !self.kind.frame())
            && (self.serifs.is_empty()
                || self.serifs.len() <= Serif::MANY
                    && matches!(&self.kind, Kind::Path(p) if self.serifs.iter().all(|s| s.valid(p))))
            && (self.widths.is_empty()
                || !self.kind.frame()
                    && self.widths.len() <= WidthRegion::MANY
                    && self.widths.iter().all(WidthRegion::valid))
            && (self.g2_locks.is_empty()
                || matches!(&self.kind,Kind::Path(p)
                if junctions(p).iter().filter(|j|j.lockable && self.g2_locks.contains(&j.index)).count()==self.g2_locks.len()))
            && (self.anchor_kinds.is_empty()
                || matches!(&self.kind, Kind::Path(p) if self.anchor_kinds.keys().all(|&k| {
                    p.elements().get(k).is_some_and(|e| e.end_point().is_some())
                })))
            && self
                .recipe
                .as_ref()
                .is_none_or(|r| matches!(self.kind, Kind::Path(_)) && r.valid())
            && self
                .text
                .as_ref()
                .is_none_or(|t| matches!(self.kind, Kind::Path(_)) && t.valid())
            && self
                .skeleton
                .as_ref()
                .is_none_or(|s| matches!(&self.kind, Kind::Path(p) if s.valid(p)))
            && self.valid_point_ids()
            && self
                .symmetry
                .is_none_or(|a| matches!(self.kind, Kind::Path(_)) && a.valid())
            && self.kept.len() <= diagnose::Kept::MANY
            && self.kept.iter().all(|k| k.at.is_finite())
            && [self.appearance.stroke_alpha, self.appearance.fill_alpha]
                .iter()
                .all(|x| (0.0..=1.).contains(x))
            && self
                .corner_overrides
                .iter()
                .all(|(&k, &v)| match self.kind {
                    Kind::Rectangle { .. } => k < 4 && (0.0..=1e7).contains(&v),
                    Kind::Radial(s) => k < 2 * s.count && v.abs() <= Radial::ROUND,
                    _ => false,
                })
            && (0.0..=1024.).contains(&self.width)
            && self.name.len() <= 256
            && self
                .fill
                .into_iter()
                .chain(self.stroke)
                .all(|v| v <= 0xffffff)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    version: u32,
    pub(crate) next: Id,
    pub(crate) items: Vec<Arc<Item>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) combinations: Vec<Combination>,
    #[serde(default, skip_serializing_if = "Groups::is_empty")]
    pub(crate) groups: Groups,
    #[serde(default, skip_serializing_if = "Parts::is_empty")]
    pub(crate) parts: Parts,
    /// Artwork for ornaments along paths.
    #[serde(default, skip_serializing_if = "Brushes::is_empty")]
    pub(crate) brushes: Brushes,
    /// Conditions between shapes, which edits keep.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) relations: Vec<Tie>,
    /// Only while the artwork of a brush is edited: its anchor point.
    #[serde(skip)]
    pub(crate) anchor: Option<Point>,
}
impl Default for Document {
    fn default() -> Self {
        Self {
            version: 1,
            next: 1,
            items: vec![],
            combinations: vec![],
            groups: Groups::new(),
            parts: Parts::new(),
            brushes: Brushes::new(),
            relations: vec![],
            anchor: None,
        }
    }
}
impl Document {
    pub fn items(&self) -> impl DoubleEndedIterator<Item = &Item> {
        self.items.iter().map(Arc::as_ref)
    }
    pub(crate) fn alloc(&mut self) -> Id {
        let id = self.next;
        self.next += 1;
        id
    }
    pub(crate) fn push(&mut self, mut item: Item) -> Id {
        let id = self.alloc();
        item.id = id;
        self.items.push(Arc::new(item));
        id
    }
    pub fn encode(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
    pub fn decode(data: &str) -> Result<Self, String> {
        let mut doc: Self = serde_json::from_str(data).map_err(|e| e.to_string())?;
        doc.name_groups();
        doc.validate()?;
        crate::relations::straighten_rows(&mut doc);
        Ok(doc)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 || self.next == 0 || self.next > 1 << 60 || self.items.len() > 100_000
        {
            return Err("対応していない K-SG のバージョンか、図形が多すぎます".into());
        }
        let mut ids = HashMap::new();
        for i in self.items() {
            if !i.valid()
                || i.id == 0
                || i.id >= self.next
                || ids.insert(i.id, i.kind.frame()).is_some()
            {
                return Err(format!("図形 #{} のデータが正しくありません", i.id));
            }
        }
        for i in self.items() {
            if i.parent
                .is_some_and(|p| i.kind.frame() || ids.get(&p) != Some(&true))
                || i.group.is_some_and(|g| {
                    i.kind.frame() || g == 0 || g >= self.next || ids.contains_key(&g)
                })
            {
                return Err("フレームかグループのデータが正しくありません".into());
            }
        }
        self.validate_groups()?;
        self.validate_parts()?;
        self.validate_brushes()?;
        self.validate_relations()?;
        self.validate_combinations()
    }
    pub fn scene(n: usize) -> Self {
        let mut d = Self::default();
        for i in 0..n {
            let x = (i % 100) as f64 * 60.;
            let y = (i / 100) as f64 * 60.;
            d.push(Item::new(
                if i % 2 == 0 {
                    Kind::Ellipse
                } else {
                    Kind::Rectangle { radius: 6. }
                },
                Rect::new(x, y, x + 48., y + 48.),
                0x353942,
            ));
        }
        d
    }
}
pub fn save_atomic(path: &Path, data: &str) -> Result<(), String> {
    let run = || -> std::io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
        file.write_all(data.as_bytes())?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    };
    run().map_err(|e| e.to_string())
}

#[derive(Clone, PartialEq)]
struct Entry(AABB<[f64; 2]>, Id);
impl RTreeObject for Entry {
    type Envelope = AABB<[f64; 2]>;
    fn envelope(&self) -> Self::Envelope {
        self.0
    }
}
fn envelope(r: Rect) -> AABB<[f64; 2]> {
    AABB::from_corners([r.x0, r.y0], [r.x1, r.y1])
}
pub struct Evaluated {
    pub rect: Rect,
    /// The source outline, which direct editing works on.
    pub path: BezPath,
    /// The outline after the effects of the item, if they change it.
    pub(crate) deformed: Option<BezPath>,
    /// Areas that effects add behind the shape, and what a mask leaves of them.
    pub(crate) relief: Vec<Side>,
    clipped: Option<Vec<Side>>,
    /// None uses the source geometry. An empty path suppresses just this channel.
    pub fill_area: Option<BezPath>,
    pub stroke_area: Option<BezPath>,
    /// Both areas before a mask took part of them away.
    pub(crate) unmasked: Option<Box<[Option<BezPath>; 2]>>,
    /// The outermost metaball around the item, and whether its result is
    /// painted with this item.
    pub(crate) merged: Option<Id>,
    pub(crate) owner: bool,
    /// The item takes part in a Pathfinder result.
    pub(crate) combined: bool,
    /// Ornaments along the outline, and what a mask leaves of them.
    pub(crate) decor: Option<Arc<Decorated>>,
    veiled: Option<Arc<Decorated>>,
    /// Reflections of the item's own paint.
    copies: std::cell::OnceCell<Vec<Arc<Batch>>>,
    /// Corners of the path that can be rounded, found when they are needed.
    pub(crate) grips: std::cell::OnceCell<Vec<RoundGrip>>,
    entry: Entry,
}
impl Evaluated {
    /// The outline that is painted.
    pub fn outline(&self) -> &BezPath {
        self.deformed.as_ref().unwrap_or(&self.path)
    }
    /// What is painted behind the fill, from the back to the front.
    pub fn sides(&self) -> &[Side] {
        self.clipped.as_deref().unwrap_or(&self.relief)
    }
    /// The box around everything behind the fill.
    fn behind(&self) -> Option<Rect> {
        let areas = self.sides().iter().filter(|s| !s.area.is_empty());
        areas
            .map(|s| s.area.bounding_box())
            .reduce(|a, b| a.union(b))
    }
    pub fn is_deformed(&self) -> bool {
        self.deformed.is_some()
    }
    /// Everything the outline and a centered line can cover.
    fn reach(&self, i: &Item) -> Rect {
        let path = self.outline();
        let pad = i.line_reach(path);
        let bounds = path.bounding_box();
        // The source of a changed outline is not painted.
        let bounds = if self.is_deformed() {
            bounds
        } else {
            self.rect.union(bounds)
        };
        let bounds = bounds.inflate(pad, pad);
        let bounds = self.behind().map_or(bounds, |b| bounds.union(b));
        self.adorned(bounds)
    }
    /// A box around the paint of the item, together with that of its ornaments.
    fn adorned(&self, own: Rect) -> Rect {
        let Some(d) = self.decorated() else {
            return own;
        };
        let twins = d.twins.iter().map(|m| m.transform_rect_bbox(own));
        let all = twins.fold(own, |a, b| a.union(b));
        d.bounds.map_or(all, |b| all.union(b))
    }
    /// The ornaments that show.
    pub fn decorated(&self) -> Option<&Arc<Decorated>> {
        self.veiled.as_ref().or(self.decor.as_ref())
    }
    /// Everything that is painted over the item, from the back to the front.
    pub fn ornaments(&self, i: &Item) -> impl Iterator<Item = &Arc<Batch>> {
        let shown = self.decorated();
        let copies = shown.map_or(&[][..], |d| self.copies(i, d));
        copies.iter().chain(shown.map_or(&[][..], |d| d.batches()))
    }
    fn copies(&self, i: &Item, d: &Decorated) -> &[Arc<Batch>] {
        self.copies.get_or_init(|| {
            let mut out = Vec::new();
            if i.decor().is_none_or(|d| d.bare) {
                return out;
            }
            let mut add = |area: &BezPath, color, alpha: f64, line: Option<f64>| {
                if area.is_empty() || alpha <= 0. {
                    return;
                }
                out.extend(d.twins.iter().map(|m| {
                    let path = *m * area;
                    let pad = line.unwrap_or(0.) * 0.5;
                    Arc::new(Batch {
                        bounds: path.bounding_box().inflate(pad, pad),
                        path,
                        color,
                        alpha,
                        line,
                        count: 1,
                    })
                }))
            };
            if let Some(color) = i.fill {
                for s in self.sides() {
                    add(&s.area, s.color(color), i.appearance.fill_alpha, None)
                }
                let area = self.fill_area.as_ref().unwrap_or(self.outline());
                add(area, color, i.appearance.fill_alpha, None)
            }
            if let Some(color) = i.stroke.filter(|_| i.width > 0.) {
                let alpha = i.appearance.stroke_alpha;
                match &self.stroke_area {
                    Some(area) => add(area, color, alpha, None),
                    None => add(self.outline(), color, alpha, Some(i.width)),
                }
            }
            out
        })
    }
    pub fn extent(&self) -> Rect {
        let a = self.entry.0.lower();
        let b = self.entry.0.upper();
        Rect::new(a[0], a[1], b[0], b[1])
    }
    fn dressed(i: &Arc<Item>, offset: Vec2, d: &Document, shown: &mut Shown, draft: bool) -> Self {
        let mut e = Self::new(i, offset);
        if i.decor.is_some() {
            e.decor = shown.result(i, e.outline(), offset, &d.brushes, draft);
            e.entry = Entry(envelope(e.adorned(e.extent())), i.id)
        }
        e
    }
    pub(crate) fn new(i: &Item, offset: Vec2) -> Self {
        let rect = i.rect + offset;
        let path = i.kind.path_with_corners(rect, &i.corner_overrides);
        let (deformed, relief) = match i.deformed(&path, rect) {
            Some(d) => (Some(d.path), d.sides),
            None => (None, vec![]),
        };
        let mut e = Self {
            rect,
            path,
            deformed,
            relief,
            clipped: None,
            entry: Entry(envelope(rect), i.id),
            fill_area: None,
            stroke_area: None,
            unmasked: None,
            merged: None,
            owner: false,
            combined: false,
            decor: None,
            veiled: None,
            copies: Default::default(),
            grips: Default::default(),
        };
        let path = e.outline();
        let stroke_area = i.outlined(path).then(|| stroke_outline(i, path));
        let mut bounds = e.reach(i);
        if let Some(area) = &stroke_area
            && !area.is_empty()
        {
            bounds = bounds.union(area.bounding_box());
        }
        e.stroke_area = stroke_area;
        e.entry = Entry(envelope(bounds), i.id);
        e
    }
    /// The common outline before masks around the metaball cut it.
    pub(crate) fn merged_area(&self) -> Option<&BezPath> {
        if !self.owner {
            return None;
        }
        let [fill, stroke] = match self.unmasked.as_deref() {
            Some([fill, stroke]) => [fill, stroke],
            None => [&self.fill_area, &self.stroke_area],
        };
        let shown = |a: &&BezPath| !a.is_empty();
        fill.as_ref()
            .filter(shown)
            .or(stroke.as_ref().filter(shown))
    }
    pub fn hit(&self, i: &Item, p: Point, tolerance: f64) -> bool {
        if i.kind.frame() {
            return self.rect.contains(p);
        }
        let hit_area = |path: &BezPath, dist: f64| {
            path.winding(p).abs() % 2 == 1
                || path
                    .segments()
                    .any(|s| s.nearest(p, 0.01).distance_sq <= dist * dist)
        };
        let near = Rect::from_center_size(p, (tolerance * 2., tolerance * 2.));
        if self.decor.is_some()
            && self.ornaments(i).any(|b| {
                let reach = b.line.map_or(0., |w| w * 0.5);
                b.bounds.overlaps(near)
                    && if b.line.is_some() {
                        let far = (tolerance + reach).powi(2);
                        b.path
                            .segments()
                            .any(|s| s.nearest(p, 0.01).distance_sq <= far)
                    } else {
                        hit_area(&b.path, tolerance)
                    }
            })
        {
            return true;
        }
        // The path itself can always be taken.
        if i.decor().is_some_and(|d| d.bare) {
            return self
                .outline()
                .segments()
                .any(|s| s.nearest(p, 0.01).distance_sq <= tolerance * tolerance);
        }
        if i.fill.is_some()
            && i.appearance.fill_alpha > 0.
            && (hit_area(self.fill_area.as_ref().unwrap_or(self.outline()), tolerance)
                || self.sides().iter().any(|s| hit_area(&s.area, tolerance)))
        {
            return true;
        }
        if i.stroke.is_some() && i.appearance.stroke_alpha > 0. && i.width > 0. {
            if let Some(path) = &self.stroke_area {
                return hit_area(path, tolerance);
            }
            return self
                .outline()
                .segments()
                .any(|s| s.nearest(p, 0.01).distance_sq <= (tolerance + i.width / 2.).powi(2));
        }
        i.stroke.is_none()
            && i.fill.is_none()
            && self
                .outline()
                .segments()
                .any(|s| s.nearest(p, 0.01).distance_sq <= tolerance * tolerance)
    }
}

#[derive(Default)]
pub(crate) struct Index {
    pub slots: HashMap<Id, usize>,
    pub cache: HashMap<Id, Evaluated>,
    tree: RTree<Entry>,
    children: HashMap<Id, Vec<Id>>,
    pub roots: Vec<Id>,
    /// Results by group, kept while their sources stay the same.
    pub blobs: HashMap<Id, metaball::Blob>,
    /// Blend results by group, including compatibility and kink diagnostics.
    pub morphs: HashMap<Id, morph::MorphResult>,
    /// Metaballs and ornaments may be less accurate during a drag.
    pub draft: bool,
    shown: Shown,
}
impl Index {
    pub fn new(d: &Document) -> Self {
        Self::reusing(d, Self::default())
    }
    /// Start over, but keep the metaballs and ornaments that did not change.
    pub fn reusing(d: &Document, old: Self) -> Self {
        let mut idx = Self {
            blobs: old.blobs,
            shown: old.shown,
            ..Self::default()
        };
        for (k, i) in d.items().enumerate() {
            idx.slots.insert(i.id, k);
            if let Some(p) = i.parent {
                idx.children.entry(p).or_default().push(i.id)
            } else {
                idx.roots.push(i.id)
            }
        }
        let mut entries = Vec::with_capacity(d.items.len());
        for i in &d.items {
            let offset = idx.offset(d, i.parent);
            let e = Evaluated::dressed(i, offset, d, &mut idx.shown, false);
            entries.push(e.entry.clone());
            idx.cache.insert(i.id, e);
        }
        idx.tree = RTree::bulk_load(entries);
        let slots = &idx.slots;
        idx.shown.tidy(|id| slots.contains_key(&id));
        idx.refresh_effects(d);
        idx
    }
    pub fn refresh_effects(&mut self, d: &Document) {
        let masks = d.groups.values().any(Group::changes);
        if d.combinations.is_empty() && !masks {
            return;
        }
        // Restore raw geometry for every participant before evaluating the two independent channels.
        let mut affected = std::collections::HashSet::new();
        let sources = d.combinations.iter().flat_map(|fx| &fx.sources).copied();
        let masked = d
            .items()
            .filter(|i| masks && d.chain(i).any(|g| d.groups[&g].changes()))
            .map(|i| i.id);
        for id in sources.chain(masked) {
            if !affected.insert(id) {
                continue;
            }
            let i = &d.items[self.slots[&id]];
            let e = self.cache.get_mut(&id).unwrap();
            self.tree.remove(&e.entry);
            e.fill_area = None;
            e.stroke_area = i
                .outlined(e.outline())
                .then(|| stroke_outline(i, e.outline()));
            e.unmasked = None;
            e.clipped = None;
            e.merged = None;
            e.owner = false;
            e.combined = false;
            e.veiled = None;
            e.copies = Default::default();
        }
        for fx in &d.combinations {
            let root = fx.sources[0];
            if d.items[self.slots[&root]].hidden {
                continue;
            }
            let output = combine(
                fx,
                fx.sources.iter().filter_map(|id| {
                    let i = &*d.items[self.slots[id]];
                    (!i.hidden).then_some((i, self.cache[id].outline()))
                }),
            );
            let mut result = Some(output);
            for id in &fx.sources {
                let e = self.cache.get_mut(id).unwrap();
                let area = Some(result.take().unwrap_or_default());
                e.combined = true;
                match fx.channel {
                    Channel::Fill => {
                        e.fill_area = area;
                        // The sides would not fit the result.
                        e.clipped = Some(vec![])
                    }
                    Channel::Stroke => e.stroke_area = area,
                }
            }
        }
        if masks {
            self.apply_groups(d)
        }
        for id in affected {
            let i = &d.items[self.slots[&id]];
            let e = self.cache.get_mut(&id).unwrap();
            if e.unmasked.is_some() && !d.groups.values().any(|g| g.mask == Some(id)) {
                // Only what shows counts, which may be nothing.
                let areas = [&e.fill_area, &e.stroke_area].into_iter().flatten();
                let shown = areas
                    .filter(|a| !a.is_empty())
                    .map(|a| a.bounding_box())
                    .chain(e.behind())
                    .chain(e.ornaments(i).map(|b| b.bounds))
                    .reduce(|a, b| a.union(b));
                let c = e.rect.center();
                e.entry = Entry(envelope(shown.unwrap_or(Rect::from_points(c, c))), id);
                self.tree.insert(e.entry.clone());
                continue;
            }
            let mut bounds = e.reach(i);
            for area in [&e.fill_area, &e.stroke_area].into_iter().flatten() {
                if !area.is_empty() {
                    bounds = bounds.union(area.bounding_box());
                }
            }
            e.entry = Entry(envelope(bounds), id);
            self.tree.insert(e.entry.clone());
        }
    }
    /// Work from the inner groups outwards, so that each one takes what the
    /// groups inside of it show.
    fn apply_groups(&mut self, d: &Document) {
        let mut order: Vec<_> = d
            .groups
            .iter()
            .filter(|(_, g)| g.changes())
            .map(|(&id, g)| {
                let outer = std::iter::successors(g.parent, |p| d.groups.get(p)?.parent);
                (outer.count(), id)
            })
            .collect();
        order.sort_unstable_by(|a, b| b.cmp(a));
        self.blobs
            .retain(|g, _| d.groups.get(g).is_some_and(|g| g.metaball.is_some()));
        self.morphs
            .retain(|g, _| d.groups.get(g).is_some_and(|g| g.morph.is_some()));
        for (_, g) in order {
            let inside: Vec<_> = d.items().filter(|i| d.chain(i).any(|k| k == g)).collect();
            if let Some(settings) = d.groups[&g].metaball {
                self.apply_metaball(d, g, settings, &inside)
            } else if let Some(settings) = d.groups[&g].morph {
                self.apply_morph(d, g, settings, &inside)
            } else {
                self.apply_mask(d, g, &inside)
            }
        }
    }
    /// One item, the back one, carries the interpolated outline between the two masters.
    fn apply_morph(&mut self, d: &Document, g: Id, settings: Morph, inside: &[&Item]) {
        let shown =
            |i: &Item| !i.hidden && i.parent.is_none_or(|p| !d.items[self.slots[&p]].hidden);
        let visible: Vec<&Item> = inside.iter().copied().filter(|i| shown(i)).collect();
        let Some(&first) = visible.first() else {
            self.morphs.remove(&g);
            return;
        };
        let path_a = self.cache[&first.id].outline().clone();
        let result = if let Some(&second) = visible.get(1) {
            let path_b = self.cache[&second.id].outline().clone();
            morph::interpolate(&path_a, &path_b, settings.weight)
        } else {
            morph::MorphResult {
                path: path_a,
                status: MorphStatus::Ready { kinks: vec![] },
            }
        };
        let area = result.path.clone();
        self.morphs.insert(g, result);
        let owner = Some(first.id);
        for i in inside {
            let e = self.cache.get_mut(&i.id).unwrap();
            e.unmasked = None;
            e.clipped = Some(vec![]);
            // Ornaments follow a source, which does not show here.
            e.veiled = e.decor.as_ref().map(|_| Default::default());
            e.merged = Some(g);
            e.owner = owner == Some(i.id);
            (e.fill_area, e.stroke_area) = if !e.owner {
                (Some(BezPath::new()), Some(BezPath::new()))
            } else if i.fill.is_some() {
                let line = i.stroke.is_some().then(|| stroke_outline(i, &area));
                (Some(area.clone()), Some(line.unwrap_or_default()))
            } else if i.stroke.is_some() {
                (Some(BezPath::new()), Some(stroke_outline(i, &area)))
            } else {
                (Some(area.clone()), Some(BezPath::new()))
            };
        }
    }
    /// One item, the back one, is painted with the common outline.
    fn apply_metaball(&mut self, d: &Document, g: Id, settings: Metaball, inside: &[&Item]) {
        let shown =
            |i: &Item| !i.hidden && i.parent.is_none_or(|p| !d.items[self.slots[&p]].hidden);
        let mut owner = None;
        let mut sources = Vec::new();
        for i in inside.iter().filter(|i| shown(i)) {
            let e = &self.cache[&i.id];
            let fill = e.fill_area.as_ref().unwrap_or(e.outline());
            let source = metaball::source(i, fill, e.stroke_area.as_ref());
            if !source.is_empty() {
                owner = owner.or(Some(i.id));
                sources.push(source)
            }
        }
        let known = self
            .blobs
            .get(&g)
            .is_some_and(|b| b.fits(&sources, settings, self.draft));
        if !known {
            let blob = metaball::Blob::new(sources, settings, self.draft);
            self.blobs.insert(g, blob);
        }
        let area = &self.blobs[&g].area;
        for i in inside {
            let e = self.cache.get_mut(&i.id).unwrap();
            e.unmasked = None;
            e.clipped = Some(vec![]);
            // Ornaments follow a source, which does not show here.
            e.veiled = e.decor.as_ref().map(|_| Default::default());
            e.merged = Some(g);
            e.owner = owner == Some(i.id);
            (e.fill_area, e.stroke_area) = if !e.owner {
                (Some(BezPath::new()), Some(BezPath::new()))
            } else if i.fill.is_some() {
                let line = i.stroke.is_some().then(|| stroke_outline(i, area));
                (Some(area.clone()), Some(line.unwrap_or_default()))
            } else {
                (Some(BezPath::new()), Some(area.clone()))
            };
        }
    }
    /// Masks are not painted, and the rest of their group only inside of them.
    fn apply_mask(&mut self, d: &Document, g: Id, inside: &[&Item]) {
        let item = |id: Id| &*d.items[self.slots[&id]];
        let Some(mask) = d.active_mask(g, |m| !item(m).hidden) else {
            return;
        };
        let shape = Clip::new(item(mask), self.cache[&mask].outline());
        for &i in inside {
            let e = self.cache.get_mut(&i.id).unwrap();
            if let Some(shown) = e.decorated().cloned() {
                // The reflections are cut where they are, not where they come from.
                let cut = |area: &BezPath| {
                    if i.id == mask {
                        return BezPath::new();
                    }
                    clip(i, area, std::iter::once(&shape))
                };
                let copies = e.copies(i, &shown).iter().map(|b| {
                    let path = cut(&b.area());
                    let bounds = path.bounding_box();
                    Arc::new(Batch {
                        path,
                        bounds,
                        line: None,
                        ..Batch::clone(b)
                    })
                });
                let copies: Vec<_> = copies.filter(|b| !b.path.is_empty()).collect();
                e.copies = copies.into();
                e.veiled = Some(Arc::new(shown.clipped(cut)))
            }
            let before = [e.fill_area.take(), e.stroke_area.take()];
            let (mut fill, mut stroke) = (BezPath::new(), BezPath::new());
            let mut sides = vec![];
            if i.id != mask {
                sides = e.sides().to_vec();
                for s in &mut sides {
                    s.area = clip(i, &s.area, std::iter::once(&shape))
                }
                if i.fill.is_some() {
                    let area = before[0].as_ref().unwrap_or(e.outline());
                    fill = clip(i, area, std::iter::once(&shape))
                }
                if i.stroke.is_some() {
                    let line;
                    let area = match &before[1] {
                        Some(area) => area,
                        None => {
                            line = stroke_outline(i, e.outline());
                            &line
                        }
                    };
                    stroke = clip(i, area, std::iter::once(&shape))
                }
            }
            e.fill_area = Some(fill);
            e.stroke_area = Some(stroke);
            e.clipped = Some(sides);
            // The first state counts, before any of several masks.
            e.unmasked.get_or_insert_with(|| Box::new(before));
        }
    }
    /// Items whose ornaments still show fewer details.
    pub fn drafts(&self) -> Vec<Id> {
        self.shown.drafts().collect()
    }
    pub fn offset(&self, d: &Document, parent: Option<Id>) -> Vec2 {
        parent.map_or(Vec2::ZERO, |p| {
            d.items[self.slots[&p]].rect.origin().to_vec2()
        })
    }
    pub fn children(&self, id: Id) -> &[Id] {
        self.children.get(&id).map_or(&[], Vec::as_slice)
    }
    pub fn update(&mut self, d: &Document, id: Id) {
        let i = &d.items[self.slots[&id]];
        let offset = self.offset(d, i.parent);
        let e = Evaluated::dressed(i, offset, d, &mut self.shown, self.draft);
        self.tree.remove(&self.cache[&id].entry);
        self.tree.insert(e.entry.clone());
        self.cache.insert(id, e);
        if i.kind.frame() {
            for child in self.children(id).to_vec() {
                self.update(d, child)
            }
        }
    }
    pub fn visible(&self, d: &Document, r: Rect) -> Vec<Id> {
        let mut ids: Vec<_> = self
            .tree
            .locate_in_envelope_intersecting(envelope(r))
            .map(|e| e.1)
            .filter(|id| {
                let i = &d.items[self.slots[id]];
                !i.hidden && i.parent.is_none_or(|p| !d.items[self.slots[&p]].hidden)
            })
            .collect();
        ids.sort_unstable_by_key(|id| {
            let slot = self.slots[id];
            let item = &d.items[slot];
            (
                item.parent.map(|p| self.slots[&p]).unwrap_or(slot),
                !item.kind.frame(),
                slot,
            )
        });
        ids
    }
}

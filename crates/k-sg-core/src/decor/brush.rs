//! Vector artwork that is placed along paths. A document holds the brushes it
//! uses, so it looks the same everywhere.
use super::*;

/// How a brush is placed when it is chosen for a path.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub mode: BrushMode,
    pub size: f64,
    /// As a part of the size.
    pub spacing: f64,
    pub side: BrushSide,
    pub colors: bool,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            mode: BrushMode::Repeat,
            size: 40.,
            spacing: 1.,
            side: BrushSide::Left,
            colors: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brush {
    pub name: String,
    pub(crate) part: Part,
    /// Sits on the path, in the coordinates of the artwork.
    pub(crate) anchor: Point,
    /// The size of the artwork when it became a brush. It stays the same while
    /// the artwork is edited, so that placed copies keep their size.
    pub(crate) unit: f64,
    /// The preset it was made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// Stays in the document without being used.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) kept: bool,
    #[serde(default)]
    pub plan: Plan,
}
pub type Brushes = BTreeMap<Id, Arc<Brush>>;

impl Brush {
    /// The most elements in the artwork of one brush.
    pub(crate) const ELEMENTS: usize = 12_000;

    /// The anchor point lies in the middle of the artwork at first.
    pub(crate) fn new(name: &str, part: Part) -> Option<Self> {
        let r = part.bounds()?;
        let name: String = name.trim().chars().take(60).collect();
        let brush = Self {
            name: if name.is_empty() {
                "Brush".into()
            } else {
                name
            },
            part,
            anchor: r.center(),
            unit: r.width().max(r.height()),
            origin: None,
            kept: false,
            plan: Plan::default(),
        };
        brush.valid().then_some(brush)
    }
    pub(crate) fn valid(&self) -> bool {
        let elements = self.part.items.iter().map(|i| match &i.kind {
            Kind::Path(p) => p.elements().len(),
            _ => 16,
        });
        self.name.len() <= 256
            && self.anchor.is_finite()
            && self.anchor.to_vec2().hypot() <= 1e8
            && (1e-4..=1e7).contains(&self.unit)
            && self.part.valid(u64::MAX)
            // A brush never contains another one.
            && self.part.items.iter().all(|i| i.decor.is_none())
            && elements.sum::<usize>() <= Self::ELEMENTS
            && (0.01..=1e5).contains(&self.plan.size)
            && (0.01..=100.).contains(&self.plan.spacing)
    }
    pub fn picture(&self) -> Vec<Swatch> {
        self.part.picture(&Brushes::new())
    }
    /// The anchor point in the coordinates of the picture.
    pub fn anchor(&self) -> Point {
        self.anchor
    }
    /// Whether both look the same and are placed the same way.
    pub(crate) fn same(&self, other: &Self) -> bool {
        self.part == other.part && self.anchor == other.anchor && self.unit == other.unit
    }
}

/// Artwork with the anchor point at 0 and a size of 1, as plain areas.
pub(crate) struct Master {
    pub inks: Vec<Ink>,
    pub bounds: Rect,
}
pub(crate) struct Ink {
    pub path: BezPath,
    pub color: u32,
    pub alpha: f64,
}
impl Master {
    fn new(part: &Part, anchor: Point, unit: f64) -> Self {
        let to = Affine::scale(unit.recip()) * Affine::translate(-anchor.to_vec2());
        let inks: Vec<_> = part
            .shapes()
            .into_iter()
            .map(|s| Ink {
                path: to * s.path,
                color: s.color,
                alpha: s.alpha,
            })
            .collect();
        let all = inks.iter().map(|i| i.path.bounding_box());
        let bounds = all.reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
        Self { inks, bounds }
    }
}
/// The artwork of a single copy, its brush, and what was prepared from both.
type InPart = (Arc<Part>, Arc<Brush>, Arc<Master>);
/// Prepared artwork, as long as something holds on to it.
#[derive(Default)]
pub(crate) struct Masters {
    brushes: HashMap<usize, (Arc<Brush>, Arc<Master>)>,
    parts: HashMap<(usize, usize), InPart>,
}
impl Masters {
    pub fn brush(&mut self, brush: &Arc<Brush>) -> Arc<Master> {
        let key = Arc::as_ptr(brush) as usize;
        let known = self.brushes.entry(key).or_insert_with(|| {
            let master = Master::new(&brush.part, brush.anchor, brush.unit);
            (brush.clone(), Arc::new(master))
        });
        known.1.clone()
    }
    /// Artwork of a single copy, which shares anchor point and size.
    pub fn part(&mut self, part: &Arc<Part>, brush: &Arc<Brush>) -> Arc<Master> {
        let key = (Arc::as_ptr(part) as usize, Arc::as_ptr(brush) as usize);
        let known = self.parts.entry(key).or_insert_with(|| {
            let master = Master::new(part, brush.anchor, brush.unit);
            (part.clone(), brush.clone(), Arc::new(master))
        });
        known.2.clone()
    }
    /// Forget artwork that only this list still knows.
    pub fn tidy(&mut self) {
        self.parts.retain(|_, (p, ..)| Arc::strong_count(p) > 1);
        self.brushes.retain(|_, (b, _)| Arc::strong_count(b) > 1);
    }
}

impl Document {
    pub fn brushes(&self) -> &Brushes {
        &self.brushes
    }
    fn decorated(&self) -> impl Iterator<Item = &Decor> {
        let parts = self.parts.values().flat_map(|p| &p.items);
        self.items
            .iter()
            .chain(parts)
            .filter_map(|i| i.decor.as_deref())
    }
    /// Brushes that ornaments refer to.
    pub(crate) fn used_brushes(&self) -> std::collections::BTreeSet<Id> {
        let mut used = Default::default();
        for d in self.decorated() {
            d.brushes(&mut used)
        }
        used
    }
    /// Drop brushes that nothing uses, unless they were made in this document.
    pub(crate) fn prune_brushes(&mut self) {
        if self.brushes.values().all(|b| b.kept) {
            return;
        }
        let used = self.used_brushes();
        self.brushes.retain(|id, b| b.kept || used.contains(id))
    }
    pub(crate) fn validate_brushes(&self) -> Result<(), String> {
        let known = self.brushes.iter().all(|(&id, b)| {
            id != 0
                && id < self.next
                && !self.parts.contains_key(&id)
                && !self.groups.contains_key(&id)
                && b.valid()
        });
        if !known || self.brushes.len() > 1000 {
            return Err("ブラシのデータが正しくありません".into());
        }
        if self
            .used_brushes()
            .iter()
            .all(|id| self.brushes.contains_key(id))
        {
            Ok(())
        } else {
            Err("装飾に使うブラシがありません".into())
        }
    }
    /// Numbers for brushes of another document. Brushes that are the same stay
    /// one brush.
    pub(crate) fn adopt_brushes(&mut self, from: &Brushes) -> HashMap<Id, Id> {
        let mut ids = HashMap::new();
        for (&id, brush) in from {
            let same = self
                .brushes
                .iter()
                .find(|(k, b)| **k == id && b.same(brush))
                .or_else(|| self.brushes.iter().find(|(_, b)| b.same(brush)))
                .map(|(&k, _)| k);
            let to = same.unwrap_or_else(|| {
                let new = self.alloc();
                self.brushes.insert(new, brush.clone());
                new
            });
            ids.insert(id, to);
        }
        ids
    }
}

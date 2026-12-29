//! Relations between shapes, sides and stems, and how they are stored.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
mod stems;
mod system;
pub(crate) use stems::{sides, stems};
pub use system::Mark;
pub(crate) use system::{Change, Plan, arrange, follow, marks, prepare};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RelationKind {
    EqualWidth,
    EqualSpacing,
    EqualLength,
    EqualRadius,
    Horizontal,
    Vertical,
    Parallel,
    Perpendicular,
    Tangent,
    Coincident,
    Distance,
    MinDistance,
    MaxWidth,
    MinWidth,
    Fixed,
}
impl RelationKind {
    pub const ALL: [Self; 15] = [
        Self::EqualWidth,
        Self::EqualSpacing,
        Self::EqualLength,
        Self::EqualRadius,
        Self::Horizontal,
        Self::Vertical,
        Self::Parallel,
        Self::Perpendicular,
        Self::Tangent,
        Self::Coincident,
        Self::Distance,
        Self::MinDistance,
        Self::MaxWidth,
        Self::MinWidth,
        Self::Fixed,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::EqualWidth => "Equal width",
            Self::EqualSpacing => "Equal spacing",
            Self::EqualLength => "Equal length",
            Self::EqualRadius => "Equal radius",
            Self::Horizontal => "Horizontal",
            Self::Vertical => "Vertical",
            Self::Parallel => "Parallel",
            Self::Perpendicular => "Perpendicular",
            Self::Tangent => "Tangent",
            Self::Coincident => "Coincident",
            Self::Distance => "Distance",
            Self::MinDistance => "Distance ≥",
            Self::MaxWidth => "Width ≤",
            Self::MinWidth => "Width ≥",
            Self::Fixed => "Fixed",
        }
    }
    /// What stands for it in a list, where nothing else tells it from others.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::EqualWidth => "= W",
            Self::EqualSpacing => "= S",
            Self::EqualLength => "= L",
            Self::EqualRadius => "= R",
            Self::Horizontal => "H",
            Self::Vertical => "V",
            Self::Parallel => "//",
            Self::Perpendicular => "90°",
            Self::Tangent => "T",
            Self::Coincident => "+",
            Self::Distance => "↔",
            Self::MinDistance => "↔ ≥",
            Self::MinWidth => "W ≥",
            Self::MaxWidth => "W ≤",
            Self::Fixed => "Fixed",
        }
    }
    /// What the relation does, for the note beside its button.
    pub fn about(self) -> &'static str {
        match self {
            Self::EqualWidth => "太さをそろえます。線は線幅、図形は短い側の寸法が対象です",
            Self::EqualSpacing => "3つ以上の図形のすき間をそろえます",
            Self::EqualLength => "長さをそろえます。図形は長い側の寸法が対象です",
            Self::EqualRadius => "円の半径をそろえます",
            Self::Horizontal => "線を水平にします。図形は中心の高さをそろえます",
            Self::Vertical => "線を垂直にします。図形は中心を縦にそろえます",
            Self::Parallel => "線を平行にします",
            Self::Perpendicular => "線を直角にします",
            Self::Tangent => "円を、線かほかの図形に接したままにします",
            Self::Coincident => "線の端か図形の中心を、同じ位置に重ねます",
            Self::Distance => "2つの図形の間隔を保ちます",
            Self::MinDistance => "2つの図形を、この間隔より近づけません",
            Self::MaxWidth => "太さの上限を決めます",
            Self::MinWidth => "太さの下限を決めます",
            Self::Fixed => "位置と大きさを固定します",
        }
    }
    /// Whether the relation has a number of its own.
    pub fn numeric(self) -> bool {
        matches!(
            self,
            Self::Distance | Self::MinDistance | Self::MaxWidth | Self::MinWidth
        )
    }
    /// Whether every member has a sign of its own, and can leave.
    pub(crate) fn separate(self) -> bool {
        !matches!(
            self,
            Self::EqualSpacing
                | Self::Tangent
                | Self::Coincident
                | Self::Distance
                | Self::MinDistance
        )
    }
    /// The least number of members.
    pub(crate) fn least(self) -> usize {
        match self {
            Self::Horizontal | Self::Vertical => 1,
            Self::MaxWidth | Self::MinWidth | Self::Fixed => 1,
            Self::EqualSpacing => 3,
            _ => 2,
        }
    }
    pub(crate) fn most(self) -> usize {
        match self {
            Self::Tangent | Self::Coincident | Self::Distance | Self::MinDistance => 2,
            _ => 64,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Strength {
    /// Always holds.
    #[default]
    Hard,
    /// Gives way to the pointer and to hard relations.
    Soft,
    /// Only shown.
    Guide,
    Off,
}
impl Strength {
    pub const ALL: [Self; 4] = [Self::Hard, Self::Soft, Self::Guide, Self::Off];
    pub fn name(self) -> &'static str {
        match self {
            Self::Hard => "Hard",
            Self::Soft => "Soft",
            Self::Guide => "Guide",
            Self::Off => "Off",
        }
    }
    pub(crate) fn works(self) -> bool {
        matches!(self, Self::Hard | Self::Soft)
    }
}
/// The part of an item that a relation holds on to. Numbers are those of
/// `Item::point_id`, which survive changes of the outline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Spot {
    /// Everything in its box. An upright shape has its thickness across.
    Shape { upright: bool },
    /// A circle, which stays one.
    Round,
    /// A straight side, or a line as a whole.
    Edge(u32, u32),
    /// Two sides that face each other.
    Stem([Vec<u32>; 2]),
}
impl Spot {
    /// Numbers of the anchors that it names.
    pub fn anchors(&self) -> Vec<u32> {
        match self {
            Self::Edge(a, b) => vec![*a, *b],
            Self::Stem([a, b]) => a.iter().chain(b).copied().collect(),
            _ => vec![],
        }
    }
    pub fn whole(&self) -> bool {
        matches!(self, Self::Shape { .. } | Self::Round)
    }
    /// Whether both are the same part of one shape. A stem may have been chosen
    /// by only some of its anchors.
    fn meets(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Edge(a, b), Self::Edge(c, d)) => (a, b) == (c, d) || (a, b) == (d, c),
            (Self::Stem([a, b]), Self::Stem([c, d])) => {
                let share = |a: &[u32], b: &[u32]| a.iter().any(|id| b.contains(id));
                share(a, c) && share(b, d) || share(a, d) && share(b, c)
            }
            _ => self.whole() || other.whole(),
        }
    }
    fn present(&self, i: &Item) -> bool {
        let there = |id: &u32| i.point_at(*id).is_some();
        match self {
            Self::Edge(a, b) => a != b && there(a) && there(b),
            Self::Stem([a, b]) => {
                let sides = !a.is_empty() && !b.is_empty() && a.len().max(b.len()) > 1;
                sides && a.iter().chain(b).all(there)
            }
            _ => true,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Place {
    #[default]
    Center,
    Start,
    End,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Target {
    pub item: Id,
    pub spot: Spot,
    /// The place that coincides with another one.
    #[serde(default)]
    pub place: Place,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tie {
    pub id: Id,
    pub kind: RelationKind,
    pub(crate) targets: Vec<Target>,
    #[serde(default)]
    pub strength: Strength,
    #[serde(default)]
    pub value: f64,
    /// Shapes are measured across, instead of from top to bottom.
    #[serde(default)]
    pub(crate) across: bool,
    /// The second member lies on the other side of the first.
    #[serde(default)]
    pub(crate) flipped: bool,
}
impl Target {
    pub fn meets(&self, other: &Self) -> bool {
        self.item == other.item && self.spot.meets(&other.spot)
    }
}
impl Tie {
    pub(crate) const MANY: usize = 10_000;
    pub fn items(&self) -> impl Iterator<Item = Id> {
        self.targets.iter().map(|t| t.item)
    }
    pub fn members(&self) -> usize {
        self.targets.len()
    }
    pub(crate) fn sign(&self) -> f64 {
        if self.flipped { -1. } else { 1. }
    }
}

pub(crate) fn slots(doc: &Document) -> HashMap<Id, usize> {
    doc.items().enumerate().map(|(k, i)| (i.id, k)).collect()
}
/// Whether the item is a single open line between two points.
pub(crate) fn plain_line(i: &Item) -> bool {
    let Kind::Path(p) = &i.kind else { return false };
    matches!(p.elements(), [PathEl::MoveTo(_), PathEl::LineTo(_)])
}
pub(crate) fn round(i: &Item) -> bool {
    let (w, h) = (i.rect.width(), i.rect.height());
    if (w - h).abs() > 1e-6 * w.max(h) {
        return false;
    }
    match &i.kind {
        Kind::Ellipse => true,
        // Circles of an SVG are outlines.
        Kind::Path(p) => drawn_round(p),
        _ => false,
    }
}
fn drawn_round(p: &BezPath) -> bool {
    use kurbo::ParamCurve;
    let el = p.elements();
    let simple = (3..=12).contains(&el.len()) && el.last() == Some(&PathEl::ClosePath);
    let center = Point::new(0.5, 0.5);
    let near = |p: Point| (p.distance(center) - 0.5).abs() < 1e-3;
    simple
        && el.iter().filter(|e| matches!(e, PathEl::MoveTo(_))).count() == 1
        && p.segments()
            .all(|s| [0., 0.25, 0.5, 0.75, 1.].iter().all(|&t| near(s.eval(t))))
}

impl Document {
    pub fn relations(&self) -> &[Tie] {
        &self.relations
    }
    pub(crate) fn validate_relations(&self) -> Result<(), String> {
        if self.relations.is_empty() {
            return Ok(());
        }
        let slots = slots(self);
        let mut ids = HashSet::new();
        let fits = |t: &Target| {
            slots.get(&t.item).is_some_and(|&k| {
                let i = &self.items[k];
                !i.kind.frame() && t.spot.present(i)
            })
        };
        let good = |r: &Tie| {
            r.id != 0
                && r.id < self.next
                && !slots.contains_key(&r.id)
                && !self.groups.contains_key(&r.id)
                && (r.kind.least()..=r.kind.most()).contains(&r.targets.len())
                && (0.0..=1e7).contains(&r.value)
                && r.targets.iter().all(fits)
        };
        if self.relations.len() <= Tie::MANY
            && self.relations.iter().all(|r| ids.insert(r.id) && good(r))
        {
            Ok(())
        } else {
            Err("図形の関係のデータが正しくありません".into())
        }
    }
    /// Keep the numbers of anchors up to date, and forget relations whose
    /// members are gone. Shapes in copies of parts cannot have any.
    /// Those in the list have got their numbers already.
    pub(crate) fn prune_relations(&mut self, before: &Document, numbered: &[Id]) {
        if self.relations.is_empty() {
            return;
        }
        let old = slots(before);
        let new = slots(self);
        let sided: HashSet<Id> = self
            .relations
            .iter()
            .flat_map(|r| &r.targets)
            .filter(|t| !t.spot.whole())
            .map(|t| t.item)
            .collect();
        for id in sided {
            let (Some(&a), Some(&b)) = (old.get(&id), new.get(&id)) else {
                continue;
            };
            let (was, now) = (&before.items[a], &self.items[b]);
            if !Arc::ptr_eq(was, now) && now.kind != was.kind && !numbered.contains(&id) {
                Arc::make_mut(&mut self.items[b]).renumber(was)
            }
        }
        let shared: HashSet<Id> = self
            .relations
            .iter()
            .flat_map(Tie::items)
            .filter(|id| {
                new.get(id)
                    .is_none_or(|&k| self.copy_of(&self.items[k]).is_some())
            })
            .collect();
        let items = &self.items;
        for r in &mut self.relations {
            r.targets.retain(|t| {
                new.get(&t.item).is_some_and(|&k| {
                    let i = &items[k];
                    !i.kind.frame() && t.spot.present(i) && !shared.contains(&t.item)
                })
            })
        }
        self.relations.retain(|r| r.targets.len() >= r.kind.least());
    }
}

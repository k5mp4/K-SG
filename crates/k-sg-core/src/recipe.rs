//! A generated shape whose points were edited. The numbers stay, and the edits
//! are kept as differences from the generated outline. The item itself holds the
//! result as a path, so nothing else has to know about this.
use super::*;
use crate::anchors::Kinds;
use crate::deform::unit;
use PathEl::*;
use kurbo::Affine;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Recipe {
    pub kind: Kind,
    pub rect: Rect,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub corners: BTreeMap<u32, f64>,
    /// From the generated outline to the unit box of the item.
    pub frame: Affine,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<Edit>,
}
/// Which anchor of a corner. Rounding a corner makes two of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Spot {
    Whole,
    Before,
    After,
}
type Name = (u32, Spot);
/// Difference of one anchor and its handles from the generated outline, in a
/// frame that turns with the corner.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Edit {
    corner: u32,
    spot: Spot,
    shift: Vec2,
    /// Incoming and outgoing handle.
    arms: [Vec2; 2],
}
impl Edit {
    fn name(&self) -> Name {
        (self.corner, self.spot)
    }
}
#[derive(Clone, Copy, Debug)]
struct Node {
    at: Point,
    /// Tips of the handles, measured from the anchor. Zero next to a line.
    arms: [Vec2; 2],
}
impl Node {
    fn add(&mut self, turn: Affine, e: &Edit) {
        let map = |v: Vec2| (turn * v.to_point()).to_vec2();
        self.at += map(e.shift);
        for (arm, change) in self.arms.iter_mut().zip(e.arms) {
            *arm += map(change)
        }
    }
}
fn extent(nodes: &[Node]) -> f64 {
    let points = nodes.iter().map(|n| n.at);
    let r = points.fold(None, |r: Option<Rect>, p| {
        Some(r.map_or(Rect::from_points(p, p), |r| r.union_pt(p)))
    });
    r.map_or(0., |r| r.width().max(r.height()))
}
/// One closed contour as a ring of anchors. The seam counts once.
fn read(path: &BezPath) -> Option<Vec<Node>> {
    let el = path.elements();
    let (MoveTo(first), Some(ClosePath)) = (*el.first()?, el.last()) else {
        return None;
    };
    let node = |at| Node {
        at,
        arms: [Vec2::ZERO; 2],
    };
    let mut nodes = vec![node(first)];
    for e in &el[1..el.len() - 1] {
        let last = nodes.last_mut()?;
        let (a, b, end) = match *e {
            LineTo(p) => (last.at, p, p),
            QuadTo(q, p) => (last.at.lerp(q, 2. / 3.), p.lerp(q, 2. / 3.), p),
            CurveTo(a, b, p) => (a, b, p),
            _ => return None,
        };
        last.arms[1] = a - last.at;
        let mut next = node(end);
        next.arms[0] = b - end;
        nodes.push(next);
    }
    let last = *nodes.last()?;
    if nodes.len() > 2 && last.at.distance(first) <= 1e-9 * extent(&nodes) {
        nodes[0].arms[0] = last.arms[0];
        nodes.pop();
    }
    Some(nodes)
}
/// Element k of the result is anchor k.
fn write(nodes: &[Node]) -> BezPath {
    let mut path = BezPath::new();
    path.move_to(nodes[0].at);
    for (k, a) in nodes.iter().enumerate() {
        let b = nodes[(k + 1) % nodes.len()];
        let line = a.arms[1] == Vec2::ZERO && b.arms[0] == Vec2::ZERO;
        if !line {
            path.curve_to(a.at + a.arms[1], b.at + b.arms[0], b.at)
        } else if k + 1 < nodes.len() {
            path.line_to(b.at)
        }
    }
    path.close_path();
    path
}

impl Recipe {
    /// Start with a shape that still has its numbers. None for paths and frames.
    pub fn of(i: &Item) -> Option<Box<Self>> {
        if matches!(i.kind, Kind::Path(_) | Kind::Frame { .. }) {
            return None;
        }
        Some(Box::new(Self {
            kind: i.kind.clone(),
            rect: i.rect,
            corners: i.corner_overrides.clone(),
            frame: unit(i.rect).inverse(),
            edits: vec![],
        }))
    }
    pub fn valid(&self) -> bool {
        !matches!(self.kind, Kind::Path(_) | Kind::Frame { .. })
            && self.kind.valid()
            && valid_rect(self.rect)
            && self.frame.is_finite()
            && self.frame.determinant().abs() > 1e-18
            && self.edits.len() <= 4096
            && self.edits.iter().all(|e| {
                [e.shift, e.arms[0], e.arms[1]]
                    .iter()
                    .all(|v| v.is_finite())
            })
    }
    /// Whether a number of the panel belongs to the generated shape.
    pub fn owns(&self, f: Field) -> bool {
        use Field::*;
        match self.kind {
            Kind::Rectangle { .. } => matches!(f, Radius | CornerRound(_)),
            Kind::Superellipse(_) => f == Power,
            Kind::Radial(_) => matches!(
                f,
                Count | Inner | Outer | Round | Tip | Valley | Twist | Rotation | CornerRound(_)
            ),
            _ => false,
        }
    }
    fn place(&self, rect: Rect) -> Affine {
        unit(rect) * self.frame
    }
    /// Edits stay with the direction of their corner when the count changes.
    fn turn(&self, corner: u32) -> Affine {
        match self.kind {
            Kind::Radial(s) => {
                Affine::rotate((s.vertex(self.rect, corner) - self.rect.center()).atan2())
            }
            _ => Affine::IDENTITY,
        }
    }
    fn names(&self, count: usize) -> Vec<Name> {
        let rounded: Vec<bool> = match self.kind {
            Kind::Rectangle { radius } => rectangle_radii(self.rect, radius, &self.corners)
                .iter()
                .map(|r| *r > 0.)
                .collect(),
            Kind::Radial(s) => (0..2 * s.count)
                .map(|k| self.corners.get(&k).copied().unwrap_or(s.roundness) != 0.)
                .collect(),
            _ => vec![false; count],
        };
        let mut names = Vec::new();
        for (k, rounded) in (0..).zip(rounded) {
            if rounded {
                names.extend([(k, Spot::Before), (k, Spot::After)])
            } else {
                names.push((k, Spot::Whole))
            }
        }
        // A seam between two corners without a side between them.
        if names.len() == count + 1 {
            names.pop();
        }
        names
    }
    /// The generated outline. An edit of a sharp corner moves both anchors of
    /// the same corner when it is round.
    fn base(&self) -> Option<(Vec<Node>, Vec<Name>)> {
        let mut nodes = read(&self.kind.path_with_corners(self.rect, &self.corners))?;
        let names = self.names(nodes.len());
        if names.len() != nodes.len() {
            return None;
        }
        for (node, name) in nodes.iter_mut().zip(&names) {
            if name.1 != Spot::Whole {
                for e in self
                    .edits
                    .iter()
                    .filter(|e| e.name() == (name.0, Spot::Whole))
                {
                    node.at += (self.turn(e.corner) * e.shift.to_point()).to_vec2()
                }
            }
        }
        Some((nodes, names))
    }
    fn outline(&self) -> Option<(BezPath, Vec<Name>)> {
        let (mut nodes, names) = self.base()?;
        for (node, name) in nodes.iter_mut().zip(&names) {
            for e in self.edits.iter().filter(|e| e.name() == *name) {
                node.add(self.turn(e.corner), e)
            }
        }
        Some((write(&nodes), names))
    }
    /// Take over an outline that has the same anchors. False if it does not.
    fn record(&mut self, path: &BezPath, place: Affine) -> bool {
        let Some(nodes) = read(&(place.inverse() * path)) else {
            return false;
        };
        let Some((base, names)) = self.base().filter(|b| b.0.len() == nodes.len()) else {
            return false;
        };
        let noise = 1e-9 * extent(&base).max(1e-3);
        let sharp = |e: &Edit| e.spot == Spot::Whole && names.contains(&(e.corner, Spot::Before));
        // Edits of corners that are missing now wait for them to come back.
        let mut edits = self.edits.clone();
        edits.retain(|e| sharp(e) || !names.contains(&e.name()));
        for ((new, old), name) in nodes.iter().zip(&base).zip(&names) {
            let back = self.turn(name.0).inverse();
            let change = |v: Vec2| {
                if v.hypot() <= noise {
                    Vec2::ZERO
                } else {
                    (back * v.to_point()).to_vec2()
                }
            };
            let e = Edit {
                corner: name.0,
                spot: name.1,
                shift: change(new.at - old.at),
                arms: [0, 1].map(|k| change(new.arms[k] - old.arms[k])),
            };
            if e.shift != Vec2::ZERO || e.arms != [Vec2::ZERO; 2] {
                edits.push(e)
            }
        }
        self.edits = edits;
        true
    }
    /// Edits in use, and edits whose corner does not exist now.
    pub fn count(&self) -> (usize, usize) {
        let names = self.base().map_or(vec![], |b| b.1);
        let used = |e: &&Edit| {
            names.contains(&e.name())
                || e.spot == Spot::Whole && names.contains(&(e.corner, Spot::Before))
        };
        let used = self.edits.iter().filter(used).count();
        (used, self.edits.len() - used)
    }
}

impl Item {
    /// The numbers that this shape was made from, also after its points were
    /// edited. A path without them returns itself.
    pub fn made_from(&self) -> (&Kind, &BTreeMap<u32, f64>) {
        match &self.recipe {
            Some(r) => (&r.kind, &r.corners),
            None => (&self.kind, &self.corner_overrides),
        }
    }
    /// The box that those numbers refer to.
    pub fn made_in(&self) -> Rect {
        self.recipe.as_ref().map_or(self.rect, |r| r.rect)
    }
    /// How many edited points are in use, and how many wait for their corner to
    /// come back. None without numbers under the path.
    pub fn point_edits(&self) -> Option<(usize, usize)> {
        self.recipe.as_ref().map(|r| r.count())
    }
    /// Become a plain path. Call it when the kind is replaced from the outside.
    pub(crate) fn plain(&mut self) {
        self.corner_overrides.clear();
        self.g2_locks.clear();
        self.anchor_kinds.clear();
        self.kept.clear();
        self.symmetry = None;
        self.recipe = None;
        self.text = None;
        self.skeleton = None
    }
    /// The recipe after an edit of the outline, which is in the coordinates of
    /// the item. None if the anchors are no longer the generated ones.
    pub(crate) fn recorded(&self, path: &BezPath, rect: Rect) -> Option<Box<Recipe>> {
        let mut r = self.recipe.clone().or_else(|| Recipe::of(self))?;
        let place = r.place(self.rect);
        if !r.record(path, place) {
            return None;
        }
        r.frame = unit(rect).inverse() * place;
        Some(r)
    }
    /// Change the numbers under the edited points.
    pub(crate) fn remake(&mut self, change: impl FnOnce(&mut Item)) -> bool {
        let Some(r) = &self.recipe else { return false };
        let mut shape = Item::new(r.kind.clone(), r.rect, 0);
        shape.corner_overrides = r.corners.clone();
        change(&mut shape);
        let next = Recipe {
            kind: shape.kind,
            rect: shape.rect,
            corners: shape.corner_overrides,
            ..(**r).clone()
        };
        self.rebuild_from(next)
    }
    fn rebuild_from(&mut self, mut next: Recipe) -> bool {
        let Some(now) = &self.recipe else {
            return false;
        };
        let names = now.base().map_or(vec![], |b| b.1);
        let place = now.place(self.rect);
        let Some((path, new_names)) = next.outline() else {
            return false;
        };
        let mut path = place * path;
        let follow = |k: &usize| {
            let name = names.get(*k)?;
            new_names.iter().position(|n| n == name)
        };
        let joints = junctions(&path);
        let lockable = |k: &usize| joints.iter().any(|j| j.index == *k && j.lockable);
        let locks: BTreeSet<_> = self.g2_locks.iter().filter_map(follow).collect();
        let locks: BTreeSet<_> = locks.into_iter().filter(lockable).collect();
        let kinds: Kinds = self
            .anchor_kinds
            .iter()
            .filter_map(|(k, kind)| Some((follow(k)?, *kind)))
            .collect();
        let raw = path.clone();
        anchors::settle(&raw, &mut path, &kinds, &locks);
        smooth::constrain(&mut path, &locks);
        if path != raw && !next.record(&path, place) {
            return false;
        }
        let Some((kind, rect)) = normalize_path(&path) else {
            return false;
        };
        let old = self.kind.path(self.rect);
        if old.elements().len() != path.elements().len() {
            self.serifs = crate::deform::serif::transfer(&self.serifs, &old, &path, 1e-6)
        }
        self.kind = kind;
        self.g2_locks = locks;
        self.anchor_kinds = kinds;
        let before = std::mem::replace(&mut self.rect, rect);
        self.recipe = None;
        self.carry(before, Affine::IDENTITY);
        if !self.widths.is_empty() && old.segments().count() != path.segments().count() {
            crate::deform::profile::rebind_all(&mut self.widths, &old, before, &path, rect);
        }
        next.frame = unit(rect).inverse() * place;
        self.recipe = Some(Box::new(next));
        true
    }
    /// Forget edits that wait for missing corners.
    pub(crate) fn drop_waiting(&mut self) {
        if let Some(r) = &mut self.recipe {
            let names = r.base().map_or(vec![], |b| b.1);
            r.edits.retain(|e| {
                names.contains(&e.name())
                    || e.spot == Spot::Whole && names.contains(&(e.corner, Spot::Before))
            })
        }
    }
    /// Go back to the generated shape. A turned one stays a path with numbers.
    pub(crate) fn drop_edits(&mut self) -> bool {
        let Some(mut r) = self.recipe.clone() else {
            return false;
        };
        let place = r.place(self.rect);
        r.edits.clear();
        self.g2_locks.clear();
        self.anchor_kinds.clear();
        let [a, b, c, d, ..] = place.as_coeffs();
        let slack = 1e-9 * a.abs().max(d.abs());
        if !self.rebuild_from((*r).clone()) {
            return false;
        }
        // Corner radii are lengths, so they cannot follow a change of the size.
        let sized =
            matches!(r.kind, Kind::Rectangle { .. }) && (a - 1.).abs().max((d - 1.).abs()) > 1e-9;
        if b.abs().max(c.abs()) <= slack && a > 0. && d > 0. && !sized && self.serifs.is_empty() {
            let before = std::mem::replace(&mut self.rect, place.transform_rect_bbox(r.rect));
            self.kind = r.kind.clone();
            self.corner_overrides = r.corners.clone();
            self.recipe = None;
            self.carry(before, Affine::IDENTITY);
            self.kept.clear();
        }
        true
    }
}

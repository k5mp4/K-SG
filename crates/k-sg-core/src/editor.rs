use super::*;
use document::Index;
use kurbo::ParamCurve;
mod arrange;
pub use arrange::Arrange;
pub use relations::Joining;
mod curves;
mod variations;
pub use variations::VariationGrid;
mod bench;
pub use bench::BenchTarget;
mod decor;
pub use decor::{DecorEdit, DecorGrip, DecorHandle, SpotEdit, SpotParam};
mod deform;
pub use deform::EffectEdit;
mod falloff;
mod flip;
mod groups;
mod metaball;
mod morph;
pub use falloff::{Influence, ProportionalMode};
use groups::Wrap;
mod modal;
mod ornament;
mod outline;
mod parts;
pub use parts::LinkedCopy;
mod points;
mod profile;
mod relations;
pub use profile::{WidthHandle, WidthOverlay, WidthPart, WidthPreview};
mod rounding;
pub use modal::{Transform, Transforming};
mod serif;
pub use serif::{SerifEdge, SerifHandle};
mod axis;
mod shape;
mod slide;
mod stack;
pub use stack::Landing;
mod symmetry;
mod text;
use crate::symmetry::Lead;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
pub use symmetry::Mirroring;
pub use text::{TextEdit, TextKey, Typing, TypingView};

#[derive(Clone, Default)]
struct State {
    doc: Document,
    selection: Vec<Id>,
    rev: u64,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Handle {
    Corner(usize),
    /// A side of the box, clockwise from the top. It has no point of its own.
    Side(usize),
    Inner,
    Rotate,
    Radius(u32),
    Round(u32),
    Power,
    /// How far the shapes of a metaball reach out to each other.
    Reach,
    /// A corner of the pin effect that is being edited.
    Pin(usize),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    X,
    Y,
    W,
    H,
    Width,
    Opacity(Channel),
    Radius,
    CornerRound(u32),
    Fillet(usize),
    /// Anchors of all selected paths together.
    Points,
    /// Direction of the selected handles in degrees, as in `handle_value`.
    HandleAngle,
    HandleLength,
    /// How far the first or second handle of the selected curve reaches toward the
    /// crossing of both. A length where they do not cross.
    Tension(usize),
    /// Angle of the last rotation around a crossing, in degrees.
    Turn,
    /// Settings of the metaball around the selection.
    Reach,
    Soften,
    Smooth,
    /// Blend weight between two shapes (0..=1).
    BlendWeight,
    Power,
    Count,
    Inner,
    Outer,
    Round,
    Tip,
    Valley,
    Twist,
    Rotation,
    /// A number of one effect, counted from the first.
    Effect(usize, Param),
    /// A number of one ornament of the selected path.
    Decor(usize, DecorParam),
    /// A number of one copy of a brush, by its ornament and its own number.
    Spot(usize, u32, SpotParam),
    /// The least width of strokes in the filled area.
    MinWidth,
    /// A number of the chosen endings, for one of their ends.
    Serif(usize, SerifParam),
    /// Left / right relative width and spine position of the selected width stop.
    WidthLeft,
    WidthRight,
    WidthPos,
    /// The number of a relation.
    Relation(Id),
    /// Of the symmetry that a shape keeps.
    AxisAngle,
    SymmetryCount,
    /// Height of one em of a text.
    FontSize,
    /// Space behind every letter, in thousandths of the size.
    Tracking,
    /// Distance of the baselines, in units of the size.
    Leading,
    /// A place on an axis of a variable font, counted from the first.
    FontAxis(usize),
    /// Widths and endings of letters that follow their centerlines.
    SkeletonVertical,
    SkeletonHorizontal,
    SkeletonHarai,
    SkeletonHane,
    SkeletonUroko,
}
#[derive(Clone, Debug)]
pub enum Command {
    Delete,
    Duplicate,
    Group,
    Ungroup,
    Raise,
    Lower,
    Clip,
    FitContent,
    Rename(String),
    Fill(Option<u32>),
    LineCap(Cap),
    LineJoin(Join),
    LineAlign(Align),
    Stroke(Option<u32>),
    Set(Field, f64),
    Preset(Radial),
    ResetCorners,
}
impl Field {
    /// Whether the selected anchors and handles survive a change of this number.
    fn keeps_points(self) -> bool {
        matches!(
            self,
            Self::HandleAngle
                | Self::HandleLength
                | Self::Tension(_)
                | Self::Relation(_)
                | Self::SkeletonVertical
                | Self::SkeletonHorizontal
                | Self::SkeletonHarai
                | Self::SkeletonHane
                | Self::SkeletonUroko
        )
    }
}
fn set_corner(overrides: &mut std::collections::BTreeMap<u32, f64>, k: u32, value: f64, base: f64) {
    if value == base {
        overrides.remove(&k);
    } else {
        overrides.insert(k, value);
    }
}
impl Item {
    fn round_path(&mut self, index: usize, value: f64) -> Option<f64> {
        self.round_corner(index, value, None)
    }
    /// Round corners alike. Returns the radius and the new index of the first.
    fn round_twins(&mut self, index: usize, twins: &[usize], value: f64) -> Option<(f64, usize)> {
        let path = self
            .kind
            .path_with_corners(self.rect, &self.corner_overrides);
        let limit = LineCorner::source(&path, index)?.0.max_radius;
        // Later corners first, because an arc shifts the elements behind it.
        let mut radius = 0.;
        let mut all = twins.to_vec();
        all.push(index);
        all.sort_unstable_by(|a, b| b.cmp(a));
        all.dedup();
        for &k in &all {
            radius = self.round_corner(k, value, Some(limit))?
        }
        let mut place = index;
        for &twin in all.iter().filter(|&&k| k < index) {
            let previous = LineCorner::source(&path, twin)?.2;
            place = match (previous > 0., radius > 0.) {
                (false, true) => place + 1,
                (true, false) => place - 1,
                _ => place,
            }
        }
        Some((radius, place))
    }
    /// The limit replaces the free length beside the corner, which an equal
    /// neighbor may already have used up.
    fn round_corner(&mut self, index: usize, value: f64, limit: Option<f64>) -> Option<f64> {
        let path = self
            .kind
            .path_with_corners(self.rect, &self.corner_overrides);
        let (mut corner, sharp, previous) = LineCorner::source(&path, index)?;
        corner.max_radius = limit.unwrap_or(corner.max_radius);
        let radius = if value < 1e-8 {
            0.
        } else {
            value.min(corner.max_radius)
        };
        if (previous - radius).abs() > 1e-9 {
            let rounded = if radius > 0. {
                corner.apply(&sharp, radius)
            } else {
                sharp.into_owned()
            };
            self.store_rounded(&path, rounded)?
        }
        Some(radius)
    }
    fn change(&mut self, f: Field, v: f64) {
        use Field::*;
        if self.recipe.as_ref().is_some_and(|r| r.owns(f)) {
            self.remake(|i| i.change(f, v));
            return;
        }
        if f.letters() {
            self.change_letters(f, v);
            return;
        }
        match (f, &mut self.kind) {
            (X, _) => self.rect = self.rect + Vec2::new(v - self.rect.x0, 0.),
            (Y, _) => self.rect = self.rect + Vec2::new(0., v - self.rect.y0),
            (W, _) => self.rect.x1 = self.rect.x0 + v.max(0.01),
            (H, _) => self.rect.y1 = self.rect.y0 + v.max(0.01),
            (Opacity(channel), _) => {
                let alpha = v.clamp(0., 1.);
                match channel {
                    Channel::Fill => self.appearance.fill_alpha = alpha,
                    Channel::Stroke => self.appearance.stroke_alpha = alpha,
                }
            }
            (Effect(k, param), _) => {
                if let Some(d) = self.deformers.get_mut(k) {
                    d.effect.set(param, v)
                }
            }
            (Decor(k, param), _) => {
                if let Some(l) = self.decor.as_mut().and_then(|d| d.layers.get_mut(k)) {
                    l.set(param, v)
                }
            }
            (Spot(k, slot, param), _) => self.set_spot(k, slot, param, v),
            (MinWidth, kind) if !kind.frame() => self.min_width = v.clamp(0., Self::WIDEST),
            (
                SkeletonVertical | SkeletonHorizontal | SkeletonHarai | SkeletonHane
                | SkeletonUroko,
                _,
            ) => self.set_skeleton(f, v),
            (Width, _) => self.width = v.clamp(0., 1024.),
            (Radius, Kind::Rectangle { radius }) => {
                *radius = v.clamp(0., self.rect.width().min(self.rect.height()) / 2.);
                self.corner_overrides.clear();
            }
            (Radius, Kind::Path(_)) => self.round_corners(None, v.max(0.)),
            (CornerRound(k), Kind::Rectangle { radius }) if k < 4 => {
                let value = v.clamp(0., self.rect.width().min(self.rect.height()) * 0.5);
                set_corner(&mut self.corner_overrides, k, value, *radius);
            }
            (CornerRound(k), Kind::Radial(s)) if k < 2 * s.count => {
                set_corner(
                    &mut self.corner_overrides,
                    k,
                    v.clamp(-Radial::ROUND, Radial::ROUND),
                    s.roundness,
                );
            }
            (Fillet(index), Kind::Path(_)) => {
                self.round_path(index, v);
            }
            (Power, Kind::Superellipse(n)) => *n = v.clamp(1., 12.),
            (_, Kind::Radial(s)) => match f {
                Count => {
                    let (min, max) = Radial::COUNT.into_inner();
                    s.count = (v.round() as u32).clamp(min, max);
                    self.corner_overrides.retain(|&k, _| k < 2 * s.count);
                }
                Inner => s.inner = v.clamp(*Radial::INNER.start(), *Radial::INNER.end()),
                Outer => s.outer = v.clamp(*Radial::OUTER.start(), *Radial::OUTER.end()),
                Round => s.roundness = v.clamp(-Radial::ROUND, Radial::ROUND),
                Tip => s.outer_tension = v.clamp(-Radial::TENSION, Radial::TENSION),
                Valley => s.inner_tension = v.clamp(-Radial::TENSION, Radial::TENSION),
                Twist => s.twist = v.clamp(-Radial::TWIST, Radial::TWIST),
                Rotation => s.rotation = v % 360.,
                _ => (),
            },
            _ => (),
        }
    }
}
const OPEN_ENDS: &str = "開いたパスの端の点を2つか、開いたパスを2本選択してください";
/// The closest pair of ends. Within one path they belong to different contours.
fn nearest(a: &[(usize, Point)], b: &[(usize, Point)], within: bool) -> Option<(usize, usize)> {
    let mut best = None;
    for (i, u) in a.iter().enumerate() {
        for (j, v) in b.iter().enumerate() {
            let distance = u.1.distance(v.1);
            if (!within || i / 2 < j / 2) && best.is_none_or(|(_, least)| distance < least) {
                best = Some(((u.0, v.0), distance))
            }
        }
    }
    best.map(|b| b.0)
}
/// Whether an outline crosses a rectangle, or its fill covers it.
fn meets(path: &BezPath, r: Rect, filled: bool) -> bool {
    use kurbo::{ParamCurve, Shape};
    let corners = [
        r.origin(),
        Point::new(r.x1, r.y0),
        Point::new(r.x1, r.y1),
        Point::new(r.x0, r.y1),
        r.origin(),
    ];
    path.segments().any(|s| {
        r.contains(s.start())
            || s.bounding_box().overlaps(r)
                && corners
                    .windows(2)
                    .any(|w| !s.intersect_line(kurbo::Line::new(w[0], w[1])).is_empty())
    }) || filled && path.winding(r.center()) % 2 != 0
}
enum Gesture {
    Curve(CurveTarget, BezPath),
    Tangent(TangentDrag, BezPath),
    /// The line between both handles of the curve with this element.
    Tunni(usize),
    BoxSelect(Rect, Vec<usize>, Vec<CurveTarget>),
    Modal(modal::Modal),
    Marquee(Marquee),
    /// Rounding one corner, or all of the chosen anchors.
    Round(RoundGrip, Option<Vec<usize>>),
    Create(Id),
    Move,
    Handle(Handle, f64),
    Scrub(Field, f64),
    Build(shape::Stroke),
    Pivot(shape::Pivot),
    Serif(serif::Pull),
    SerifMarquee(serif::Marquee),
    SerifSide(serif::Side),
    WidthSelect(profile::Select),
    WidthDrag(profile::Pull),
    /// Moving the axis of a symmetric shape.
    Axis(Axis),
    Decor(Box<decor::Pull>),
    /// A stop of a curve in the inspector.
    Ramp(decor::RampPull),
    /// The anchor point of a brush that is being edited.
    Anchor(Point),
}
/// Selecting objects with a rectangle. Until it moves, the press is a click.
struct Marquee {
    rect: Option<Rect>,
    baseline: Vec<Id>,
    frame: Option<Id>,
    extend: bool,
    clear: f64,
}
struct Drag {
    before: State,
    /// The state without the copies, when this drag moves copies.
    origin: Option<State>,
    /// These copies come from the list of parts, so they stay without a movement.
    fresh: bool,
    start: Point,
    mode: Gesture,
    bounds: Rect,
    /// Drawing and scaling keep the center instead of the opposite side.
    centered: bool,
    magnets: snap::Magnets,
    serif_face: bool,
    previous_points: Vec<usize>,
    previous_grips: Vec<CurveTarget>,
    toggle_on_click: Vec<usize>,
    /// Anchors that lose their handles if this press stays a click.
    retract: Option<Vec<usize>>,
    fillet: Option<(usize, f64)>,
    falloff: Option<falloff::Falloff>,
}
fn edge_anchors(path: &BezPath, k: usize) -> [usize; 2] {
    let (first, last, joined) = curve::contour(path.elements(), k);
    [
        k - 1,
        if k > last || (joined && k == last) {
            first
        } else {
            k
        },
    ]
}

#[derive(Default)]
pub struct Editor {
    pub selection_mode: SelectionMode,
    state: State,
    index: Index,
    undo: Vec<State>,
    redo: Vec<State>,
    drag: Option<Drag>,
    counter: u64,
    /// Revision made by the last arrow key.
    nudged: Option<u64>,
    saved: u64,
    clipboard: groups::Copied,
    /// Clicks select single parts of this group.
    scope: Option<Id>,
    pub snap: bool,
    pub smart: bool,
    /// Repeat edits of points and handles on symmetric artwork.
    pub mirror: bool,
    /// Moving anchors takes their neighbors along.
    pub proportional: bool,
    /// Straight-line distance or connected outline distance for proportional editing.
    pub proportional_mode: ProportionalMode,
    /// How far this reaches along the outline. None fits the direct neighbors.
    pub range: Option<f64>,
    pub guide_view: Option<Rect>,
    points: Vec<usize>,
    /// Selected Bézier handles, the base first. Never together with points.
    grips: Vec<CurveTarget>,
    other_end: Option<(Id, usize)>,
    radial_corner: Option<(Id, u32)>,
    /// An effect whose pins are shown, as long as the selection stays.
    pinned: Option<(Vec<Id>, usize)>,
    regions: shape::Cache,
    built: Option<Id>,
    settled: parts::Settled,
    /// The copy was entered by pressing one of its points, not on purpose, so
    /// new shapes stay out of it.
    passing: bool,
    detail: Option<crate::simplify::Ladder>,
    origins: HashMap<Id, points::Origin>,
    links: symmetry::Links,
    /// Sides chosen for their endings.
    picks: Vec<serif::Pick>,
    /// Points chosen on these endings.
    tips: Vec<serif::Chosen>,
    style: SerifStyle,
    /// Selected width region `(item_id, region_index)` and stop index.
    width_region: Option<(Id, usize)>,
    width_stop: Option<usize>,
    inspection: Option<curves::Inspection>,
    /// A turned crossing stays smooth.
    smooth_turn: bool,
    /// Recent rotations, whose angle can still be changed.
    turns: Vec<shape::Turned>,
    /// The rotation of the current edit.
    turned: Option<shape::Turned>,
    ties: relations::Ties,
    typing: Option<Box<Typing>>,
    /// The ornament of a path that is being edited, and one copy in it.
    chosen: Option<decor::Chosen>,
    /// An edit of artwork that is open beside this document.
    bench: Option<Box<bench::Bench>>,
    /// How the next text is set.
    letters: Text,
    letter_size: Option<f64>,
}
impl Editor {
    pub fn new(doc: Document) -> Self {
        let index = Index::new(&doc);
        Self {
            state: State {
                doc,
                ..Default::default()
            },
            index,
            ..Default::default()
        }
    }
    pub fn revision(&self) -> u64 {
        self.state.rev
    }
    pub fn roots(&self) -> &[Id] {
        &self.index.roots
    }
    pub fn children(&self, id: Id) -> &[Id] {
        self.index.children(id)
    }
    pub fn hidden(&self, id: Id) -> bool {
        let i = self.item(id);
        i.hidden || i.parent.is_some_and(|p| self.item(p).hidden)
    }
    pub fn toggle_visible(&mut self, id: Id) {
        self.cancel();
        self.clear_anchors();
        if !self.index.slots.contains_key(&id) {
            return;
        }
        let before = self.state.clone();
        let hide = !self.item(id).hidden;
        self.hide(&[id], hide);
        if self.selected().iter().any(|&v| self.hidden(v)) {
            self.state.selection.clear()
        }
        self.commit(before);
        self.index.refresh_effects(&self.state.doc);
    }
    pub fn add_path(&mut self, pen: &Pen, closed: bool) -> Option<Id> {
        if pen.nodes().len() < 2 || (closed && !pen.can_close()) {
            return None;
        }
        self.insert_path(&pen.path(closed, None), pen.nodes()[0].point, closed)
    }
    /// Turn a freehand stroke into a path. Nearly the same precision on the
    /// screen at every zoom.
    pub fn add_freehand(&mut self, stroke: &[Point], z: f64) -> Option<Id> {
        let (path, closed) = freehand(stroke, 1.6 / z)?;
        self.insert_path(&path, stroke[0], closed)
    }
    fn insert_path(&mut self, path: &BezPath, start: Point, closed: bool) -> Option<Id> {
        self.cancel();
        let (kind, r) = normalize_path(path)?;
        self.clear_anchors();
        let host = self.host();
        let parent = match host {
            Some(g) => self.frame_of(g),
            None => self.frame_at(start),
        };
        let mut item = Item::new(kind, r - self.index.offset(self.doc(), parent), INK);
        item.parent = parent;
        item.name = format!("Path {:02}", self.doc().next);
        if !closed {
            item.fill = None;
            item.stroke = Some(INK);
            item.width = 3.
        }
        let before = self.state.clone();
        let id = self.state.doc.push(item);
        self.join_scope(host.is_some(), id);
        self.state.selection = vec![id];
        self.commit(before);
        self.rebuild();
        self.primary().filter(|&v| v == id)
    }
    pub fn curve_id(&self) -> Option<Id> {
        self.primary().filter(|&id| {
            self.selected().len() == 1 && !self.item(id).kind.frame() && !self.hidden(id)
        })
    }
    pub fn fillet_value(&self, index: usize) -> Option<f64> {
        let id = self.curve_id()?;
        if let Some((k, value)) = self.drag.as_ref().and_then(|d| d.fillet)
            && k == index
        {
            return Some(value);
        }
        if !matches!(self.item(id).kind, Kind::Path(_)) {
            return None;
        }
        LineCorner::at(&self.eval(id).path, index).map(|_| 0.)
    }
    pub fn round_grip(&self) -> Option<RoundGrip> {
        if let Some(Drag {
            mode: Gesture::Round(grip, _),
            fillet,
            ..
        }) = &self.drag
        {
            let mut g = *grip;
            if let Some((_, radius)) = fillet {
                g.radius = *radius
            }
            return Some(g);
        }
        let [index] = self.points[..] else {
            return None;
        };
        if self.other_end.is_some() || self.dragging() {
            return None;
        }
        let id = self.curve_id()?;
        let path = &self.eval(id).path;
        if !matches!(self.item(id).kind, Kind::Path(_)) {
            return None;
        }
        RoundGrip::find(path, index)
            .or_else(|| RoundGrip::find(path, index.checked_sub(1)?).filter(|g| g.radius > 0.))
            .filter(|g| {
                let mut ends = crate::deform::serif::corners(path, self.item(id).serifs());
                !ends.any(|p| p.distance(g.origin) * 1e6 < g.side)
            })
            .map(|g| RoundGrip { id, ..g })
    }
    pub fn rounding(&self) -> bool {
        matches!(
            self.drag.as_ref().map(|d| &d.mode),
            Some(Gesture::Round(..))
        )
    }
    pub fn press_round(&mut self, p: Point, zoom: f64) -> bool {
        self.press_grip(p, zoom, true)
    }
    pub fn tangent_drag(&self) -> Option<(TangentMode, CurveTarget, bool)> {
        let d = self.drag.as_ref()?;
        let Gesture::Tangent(t, _) = &d.mode else {
            return None;
        };
        let id = self.curve_id()?;
        let locked = d.before.doc.items[self.index.slots[&id]]
            .g2_locks
            .contains(&t.anchor);
        Some((t.mode, t.handle(), locked))
    }
    fn edge_selected(&self, path: &BezPath, k: usize) -> bool {
        edge_anchors(path, k)
            .iter()
            .all(|i| self.points.binary_search(i).is_ok())
    }
    /// Highlight the spans whose two endpoints are selected.
    pub fn selected_edges(&self) -> Option<BezPath> {
        if self.selection_mode != SelectionMode::Edge || self.points.len() < 2 {
            return None;
        }
        let path = &self.eval(self.curve_id()?).path;
        let mut spans = BezPath::new();
        for &start in &self.points {
            let k = start + 1;
            if let Some(seg) = path.get_seg(k)
                && self.edge_selected(path, k)
            {
                spans.move_to(seg.start());
                spans.push(seg.as_path_el());
            }
        }
        Some(spans)
    }
    pub fn curve_at(&self, p: Point, z: f64) -> Option<CurveTarget> {
        self.selection_mode
            .hit(&self.eval(self.curve_id()?).path, p, z)
    }
    pub fn selected_junctions(&self) -> Vec<Junction> {
        let Some(id) = self.curve_id() else {
            return vec![];
        };
        junctions(&self.eval(id).path)
            .into_iter()
            .filter(|j| self.points.binary_search(&j.index).is_ok())
            .collect()
    }
    pub fn selection_locked(&self) -> bool {
        self.curve_id().is_some_and(|id| {
            self.points
                .iter()
                .any(|k| self.item(id).g2_locks.contains(k))
        })
    }
    pub fn toggle_g2(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let id = self
            .curve_id()
            .ok_or("パスを選び、両側に線がある点を選択してください")?;
        let selected: Vec<_> = self
            .selected_junctions()
            .into_iter()
            .filter(|j| j.lockable)
            .collect();
        if selected.is_empty() {
            return Err("片側以上が曲線の接続点を選択してください");
        }
        let before = self.state.clone();
        let mut locks = self.item(id).g2_locks.clone();
        let enable = !selected.iter().all(|j| locks.contains(&j.index));
        for j in &selected {
            if enable {
                locks.insert(j.index);
            } else {
                locks.remove(&j.index);
            }
        }
        self.refresh_symmetry();
        for j in selected.iter().flat_map(|j| self.twin_anchors(j.index)) {
            if enable {
                locks.insert(j);
            } else {
                locks.remove(&j);
            }
        }
        if enable {
            // A lock and a corner exclude each other.
            let corner =
                |k: &usize, v: &mut AnchorKind| !(locks.contains(k) && *v == AnchorKind::Corner);
            self.edit(id).anchor_kinds.retain(corner);
            let src = self.eval(id).path.clone();
            if !self.replace_with_locks(id, &src, locks) {
                return Err("G2 でつなげませんでした");
            }
        } else {
            self.edit(id).g2_locks = locks;
        }
        self.link(id, &before.doc, None);
        self.commit(before);
        self.index.refresh_effects(&self.state.doc);
        Ok(())
    }
    fn replace_curve(&mut self, id: Id, path: &BezPath) -> bool {
        let mut locks = self.item(id).g2_locks.clone();
        let old = &self.eval(id).path;
        if !locks.is_empty() && path.elements().len() != old.elements().len() {
            locks = Track::new(old, path).locks(&locks, path);
        }
        self.replace_with_locks(id, path, locks)
    }
    fn replace_with_locks(
        &mut self,
        id: Id,
        path: &BezPath,
        locks: std::collections::BTreeSet<usize>,
    ) -> bool {
        let mut solved;
        let data = if locks.is_empty() {
            path
        } else {
            solved = path.clone();
            let old = &self.eval(id).path;
            if old.elements().len() == path.elements().len() {
                let kinds = &self.item(id).anchor_kinds;
                anchors::settle(old, &mut solved, kinds, &locks);
            }
            smooth::constrain(&mut solved, &locks);
            &solved
        };
        self.store_curve(id, data, locks)
    }
    fn store_curve(
        &mut self,
        id: Id,
        data: &BezPath,
        locks: std::collections::BTreeSet<usize>,
    ) -> bool {
        let mut kinds = self.item(id).anchor_kinds.clone();
        let mut settled;
        let data = if kinds.is_empty() {
            data
        } else {
            let old = &self.eval(id).path;
            if old.elements().len() != data.elements().len() {
                kinds = Track::new(old, data).kinds(&kinds, data)
            }
            settled = data.clone();
            anchors::settle(old, &mut settled, &kinds, &locks);
            &settled
        };
        let Some((kind, r)) = normalize_path(data) else {
            return false;
        };
        let offset = self.index.offset(self.doc(), self.item(id).parent);
        let local = Affine::translate(-offset) * data;
        let recipe = self.item(id).recorded(&local, r - offset);
        let i = self.edit(id);
        let old_world_path = (!i.widths.is_empty()).then(|| {
            i.kind
                .path_with_corners(i.rect + offset, &i.corner_overrides)
        });
        if !i.serifs.is_empty()
            && let Kind::Path(old) = &i.kind
            && old.elements().len() != data.elements().len()
        {
            let old = i.kind.path(i.rect + offset);
            i.serifs = crate::deform::serif::transfer(&i.serifs, &old, data, 1e-6)
        }
        if i.skeleton.is_some() {
            let old = i.kind.path(i.rect);
            i.rebase_skeleton(&old, &local)
        }
        i.kind = kind;
        i.g2_locks = locks;
        i.anchor_kinds = kinds;
        i.corner_overrides.clear();
        let before = std::mem::replace(&mut i.rect, r - offset);
        i.carry(before, Affine::IDENTITY);
        i.recipe = recipe;
        i.text = None;
        if let Some(old_path) = old_world_path
            && old_path.segments().count() != data.segments().count()
        {
            crate::deform::profile::rebind_all(&mut i.widths, &old_path, before + offset, data, r);
        }
        self.index.update(&self.state.doc, id);
        true
    }
    pub fn delete_anchor(&mut self, index: usize) -> bool {
        self.cancel();
        let Some(id) = self.curve_id() else {
            return false;
        };
        let Some(path) = remove_anchor(&self.eval(id).path, index) else {
            return false;
        };
        let before = self.state.clone();
        let ok = self.replace_curve(id, &path);
        self.clear_anchors();
        self.commit(before);
        self.index.refresh_effects(&self.state.doc);
        ok
    }
    pub fn anchors(&self) -> &[usize] {
        &self.points
    }
    pub fn select_all_shapes(&mut self) {
        let ids: Vec<_> = self
            .doc()
            .items()
            .filter(|i| !i.kind.frame() && !self.hidden(i.id))
            .map(|i| i.id)
            .collect();
        self.select(None, false);
        for id in ids {
            if !self.selected().contains(&id) {
                self.select(Some(id), true);
            }
        }
    }
    pub fn clear_anchors(&mut self) {
        self.points.clear();
        self.grips.clear();
        self.other_end = None
    }
    pub fn join_target(&self) -> Option<(Id, Point)> {
        let (id, i) = self.other_end?;
        Some((
            id,
            self.index
                .cache
                .get(&id)?
                .path
                .elements()
                .get(i)?
                .end_point()?,
        ))
    }
    /// Move the selected objects. A held key keeps extending one history entry.
    pub fn nudge(&mut self, delta: Vec2, held: bool) -> bool {
        if self.dragging() || self.selected().is_empty() || !delta.is_finite() {
            return false;
        }
        let rev = self.state.rev;
        self.begin(Point::ZERO, Gesture::Move, self.state.clone());
        self.drag_with_modifiers(delta.to_point(), false, 0., true);
        self.finish();
        self.merge_nudge(rev, held);
        self.state.rev != rev
    }
    fn merge_nudge(&mut self, old: u64, held: bool) {
        if self.state.rev == old {
            return;
        }
        if held && self.nudged == Some(old) {
            self.undo.pop();
        }
        self.nudged = Some(self.state.rev)
    }
    /// Turn one handle of the edited path so that it matches another.
    pub fn align_handles(
        &mut self,
        base: CurveTarget,
        targets: &[CurveTarget],
        relation: Relation,
    ) -> Result<(), &'static str> {
        self.cancel();
        let id = self.curve_id().ok_or("先にパスを1つ選択してください")?;
        let mut path = self.eval(id).path.clone();
        let goal = if relation == Relation::Parallel {
            0.
        } else {
            90.
        };
        self.refresh_symmetry();
        let before = self.state.clone();
        let mut locks = self.item(id).g2_locks.clone();
        let mut changed = false;
        for &target in targets.iter().filter(|&&t| t != base) {
            let angle = handle_angle(&path, base, target)
                .ok_or("同じパスのハンドルを2つ選択してください")?;
            if (angle - goal).abs() < 1e-6 {
                continue;
            }
            let (new, anchor) = curve::align_handle(&path, base, target, relation)
                .ok_or("このハンドルは回せません")?;
            path = new;
            let kinds = &mut self.edit(id).anchor_kinds;
            curves::loosen(kinds, &path, std::iter::once(anchor));
            // A G2 projection would turn the handle away again.
            locks.remove(&anchor);
            changed = true;
        }
        if !changed {
            return Err("ハンドルの角度はすでにそろっています");
        }
        if !self.store_curve(id, &path, locks) {
            return Err("このハンドルは回せません");
        }
        let turned: Vec<_> = targets.iter().copied().filter(|&t| t != base).collect();
        self.link(id, &before.doc, Some(Lead::Controls(&turned)));
        self.commit(before);
        self.index.refresh_effects(&self.state.doc);
        Ok(())
    }
    pub fn nudge_points(&mut self, delta: Vec2, held: bool) -> bool {
        if (self.points.is_empty() && self.grips.is_empty())
            || self.dragging()
            || !delta.is_finite()
            || self.other_end.is_some()
        {
            return false;
        }
        let Some(id) = self.curve_id() else {
            return false;
        };
        self.refresh_symmetry();
        let before = self.state.clone();
        let path = self.eval(id).path.clone();
        let locks = self.item(id).g2_locks.clone();
        let falloff = self
            .falloff(&path, &self.points)
            .filter(|_| self.grips.is_empty());
        if !self.grab(id, &path, delta, locks, falloff.as_ref()) {
            return false;
        }
        let (points, grips) = (self.points.clone(), self.grips.clone());
        let lead = if grips.is_empty() {
            Lead::Anchors(&points)
        } else {
            Lead::Controls(&grips)
        };
        self.link(id, &before.doc, Some(lead));
        let rev = before.rev;
        self.commit(before);
        self.merge_nudge(rev, held);
        self.index.refresh_effects(&self.state.doc);
        true
    }
    pub fn marquee(&self) -> Option<Rect> {
        match &self.drag.as_ref()?.mode {
            Gesture::BoxSelect(r, ..) => Some(*r),
            Gesture::Marquee(m) => m.rect,
            Gesture::SerifMarquee(m) => m.rect,
            _ => None,
        }
    }
    pub fn guides(&self) -> &[Guide] {
        self.drag
            .as_ref()
            .map_or(&[], |d| d.magnets.guides.as_slice())
    }
    pub fn select_all_anchors(&mut self) {
        self.clear_anchors();
        if let Some(id) = self.curve_id() {
            self.points = curve_handles(&self.eval(id).path)
                .into_iter()
                .filter_map(|h| match h.target {
                    CurveTarget::Anchor(k) => Some(k),
                    _ => None,
                })
                .collect();
        }
    }
    pub fn delete_points(&mut self) -> bool {
        self.cancel();
        let Some(id) = self.curve_id() else {
            return false;
        };
        if self.points.is_empty() {
            return false;
        }
        self.refresh_symmetry();
        let mut path = self.eval(id).path.clone();
        let mut points = self.points.clone();
        points.extend(self.points.iter().flat_map(|&k| self.twin_anchors(k)));
        points.sort_unstable();
        points.dedup();
        for &k in points.iter().rev() {
            let Some(next) = remove_anchor(&path, k) else {
                return false;
            };
            path = next;
        }
        let before = self.state.clone();
        if !self.replace_curve(id, &path) {
            return false;
        }
        self.link(id, &before.doc, None);
        self.clear_anchors();
        self.commit(before);
        self.index.refresh_effects(&self.state.doc);
        true
    }
    pub fn join_paths(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let before = self.state.clone();
        let mut chosen = self.selected().to_vec();
        if let Some((id, _)) = self.other_end {
            chosen.push(id)
        }
        match chosen[..] {
            [id] if !self.item(id).kind.frame() => {
                let p = &self.eval(id).path;
                let ends = path_tools::free_ends(p);
                let (a, b) = match self.points[..] {
                    [a, b] if [a, b].iter().all(|k| ends.iter().any(|e| e.0 == *k)) => (a, b),
                    [] if ends.len() == 2 => (ends[0].0, ends[1].0),
                    [] => nearest(&ends, &ends, true).ok_or(OPEN_ENDS)?,
                    // One end closes its own contour. Both are neighbors in the list.
                    [k] => {
                        let i = ends.iter().position(|e| e.0 == k).ok_or(OPEN_ENDS)?;
                        (ends[i & !1].0, ends[i | 1].0)
                    }
                    _ => return Err(OPEN_ENDS),
                };
                let p = path_tools::join_ends(p, a, b).ok_or("この2つの端はつなげません")?;
                if !self.reorder(id, &p) {
                    return Err("このパスは閉じられません");
                }
            }
            [a, b]
                if self.item(a).parent == self.item(b).parent
                    && !self.item(a).kind.frame()
                    && !self.item(b).kind.frame() =>
            {
                if self
                    .effects()
                    .iter()
                    .any(|fx| fx.sources.contains(&a) || fx.sources.contains(&b))
                {
                    return Err("先に Pathfinder を Release してから結合してください");
                }
                self.unsealed(&[a, b])?;
                if self.has_effects(a) || self.has_effects(b) {
                    return Err(
                        "先に Effects、Serif、Min width を Expand してから結合してください",
                    );
                }
                let (first, second) = (&self.eval(a).path, &self.eval(b).path);
                let ends = [first, second].map(path_tools::free_ends);
                let (j, k) = match (self.other_end, &self.points[..]) {
                    (Some((_, k)), &[j]) => (j, k),
                    _ => nearest(&ends[0], &ends[1], false)
                        .ok_or("端のある開いたパスを2つ選択してください")?,
                };
                // Both in one path, the elements of the second behind.
                let shift = first.elements().len();
                let mut both = first.clone();
                both.extend(second.iter());
                let p = path_tools::join_ends(&both, j, k + shift)
                    .ok_or("これらのパスは結合できません")?;
                let (one, two) = (self.item(a), self.item(b));
                let behind = |k: &usize| k + shift;
                let track = Track::new(&both, &p);
                let mut locks = one.g2_locks.clone();
                locks.extend(two.g2_locks.iter().map(behind));
                let locks = track.locks(&locks, &p);
                let mut kinds = one.anchor_kinds.clone();
                kinds.extend(two.anchor_kinds.iter().map(|(k, v)| (behind(k), *v)));
                let kinds = track.kinds(&kinds, &p);
                if !self.restructure(a, &p, locks, kinds) {
                    return Err("これらのパスは結合できません");
                }
                self.state.doc.items.retain(|i| i.id != b);
                self.state.selection = vec![a];
            }
            _ => return Err("同じフレーム内の開いたパスを1本か2本選択してください"),
        }
        self.clear_anchors();
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    pub fn press_curve(
        &mut self,
        p: Point,
        z: f64,
        split: bool,
        independent: bool,
    ) -> Option<CurveTarget> {
        self.cancel();
        self.press_points(p, z, split, independent, false)
    }
    pub fn press_points(
        &mut self,
        p: Point,
        z: f64,
        split: bool,
        independent: bool,
        extend: bool,
    ) -> Option<CurveTarget> {
        self.cancel();
        let before = self.state.clone();
        self.other_end = None;
        let previous = self.points.clone();
        let grips = self.grips.clone();
        let mut hit = self.curve_at(p, z);
        if hit.is_none() {
            let id = self.hit(p, z).filter(|&id| !self.item(id).kind.frame());
            if extend
                && let Some(a) = self.curve_id()
                && let Some(b) = id
                && a != b
                && self.item(a).parent == self.item(b).parent
                && let [k] = self.points[..]
                && path_tools::free_ends(&self.eval(a).path)
                    .iter()
                    .any(|e| e.0 == k)
                && let Some((j, at)) = path_tools::free_ends(&self.eval(b).path)
                    .into_iter()
                    .min_by(|u, v| u.1.distance(p).total_cmp(&v.1.distance(p)))
                && at.distance(p) * z <= 7.
            {
                self.other_end = Some((b, j));
                return None;
            }
            if self.curve_id().is_some() && (id.is_none() || extend) {
                let baseline = if extend { previous.clone() } else { vec![] };
                self.begin(
                    p,
                    Gesture::BoxSelect(
                        Rect::from_points(p, p),
                        baseline.clone(),
                        if extend { grips } else { vec![] },
                    ),
                    before,
                );
                self.points = baseline;
                if !extend {
                    self.grips.clear()
                }
                return None;
            }
            self.clear_anchors();
            self.state.selection = id.into_iter().collect();
            self.enter_copy();
            hit = self.curve_at(p, z);
            if hit.is_none()
                && id.is_some()
                && !extend
                && self.selection_mode == SelectionMode::Auto
            {
                self.begin_face(p, z, before);
                if let Some(d) = &mut self.drag {
                    d.previous_points = previous;
                    d.previous_grips = grips;
                }
                return None;
            }
        }
        let target = hit?;
        let id = self.curve_id()?;
        self.enter_copy();
        let path = self.eval(id).path.clone();
        if self.selection_mode == SelectionMode::Auto
            && split
            && let CurveTarget::Segment(i, t) = target
        {
            self.refresh_symmetry();
            let (result, i) = self.split_twins(&path, i, t)?;
            if !self.replace_curve(id, &result) {
                return None;
            }
            self.link(id, &before.doc, None);
            self.commit(before);
            self.index.refresh_effects(&self.state.doc);
            self.points = vec![i];
            self.grips.clear();
            return Some(CurveTarget::Anchor(i));
        }
        if let Some(mut t) = TangentDrag::begin(&path, target, independent, z) {
            if t.mode == TangentMode::Linked {
                match self.item(id).anchor_kinds.get(&t.anchor) {
                    Some(AnchorKind::Corner) => t.mode = TangentMode::Independent,
                    Some(AnchorKind::Symmetric) => t.equal = true,
                    _ => (),
                }
            }
            self.begin(p, Gesture::Tangent(t, path), before);
            self.points.clear();
            self.grips.clear();
            match target {
                CurveTarget::Anchor(i) => self.points.push(i),
                _ => self.grips.push(target),
            }
            if let Some(d) = self.drag.as_mut() {
                if let CurveTarget::Anchor(i) = target {
                    d.retract = Some(if previous.contains(&i) {
                        previous.clone()
                    } else {
                        vec![i]
                    })
                }
                d.previous_points = previous;
            }
            return Some(target);
        }
        let mut toggle = vec![];
        if let CurveTarget::Anchor(i) = target {
            if self.points.contains(&i) {
                if extend {
                    toggle.push(i)
                }
            } else {
                if !extend {
                    self.points.clear()
                }
                self.points.push(i);
                self.points.sort_unstable();
            }
        } else if let CurveTarget::Segment(k, _) = target
            && !independent
        {
            let edges = self.selection_mode == SelectionMode::Edge;
            let edge = edge_anchors(&path, k);
            if edges && self.edge_selected(&path, k) {
                if extend {
                    // Keep the ends that other selected edges still need.
                    let kept: Vec<_> = (1..path.elements().len())
                        .filter(|&i| i != k && path.get_seg(i).is_some())
                        .filter(|&i| self.edge_selected(&path, i))
                        .flat_map(|i| edge_anchors(&path, i))
                        .collect();
                    toggle.extend(edge.iter().filter(|i| !kept.contains(i)));
                    if toggle.is_empty() {
                        toggle.extend(edge)
                    }
                }
            } else {
                if !(edges && extend) {
                    self.points.clear()
                }
                self.points.extend(edge);
                self.points.sort_unstable();
                self.points.dedup();
            }
        } else {
            self.points.clear()
        }
        self.begin(p, Gesture::Curve(target, path), before);
        let magnets = if matches!(target, CurveTarget::Anchor(_)) {
            snap::Magnets::collect(self, z, true)
        } else {
            Default::default()
        };
        if let Some(d) = self.drag.as_mut() {
            d.magnets = magnets;
            d.previous_points = previous;
            d.previous_grips = grips;
            d.toggle_on_click = toggle
        }
        self.grips.clear();
        Some(target)
    }
    pub fn doc(&self) -> &Document {
        &self.state.doc
    }
    pub fn dirty(&self) -> bool {
        self.state.rev != self.saved
    }
    pub fn mark_saved(&mut self) {
        self.saved = self.state.rev
    }
    pub fn selected(&self) -> &[Id] {
        &self.state.selection
    }
    pub fn primary(&self) -> Option<Id> {
        self.selected().last().copied()
    }
    pub fn item(&self, id: Id) -> &Item {
        &self.doc().items[self.index.slots[&id]]
    }
    pub fn eval(&self, id: Id) -> &Evaluated {
        &self.index.cache[&id]
    }
    pub fn clip(&self, id: Id) -> Option<Rect> {
        self.item(id)
            .parent
            .filter(|p| matches!(self.item(*p).kind, Kind::Frame { clip: true }))
            .map(|p| self.eval(p).rect)
    }
    fn edit(&mut self, id: Id) -> &mut Item {
        Arc::make_mut(&mut self.state.doc.items[self.index.slots[&id]])
    }
    fn rebuild(&mut self) {
        let old = std::mem::take(&mut self.index);
        self.index = Index::reusing(self.doc(), old)
    }
    fn commit(&mut self, before: State) {
        let turned = self.turned.take();
        self.state.doc.prune_groups();
        self.state.doc.prune_brushes();
        let mut same = before.doc == self.state.doc;
        let mut followed = false;
        if !same && !(before.doc.relations.is_empty() && self.state.doc.relations.is_empty()) {
            followed = self.settle_relations(&before.doc);
            // Relations may have taken everything back.
            same = before.doc == self.state.doc
        }
        if !same {
            followed |= self.settle_symmetry(&before.doc);
            same = before.doc == self.state.doc
        }
        followed |= !same && self.sync_copies(&before.doc);
        self.forget_settled();
        if same {
            if followed {
                self.rebuild()
            }
            return;
        }
        if self.doc().validate().is_err() {
            self.state = before;
            self.rebuild();
            return;
        }
        if followed {
            self.rebuild()
        }
        if self.undo.len() >= 100 {
            self.undo.remove(0);
        }
        self.undo.push(before);
        self.redo.clear();
        self.counter += 1;
        self.state.rev = self.counter;
        if let Some(t) = turned {
            self.remember_turn(t)
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self) {
        self.cancel();
        let grips = self.keep_grips();
        self.clear_anchors();
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.state, prev));
            self.check_clipboard();
            self.rebuild()
        }
        self.restore_grips(grips)
    }
    pub fn redo(&mut self) {
        self.cancel();
        let grips = self.keep_grips();
        self.clear_anchors();
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.state, next));
            self.check_clipboard();
            self.rebuild()
        }
        self.restore_grips(grips)
    }
    pub fn visible(&self, r: Rect) -> Vec<Id> {
        self.index.visible(self.doc(), r)
    }
    pub fn hit(&self, p: Point, z: f64) -> Option<Id> {
        let t = 4. / z;
        self.visible(Rect::from_center_size(p, (2. * t, 2. * t)))
            .into_iter()
            .rev()
            .find(|&id| {
                self.clip(id).is_none_or(|r| r.contains(p))
                    && self.eval(id).hit(self.item(id), p, t)
            })
            .map(|id| self.source_at(id, p, t))
    }
    fn frame_at(&self, p: Point) -> Option<Id> {
        self.visible(Rect::from_center_size(p, (1., 1.)))
            .into_iter()
            .rev()
            .find(|&id| self.item(id).kind.frame() && self.eval(id).rect.contains(p))
    }
    /// Camera fitting includes overshoot. Resize handles still use the design box.
    pub fn artwork_bounds(&self, selection: bool) -> Option<Rect> {
        if selection {
            self.selected()
                .iter()
                .map(|&id| self.eval(id).extent())
                .reduce(|a, b| a.union(b))
        } else {
            self.index
                .cache
                .iter()
                .filter(|(id, _)| !self.hidden(**id))
                .map(|(_, e)| e.extent())
                .reduce(|a, b| a.union(b))
        }
    }
    /// A mask stands for everything that it clips. Hidden parts do not count
    /// beside visible ones.
    fn bounds_of(&self, all: &[Id]) -> Option<Rect> {
        let any = all.iter().any(|&id| !self.hidden(id));
        all.iter()
            .filter(|&&id| !any || !self.hidden(id))
            .filter(|&&id| self.masked_by(id).is_none_or(|m| !all.contains(&m)))
            .map(|&id| self.eval(id).rect)
            .reduce(|a, b| a.union(b))
    }
    pub fn bounds(&self, selection: bool) -> Option<Rect> {
        if selection {
            self.bounds_of(self.selected())
        } else {
            self.index
                .cache
                .values()
                .map(|e| e.rect)
                .reduce(|a, b| a.union(b))
        }
    }
    pub fn select(&mut self, target: Option<Id>, extend: bool) {
        self.cancel();
        self.radial_corner = None;
        self.clear_anchors();
        let Some(id) = target else {
            self.scope = None;
            self.state.selection.clear();
            return;
        };
        if !self.index.slots.contains_key(&id) {
            return;
        }
        self.widen_scope(id);
        let frame = self.item(id).kind.frame();
        let ids = self.unit(id);
        if !extend || frame || self.selected().iter().any(|&k| self.item(k).kind.frame()) {
            self.state.selection.clear()
        }
        if self.selected().contains(&id) {
            self.state.selection.retain(|x| !ids.contains(x))
        } else {
            self.state.selection.extend(ids)
        }
    }
    pub fn edit_radial_corner(&mut self, index: Option<u32>) {
        self.radial_corner = self.primary().zip(index);
    }
    pub fn radial_corner(&self) -> Option<u32> {
        let (id, k) = self.radial_corner?;
        if self.selected() != [id] {
            return None;
        }
        let Kind::Radial(s) = self.item(id).kind else {
            return None;
        };
        Some(k.min(2 * s.count - 1))
    }
    pub fn handles(&self, z: f64) -> Vec<(Handle, Point)> {
        let Some(r) = self.bounds(true) else {
            return vec![];
        };
        if let Some(pins) = self.pins() {
            let place = |(k, p)| (Handle::Pin(k), p);
            return pins.into_iter().enumerate().map(place).collect();
        }
        let mut h = Vec::new();
        if self.selected().len() == 1 && self.unsealed(self.selected()).is_ok() {
            let item = self.item(self.primary().unwrap());
            match item.kind {
                Kind::Radial(s) if self.radial_corner().is_some() => {
                    for k in 0..2 * s.count {
                        h.push((Handle::Round(k), s.vertex(r, k)));
                    }
                    return h;
                }
                Kind::Radial(s) => {
                    h.push((Handle::Inner, s.vertex(r, 1)));
                    let d = s.vertex(r, 0) - r.center();
                    h.push((Handle::Rotate, r.center() + d + d.normalize() * (22. / z)));
                }
                Kind::Rectangle { radius } => {
                    let radii = rectangle_radii(r, radius, &item.corner_overrides);
                    let side = r.width().min(r.height());
                    for (k, p) in corners(r).into_iter().enumerate() {
                        let off = (radii[k] + 12. / z).min(side * 0.39);
                        let sign = r.center() - p;
                        h.push((
                            Handle::Radius(k as u32),
                            p + Vec2::new(sign.x.signum(), sign.y.signum()) * off,
                        ));
                    }
                }
                Kind::Superellipse(n) => h.push((
                    Handle::Power,
                    Point::new(r.x0 + r.width() * n / 13., r.center().y),
                )),
                _ => (),
            }
        }
        for (i, p) in corners(r).into_iter().enumerate() {
            h.push((Handle::Corner(i), p))
        }
        if let Some((g, m)) = self.selected_metaball()
            && self.selected_group() == Some(g)
        {
            let at = Point::new(r.x1 + m.reach + 24. / z, r.center().y);
            h.push((Handle::Reach, at))
        }
        h
    }
    pub fn handle_at(&self, p: Point, z: f64) -> Option<Handle> {
        self.knob_at(p, z).or_else(|| self.side_at(p, z))
    }
    /// The corner or side of the box that a press there would pull.
    pub fn frame_handle_at(&self, p: Point, z: f64) -> Option<Handle> {
        self.handle_at(p, z)
            .filter(|h| matches!(h, Handle::Corner(_) | Handle::Side(_)))
    }
    /// A side can be pulled along its whole length. It reaches less far to the
    /// inside, where a press moves the selection.
    fn side_at(&self, p: Point, z: f64) -> Option<Handle> {
        let r = self.bounds(true)?;
        if self.pins().is_some() || self.radial_corner().is_some() {
            return None;
        }
        // Without a fill, only the line itself can be taken to move the shape.
        let filled = |&id: &Id| self.item(id).kind.frame() || self.item(id).fill.is_some();
        let inside = if self.selected().iter().any(filled) {
            4.
        } else {
            1.
        };
        let across = p.x >= r.x0 && p.x <= r.x1;
        let along = p.y >= r.y0 && p.y <= r.y1;
        [
            (r.y0 - p.y, r.height(), across),
            (p.x - r.x1, r.width(), along),
            (p.y - r.y1, r.height(), across),
            (r.x0 - p.x, r.width(), along),
        ]
        .into_iter()
        .enumerate()
        .filter(|&(_, (out, extent, beside))| {
            let (out, extent) = (out * z, extent * z);
            beside && extent >= 12. && out <= 5. && -out <= f64::min(inside, extent / 6.)
        })
        .min_by(|(_, a), (_, b)| a.0.abs().total_cmp(&b.0.abs()))
        .map(|(k, _)| Handle::Side(k))
    }
    /// The handle with a point of its own that lies there.
    fn knob_at(&self, p: Point, z: f64) -> Option<Handle> {
        self.handles(z)
            .into_iter()
            .filter(|(_, q)| p.distance(*q) * z <= 8.)
            .min_by(|(_, a), (_, b)| p.distance_squared(*a).total_cmp(&p.distance_squared(*b)))
            .map(|(h, _)| h)
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn original(&self) -> Option<Rect> {
        self.drag.as_ref().and_then(|d| {
            (!d.fresh
                && !matches!(
                    d.mode,
                    Gesture::Create(..) | Gesture::Marquee(_) | Gesture::SerifMarquee(_)
                ))
            .then_some(d.bounds)
        })
    }
    fn begin(&mut self, start: Point, mode: Gesture, before: State) {
        if matches!(
            mode,
            Gesture::Curve(..)
                | Gesture::Tangent(..)
                | Gesture::Tunni(..)
                | Gesture::Modal(_)
                | Gesture::Round(..)
                | Gesture::Scrub(
                    Field::Fillet(_) | Field::HandleAngle | Field::HandleLength | Field::Tension(_),
                    _
                )
        ) {
            self.refresh_symmetry()
        }
        let anchors = match &mode {
            Gesture::Curve(CurveTarget::Anchor(_), _) => true,
            Gesture::Modal(m) => m.moves_anchors(),
            _ => false,
        };
        let falloff = self
            .curve_id()
            .filter(|_| anchors)
            .and_then(|id| self.falloff(&self.eval(id).path, &self.points));
        // Only a marquee may start without a selection.
        let empty = matches!(
            mode,
            Gesture::Marquee(_) | Gesture::SerifMarquee(_) | Gesture::Anchor(_)
        )
        .then(|| Rect::from_points(start, start));
        if let Some(bounds) = self.bounds(true).or(empty) {
            self.drag = Some(Drag {
                start,
                mode,
                fillet: None,
                falloff,
                serif_face: false,
                previous_points: self.points.clone(),
                previous_grips: self.grips.clone(),
                toggle_on_click: vec![],
                retract: None,
                magnets: Default::default(),
                before,
                origin: None,
                fresh: false,
                bounds,
                centered: false,
            })
        }
    }
    /// The handle around the selection that is being pulled.
    pub fn pulling(&self) -> Option<Handle> {
        match self.drag.as_ref()?.mode {
            Gesture::Handle(h, _) => Some(h),
            _ => None,
        }
    }
    /// Whether the current drag moves whole shapes.
    pub fn moving(&self) -> bool {
        matches!(&self.drag, Some(d) if matches!(d.mode, Gesture::Move))
    }
    pub fn begin_scrub(&mut self, f: Field, v: f64) {
        self.finish_typing();
        if f == Field::Points {
            self.begin_points()
        }
        self.begin(Point::ZERO, Gesture::Scrub(f, v), self.state.clone())
    }
    /// The number that is being scrubbed.
    pub fn scrubbing(&self) -> Option<Field> {
        match self.drag.as_ref().map(|d| &d.mode) {
            Some(Gesture::Scrub(f, _)) => Some(*f),
            _ => None,
        }
    }
    pub fn in_combination(&self, id: Id) -> bool {
        self.effects().iter().any(|fx| fx.sources.contains(&id))
    }
    // A source chosen in Layers remains draggable even if its area was subtracted.
    fn selected_source_at(&self, p: Point, z: f64) -> Option<Id> {
        use kurbo::{ParamCurveNearest, Shape};
        self.selected().iter().rev().copied().find(|&id| {
            let clipped = self
                .masked_by(id)
                .is_some_and(|m| !self.selected().contains(&m));
            if !(self.in_combination(id)
                || self.is_mask(id)
                || clipped
                || self.merged(id).is_some())
                || self.hidden(id)
                || self.clip(id).is_some_and(|r| !r.contains(p))
            {
                return false;
            }
            let i = self.item(id);
            let path = self.eval(id).outline();
            let tolerance = 4. / z + i.line_reach(path);
            (i.fill.is_some() && path.winding(p).abs() % 2 == 1)
                || path
                    .segments()
                    .any(|s| s.nearest(p, 0.01).distance_sq <= tolerance * tolerance)
        })
    }
    /// Like a press, but the blank area of a frame takes the frame. Follow with
    /// drag_copy to move copies.
    pub fn press_copy(&mut self, p: Point, z: f64) {
        self.cancel();
        if self.handle_at(p, z).is_none()
            && self.selected_source_at(p, z).is_none()
            && let Some(id) = self.hit(p, z)
            && self.item(id).kind.frame()
            && !self.selected().contains(&id)
        {
            self.select(Some(id), false)
        }
        self.press(p, z, false)
    }
    /// Continue moving the selection as copies and leave the originals in place.
    /// True while the pointer has not moved far enough to be a drag.
    pub fn drag_copy(&mut self, p: Point, z: f64) -> bool {
        let Some(d) = &self.drag else { return false };
        if !matches!(d.mode, Gesture::Move) || d.origin.is_some() {
            return false;
        }
        if p.distance(d.start) * z < 3. {
            return true;
        }
        let mut d = self.drag.take().unwrap();
        self.forget_ties();
        // The press itself may have chosen what to copy.
        let chosen = std::mem::take(&mut self.state.selection);
        self.state = d.before.clone();
        self.forget_settled();
        self.state.selection = chosen;
        self.rebuild();
        if self.place_copy(self.copied(), Vec2::ZERO, true) {
            d.origin = Some(std::mem::replace(&mut d.before, self.state.clone()));
        }
        self.drag = Some(d);
        let magnets = snap::Magnets::collect(self, z, false);
        if let Some(d) = &mut self.drag {
            d.magnets = magnets
        }
        false
    }
    /// Whether the current drag moves copies.
    pub fn copying(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.origin.is_some())
    }
    pub fn press(&mut self, p: Point, z: f64, shift: bool) {
        self.cancel();
        self.clear_anchors();
        let before = self.state.clone();
        if self.selection_mode != SelectionMode::Face
            && let Some(h) = self.handle_at(p, z)
        {
            if let Handle::Round(k) = h {
                self.edit_radial_corner(Some(k));
            }
            self.begin(p, Gesture::Handle(h, z), before);
            if matches!(h, Handle::Corner(_) | Handle::Side(_) | Handle::Pin(_)) {
                let targets = snap::Magnets::collect(self, z, false);
                if let Some(d) = &mut self.drag {
                    d.magnets = targets
                }
            }
            return;
        }
        let hit = if shift {
            self.hit(p, z)
        } else {
            self.selected_source_at(p, z).or_else(|| self.hit(p, z))
        };
        // The blank area of a frame starts a marquee, unless the frame is selected.
        let blank = hit.is_none_or(|id| {
            self.item(id).kind.frame() && (shift || !self.selected().contains(&id))
        });
        if blank {
            if !shift {
                self.select(None, false)
            }
            self.radial_corner = None;
            let marquee = Marquee {
                rect: None,
                baseline: self.state.selection.clone(),
                frame: hit,
                extend: shift,
                clear: 3. / z,
            };
            self.begin(p, Gesture::Marquee(marquee), before);
            return;
        }
        if shift || hit.is_some_and(|id| !self.selected().contains(&id)) {
            self.select(hit, shift)
        }
        if !shift && hit.is_some() {
            self.begin_face(p, z, before);
        }
    }
    /// Take a frame by its name, which lies outside of its area. Like a press on
    /// a selected frame, so follow with drag_copy to move a copy instead.
    pub fn press_frame(&mut self, id: Id, p: Point, z: f64) {
        self.cancel();
        self.clear_anchors();
        if self.hidden(id) || !self.item(id).kind.frame() {
            return;
        }
        let before = self.state.clone();
        self.select(Some(id), false);
        self.begin_face(p, z, before)
    }
    fn begin_face(&mut self, p: Point, z: f64, before: State) {
        self.begin(p, Gesture::Move, before);
        let targets = snap::Magnets::collect(self, z, false);
        if let Some(d) = &mut self.drag {
            d.magnets = targets
        }
    }
    /// Visible artwork, except frames, whose paint or outline meets a rectangle.
    fn touched(&self, r: Rect) -> Vec<Id> {
        self.visible(r)
            .into_iter()
            .filter(|&id| {
                let item = self.item(id);
                let mut area = r;
                if let Some(clip) = self.clip(id) {
                    area = r.intersect(clip);
                    if r.x0.max(clip.x0) > r.x1.min(clip.x1)
                        || r.y0.max(clip.y0) > r.y1.min(clip.y1)
                    {
                        return false;
                    }
                }
                let e = self.eval(id);
                if e.ornaments(item)
                    .any(|b| b.bounds.overlaps(area) && meets(&b.path, area, b.line.is_none()))
                {
                    return true;
                }
                if e.merged.is_some() && item.fill.is_some() && meets(e.outline(), area, true) {
                    return true;
                }
                if e.unmasked.is_some() || e.merged.is_some() {
                    let shown = [&e.fill_area, &e.stroke_area].into_iter().flatten();
                    let mut shown = shown.chain(e.sides().iter().map(|s| &s.area));
                    return shown.any(|a| !a.is_empty() && meets(a, area, true));
                }
                let pad = item.line_reach(e.outline());
                !item.kind.frame()
                    && (meets(e.outline(), area.inflate(pad, pad), item.fill.is_some())
                        || e.sides().iter().any(|s| meets(&s.area, area, true))
                        || e.stroke_area.as_ref().is_some_and(|a| meets(a, area, true)))
            })
            .collect()
    }
    pub fn create(&mut self, p: Point, kind: Kind, color: u32) {
        self.create_at(p, kind, color, 1.);
    }
    pub fn create_at(&mut self, p: Point, kind: Kind, color: u32, zoom: f64) {
        self.cancel();
        self.clear_anchors();
        if !p.is_finite() || !kind.valid() {
            return;
        }
        let before = self.state.clone();
        let host = self.host().filter(|_| !kind.frame());
        let parent = match host {
            Some(g) => self.frame_of(g),
            None if kind.frame() => None,
            None => self.frame_at(p),
        };
        let mut item = Item::new(
            kind,
            Rect::from_origin_size(p, (1., 1.)) - self.index.offset(self.doc(), parent),
            color,
        );
        item.parent = parent;
        item.name = format!("{} {:02}", item.name, self.doc().next);
        let id = self.state.doc.push(item);
        self.join_scope(host.is_some(), id);
        self.state.selection = vec![id];
        self.rebuild();
        self.begin(p, Gesture::Create(id), before);
        let targets = snap::Magnets::collect(self, zoom, false);
        if let Some(d) = &mut self.drag {
            d.magnets = targets
        }
    }
    pub fn creating(&self) -> bool {
        matches!(&self.drag, Some(d) if matches!(d.mode, Gesture::Create(..)))
    }
    /// Whether the drag pulls a corner or side of the box.
    pub fn scaling(&self) -> bool {
        matches!(self.pulling(), Some(Handle::Corner(_) | Handle::Side(_)))
    }
    /// Draw a new shape around the start, or scale the selection around its
    /// center. Takes effect with the next movement.
    pub fn from_center(&mut self, on: bool) {
        if let Some(d) = &mut self.drag {
            d.centered = on
        }
    }
    pub fn drag_to(&mut self, p: Point, shift: bool, grid: f64) {
        self.drag_with_modifiers(p, shift, grid, false)
    }
    pub fn drag_with_modifiers(&mut self, p: Point, shift: bool, grid: f64, bypass: bool) {
        if !p.is_finite() {
            return;
        }
        let stale = self.following();
        self.rewind_ties();
        self.drag_step(p, shift, grid, bypass);
        self.follow_drag();
        if let Some(stale) = stale {
            self.follow_copies(stale)
        }
    }
    fn drag_step(&mut self, p: Point, shift: bool, grid: f64, bypass: bool) {
        let Some(mut d) = self.drag.take() else {
            return;
        };
        self.index.draft = true;
        let r = d.bounds;
        let mut delta = p - d.start;
        if delta.hypot() > 1e-8 {
            d.toggle_on_click.clear()
        }
        if let Gesture::Tangent(t, _) = &d.mode
            && !t.still(delta)
        {
            d.retract = None
        }
        if let Gesture::Modal(modal) = &mut d.mode {
            modal.follow(p, shift, bypass);
            self.drag_modal(&mut d);
            self.drag = Some(d);
            return;
        }
        if let Gesture::BoxSelect(ref mut marquee, ref baseline, ref grips) = d.mode {
            *marquee = Rect::from_points(d.start, p);
            self.points = baseline.clone();
            self.grips = grips.clone();
            if let Some(id) = self.curve_id() {
                let path = &self.index.cache[&id].path;
                if self.selection_mode == SelectionMode::Edge {
                    for k in 1..path.elements().len() {
                        if let Some(seg) = path.get_seg(k)
                            && marquee.contains(seg.start())
                            && marquee.contains(seg.end())
                        {
                            self.points.extend(edge_anchors(path, k));
                        }
                    }
                } else {
                    let handles = curve_handles(path);
                    for h in handles.iter().filter(|_| grips.is_empty()) {
                        if let CurveTarget::Anchor(k) = h.target
                            && marquee.contains(h.at)
                        {
                            self.points.push(k)
                        }
                    }
                }
                self.points.sort_unstable();
                self.points.dedup();
                // Anchors carry their handles, so handles count only without them.
                if self.selection_mode == SelectionMode::Auto && self.points.is_empty() {
                    for h in curve_handles(path).iter().filter(|h| h.origin.is_some()) {
                        if marquee.contains(h.at) && !self.grips.contains(&h.target) {
                            self.grips.push(h.target)
                        }
                    }
                }
            }
            self.drag = Some(d);
            return;
        }
        if let Gesture::SerifSide(side) = &mut d.mode {
            self.drag_side(side, &d.before, delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::WidthSelect(sel) = &mut d.mode {
            self.drag_width_select(sel, p);
            self.drag = Some(d);
            return;
        }
        if let Gesture::WidthDrag(pull) = &d.mode {
            self.drag_width_handle(pull, p);
            self.drag = Some(d);
            return;
        }
        if let Gesture::SerifMarquee(m) = &mut d.mode {
            if m.rect.is_some() || delta.hypot() >= m.clear {
                m.rect = Some(Rect::from_points(d.start, p));
                self.touch_serifs(m)
            }
            self.drag = Some(d);
            return;
        }
        if let Gesture::Marquee(m) = &mut d.mode {
            if m.rect.is_some() || delta.hypot() >= m.clear {
                let rect = Rect::from_points(d.start, p);
                m.rect = Some(rect);
                self.state.selection = m.baseline.clone();
                // A frame is only ever selected alone.
                if m.baseline.iter().any(|&id| self.item(id).kind.frame()) {
                    self.state.selection.clear()
                }
                let touched = self.touched(rect);
                let groups: HashSet<_> = touched
                    .iter()
                    .filter_map(|&id| self.unit_group(id))
                    .collect();
                let hits: HashSet<_> = touched.into_iter().collect();
                let added: Vec<_> = self
                    .doc()
                    .items()
                    .filter(|i| {
                        !self.selected().contains(&i.id)
                            && (hits.contains(&i.id)
                                || self.unit_group(i.id).is_some_and(|g| groups.contains(&g))
                                    && (!self.hidden(i.id) || self.is_mask(i.id)))
                    })
                    .map(|i| i.id)
                    .collect();
                self.state.selection.extend(added);
            }
            self.drag = Some(d);
            return;
        }
        if let Gesture::Scrub(Field::Points, v) = d.mode {
            self.drag_points(&d.before, v, p.x - d.start.x);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Anchor(from) = d.mode {
            let grid_delta = if self.snap && !bypass && grid > 0. {
                let v = from + delta;
                Point::new((v.x / grid).round() * grid, (v.y / grid).round() * grid) - from
            } else {
                delta
            };
            let by = d.magnets.adjust(&[from], delta, grid_delta, shift, bypass);
            self.state.doc.anchor = Some(from + by);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Ramp(pull) = &d.mode {
            self.drag_ramp(pull, delta);
            self.drag = Some(d);
            return;
        }
        if matches!(d.mode, Gesture::Decor(_)) {
            self.drag_decor(&mut d, p, shift, grid, bypass);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Axis(from) = d.mode {
            self.drag_axis(&d.before, from, delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Scrub(f @ (Field::AxisAngle | Field::SymmetryCount), _) = d.mode {
            let delta = p.x - d.start.x;
            self.change_axis(&d.before, f, |old| old + delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Scrub(Field::Relation(id), _) = d.mode {
            let delta = p.x - d.start.x;
            self.change_relation(&d.before, id, |old| old + delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Scrub(f @ (Field::HandleAngle | Field::HandleLength), _) = d.mode {
            let delta = p.x - d.start.x;
            self.change_handles(&d.before, f, |old| old + delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Tunni(index) = d.mode {
            self.drag_tunni(&d.before.doc, index, delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Scrub(Field::Tension(side), _) = d.mode {
            let delta = p.x - d.start.x;
            self.change_tension(&d.before.doc, side, |old| old + delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Scrub(Field::Turn, _) = d.mode {
            let delta = p.x - d.start.x;
            self.change_turn(&d.before, |old| old + delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Scrub(f @ (Field::Reach | Field::Soften | Field::Smooth), _) = d.mode {
            let delta = p.x - d.start.x;
            self.change_metaball(&d.before, f, |old| old + delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Scrub(Field::BlendWeight, _) = d.mode {
            let delta = p.x - d.start.x;
            self.change_morph(&d.before, |old| old + delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Handle(Handle::Reach, _) = d.mode {
            let delta = p.x - d.start.x;
            self.change_metaball(&d.before, Field::Reach, |old| old + delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Scrub(Field::Serif(end, param), _) = d.mode {
            let delta = p.x - d.start.x;
            self.change_serifs(&d.before, end, param, |old| old + delta);
            self.drag = Some(d);
            return;
        }
        if let Gesture::Scrub(f @ (Field::WidthLeft | Field::WidthRight | Field::WidthPos), _) =
            d.mode
        {
            let delta = p.x - d.start.x;
            self.change_width(&d.before, f, |old| old + delta);
            self.drag = Some(d);
            return;
        }
        if matches!(d.mode, Gesture::Serif(_)) {
            self.drag_serif(&mut d, p, shift, grid, bypass);
            self.drag = Some(d);
            return;
        }
        if matches!(d.mode, Gesture::Build(_) | Gesture::Pivot(_)) {
            self.drag_shape(&mut d, p, shift);
            self.drag = Some(d);
            return;
        }
        let active = self.snap && !bypass;
        let snap = |v: Point| {
            if active && grid > 0. {
                Point::new((v.x / grid).round() * grid, (v.y / grid).round() * grid)
            } else {
                v
            }
        };
        if matches!(d.mode, Gesture::Move) && delta.hypot() > 0. {
            let grid_delta = snap(r.origin() + delta) - r.origin();
            delta = d.magnets.adjust(
                &[r.origin(), r.center(), Point::new(r.x1, r.y1)],
                delta,
                grid_delta,
                shift,
                bypass,
            )
        } else if let Gesture::Curve(CurveTarget::Anchor(k), ref src) = d.mode {
            let at = src.elements()[k].end_point().unwrap();
            let grid_delta = snap(at + delta) - at;
            delta = d.magnets.adjust(&[at], delta, grid_delta, shift, bypass)
        } else if let Gesture::Handle(Handle::Pin(k), _) = d.mode
            && let Some(at) = self.pins_in(&d.before.doc).map(|pins| pins[k])
        {
            let grid_delta = snap(at + delta) - at;
            if delta != Vec2::ZERO {
                delta = d
                    .magnets
                    .adjust(&[at], delta, grid_delta, false, bypass || shift)
            }
        } else {
            d.magnets.guides.clear()
        }
        let mut next = r;
        if let Gesture::Handle(Handle::Corner(k), _) = d.mode {
            let pts = corners(r);
            let a = if d.centered {
                r.center()
            } else {
                pts[(k + 2) % 4]
            };
            let mut size = if delta == Vec2::ZERO {
                pts[k] - a
            } else {
                let grid_delta = snap(pts[k] + delta) - pts[k];
                pts[k]
                    + d.magnets
                        .adjust(&[pts[k]], delta, grid_delta, false, bypass || shift)
                    - a
            };
            let sign = pts[k] - a;
            size.x = sign.x.signum() * (size.x * sign.x.signum()).max(0.1);
            size.y = sign.y.signum() * (size.y * sign.y.signum()).max(0.1);
            if shift {
                size = sign * (size.x / sign.x).max(size.y / sign.y)
            }
            next = Rect::from_points(if d.centered { a - size } else { a }, a + size);
        }
        if let Gesture::Handle(Handle::Side(k), _) = d.mode {
            let pts = corners(r);
            let at = pts[k].midpoint(pts[(k + 1) % 4]);
            let level = k % 2 == 0;
            // Only the way across the side counts.
            let only = |v: Vec2| {
                if level {
                    Vec2::new(0., v.y)
                } else {
                    Vec2::new(v.x, 0.)
                }
            };
            let grid_delta = only(snap(at + delta) - at);
            let moved = d
                .magnets
                .adjust(&[at], only(delta), grid_delta, false, bypass);
            d.magnets.guides.retain(|g| g.axis == usize::from(level));
            let out = only(at - r.center()).normalize();
            let whole = if level { r.height() } else { r.width() };
            let grown = only(moved).dot(out) * if d.centered { 2. } else { 1. };
            let size = (whole + grown).max(0.1);
            next = match (k, d.centered) {
                (0 | 2, true) => {
                    let c = r.center().y;
                    Rect::new(r.x0, c - size / 2., r.x1, c + size / 2.)
                }
                (_, true) => {
                    let c = r.center().x;
                    Rect::new(c - size / 2., r.y0, c + size / 2., r.y1)
                }
                (0, _) => Rect::new(r.x0, r.y1 - size, r.x1, r.y1),
                (1, _) => Rect::new(r.x0, r.y0, r.x0 + size, r.y1),
                (2, _) => Rect::new(r.x0, r.y0, r.x1, r.y0 + size),
                _ => Rect::new(r.x1 - size, r.y0, r.x1, r.y1),
            };
            if shift {
                // The other direction grows to both sides.
                let more = (size / whole - 1.) / 2.;
                next = if level {
                    next.inflate(r.width() * more, 0.)
                } else {
                    next.inflate(0., r.height() * more)
                }
            }
        }
        for id in self.state.selection.clone() {
            let source = if matches!(d.mode, Gesture::Create(..)) {
                self.doc()
            } else {
                &d.before.doc
            };
            let mut i = (*source.items[self.index.slots[&id]]).clone();
            let offset = self.index.offset(self.doc(), i.parent);
            let old = i.rect + offset;
            match d.mode {
                Gesture::BoxSelect(..)
                | Gesture::Tunni(..)
                | Gesture::Modal(_)
                | Gesture::Marquee(_)
                | Gesture::SerifMarquee(_)
                | Gesture::Build(_)
                | Gesture::Pivot(_)
                | Gesture::SerifSide(_)
                | Gesture::Serif(_)
                | Gesture::WidthSelect(_)
                | Gesture::Axis(_)
                | Gesture::Decor(_)
                | Gesture::Ramp(_)
                | Gesture::Anchor(_)
                | Gesture::WidthDrag(_) => unreachable!(),
                Gesture::Tangent(ref t, ref path) => {
                    self.rewind(id, &d.before.doc);
                    if let Some(new) = t.apply(path, delta, shift) {
                        let kinds = &mut self.edit(id).anchor_kinds;
                        match (t.mode, kinds.get(&t.anchor)) {
                            (TangentMode::Independent, _) => {
                                kinds.insert(t.anchor, AnchorKind::Corner);
                            }
                            (_, Some(AnchorKind::Auto))
                            | (TangentMode::Pull, Some(AnchorKind::Corner)) => {
                                kinds.insert(t.anchor, AnchorKind::Smooth);
                            }
                            _ => (),
                        }
                        let mut locks = i.g2_locks.clone();
                        // Alt is an explicit tangent override. An ordinary drag
                        // retains G2, while Alt only releases this one joint.
                        if t.mode != TangentMode::Linked {
                            locks.remove(&t.anchor);
                        }
                        if !locks.is_empty() && new.elements().len() != path.elements().len() {
                            locks = Track::new(path, &new).locks(&locks, &new);
                        }
                        // A neighboring G2 projection could rewrite the manual
                        // handle. Leave those locks visible as conflicts instead.
                        let applied = if t.mode == TangentMode::Linked {
                            self.replace_with_locks(id, &new, locks)
                        } else {
                            self.store_curve(id, &new, locks)
                        };
                        if applied {
                            continue;
                        }
                    }
                    *self.edit(id) = i;
                    self.index.update(&self.state.doc, id);
                    continue;
                }
                Gesture::Curve(target, ref path) => {
                    if delta != Vec2::ZERO {
                        self.rewind(id, &d.before.doc);
                        let new = match target {
                            CurveTarget::Anchor(_) => match &d.falloff {
                                Some(f) => f.apply(self.range, delta),
                                None => path_tools::move_points(path, &self.points, delta),
                            },
                            CurveTarget::Segment(k, _) if !self.points.is_empty() => {
                                // A span crossing its own mirror can only translate along the axis.
                                let mut shift = delta;
                                if self.twin_spans(k).contains(&(k, true))
                                    && let Some(Symmetry::Line { angle, .. }) =
                                        self.mirroring().and_then(|m| m.own)
                                {
                                    let axis = Vec2::from_angle(angle);
                                    shift = axis * axis.dot(delta);
                                }
                                serif::move_side(
                                    path,
                                    &i.serifs,
                                    &self.points,
                                    edge_anchors(path, k),
                                    shift,
                                )
                            }
                            CurveTarget::Segment(k, t) => bend_segment(path, k, t, delta),
                            CurveTarget::Control(..) => unreachable!("handled by Gesture::Tangent"),
                        };
                        self.replace_curve(id, &new);
                    } else {
                        *self.edit(id) = i;
                        self.index.update(&self.state.doc, id);
                    }
                    continue;
                }
                Gesture::Round(ref grip, ref chosen) => {
                    let moved = delta.dot(grip.axis);
                    let radius = self.drag_round(&mut i, grip, chosen.as_deref(), moved, shift);
                    if id == grip.id {
                        let single = match grip.corner {
                            RoundCorner::Path(k) if chosen.is_none() && !shift => k,
                            _ => usize::MAX,
                        };
                        d.fillet = Some((single, radius))
                    }
                }
                Gesture::Scrub(Field::Fillet(index), _) => {
                    d.fillet = self.round_linked(&mut i, index, delta.x);
                }
                Gesture::Scrub(f, v) => {
                    if delta.x != 0. {
                        i.change(f, v + delta.x)
                    }
                }
                Gesture::Move => i.rect = i.rect + delta,
                Gesture::Create(_) => {
                    let mut v = d.magnets.adjust(
                        &[d.start],
                        delta,
                        snap(p) - d.start,
                        false,
                        bypass || shift || matches!(i.kind, Kind::Radial(_)),
                    );
                    if shift || matches!(i.kind, Kind::Radial(_)) {
                        let s = v.x.abs().max(v.y.abs());
                        v = Vec2::new(s * v.x.signum(), s * v.y.signum())
                    }
                    let from = if d.centered { d.start - v } else { d.start };
                    i.rect = Rect::from_points(from, d.start + v) - offset;
                }
                Gesture::Handle(h, zoom) => match h {
                    Handle::Corner(_) | Handle::Side(_) => {
                        let map = |v: Point| {
                            Point::new(
                                next.x0 + (v.x - r.x0) * next.width() / r.width(),
                                next.y0 + (v.y - r.y0) * next.height() / r.height(),
                            )
                        };
                        i.rect =
                            Rect::from_points(map(old.origin()), map(Point::new(old.x1, old.y1)))
                                - offset;
                    }
                    Handle::Inner => {
                        if let Kind::Radial(s) = &mut i.kind {
                            let axis = Radial { inner: 1., ..*s }.vertex(r, 1) - r.center();
                            let value = s.inner + delta.dot(axis) / axis.hypot2().max(1e-20);
                            i.change(Field::Inner, value);
                        }
                    }
                    Handle::Rotate => {
                        if let Kind::Radial(s) = &mut i.kind {
                            let angle = |q: Point| {
                                ((q.y - r.center().y) / r.height())
                                    .atan2((q.x - r.center().x) / r.width())
                            };
                            s.rotation =
                                (s.rotation + (angle(p) - angle(d.start)).to_degrees()) % 360.;
                            if shift {
                                s.rotation = (s.rotation / 15.).round() * 15.
                            }
                        }
                    }
                    Handle::Radius(k) => {
                        if let Kind::Rectangle { radius } = i.kind {
                            let corner = corners(r)[k as usize];
                            let sign = r.center() - corner;
                            let distance =
                                (sign.x.signum() * delta.x + sign.y.signum() * delta.y) * 0.5;
                            let base = rectangle_radii(r, radius, &i.corner_overrides)[k as usize];
                            if distance != 0. {
                                i.change(
                                    if shift {
                                        Field::Radius
                                    } else {
                                        Field::CornerRound(k)
                                    },
                                    base + distance,
                                );
                            }
                        }
                    }
                    Handle::Round(k) => {
                        if let Kind::Radial(s) = i.kind
                            && delta.x != 0.
                        {
                            let base = i.corner_overrides.get(&k).copied().unwrap_or(s.roundness);
                            i.change(Field::CornerRound(k), base + delta.x * zoom * 0.01);
                        }
                    }
                    Handle::Reach => unreachable!("changes the group"),
                    Handle::Pin(k) => {
                        if delta != Vec2::ZERO {
                            self.drag_pin(&mut i, &d.before.doc, k, delta, shift)
                        }
                    }
                    Handle::Power => {
                        if let Kind::Superellipse(n) = i.kind {
                            i.change(Field::Power, n + delta.x * 13. / r.width())
                        }
                    }
                },
            }
            if i.valid() {
                if i.kind.frame()
                    && !matches!(
                        d.mode,
                        Gesture::Move
                            | Gesture::Create(..)
                            | Gesture::Scrub(Field::X | Field::Y, _)
                    )
                {
                    for child in self.index.children(id).to_vec() {
                        let local = d.before.doc.items[self.index.slots[&child]].rect;
                        self.edit(child).rect = local + (old.origin() - i.rect.origin());
                    }
                }
                *self.edit(id) = i;
                self.index.update(&self.state.doc, id);
            }
        }
        if let Some(id) = self.curve_id() {
            let points = self.points.clone();
            let grip;
            let lead = match &d.mode {
                Gesture::Curve(CurveTarget::Segment(k, _), _) if points.is_empty() => {
                    Some(Lead::Segment(*k))
                }
                Gesture::Curve(..) => Some(Lead::Anchors(&points)),
                Gesture::Tangent(t, _) => {
                    grip = [t.handle()];
                    Some(Lead::Controls(&grip))
                }
                _ => None,
            };
            if lead.is_some()
                || matches!(
                    d.mode,
                    Gesture::Move | Gesture::Round(..) | Gesture::Scrub(Field::Fillet(_), _)
                )
            {
                self.link(id, &d.before.doc, lead)
            }
        }
        if (!self.effects().is_empty() || !self.doc().groups.is_empty())
            && self
                .selected()
                .iter()
                .any(|&id| self.derived(id) || self.children(id).iter().any(|&c| self.derived(c)))
        {
            self.index.refresh_effects(&self.state.doc);
        }
        self.drag = Some(d);
    }
    pub fn cancel(&mut self) {
        self.finish_typing();
        self.detail = None;
        self.turned = None;
        self.forget_ties();
        self.links.clear_shift();
        if let Some(d) = self.drag.take() {
            self.state = d.origin.unwrap_or(d.before);
            self.forget_settled();
            self.points = d.previous_points;
            self.grips = d.previous_grips;
            if let Gesture::SerifMarquee(m) = d.mode {
                (self.picks, self.tips) = (m.picks, m.tips)
            }
            self.rebuild()
        }
    }
    pub fn finish(&mut self) {
        self.finish_drag();
        self.links.clear_shift();
        if std::mem::take(&mut self.index.draft) {
            for id in self.index.drafts() {
                self.index.update(&self.state.doc, id)
            }
            self.index.refresh_effects(&self.state.doc)
        }
    }
    fn finish_drag(&mut self) {
        let Some(mut d) = self.drag.take() else {
            return;
        };
        if d.serif_face {
            self.clear_serif_edges();
        }
        let origin = d.origin.take();
        if let Some(origin) = &origin
            && !d.fresh
            && self.state.doc == d.before.doc
        {
            // The copies came back to the start, exactly on top of the originals.
            self.state = origin.clone();
            self.rebuild();
            return;
        }
        if matches!(d.mode, Gesture::Scrub(Field::Points, _)) {
            self.finish_points(&d.before)
        }
        if let Gesture::Marquee(m) = d.mode {
            if m.rect.is_none() && m.frame.is_some() {
                self.select(m.frame, m.extend)
            }
            return;
        }
        if let Gesture::SerifSide(side) = &d.mode {
            self.finish_side(side);
        }
        if let Gesture::SerifMarquee(m) = d.mode {
            if m.rect.is_none() {
                self.click_serifs(m)
            }
            return;
        }
        if let Gesture::Build(stroke) = d.mode {
            self.apply_stroke(stroke);
            return;
        }
        if let Gesture::WidthSelect(sel) = d.mode {
            self.finish_width_select(sel, d.before);
            return;
        }
        if matches!(d.mode, Gesture::Scrub(f, _) if !f.keeps_points())
            && self.state.doc != d.before.doc
        {
            self.clear_anchors()
        }
        if let Gesture::Round(..) = &d.mode
            && self.state.doc != d.before.doc
            && !d.fillet.is_some_and(|f| f.0 != usize::MAX)
        {
            // Several corners changed, and with them the numbers of the anchors.
            self.clear_anchors()
        } else if let Gesture::Round(
            RoundGrip {
                corner: RoundCorner::Path(index),
                ..
            },
            _,
        ) = &d.mode
            && !self.points.is_empty()
            && let Some((_, radius)) = d.fillet
            && let Some(id) = self.curve_id()
        {
            // An arc at the twin may have shifted this corner.
            let mut before = (*d.before.doc.items[self.index.slots[&id]]).clone();
            let twins = self.twin_corners(&before, *index);
            if !twins.is_empty()
                && let Some((_, k)) = before.round_twins(*index, &twins, radius)
            {
                self.points = vec![k]
            }
        }
        self.points.retain(|k| !d.toggle_on_click.contains(k));
        if let Some(anchors) = d.retract.take()
            && self.state.doc == d.before.doc
            && let Gesture::Tangent(_, path) = &d.mode
            && let Some(id) = self.curve_id()
        {
            let new = curve::retract_handles(path, &anchors);
            if new != *path {
                // A corner has no tangent that a lock could keep.
                let mut locks = self.item(id).g2_locks.clone();
                locks.retain(|k| !anchors.contains(k));
                for (k, kind) in &mut self.edit(id).anchor_kinds {
                    if anchors.contains(k) {
                        *kind = AnchorKind::Corner
                    }
                }
                self.replace_with_locks(id, &new, locks);
                self.link(id, &d.before.doc, Some(Lead::Anchors(&anchors)));
                if self.derived(id) {
                    self.index.refresh_effects(&self.state.doc)
                }
            }
            self.points = anchors
        }
        if let Gesture::Create(id) = d.mode {
            let r = self.eval(id).rect;
            if r.width() < 1.01 || r.height() < 1.01 {
                self.state = d.before;
                self.rebuild();
                return;
            }
        }
        if matches!(d.mode, Gesture::Move) && self.state.doc != d.before.doc {
            let mut changed_parent = false;
            let landing = self.landing();
            let tied = self.tied_copies(&landing);
            for (id, parent) in landing {
                if self.item(id).kind.frame() {
                    continue;
                }
                let r = self.eval(id).rect;
                let stays = match self.doc().copy_of(self.item(id)) {
                    Some(copy) => tied.contains(&copy),
                    None => self.in_combination(id),
                };
                if stays {
                    continue;
                }
                if self.item(id).parent == parent {
                    continue;
                }
                changed_parent = true;
                let rect = r - self.index.offset(self.doc(), parent);
                let item = self.edit(id);
                item.parent = parent;
                item.rect = rect;
            }
            if changed_parent {
                self.rebuild()
            }
        }
        self.commit(origin.unwrap_or(d.before));
    }
    fn expanded(&self) -> HashSet<Id> {
        let mut ids = HashSet::new();
        for &id in self.selected() {
            ids.insert(id);
            ids.extend(self.index.children(id));
        }
        ids
    }
    pub fn effects(&self) -> &[Combination] {
        &self.state.doc.combinations
    }
    pub fn selected_effect(&self, channel: Channel) -> Option<&Combination> {
        self.effects().iter().find(|fx| {
            fx.channel == channel && self.selected().iter().any(|id| fx.sources.contains(id))
        })
    }
    pub fn pathfinder(
        &mut self,
        channel: Channel,
        operation: Option<Operation>,
    ) -> Result<(), &'static str> {
        self.cancel();
        let mut sources: Vec<_> = self.selected().to_vec();
        if sources.is_empty() {
            return Err("先に図形を選択してください");
        }
        if operation.is_some() && sources.iter().any(|&id| self.is_mask(id)) {
            return Err("先に Release mask でマスクを外してください");
        }
        let home = |id: Id| self.doc().copy_of(self.item(id));
        let copy = home(sources[0]);
        if sources.iter().all(|&id| home(id) == copy) {
            self.unsealed(&sources)?
        }
        let existing = self.selected_effect(channel).cloned();
        let before = self.state.clone();
        if let Some(operation) = operation {
            if sources.len() == 1 {
                let fx = existing.ok_or("図形を2つ以上選択してください")?;
                sources = fx.sources;
            } else {
                sources.sort_by_key(|id| self.index.slots[id]);
            }
            let parent = self.item(sources[0]).parent;
            if sources
                .iter()
                .any(|&id| self.item(id).kind.frame() || self.item(id).parent != parent)
            {
                return Err("同じフレーム内の図形を選択してください");
            }
            if sources.iter().any(|&id| {
                self.item(id).color(channel).is_none()
                    || (channel == Channel::Stroke && self.item(id).width <= 0.)
            }) {
                return Err("先に、選択した図形すべてに塗りか線を設定してください");
            }
            if self.effects().iter().any(|fx| {
                fx.channel == channel
                    && fx.sources.iter().any(|id| sources.contains(id))
                    && (fx.sources.len() != sources.len()
                        || !fx.sources.iter().all(|id| sources.contains(id)))
            }) {
                return Err("先に、既存の演算を Release してください");
            }
            if let Some(fx) = self
                .state
                .doc
                .combinations
                .iter_mut()
                .find(|fx| fx.channel == channel && fx.sources.contains(&sources[0]))
            {
                fx.operation = operation;
            } else {
                self.state.doc.combinations.push(Combination {
                    channel,
                    operation,
                    sources,
                });
            }
        } else {
            self.state.doc.combinations.retain(|fx| {
                fx.channel != channel || !fx.sources.iter().any(|id| sources.contains(id))
            });
        }
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    pub fn copy(&mut self) {
        self.clipboard = self.copied()
    }
    pub fn paste(&mut self) {
        self.insert_copy(self.clipboard.clone(), Vec2::new(24., 24.), false)
    }
    pub fn insert(&mut self, items: Vec<Item>, delta: Vec2) {
        let copied = groups::Copied {
            items,
            ..Default::default()
        };
        self.insert_copy(copied, delta, false)
    }
    fn insert_copy(&mut self, copied: groups::Copied, delta: Vec2, stay: bool) {
        let before = self.state.clone();
        if self.place_copy(copied, delta, stay) {
            self.commit(before);
            self.rebuild()
        }
    }
    pub fn command(&mut self, cmd: Command) {
        if let Command::Set(f, v) = cmd
            && f.letters()
            && (self.typing.is_some() || self.selected().is_empty())
        {
            self.set_letter_number(f, v);
            return;
        }
        self.cancel();
        if let Command::Set(f @ (Field::HandleAngle | Field::HandleLength), v) = cmd {
            self.set_handles(f, v);
            return;
        }
        if let Command::Set(f @ (Field::Tension(_) | Field::Turn), v) = cmd {
            if v.is_finite() {
                self.refresh_symmetry();
                let before = self.state.clone();
                if let Field::Tension(side) = f {
                    self.change_tension(&before.doc, side, |_| v)
                } else {
                    self.change_turn(&before, |_| v)
                }
                self.commit(before);
                self.index.refresh_effects(&self.state.doc)
            }
            return;
        }
        if let Command::Set(Field::Fillet(k), v) = cmd
            && let Some(id) = self.curve_id()
        {
            // Images of the corner get the same radius.
            self.refresh_symmetry();
            let before = self.state.clone();
            let mut item = self.item(id).clone();
            if v.is_finite() && self.round_linked(&mut item, k, v).is_some() {
                *self.edit(id) = item;
                self.index.update(&self.state.doc, id);
                self.link(id, &before.doc, None)
            }
            self.clear_anchors();
            self.commit(before);
            self.index.refresh_effects(&self.state.doc);
            return;
        }
        if let Command::Set(Field::Relation(id), v) = cmd {
            let before = self.state.clone();
            self.change_relation(&before, id, |_| v);
            self.commit(before);
            self.rebuild();
            return;
        }
        if let Command::Set(f @ (Field::AxisAngle | Field::SymmetryCount), v) = cmd {
            let before = self.state.clone();
            self.change_axis(&before, f, |_| v);
            self.clear_anchors();
            self.commit(before);
            self.index.refresh_effects(&self.state.doc);
            return;
        }
        self.clear_anchors();
        if matches!(cmd, Command::Group | Command::Ungroup) {
            let _ = if matches!(cmd, Command::Group) {
                self.group()
            } else {
                self.ungroup()
            };
            return;
        }
        if let Command::Set(Field::Points, v) = cmd {
            if v.is_finite() {
                self.set_points(v)
            }
            return;
        }
        if let Command::Set(f @ (Field::Reach | Field::Soften | Field::Smooth), v) = cmd {
            if v.is_finite() {
                let before = self.state.clone();
                self.change_metaball(&before, f, |_| v);
                self.commit(before)
            }
            return;
        }
        if let Command::Set(Field::BlendWeight, v) = cmd {
            if v.is_finite() {
                let before = self.state.clone();
                self.change_morph(&before, |_| v);
                self.commit(before)
            }
            return;
        }
        if let Command::Set(Field::Serif(end, param), v) = cmd {
            if v.is_finite() {
                let before = self.state.clone();
                self.change_serifs(&before, end, param, |_| v);
                self.commit(before)
            }
            return;
        }
        if let Command::Set(f @ (Field::WidthLeft | Field::WidthRight | Field::WidthPos), v) = cmd {
            if v.is_finite() {
                let before = self.state.clone();
                self.change_width(&before, f, |_| v);
                self.commit(before)
            }
            return;
        }
        let Some(id) = self.primary() else { return };
        let before = self.state.clone();
        use Command::*;
        match cmd {
            Duplicate => {
                let r = self.eval(id).rect;
                let delta = if self.item(id).kind.frame() {
                    Vec2::new(r.width() + 48., 0.)
                } else {
                    Vec2::new(20., 20.)
                };
                self.insert_copy(self.copied(), delta, true);
                return;
            }
            Delete => {
                let ids = self.with_hidden_parts(self.expanded());
                self.state.doc.unlink(&ids);
                self.state.doc.items.retain(|i| !ids.contains(&i.id));
                self.state.selection.clear()
            }
            Raise | Lower => self.restack(matches!(cmd, Raise)),
            Clip => {
                if let Kind::Frame { clip } = &mut self.edit(id).kind {
                    *clip = !*clip
                }
            }
            FitContent => {
                let children = self.index.children(id).to_vec();
                if let Some(r) = children
                    .iter()
                    .map(|&k| self.eval(k).extent())
                    .reduce(|a, b| a.union(b))
                {
                    for k in children {
                        self.edit(k).rect = self.eval(k).rect - r.origin().to_vec2()
                    }
                    self.edit(id).rect = r;
                }
            }
            Rename(name) => {
                if name.trim().is_empty() {
                } else if let Some(copy) = self.selected_copy().filter(|c| !c.entered) {
                    self.rename_part(copy.part, name)
                } else if let Some(g) = self.selected_group() {
                    self.state.doc.groups.get_mut(&g).unwrap().name = name
                } else {
                    self.edit(id).name = name
                }
            }
            _ => {
                for k in self.state.selection.clone() {
                    let i = self.edit(k);
                    match cmd {
                        LineCap(cap) => i.appearance.cap = cap,
                        LineJoin(join) => i.appearance.join = join,
                        LineAlign(align) => i.appearance.align = align,
                        Fill(v) => i.fill = v,
                        Stroke(v) => i.stroke = v,
                        Set(f, v) if v.is_finite() => i.change(f, v),
                        Preset(s) if matches!(i.kind, Kind::Radial(_)) => {
                            i.corner_overrides.clear();
                            i.kind = Kind::Radial(s);
                        }
                        Preset(s) if matches!(i.made_from().0, Kind::Radial(_)) => {
                            i.remake(|i| {
                                i.corner_overrides.clear();
                                i.kind = Kind::Radial(s)
                            });
                        }
                        ResetCorners if i.recipe.is_some() => {
                            i.remake(|i| i.corner_overrides.clear());
                        }
                        ResetCorners => i.corner_overrides.clear(),
                        _ => (),
                    }
                }
            }
        }
        self.commit(before);
        self.rebuild()
    }
}

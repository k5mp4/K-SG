//! Selected Bézier handles, and moving, stretching or rotating them without a
//! held button.
use super::slide::Slide;
use super::*;
use crate::slant::Slant;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Transform {
    /// Move handles or anchors freely or along one axis.
    Grab,
    /// Change the length of handles and keep their direction.
    Stretch,
    /// Turn handles around their anchors, or several anchors around their middle.
    Rotate,
}
pub(super) struct Modal {
    pub pointer: Point,
    kind: Transform,
    /// 0 allows only horizontal movement, 1 only vertical.
    axis: Option<usize>,
    path: BezPath,
    pivot: Point,
    targets: Vec<CurveTarget>,
    /// Pointer distances shorter than this do not make stretching faster.
    reach: f64,
    /// Where turning is measured from. Close to the pivot there is no usable
    /// direction, so this waits until the pointer has left it.
    from: Option<Point>,
    /// Turn in steps of 15 degrees.
    snap: bool,
    /// The end of a stroke, whose corners can slide along its sides.
    slant: Option<Slant>,
    /// The outline beside moving anchors, which they can slide along.
    rails: Option<Slide>,
    pub sliding: bool,
    /// The direction of the side that turns, and other ends of the same shape
    /// to become parallel to.
    chord: Vec2,
    others: Vec<BezPath>,
    bypass: bool,
    /// What the Serif tool changes, instead of the edited path.
    pub(super) serif: Option<serif::Work>,
}
/// What the running transform shows on the canvas.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Transforming {
    pub kind: Transform,
    pub axis: Option<usize>,
    pub pivot: Point,
    pub delta: Vec2,
    pub factor: f64,
    /// Radians, clockwise on the screen.
    pub angle: f64,
    /// Whether the corners slide along the sides of a stroke while its end
    /// turns, or moving anchors along the outline. None if that is not possible.
    pub sliding: Option<bool>,
}
/// Handles of one path, as long as its structure stays the same.
pub(super) struct Kept(Id, usize, Vec<CurveTarget>);

/// From the start to the end of a line.
fn ends(line: &BezPath) -> Vec2 {
    let el = line.elements();
    let at = |k: usize| el[k].end_point().unwrap_or_default();
    at(el.len() - 1) - at(0)
}
/// Release the locks of these anchors where the curvature no longer matches.
pub(super) fn release_locks(
    locks: &mut BTreeSet<usize>,
    path: &BezPath,
    anchors: impl Iterator<Item = usize>,
) {
    let changed: BTreeSet<_> = anchors.collect();
    for j in junctions(path) {
        if j.continuity != Continuity::Smooth && changed.contains(&j.index) {
            locks.remove(&j.index);
        }
    }
}

impl Modal {
    pub fn new(kind: Transform, p: Point, z: f64, path: BezPath, origins: &[Point]) -> Self {
        let sum: Vec2 = origins.iter().map(|o| o.to_vec2()).sum();
        Self {
            pointer: p,
            kind,
            axis: None,
            path,
            pivot: (sum / origins.len() as f64).to_point(),
            targets: vec![],
            reach: 40. / z,
            from: None,
            snap: false,
            slant: None,
            rails: None,
            sliding: false,
            chord: Vec2::ZERO,
            others: vec![],
            bypass: false,
            serif: None,
        }
    }
    /// Offer to slide the corners of this end.
    pub fn slide(&mut self, slant: Option<Slant>, on: bool) {
        self.sliding = on && slant.is_some();
        self.slant = slant
    }
    pub fn moves_anchors(&self) -> bool {
        self.kind == Transform::Grab && self.targets.is_empty() && self.serif.is_none()
    }
    /// Let this side snap to the directions of others.
    pub fn attract(&mut self, chord: Vec2, others: Vec<BezPath>) {
        self.chord = chord;
        self.others = others
    }
    /// The turn that makes the side parallel to a nearby direction.
    fn parallel(&self, angle: f64) -> Option<(f64, &BezPath)> {
        use std::f64::consts::PI;
        const NEAR: f64 = 4.;
        if self.kind != Transform::Rotate || self.snap || self.bypass {
            return None;
        }
        let now = self.chord.atan2() + angle;
        self.others
            .iter()
            .map(|line| {
                let v = ends(line);
                let far = (v.atan2() - now + PI / 2.).rem_euclid(PI) - PI / 2.;
                (angle + far, line)
            })
            .filter(|(new, _)| (new - angle).abs() <= NEAR.to_radians())
            .min_by(|a, b| (a.0 - angle).abs().total_cmp(&(b.0 - angle).abs()))
    }
    pub fn follow(&mut self, p: Point, snap: bool, bypass: bool) {
        self.bypass = bypass;
        self.pointer = p;
        self.snap = snap;
        if self.from.is_none() && p.distance(self.pivot) >= self.reach / 5. {
            self.from = Some(p)
        }
    }
    pub(super) fn state(&self, start: Point) -> Transforming {
        let mut delta = self.pointer - start;
        match self.axis {
            Some(0) => delta.y = 0.,
            Some(_) => delta.x = 0.,
            None => (),
        }
        let (old, new) = (
            start.distance(self.pivot),
            self.pointer.distance(self.pivot),
        );
        // Never reach zero, because a direction would be lost.
        let factor = (1. + (new - old) / old.max(self.reach)).max(0.01);
        let mut angle = self.from.map_or(0., |from| {
            let (u, v) = (from - self.pivot, self.pointer - self.pivot);
            u.cross(v).atan2(u.dot(v))
        });
        if self.snap {
            let step = 15_f64.to_radians();
            angle = (angle / step).round() * step
        }
        if let Some((new, _)) = self.parallel(angle) {
            angle = new
        }
        let slant = self.slant.as_ref();
        if let Some(s) = slant.filter(|_| self.sliding) {
            angle = s.limit(angle)
        }
        Transforming {
            kind: self.kind,
            axis: self.axis,
            pivot: self.pivot,
            delta,
            factor,
            angle,
            sliding: (slant.is_some() || self.rails.is_some()).then_some(self.sliding),
        }
    }
}

impl Editor {
    /// Selected handles of the edited path. The first one is the base.
    pub fn selected_handles(&self) -> &[CurveTarget] {
        if self.curve_id().is_some() {
            &self.grips
        } else {
            &[]
        }
    }
    /// Select existing handles, and no anchors.
    pub fn select_handles(&mut self, targets: Vec<CurveTarget>) {
        self.cancel();
        self.clear_anchors();
        let Some(id) = self.curve_id() else { return };
        let path = &self.eval(id).path;
        let mut grips = targets;
        grips.retain(|&t| curve::handle_origin(path, t).is_some());
        self.grips = grips
    }
    /// Add a handle to the selection, or take it out.
    pub fn toggle_handle(&mut self, target: CurveTarget) {
        let mut grips = self.grips.clone();
        if grips.contains(&target) {
            grips.retain(|&t| t != target)
        } else {
            grips.push(target)
        }
        self.select_handles(grips)
    }
    /// Direction and length of the base handle, as in `handle_value`.
    pub fn handle_value(&self) -> Option<(f64, f64)> {
        let &base = self.selected_handles().first()?;
        curve::handle_value(&self.eval(self.curve_id()?).path, base)
    }
    /// Give all selected handles the same angle or length.
    pub(super) fn set_handles(&mut self, f: Field, value: f64) {
        if !value.is_finite() || self.selected_handles().is_empty() {
            return;
        }
        self.begin_scrub(f, value);
        if let Some(d) = self.drag.take() {
            self.change_handles(&d.before, f, |_| value);
            self.drag = Some(d)
        }
        self.finish()
    }
    /// Compute new angles or lengths from those at the start of the gesture.
    pub(super) fn change_handles(&mut self, before: &State, f: Field, new: impl Fn(f64) -> f64) {
        let Some(id) = self.curve_id() else { return };
        let original = before.doc.items[self.index.slots[&id]].clone();
        *self.edit(id) = (*original).clone();
        self.index.update(&self.state.doc, id);
        let path = self.eval(id).path.clone();
        let mut locks = original.g2_locks.clone();
        let anchors: Vec<_> = self
            .grips
            .iter()
            .filter_map(|&t| curve::handle_anchor(&path, t))
            .collect();
        // Ignore rounding noise, so that entering the shown value changes nothing.
        if f == Field::HandleAngle {
            let angle = |v: Vec2| {
                let old = v.atan2().to_degrees();
                let turn = (new(old) - old) % 360.;
                if turn.abs() < 1e-6 {
                    0.
                } else {
                    turn.to_radians()
                }
            };
            let result = curve::turn_handles(&path, &self.grips, angle);
            if result != path {
                let kinds = &mut self.edit(id).anchor_kinds;
                curves::loosen(kinds, &result, anchors.iter().copied());
                release_locks(&mut locks, &result, anchors.into_iter());
                self.replace_with_locks(id, &result, locks);
            }
        } else {
            // Never reach zero, because the direction would be lost.
            let factor = |old: f64| {
                let new = new(old).max(0.01);
                if (new - old).abs() < 1e-6 {
                    1.
                } else {
                    new / old
                }
            };
            let result = curve::stretch_handles(&path, &self.grips, factor, &locks);
            if result != path {
                let kinds = &mut self.edit(id).anchor_kinds;
                curves::loosen(kinds, &result, anchors.iter().copied());
                // Two selected sides of one anchor may get different factors.
                let both = anchors
                    .iter()
                    .filter(|k| anchors.iter().filter(|a| a == k).count() > 1);
                release_locks(&mut locks, &result, both.copied());
                self.store_curve(id, &result, locks);
            }
        }
        let grips = self.grips.clone();
        self.link(id, &before.doc, Some(Lead::Controls(&grips)));
        if self.derived(id) {
            self.index.refresh_effects(&self.state.doc)
        }
    }
    pub(super) fn keep_grips(&mut self) -> Option<Kept> {
        let id = self.curve_id().filter(|_| !self.grips.is_empty())?;
        let len = self.eval(id).path.elements().len();
        Some(Kept(id, len, std::mem::take(&mut self.grips)))
    }
    pub(super) fn restore_grips(&mut self, kept: Option<Kept>) {
        if let Some(Kept(id, len, grips)) = kept
            && self.curve_id() == Some(id)
            && self.eval(id).path.elements().len() == len
        {
            self.select_handles(grips)
        }
    }

    /// Start a transform of the selected handles or anchors at the pointer. It
    /// follows drag_to until finish or cancel.
    pub fn begin_transform(
        &mut self,
        kind: Transform,
        p: Point,
        z: f64,
    ) -> Result<(), &'static str> {
        self.cancel();
        let id = self.curve_id().ok_or("先にパスを1つ選択してください")?;
        let path = self.eval(id).path.clone();
        let mut targets = self.grips.clone();
        targets.retain(|&t| curve::handle_origin(&path, t).is_some());
        if targets.is_empty() && self.points.is_empty() {
            return Err("先にハンドルか点を選択してください");
        }
        if targets.is_empty() && kind == Transform::Stretch {
            targets = curve::handles_of(&path, &self.points);
            if targets.is_empty() {
                return Err(
                    "選択した点にハンドルがありません   ·   点を Alt＋ドラッグすると引き出せます",
                );
            }
        }
        if targets.is_empty()
            && kind == Transform::Rotate
            && self.points.len() == 1
            && curve::handles_of(&path, &self.points).is_empty()
        {
            return Err("この点にハンドルがありません   ·   回すには点を2つ以上選択してください");
        }
        let mut origins: Vec<_> = targets
            .iter()
            .filter_map(|&t| curve::handle_origin(&path, t))
            .collect();
        if origins.is_empty() {
            let el = path.elements();
            origins.extend(self.points.iter().filter_map(|&k| el[k].end_point()))
        }
        let slant = (kind == Transform::Rotate && targets.is_empty())
            .then(|| Slant::new(&path, &self.points))
            .flatten();
        let mut modal = Modal::new(kind, p, z, path, &origins);
        modal.targets = targets;
        let stroke = slant.as_ref().is_some_and(|s| s.stroke);
        if let Some(s) = slant.as_ref().filter(|_| self.smart) {
            // The other side of a linked shape would run away.
            let others = if self.mirroring().is_some() {
                vec![]
            } else {
                self.other_ends(id, &self.points)
            };
            modal.attract(s.chord(), others)
        }
        modal.slide(slant, stroke);
        if modal.moves_anchors() {
            modal.rails = Slide::new(&modal.path, &self.points)
        }
        modal.follow(p, false, false);
        self.other_end = None;
        self.begin(p, Gesture::Modal(modal), self.state.clone());
        Ok(())
    }
    pub fn transforming(&self) -> Option<Transforming> {
        let d = self.drag.as_ref()?;
        match &d.mode {
            Gesture::Modal(m) => Some(m.state(d.start)),
            _ => None,
        }
    }
    /// The side that the turning one is parallel to right now.
    pub fn parallel_to(&self) -> Option<&BezPath> {
        let d = self.drag.as_ref()?;
        let Gesture::Modal(m) = &d.mode else {
            return None;
        };
        // The turn may have stopped before it got there.
        let (angle, line) = m.parallel(m.state(d.start).angle)?;
        ((angle - m.state(d.start).angle).abs() < 1e-9).then_some(line)
    }
    /// Keep the movement on one axis. The same axis again releases it.
    pub fn toggle_axis(&mut self, axis: usize) {
        let Some(mut d) = self.drag.take() else {
            return;
        };
        if let Gesture::Modal(m) = &mut d.mode
            && m.kind == Transform::Grab
        {
            m.sliding = false;
            m.axis = (m.axis != Some(axis)).then_some(axis);
            self.drag_modal(&mut d)
        }
        self.drag = Some(d);
        self.follow_copies(vec![])
    }
    /// While the end of a stroke turns, change between sliding its corners
    /// along the sides and turning them around their middle. While anchors move,
    /// change between sliding them along the outline and moving them freely.
    pub fn toggle_sliding(&mut self) -> Result<(), &'static str> {
        let Some(mut d) = self.drag.take() else {
            return Ok(());
        };
        let mut result = Ok(());
        if let Gesture::Modal(m) = &mut d.mode {
            if m.slant.is_some() || m.rails.is_some() {
                m.sliding = !m.sliding;
                m.axis = None;
                self.drag_modal(&mut d)
            } else if m.moves_anchors() {
                result = Err("隣の点もすべて選択されているため、辺に沿って動かせません")
            } else if m.kind == Transform::Grab {
                result = Err("辺に沿って動かせるのは、A で選択した点だけです")
            }
        }
        self.drag = Some(d);
        self.follow_copies(vec![]);
        result
    }
    /// The parts of the outline that anchors slide along right now, and how much
    /// of its part the first anchor has gone.
    pub fn slide_along(&self) -> Option<(BezPath, f64)> {
        let d = self.drag.as_ref()?;
        let Gesture::Modal(m) = &d.mode else {
            return None;
        };
        let rails = m.rails.as_ref().filter(|_| m.sliding)?;
        Some(rails.along(m.pointer - d.start))
    }
    pub(super) fn drag_modal(&mut self, d: &mut Drag) {
        let Gesture::Modal(m) = &d.mode else { return };
        if let Some(work) = &m.serif {
            return self.transform_serifs(work, m.state(d.start), &d.before);
        }
        let Some(id) = self.curve_id() else { return };
        let original = d.before.doc.items[self.index.slots[&id]].clone();
        let state = m.state(d.start);
        self.rewind(id, &d.before.doc);
        let handled = |t: &CurveTarget| curve::handle_anchor(&m.path, *t);
        let mut locks = original.g2_locks.clone();
        let stored = match m.kind {
            Transform::Grab if state.delta != Vec2::ZERO && m.sliding => {
                let new = m.rails.as_ref().map(|r| r.apply(state.delta));
                new.is_some_and(|new| new != m.path && self.replace_with_locks(id, &new, locks))
            }
            Transform::Grab if state.delta != Vec2::ZERO => {
                self.grab(id, &m.path, state.delta, locks, d.falloff.as_ref())
            }
            Transform::Stretch if state.factor != 1. => {
                let new = curve::stretch_handles(&m.path, &m.targets, |_| state.factor, &locks);
                let kinds = &mut self.edit(id).anchor_kinds;
                curves::loosen(kinds, &new, m.targets.iter().filter_map(handled));
                self.store_curve(id, &new, locks)
            }
            Transform::Rotate if state.angle != 0. => {
                let new = if let Some(s) = m.slant.as_ref().filter(|_| m.sliding) {
                    s.apply(&m.path, state.angle)
                } else if m.targets.is_empty() {
                    curve::turn_anchors(&m.path, &self.points, m.pivot, state.angle)
                } else {
                    curve::turn_handles(&m.path, &m.targets, |_| state.angle)
                };
                // The lock would turn the handles straight back, so release it
                // where turning alone does not keep the curvature.
                let anchors = m.targets.iter().filter_map(handled);
                let kinds = &mut self.edit(id).anchor_kinds;
                curves::loosen(kinds, &new, anchors.clone());
                release_locks(&mut locks, &new, anchors.chain(self.points.iter().copied()));
                self.replace_with_locks(id, &new, locks)
            }
            _ => false,
        };
        if !stored {
            *self.edit(id) = (*original).clone();
            self.index.update(&self.state.doc, id);
        }
        let points = self.points.clone();
        let lead = if m.targets.is_empty() {
            Lead::Anchors(&points)
        } else {
            Lead::Controls(&m.targets)
        };
        self.link(id, &d.before.doc, Some(lead));
        if self.derived(id) {
            self.index.refresh_effects(&self.state.doc)
        }
    }
    /// Move the selected handles, or else the selected anchors.
    pub(super) fn grab(
        &mut self,
        id: Id,
        path: &BezPath,
        delta: Vec2,
        mut locks: BTreeSet<usize>,
        falloff: Option<&falloff::Falloff>,
    ) -> bool {
        let new = if let Some(f) = falloff {
            f.apply(self.range, delta)
        } else if self.grips.is_empty() {
            path_tools::move_points(path, &self.points, delta)
        } else {
            let new = curve::move_handles(path, &self.grips, delta, &mut locks);
            let handled = self.grips.iter();
            let anchors: Vec<_> = handled
                .filter_map(|&t| curve::handle_anchor(path, t))
                .collect();
            let kinds = &mut self.edit(id).anchor_kinds;
            curves::loosen(kinds, &new, anchors.into_iter());
            new
        };
        self.replace_with_locks(id, &new, locks)
    }
}

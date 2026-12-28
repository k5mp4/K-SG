//! Make shapes symmetric, and move the axis of a shape that stays so.
use super::*;
use crate::symmetry::{Net, cut, images, moved, settle};

const SHAPE_FIRST: &str = "先に図形を1つ選択してください";
/// The ends of an axis stand out from the shape by this many pixels.
const OUT: f64 = 22.;

impl Editor {
    /// The symmetry that a shape keeps, in the coordinates of the document.
    pub(super) fn axis_of(&self, id: Id) -> Option<Axis> {
        let axis = self.item(id).symmetry?;
        Some(axis.placed(self.eval(id).rect))
    }
    pub fn symmetry_axis(&self) -> Option<Axis> {
        self.axis_of(self.curve_id()?)
    }
    /// What `make_symmetric` would do with the pointer there: the part of the
    /// shape under it stays. The axis goes through the middle of the box.
    pub fn plan_symmetry(
        &self,
        kind: SymmetryKind,
        count: u32,
        pointer: Point,
    ) -> Result<(Axis, BezPath), &'static str> {
        let id = self.curve_id().ok_or(SHAPE_FIRST)?;
        let e = self.eval(id);
        let at = e.rect.center();
        let v = pointer - at;
        let toward = if kind == SymmetryKind::Radial {
            // Small movements of the hand do not change the result.
            (v.atan2().to_degrees() / 5.).round() * 5.
        } else if self.flips_vertically(pointer) {
            90_f64.copysign(v.y)
        } else if v.x < 0. {
            180.
        } else {
            0.
        };
        let axis = Axis {
            kind,
            at,
            toward: toward.to_radians(),
            count: count.clamp(*Axis::COUNT.start(), *Axis::COUNT.end()),
        };
        let mut kept = cut(&e.path, &axis).ok_or("この形は対称にできません")?;
        kept.merge(e.rect.width().hypot(e.rect.height()) * 0.02);
        let path = kept.repeat(&axis, &axis)?;
        let net = Net::new(&path).filter(|net| images(net, axis.symmetry()).is_some());
        net.ok_or("この形は対称にできません")?;
        Ok((axis, path))
    }
    pub fn make_symmetric(
        &mut self,
        kind: SymmetryKind,
        count: u32,
        pointer: Point,
    ) -> Result<(), &'static str> {
        self.cancel();
        let (axis, path) = self.plan_symmetry(kind, count, pointer)?;
        let id = self.curve_id().ok_or(SHAPE_FIRST)?;
        let before = self.state.clone();
        if !self.store_symmetric(id, &path, axis) {
            self.state = before;
            self.rebuild();
            return Err("この形は対称にできません");
        }
        self.clear_anchors();
        self.commit(before);
        self.index.refresh_effects(&self.state.doc);
        Ok(())
    }
    /// The outline stays, and no longer follows by itself.
    pub fn release_symmetry(&mut self) {
        self.cancel();
        let Some(id) = self.curve_id() else { return };
        let before = self.state.clone();
        self.edit(id).symmetry = None;
        self.commit(before)
    }
    /// Take over an outline that was made symmetric.
    fn store_symmetric(&mut self, id: Id, path: &BezPath, axis: Axis) -> bool {
        let track = Track::new(&self.eval(id).path, path);
        let mut locks = track.locks(&self.item(id).g2_locks, path);
        let mut kinds = track.kinds(&self.item(id).anchor_kinds, path);
        let net = Net::new(path);
        let Some((net, maps)) = net.and_then(|n| {
            let maps = images(&n, axis.symmetry())?;
            Some((n, maps))
        }) else {
            return false;
        };
        // What belongs to an anchor goes to its images as well.
        let twins = |k: usize| {
            let slot = net.anchor(k);
            let all = maps.iter().filter_map(move |(_, m)| Some(m.image(slot?)));
            all.filter_map(|s| net.anchor_element(s))
        };
        for k in locks.clone() {
            locks.extend(twins(k))
        }
        for (k, kind) in kinds.clone() {
            for twin in twins(k) {
                kinds.entry(twin).or_insert(kind);
            }
        }
        let lockable = junctions(path).into_iter().filter(|j| j.lockable);
        let lockable: HashSet<usize> = lockable.map(|j| j.index).collect();
        locks.retain(|k| lockable.contains(k));
        self.edit(id).anchor_kinds.clear();
        if !self.store_curve(id, path, locks) {
            return false;
        }
        let r = self.eval(id).rect;
        let item = self.edit(id);
        item.anchor_kinds = kinds;
        item.symmetry = Some(axis.stored(r));
        true
    }
    /// Both ends of a mirror axis, or the center of another symmetry.
    pub fn axis_grips(&self, z: f64) -> Vec<Point> {
        let Some(axis) = self.symmetry_axis() else {
            return vec![];
        };
        if axis.kind != SymmetryKind::Mirror {
            return vec![];
        }
        let r = self.eval(self.curve_id().unwrap()).rect;
        let n = axis.normal();
        let along = Vec2::new(-n.y, n.x);
        let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)];
        let place = corners.map(|c| along.dot(Point::from(c) - axis.at));
        let low = place.into_iter().fold(0., f64::min) - OUT / z;
        let high = place.into_iter().fold(0., f64::max) + OUT / z;
        vec![axis.at + along * low, axis.at + along * high]
    }
    pub fn axis_grip_at(&self, p: Point, z: f64) -> bool {
        self.axis_grips(z).iter().any(|g| g.distance(p) * z <= 9.)
    }
    /// Pull the axis. The part that was kept stays, and the other one follows.
    pub fn press_axis(&mut self, p: Point, z: f64) -> bool {
        if self.dragging() || !self.axis_grip_at(p, z) {
            return false;
        }
        let Some(axis) = self.symmetry_axis() else {
            return false;
        };
        self.begin(p, Gesture::Axis(axis), self.state.clone());
        true
    }
    pub fn dragging_axis(&self) -> bool {
        matches!(
            self.drag.as_ref().map(|d| &d.mode),
            Some(Gesture::Axis(_) | Gesture::Scrub(Field::AxisAngle | Field::SymmetryCount, _))
        )
    }
    pub(super) fn drag_axis(&mut self, before: &State, from: Axis, delta: Vec2) {
        let n = from.normal();
        let to = Axis {
            at: from.at + n * n.dot(delta),
            ..from
        };
        self.remake(before, from, to)
    }
    /// Change a number of the symmetry.
    pub(super) fn change_axis(&mut self, before: &State, f: Field, new: impl Fn(f64) -> f64) {
        let Some(id) = self.curve_id() else { return };
        self.restore(id, before);
        let Some(from) = self.symmetry_axis() else {
            return;
        };
        let mut to = from;
        match (f, from.kind) {
            (Field::AxisAngle, SymmetryKind::Mirror) => {
                let value = new(from.angle());
                if !value.is_finite() {
                    return;
                }
                let turn = (value - from.angle()).rem_euclid(180.);
                let turn = if turn > 90. { turn - 180. } else { turn };
                to.toward += turn.to_radians()
            }
            (Field::SymmetryCount, SymmetryKind::Radial) => {
                let value = new(f64::from(from.count));
                if !value.is_finite() {
                    return;
                }
                let (low, high) = Axis::COUNT.into_inner();
                to.count = value.round().clamp(f64::from(low), f64::from(high)) as u32
            }
            _ => return,
        }
        self.remake(before, from, to)
    }
    fn restore(&mut self, id: Id, before: &State) {
        let slot = self.index.slots[&id];
        self.state.doc.items[slot] = before.doc.items[slot].clone();
        self.index.update(&self.state.doc, id)
    }
    /// Make the outline anew from the kept part, for another axis.
    fn remake(&mut self, before: &State, mut from: Axis, mut to: Axis) {
        let Some(id) = self.curve_id() else { return };
        self.restore(id, before);
        if from != to {
            let path = self.eval(id).path.clone();
            if from.kind == SymmetryKind::Radial {
                // Cut at an anchor, so that no new ones are needed.
                let half = std::f64::consts::PI / f64::from(from.count);
                let side = from.toward - half;
                let ends = path.iter().filter_map(|e| e.end_point());
                let turns = ends.filter(|p| p.distance(from.at) > 1e-6).map(|p| {
                    let angle = (p - from.at).atan2() - side;
                    (angle + half).rem_euclid(2. * half) - half
                });
                let turn = turns.min_by(|a, b| a.abs().total_cmp(&b.abs()));
                from.toward += turn.unwrap_or(0.);
                to.toward = from.toward
            }
            if let Some(kept) = cut(&path, &from) {
                let n = from.normal();
                let by = n.dot(to.at - from.at);
                let room = kept.room(&from) * 0.95;
                if by > room {
                    to.at = from.at + n * room.max(0.)
                }
                if let Ok(path) = kept.repeat(&from, &to)
                    && !self.store_symmetric(id, &path, to)
                {
                    self.restore(id, before)
                }
            }
        }
        if self.derived(id) {
            self.index.refresh_effects(&self.state.doc)
        }
    }
    /// Before a commit, make sure that shapes really have the symmetry they
    /// keep. Returns whether something changed.
    pub(super) fn settle_symmetry(&mut self, before: &Document) -> bool {
        if self.doc().items.iter().all(|i| i.symmetry.is_none()) {
            return false;
        }
        let old: HashMap<Id, &Arc<Item>> = before.items.iter().map(|i| (i.id, i)).collect();
        let edited = |i: &&Arc<Item>| {
            i.symmetry.is_some() && old.get(&i.id).is_none_or(|o| !Arc::ptr_eq(o, i))
        };
        let holds = |i: &Item| {
            let net = Net::new(&i.kind.path(i.rect));
            let axis = i.symmetry.map(|a| a.placed(i.rect).symmetry());
            net.zip(axis).is_some_and(|(n, s)| images(&n, s).is_some())
        };
        let items = self.doc().items.iter().filter(edited);
        let broken: Vec<Id> = items.filter(|i| !holds(i)).map(|i| i.id).collect();
        if broken.is_empty() {
            return false;
        }
        self.rebuild();
        for id in broken {
            let fixed = old.get(&id).and_then(|old| self.symmetric_again(id, old));
            let stored = fixed.is_some_and(|(path, axis)| self.store_symmetric(id, &path, axis));
            if !stored {
                self.edit(id).symmetry = None
            }
        }
        true
    }
    fn symmetric_again(&self, id: Id, before: &Item) -> Option<(BezPath, Axis)> {
        let now = self.item(id);
        if now.kind == before.kind {
            // Only its box changed, on purpose.
            return None;
        }
        let offset = self.index.offset(self.doc(), now.parent);
        let mut axis = before.symmetry?.placed(before.rect + offset);
        let old = Net::new(&before.kind.path(before.rect + offset))?;
        let path = self.eval(id).path.clone();
        if let Some(by) = moved(&old, &Net::new(&path)?) {
            axis.at += by;
            return Some((path, axis));
        }
        let maps = images(&old, axis.symmetry())?;
        Some((settle(&old, &path, &maps)?, axis))
    }
}

//! Rings that round the corners of any shape, on the canvas and by number.
use super::*;
use crate::deform::serif;

/// Corners closer together than this on the screen would hide each other.
const ROOM: f64 = 24.;
/// Paths with more anchors come from tracing. Their corners are shown one by one.
const MANY: usize = 1200;

impl Item {
    fn outline(&self) -> BezPath {
        self.kind
            .path_with_corners(self.rect, &self.corner_overrides)
    }
    /// Take over a path whose corners changed, with the locks that still fit.
    pub(super) fn store_rounded(&mut self, old: &BezPath, mut rounded: BezPath) -> Option<()> {
        let track = Track::new(old, &rounded);
        if !self.g2_locks.is_empty() {
            self.g2_locks = track.locks(&self.g2_locks, &rounded);
            smooth::constrain(&mut rounded, &self.g2_locks);
        }
        let (kind, rect) = normalize_path(&rounded)?;
        // An arc adds anchors that the numbers of a shape do not know.
        self.recipe = None;
        self.text = None;
        self.anchor_kinds = track.kinds(&self.anchor_kinds, &rounded);
        if old.elements().len() != rounded.elements().len() {
            self.serifs = serif::transfer(&self.serifs, old, &rounded, 1e-7)
        }
        self.rebase_skeleton(old, &rounded);
        self.kind = kind;
        self.corner_overrides.clear();
        let before = std::mem::replace(&mut self.rect, rect);
        self.carry(before, Affine::IDENTITY);
        if !self.widths.is_empty() && old.segments().count() != rounded.segments().count() {
            crate::deform::profile::rebind_all(&mut self.widths, old, before, &rounded, rect);
        }
        Some(())
    }
    /// Round several corners of a path alike, or all of them. Each one stops
    /// where its sides end.
    pub(super) fn round_corners(&mut self, only: Option<&[usize]>, radius: f64) {
        let old = self.outline();
        let mut path = old.clone();
        let mut tips = Vec::new();
        // Back to the sharp corners first, so that no neighbor takes up room.
        for k in (0..old.elements().len()).rev() {
            if only.is_some_and(|only| !only.contains(&k)) {
                continue;
            }
            if let Some((corner, sharp, previous)) = LineCorner::source(&path, k)
                && corner.visible()
                && !self.serif_corner(&old, corner.point())
            {
                tips.push(corner.point());
                if previous > 0. {
                    path = sharp.into_owned()
                }
            }
        }
        let size = self.rect.width().max(self.rect.height());
        let corners: Vec<_> = (0..path.elements().len())
            .filter_map(|k| {
                let corner = LineCorner::at(&path, k)?;
                let tip = |p: &Point| p.distance(corner.point()) < size * 1e-7;
                tips.iter()
                    .any(tip)
                    .then_some((k, corner.max_radius.min(radius)))
            })
            .collect();
        for &(k, radius) in corners.iter().rev().filter(|c| c.1 > 1e-8) {
            if let Some(mut corner) = LineCorner::at(&path, k) {
                corner.max_radius = radius;
                path = corner.apply(&path, radius)
            }
        }
        if path != old {
            self.store_rounded(&old, path);
        }
    }
    /// The largest radius of its corners. None if it has no corners.
    pub fn corner_radius(&self) -> Option<f64> {
        let Kind::Path(path) = &self.kind else {
            return None;
        };
        if path.elements().len() > MANY {
            return None;
        }
        let path = self.outline();
        path_grips(&path)
            .map(|g| g.radius)
            .reduce(|a: f64, b| a.max(b))
    }
}
fn path_grips(path: &BezPath) -> impl Iterator<Item = RoundGrip> {
    (0..path.elements().len())
        .filter_map(|k| RoundGrip::find(path, k))
        .filter(RoundGrip::visible)
}

impl Editor {
    /// Rings for all corners of the selection with enough room on the screen.
    /// During a drag only the ring that moves. Rectangles have handles of
    /// their own while they are selected alone and as a whole.
    pub fn round_grips(&self, zoom: f64, direct: bool) -> Vec<RoundGrip> {
        if self.dragging() || self.other_end.is_some() || self.radial_corner().is_some() {
            return self
                .round_grip()
                .filter(|_| self.rounding())
                .into_iter()
                .collect();
        }
        if !direct && self.pinned().is_some() {
            return vec![];
        }
        let alone = self.selected().len() == 1;
        let mut grips = Vec::new();
        for &id in self.selected() {
            let i = self.item(id);
            if self.hidden(id) || direct && !alone {
                continue;
            }
            // Letters stay letters until their points are edited on purpose.
            if !direct && i.text.is_some() {
                continue;
            }
            // From the outside, a copy only changes its place and colors.
            if !direct && self.unsealed(&[id]).is_err() {
                continue;
            }
            let e = self.eval(id);
            // Corners that a mask cuts off are out of sight, unless the content
            // is being edited by itself.
            let mask = self
                .masked_by(id)
                .filter(|m| self.selected().contains(m))
                .map(|m| self.eval(m).outline());
            let mut add = |g: RoundGrip| {
                let shown = mask.is_none_or(|m| kurbo::Shape::contains(m, g.origin));
                if shown && g.side * zoom >= ROOM {
                    grips.push(RoundGrip { id, ..g })
                }
            };
            match i.kind {
                Kind::Rectangle { radius } if direct || !alone => {
                    let radii = rectangle_radii(e.rect, radius, &i.corner_overrides);
                    let at = corners(e.rect);
                    for k in 0..4 {
                        let sides = [at[(k + 3) % 4], at[k], at[(k + 1) % 4]];
                        if let Some(g) = RoundGrip::new(RoundCorner::Rectangle(k as u32), sides) {
                            add(RoundGrip {
                                radius: radii[k],
                                limit: g.side * 0.5,
                                gain: std::f64::consts::SQRT_2,
                                ..g
                            })
                        }
                    }
                }
                Kind::Radial(s) => {
                    let n = 2 * s.count;
                    for k in 0..n {
                        let sides = [(k + n - 1) % n, k, (k + 1) % n].map(|k| s.vertex(e.rect, k));
                        if let Some(g) = RoundGrip::new(RoundCorner::Radial(k), sides) {
                            let radius = i.corner_overrides.get(&k).copied();
                            let radius = radius.unwrap_or(s.roundness);
                            add(RoundGrip {
                                radius,
                                limit: radius.max(1.),
                                gain: g.side * 0.3,
                                ..g
                            })
                        }
                    }
                }
                Kind::Path(_) if e.path.elements().len() <= MANY => {
                    let grips = e.grips.get_or_init(|| path_grips(&e.path).collect());
                    // An ending gives its corners another shape.
                    let offset = e.rect.origin() - i.rect.origin();
                    let source = (!i.serifs.is_empty()).then(|| i.outline());
                    let free = |g: &RoundGrip| {
                        let at = g.origin - offset;
                        source.as_ref().is_none_or(|p| !i.serif_corner(p, at))
                    };
                    grips.iter().copied().filter(free).for_each(add)
                }
                _ => (),
            }
        }
        // A chosen anchor always offers its corner.
        if direct
            && let Some(mut g) = self.round_grip()
            && !grips.iter().any(|k| k.corner == g.corner)
        {
            g.id = self.selected()[0];
            grips.push(g)
        }
        grips
    }
    /// The ring under the pointer. Points and handles in the way go first,
    /// unless the ring belongs to the chosen anchor.
    pub fn grip_at(&self, p: Point, zoom: f64, direct: bool) -> Option<RoundGrip> {
        let near = |g: &RoundGrip| g.position(zoom).distance(p) * zoom <= 8.;
        if self.dragging() {
            return None;
        }
        if direct && let Some(g) = self.round_grip().filter(near) {
            return Some(g);
        }
        let g = self
            .round_grips(zoom, direct)
            .into_iter()
            .filter(near)
            .min_by(|a, b| {
                let d = |g: &RoundGrip| g.position(zoom).distance_squared(p);
                d(a).total_cmp(&d(b))
            })?;
        let taken = if direct {
            matches!(
                self.curve_at(p, zoom),
                Some(CurveTarget::Anchor(_) | CurveTarget::Control(..))
            )
        } else {
            self.handle_at(p, zoom).is_some()
        };
        (!taken).then_some(g)
    }
    /// Begin rounding the corner under the pointer.
    pub fn press_grip(&mut self, p: Point, zoom: f64, direct: bool) -> bool {
        self.cancel();
        let Some(grip) = self.grip_at(p, zoom, direct) else {
            return false;
        };
        let chosen = match grip.corner {
            RoundCorner::Path(k) if direct && self.points.len() > 1 => {
                Some(self.points.clone()).filter(|points| points.contains(&k))
            }
            _ => None,
        };
        self.begin(p, Gesture::Round(grip, chosen), self.state.clone());
        if direct
            && self
                .drag
                .as_ref()
                .is_some_and(|d| matches!(d.mode, Gesture::Round(_, None)))
            && let RoundCorner::Path(k) = grip.corner
        {
            self.grips.clear();
            self.points = vec![k]
        }
        true
    }
    /// Apply a radius to one item of the selection. The flag takes all corners.
    pub(super) fn drag_round(
        &self,
        i: &mut Item,
        grip: &RoundGrip,
        chosen: Option<&[usize]>,
        moved: f64,
        all: bool,
    ) -> f64 {
        let least = grip.radius.min(0.);
        let limit = if all { f64::MAX } else { grip.limit };
        let radius = (grip.radius + moved / grip.gain).clamp(least, limit.max(least));
        let ratio = matches!(grip.corner, RoundCorner::Radial(_));
        if moved == 0. {
            return grip.radius;
        }
        if all {
            match &mut i.kind {
                Kind::Radial(s) if ratio => {
                    s.roundness = radius.min(Radial::ROUND);
                    i.corner_overrides.clear()
                }
                Kind::Rectangle { .. } | Kind::Path(_) if !ratio => i.change(Field::Radius, radius),
                _ => (),
            }
            return radius;
        }
        if i.id != grip.id {
            return radius;
        }
        match (grip.corner, chosen) {
            (RoundCorner::Path(_), Some(chosen)) => i.round_corners(Some(chosen), radius),
            (RoundCorner::Path(k), None) => {
                if let Some((_, radius)) = self.round_linked(i, k, radius) {
                    return radius;
                }
            }
            (RoundCorner::Rectangle(k) | RoundCorner::Radial(k), _) => {
                i.change(Field::CornerRound(k), radius)
            }
        }
        radius
    }
}

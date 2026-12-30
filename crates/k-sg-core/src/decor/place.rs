//! Where the copies of a brush go.
use super::*;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrushMode {
    /// Copies at equal distances.
    #[default]
    Repeat,
    /// A number of copies over the whole range.
    Distribute,
    /// Copies at places of their own.
    Attach,
    /// Copies one after the other that bend with the path.
    Bend,
    /// One copy over the whole range.
    Stretch,
    /// Like Stretch, but the parts at both ends keep their proportions.
    Between,
}
impl BrushMode {
    pub const ALL: [Self; 6] = [
        Self::Repeat,
        Self::Distribute,
        Self::Attach,
        Self::Bend,
        Self::Stretch,
        Self::Between,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Repeat => "Repeat",
            Self::Distribute => "Distribute",
            Self::Attach => "Attach",
            Self::Bend => "Bend",
            Self::Stretch => "Stretch",
            Self::Between => "Stretch between",
        }
    }
    /// One copy covers the range.
    pub fn whole(self) -> bool {
        matches!(self, Self::Stretch | Self::Between)
    }
    pub fn bends(self) -> bool {
        self.whole() || self == Self::Bend
    }
}
/// Seen in the direction of the path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrushSide {
    #[default]
    Left,
    Right,
    Both,
    Alternate,
}
impl BrushSide {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Both, Self::Alternate];
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Both => "Both",
            Self::Alternate => "Alternate",
        }
    }
    /// The sides of a copy, true for the right one.
    pub(crate) fn sides(self, k: u32) -> &'static [bool] {
        match self {
            Self::Left => &[false],
            Self::Right => &[true],
            Self::Both => &[false, true],
            Self::Alternate if k % 2 == 1 => &[true],
            Self::Alternate => &[false],
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpotStop {
    pub id: u32,
    #[serde(default)]
    pub contour: u32,
    /// Part of the length of the contour.
    pub t: f64,
}
/// What one copy does differently.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edit {
    /// Along the path and away from it, in units of the size.
    pub shift: Vec2,
    pub scale: Vec2,
    pub turn: f64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    /// Artwork of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) shape: Option<Arc<Part>>,
}
impl Default for Edit {
    fn default() -> Self {
        Self {
            shift: Vec2::ZERO,
            scale: Vec2::new(1., 1.),
            turn: 0.,
            hidden: false,
            color: None,
            shape: None,
        }
    }
}
impl Edit {
    pub fn own_shape(&self) -> bool {
        self.shape.is_some()
    }
    fn valid(&self) -> bool {
        let scale = |v: f64| (0.01..=100.).contains(&v.abs());
        self.shift.is_finite()
            && self.shift.hypot() <= 1e4
            && scale(self.scale.x)
            && scale(self.scale.y)
            && self.turn.is_finite()
            && self.color.is_none_or(|c| c <= 0xffffff)
            && self
                .shape
                .as_ref()
                .is_none_or(|p| p.valid(u64::MAX) && p.items.iter().all(|i| i.decor.is_none()))
    }
}

/// One copy before it is drawn.
pub(crate) struct Slot {
    pub number: u32,
    pub rail: usize,
    pub s: f64,
    pub right: bool,
    /// The distance to the next copy, compared with the setting.
    pub stretch: f64,
}
impl CurveBrush {
    pub(crate) const MANY: usize = 2000;
    /// Contours, copies and sides share one number.
    const CONTOUR: u32 = 20;

    pub(crate) fn number(contour: usize, k: u32, right: bool) -> u32 {
        ((contour as u32) << Self::CONTOUR) | (k * 2 + u32::from(right))
    }
    pub(crate) fn valid(&self) -> bool {
        let sizes = [self.scale.x, self.scale.y];
        let mut ids = std::collections::BTreeSet::new();
        self.brush != 0
            && self.range[0] <= self.range[1]
            && sizes.iter().all(|v| v.is_finite())
            && self.ramps.values().all(Ramp::valid)
            && self.edits.len() <= Self::MANY
            && self.edits.values().all(Edit::valid)
            && self.stops.len() <= 500
            && self.stops.iter().all(|s| {
                (0.0..=1.).contains(&s.t)
                    && s.id < 1 << (Self::CONTOUR - 1)
                    && s.contour < 1 << 10
                    && ids.insert(s.id)
            })
    }
    fn ramp(&self, kind: RampKind, u: f64) -> f64 {
        self.ramps.get(&kind).map_or(1., |r| r.at(u))
    }
    /// From -1 to 1, always the same for one copy.
    fn chance(&self, number: u32, channel: usize) -> f64 {
        let amount = self.random[channel];
        if amount == 0. {
            return 0.;
        }
        let mut x = u64::from(self.seed) << 40 ^ u64::from(number) << 4 ^ channel as u64;
        for _ in 0..2 {
            x = (x ^ x >> 30).wrapping_add(0x9e37_79b9_7f4a_7c15);
            x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
            x ^= x >> 31
        }
        (x as f64 / u64::MAX as f64 * 2. - 1.) * amount
    }
    /// The part of a curve that is decorated.
    pub(crate) fn span(&self, rail: &Rail) -> [f64; 2] {
        self.range.map(|v| v * rail.length())
    }
    pub(crate) fn slots(&self, rails: &[Rail]) -> Vec<Slot> {
        let mut out = Vec::new();
        for (k, rail) in rails.iter().enumerate().take(1 << 10) {
            let mut add = |j: u32, s: f64, stretch: f64, sides: &[bool]| {
                for &right in sides {
                    let number = Self::number(k, j, right);
                    let step = self.spacing * self.chance(number & !1, 1) * 0.5;
                    let s = if self.mode.bends() { s } else { s + step };
                    if out.len() < Self::MANY {
                        out.push(Slot {
                            number,
                            rail: k,
                            s,
                            right,
                            stretch,
                        })
                    }
                }
            };
            match self.mode {
                BrushMode::Attach => {
                    for s in self.stops.iter().filter(|s| s.contour as usize == k) {
                        // The first of alternating copies stays on its side.
                        let sides = match self.side {
                            BrushSide::Alternate => self.side.sides(s.id),
                            side => side.sides(0),
                        };
                        add(s.id, s.t * rail.length(), 1., sides)
                    }
                }
                BrushMode::Stretch | BrushMode::Between => {
                    let [a, b] = self.span(rail);
                    if b - a > rail.length() * 1e-6 {
                        add(0, (a + b) * 0.5, 1., self.side.sides(0))
                    }
                }
                _ => {
                    for (j, s, stretch) in self.steps(rail) {
                        add(j, s, stretch, self.side.sides(j))
                    }
                }
            }
        }
        out
    }
    /// Copies by number, with their arc length.
    fn steps(&self, rail: &Rail) -> Vec<(u32, f64, f64)> {
        let [from, to] = self.span(rail);
        let size = to - from;
        if size < rail.length() * 1e-9 {
            return vec![(0, from, 1.)];
        }
        let ring = rail.closed() && self.range == FULL;
        let ramp = self.ramps.get(&RampKind::Spacing);
        // Copies up to a place, if the spacing followed the ramp exactly.
        const CELLS: usize = 256;
        let table: Option<Vec<f64>> = ramp.map(|r| {
            let density = |k: usize| 1. / r.at(k as f64 / CELLS as f64).max(0.05);
            let mut sum = 0.;
            let steps = (0..CELLS).map(|k| {
                sum += (density(k) + density(k + 1)) * 0.5 / CELLS as f64;
                sum
            });
            std::iter::once(0.)
                .chain(steps.collect::<Vec<_>>())
                .collect()
        });
        let place = |part: f64| match &table {
            None => part,
            Some(t) => {
                let want = part * t[CELLS];
                let k = t.partition_point(|&v| v <= want).clamp(1, CELLS);
                (k as f64 - 1. + (want - t[k - 1]) / (t[k] - t[k - 1])) / CELLS as f64
            }
        };
        // Bent copies fill the range from edge to edge.
        let bend = self.mode == BrushMode::Bend;
        let whole = table.as_ref().map_or(1., |t| t[CELLS]) * size / self.spacing.max(1e-6);
        let whole = whole.min(Self::MANY as f64);
        let (count, gaps) = if self.mode == BrushMode::Distribute {
            let n = self.count.max(1);
            (n, f64::from(if ring { n } else { n - 1 }))
        } else if self.fit {
            let n = whole.round().max(1.);
            (n as u32 + u32::from(!ring && !bend), n)
        } else {
            let n = (whole + 1e-9).floor();
            (n as u32 + u32::from(!ring && !bend), whole.max(1e-9))
        };
        let stretch = whole / gaps.max(1.);
        if gaps == 0. {
            return vec![(0, from + size * 0.5, 1.)];
        }
        let lead = if bend { 0.5 } else { 0. };
        (0..count)
            .filter_map(|k| {
                let part = (f64::from(k) + lead + self.phase) / gaps;
                let part = if ring { part.rem_euclid(1.) } else { part };
                (part <= 1. + 1e-9).then(|| (k, from + size * place(part.min(1.)), stretch))
            })
            .collect()
    }
    /// Distance from the path.
    fn away(&self, number: u32, u: f64) -> f64 {
        let away = self.offset + self.chance(number, 3) * self.size;
        if self.mode.whole() {
            away
        } else {
            away + (self.ramp(RampKind::Offset, u) - 1.) * self.size
        }
    }
    /// The place of a copy as a part of the range.
    pub(crate) fn part(&self, rail: &Rail, s: f64) -> f64 {
        let [from, to] = if self.mode == BrushMode::Attach {
            [0., rail.length()]
        } else {
            self.span(rail)
        };
        ((s - from) / (to - from).max(1e-12)).clamp(0., 1.)
    }
    /// From the artwork to its place beside the path, with x along the path and
    /// y to the right of it.
    pub(crate) fn local(&self, slot: &Slot, u: f64, edit: Option<&Edit>) -> Affine {
        let n = slot.number;
        let size = self.size * self.ramp(RampKind::Size, u) * (1. + self.chance(n, 0)).max(0.02);
        let size = size.max(1e-6);
        let turn = self.rotation
            + (self.ramp(RampKind::Rotation, u) - 1.) * 180.
            + self.chance(n, 2) * 180.;
        let away = self.away(n, u);
        let wide = if self.mode.whole() {
            1.
        } else {
            self.ramp(RampKind::Width, u).max(1e-6)
        };
        let sign = |on: bool| if on { -1. } else { 1. };
        let own = edit.map_or(Affine::IDENTITY, |e| {
            Affine::translate(e.shift * self.size)
                * Affine::rotate(e.turn * PI / 180.)
                * Affine::scale_non_uniform(e.scale.x, e.scale.y)
        });
        Affine::translate((0., -away))
            * own
            * Affine::rotate(turn * PI / 180.)
            * Affine::scale_non_uniform(
                size * self.scale.x * sign(self.flip[0]),
                size * self.scale.y * wide * sign(self.flip[1]),
            )
            * Affine::translate(-self.anchor)
    }
    pub(crate) fn alpha(&self, u: f64) -> f64 {
        self.ramp(RampKind::Opacity, u).min(1.)
    }
    /// The frame at a place: x along the path, y to its right, or mirrored.
    pub(crate) fn frame(&self, rail: &Rail, slot: &Slot) -> Affine {
        let c = rail.sample(slot.s);
        let near = rail.length() * 1e-7;
        let corner = rail.corners().iter().any(|v| (slot.s - v).abs() < near);
        let (mut x, mut y) = (c.tangent, c.normal);
        if corner {
            let b = rail.beside(slot.s, true);
            let sum = x + b.tangent;
            if sum.hypot() > 0.1 {
                (x, y) = (sum.normalize(), (y + b.normal).normalize())
            }
        }
        let away = y;
        if !self.align {
            (x, y) = (Vec2::new(1., 0.), Vec2::new(0., 1.))
        }
        let flip = if slot.right { -1. } else { 1. };
        // Upright copies still move away from the path.
        let lift = if self.align {
            Vec2::ZERO
        } else {
            (y - away) * (self.away(slot.number, self.part(rail, slot.s)) * flip)
        };
        let p = c.position + lift;
        Affine::new([x.x, x.y, y.x * flip, y.y * flip, p.x, p.y])
    }
    /// Bend artwork along the path.
    pub(crate) fn warp(
        &self,
        rail: &Rail,
        slot: &Slot,
        local: Affine,
        bounds: Rect,
        path: &BezPath,
        tolerance: f64,
    ) -> BezPath {
        let flip = if slot.right { -1. } else { 1. };
        let total = rail.length();
        let [from, to] = self.span(rail);
        let area = local.transform_rect_bbox(bounds);
        let wide = area.width().max(1e-9);
        let caps = {
            let natural = self.caps.map(|v| v * wide);
            let room = (to - from) * 0.98;
            let sum = natural[0] + natural[1];
            natural.map(|v| v * (room / sum.max(1e-9)).min(1.))
        };
        let along = |x: f64| match self.mode {
            BrushMode::Stretch => from + (x - area.x0) / wide * (to - from),
            BrushMode::Between => {
                let part = (x - area.x0) / wide;
                let [a, b] = self.caps;
                if part < a {
                    from + part / a * caps[0]
                } else if part > 1. - b {
                    to - (1. - part) / b * caps[1]
                } else {
                    let inner = (part - a) / (1. - a - b).max(1e-9);
                    from + caps[0] + inner * (to - from - caps[0] - caps[1])
                }
            }
            _ => slot.s + x * slot.stretch,
        };
        let soft = (area.height() * 0.6).min(total * 0.1).max(total * 1e-4);
        let ring = rail.closed();
        let map = |p: Point| {
            let p = local * p;
            let mut s = along(p.x);
            let mut y = p.y;
            if self.mode.whole() {
                let u = ((s - from) / (to - from)).clamp(0., 1.);
                y = y * self.ramp(RampKind::Width, u)
                    - (self.ramp(RampKind::Offset, u) - 1.) * self.size;
                // The start of a ring is not its end.
                if ring && self.range == FULL {
                    s = s.clamp(1e-9 * total, (1. - 1e-9) * total)
                }
            }
            let c = rail.soft(s, soft);
            c.position + c.normal * ribbon::within(y * flip, c.curvature)
        };
        crate::deform::bend(path, map, tolerance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rail(d: &str) -> Vec<Rail> {
        Rail::all(&BezPath::from_svg(d).unwrap(), false)
    }
    fn at(b: &CurveBrush, rails: &[Rail]) -> Vec<f64> {
        b.slots(rails).iter().map(|s| s.s).collect()
    }
    fn gaps(v: &[f64]) -> Vec<f64> {
        v.windows(2).map(|w| w[1] - w[0]).collect()
    }
    #[test]
    fn spacing_does_not_depend_on_points_or_bends() {
        // Many points on the left half, none on the right.
        let mut d = String::from("M0 0");
        for k in 1..=40 {
            d += &format!("L{} 0", k)
        }
        d += "C60 -90 90 90 200 0";
        let rails = rail(&d);
        let mut b = CurveBrush {
            spacing: 13.,
            ..Default::default()
        };
        let all = at(&b, &rails);
        assert!((all[0], *all.last().unwrap()) == (0., rails[0].length()));
        let g = gaps(&all);
        assert!(
            g.iter()
                .all(|v| (v - g[0]).abs() < 1e-9 && (v - 13.).abs() < 1.)
        );
        b.fit = false;
        assert!(gaps(&at(&b, &rails)).iter().all(|v| (v - 13.).abs() < 1e-9));
        b.mode = BrushMode::Distribute;
        b.count = 5;
        assert_eq!(at(&b, &rails).len(), 5);
        b.count = 1;
        assert_eq!(at(&b, &rails), [rails[0].length() * 0.5]);
    }
    #[test]
    fn a_closed_path_has_no_double_at_its_seam() {
        let rails = rail("M0 0H100V50H0Z");
        let mut b = CurveBrush {
            spacing: 30.,
            ..Default::default()
        };
        let all = at(&b, &rails);
        assert_eq!(all.len(), 10);
        assert!((300. - all[9] - 30.).abs() < 1e-9);
        b.phase = 0.5;
        assert!((at(&b, &rails)[0] - 15.).abs() < 1e-9);
        b.phase = 0.;
        b.range = [0.1, 0.6];
        let part = at(&b, &rails);
        assert!((part[0] - 30.).abs() < 1e-9 && (part.last().unwrap() - 180.).abs() < 1e-9)
    }
    #[test]
    fn a_ramp_moves_copies_without_losing_the_ends() {
        let rails = rail("M0 0H1000");
        let mut b = CurveBrush {
            mode: BrushMode::Distribute,
            count: 11,
            ..Default::default()
        };
        b.ramps
            .insert(RampKind::Spacing, Ramp::shape(RampShape::Rise));
        let all = at(&b, &rails);
        assert_eq!((all.len(), all[0]), (11, 0.));
        assert!((all[10] - 1000.).abs() < 1e-6);
        let g = gaps(&all);
        assert!(g.windows(2).all(|w| w[1] > w[0] - 1e-9), "{g:?}");
        assert!(g[9] > g[0] * 2.5)
    }
    #[test]
    fn sides_share_places_or_take_turns() {
        let rails = rail("M0 0H100");
        let mut b = CurveBrush {
            spacing: 50.,
            side: BrushSide::Both,
            ..Default::default()
        };
        let sides =
            |b: &CurveBrush| -> Vec<bool> { b.slots(&rails).iter().map(|s| s.right).collect() };
        assert_eq!(sides(&b), [false, true, false, true, false, true]);
        b.side = BrushSide::Alternate;
        assert_eq!(sides(&b), [false, true, false]);
        // The right side is a mirror image across the path.
        let slots = b.slots(&rails);
        let up = Point::new(0., -10.);
        assert!((b.frame(&rails[0], &slots[0]) * up).y < 0.);
        assert!((b.frame(&rails[0], &slots[1]) * up).y > 0.);
    }
    #[test]
    fn chance_is_the_same_every_time() {
        let mut b = CurveBrush {
            random: [0.5; 4],
            ..Default::default()
        };
        let old: Vec<_> = (0..50).map(|k| b.chance(k, 0)).collect();
        assert_eq!(old, (0..50).map(|k| b.chance(k, 0)).collect::<Vec<_>>());
        assert!(old.iter().all(|v| v.abs() <= 0.5));
        let mean = old.iter().sum::<f64>() / 50.;
        assert!(mean.abs() < 0.12, "{mean}");
        b.seed = 2;
        assert_ne!(old[3], b.chance(3, 0))
    }
}

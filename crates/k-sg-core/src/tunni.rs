//! The line between the tips of both handles of a curve. Moving it changes how
//! full the curve is, while the ends and the directions there stay.
use super::*;
use kurbo::PathSeg;

/// Handles never get shorter than this part of their chord, because their
/// direction would be lost.
const LEAST: f64 = 0.002;
/// Longer handles than this many times the way to the crossing only make loops.
const MOST: f64 = 4.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tunni {
    /// Element of the curve.
    pub index: usize,
    pub ends: [Point; 2],
    /// Tips of the handles.
    pub tips: [Point; 2],
    units: [Vec2; 2],
    /// Ways from the ends to the point where both handles would meet. None if
    /// they are parallel or diverge.
    reach: Option<[f64; 2]>,
}
impl Tunni {
    pub fn read(path: &BezPath, index: usize) -> Option<Self> {
        let segment = path.get_seg(index)?;
        if matches!(segment, PathSeg::Line(_)) {
            return None;
        }
        let c = segment.to_cubic();
        let chord = c.p3 - c.p0;
        let size = chord.hypot().max((c.p1 - c.p0).hypot());
        if size < 1e-6 {
            return None;
        }
        // A retracted handle still has a direction: the one toward the other tip.
        let unit = |tip: Point, end: Point, others: [Point; 2]| {
            [tip, others[0], others[1]]
                .into_iter()
                .map(|p| p - end)
                .find(|v| v.hypot() > 1e-7 * size)
                .map(Vec2::normalize)
        };
        let units = [
            unit(c.p1, c.p0, [c.p2, c.p3])?,
            unit(c.p2, c.p3, [c.p1, c.p0])?,
        ];
        let turn = units[0].cross(units[1]);
        let reach = (turn.abs() > 1e-3)
            .then(|| [chord.cross(units[1]) / turn, chord.cross(units[0]) / turn])
            .filter(|r| r.iter().all(|v| *v > 1e-6 * size));
        Some(Self {
            index,
            ends: [c.p0, c.p3],
            tips: [c.p1, c.p2],
            units,
            reach,
        })
    }
    pub fn lengths(&self) -> [f64; 2] {
        [0, 1].map(|k| self.tips[k].distance(self.ends[k]))
    }
    /// Lengths as parts of the way to the crossing. None without one.
    pub fn tensions(&self) -> Option<[f64; 2]> {
        let (reach, lengths) = (self.reach?, self.lengths());
        Some([lengths[0] / reach[0], lengths[1] / reach[1]])
    }
    /// Whether a point is close enough to the curve and its handles to keep the
    /// line in view.
    pub fn near(&self, p: Point, slack: f64) -> bool {
        let quad = [self.ends[0], self.tips[0], self.tips[1], self.ends[1]];
        let mut path = BezPath::from_vec(vec![PathEl::MoveTo(quad[0])]);
        for q in &quad[1..] {
            path.line_to(*q)
        }
        path.close_path();
        use kurbo::{ParamCurveNearest, Shape};
        path.winding(p) != 0
            || path
                .segments()
                .any(|s| s.nearest(p, 0.01).distance_sq <= slack * slack)
    }
    pub fn distance(&self, p: Point) -> f64 {
        use kurbo::ParamCurveNearest;
        let line = kurbo::Line::new(self.tips[0], self.tips[1]);
        line.nearest(p, 0.01).distance_sq.sqrt()
    }
    /// Lengths after moving the line. It stays parallel to itself.
    fn pulled(&self, delta: Vec2) -> [f64; 2] {
        let old = self.lengths();
        if let Some(reach) = self.reach {
            let line = self.tips[1] - self.tips[0];
            let crossing = self.ends[0] + self.units[0] * reach[0];
            let across = line.cross(crossing - self.tips[0]);
            // Without a gap to the crossing, the line has no side to move to.
            if across.abs() > 0.02 * line.hypot() * reach[0].min(reach[1]) {
                let part = line.cross(delta) / across;
                return [0, 1].map(|k| old[k] + (reach[k] - old[k]) * part);
            }
        }
        let mean = self.units[0] + self.units[1];
        let along = if mean.hypot() > 1e-3 {
            delta.dot(mean) / mean.hypot2() * 2.
        } else {
            // Opposite handles: only the first one can say what longer means.
            delta.dot(self.units[0])
        };
        [old[0] + along, old[1] + along]
    }
    /// The curve with other lengths of its handles.
    fn write(&self, path: &BezPath, lengths: [f64; 2]) -> BezPath {
        let chord = self.ends[0].distance(self.ends[1]);
        let tips = [0, 1].map(|k| {
            let most = self.reach.map_or(chord * MOST, |r| r[k] * MOST);
            let least = (chord * LEAST).min(most);
            self.ends[k] + self.units[k] * lengths[k].clamp(least, most.max(least))
        });
        let mut path = path.clone();
        path.elements_mut()[self.index] = PathEl::CurveTo(tips[0], tips[1], self.ends[1]);
        path
    }
    pub(crate) fn pull(&self, path: &BezPath, delta: Vec2) -> BezPath {
        self.write(path, self.pulled(delta))
    }
    /// One handle from a tension, or from a length where there is none.
    pub(crate) fn set(&self, path: &BezPath, side: usize, value: f64) -> BezPath {
        let mut lengths = self.lengths();
        lengths[side] = value * self.reach.map_or(1., |r| r[side]);
        self.write(path, lengths)
    }
    /// Give both handles the average.
    pub(crate) fn balance(&self, path: &BezPath) -> BezPath {
        let lengths = match (self.reach, self.tensions()) {
            (Some(reach), Some([a, b])) => reach.map(|r| r * (a + b) * 0.5),
            _ => {
                let [a, b] = self.lengths();
                [(a + b) * 0.5; 2]
            }
        };
        self.write(path, lengths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arch(data: &str) -> (BezPath, Tunni) {
        let path = BezPath::from_svg(data).unwrap();
        let t = Tunni::read(&path, 1).unwrap();
        (path, t)
    }
    #[test]
    fn the_line_follows_the_pointer_and_keeps_directions() {
        // The handles meet at 100 0.
        let (path, t) = arch("M0 0 C40 0 100 70 100 100");
        assert_eq!(
            t.tensions().unwrap().map(|v| (v * 100.).round()),
            [40., 30.]
        );
        let line = t.tips[1] - t.tips[0];
        let v = Vec2::new(12., -9.);
        let new = t.pull(&path, v);
        let u = Tunni::read(&new, 1).unwrap();
        assert_eq!(u.ends, t.ends);
        assert!(u.tips[0].y.abs() < 1e-9 && (u.tips[1].x - 100.).abs() < 1e-9);
        // The new line runs through the moved point.
        assert!((u.tips[1] - u.tips[0]).cross(line).abs() < 1e-6);
        assert!((t.tips[0] + v - u.tips[0]).cross(line).abs() < 1e-6);
    }
    #[test]
    fn parallel_and_missing_handles_stay_finite() {
        let (path, t) = arch("M0 100 C0 40 100 60 100 100");
        assert_eq!(t.tensions(), None);
        let u = Tunni::read(&t.pull(&path, Vec2::new(5., -20.)), 1).unwrap();
        assert!((u.lengths()[0] - 80.).abs() < 1e-9 && (u.lengths()[1] - 60.).abs() < 1e-9);
        let even = Tunni::read(&t.balance(&path), 1).unwrap().lengths();
        assert!((even[0] - 50.).abs() < 1e-9 && (even[1] - 50.).abs() < 1e-9);
        for data in ["M0 0 C0 0 60 80 100 0", "M0 0 C0 0 100 0 100 0"] {
            let (path, t) = arch(data);
            for v in [Vec2::new(0., 30.), Vec2::new(-900., -900.), Vec2::ZERO] {
                assert!(t.pull(&path, v).is_finite());
                assert!(t.balance(&path).is_finite());
            }
        }
        assert!(Tunni::read(&BezPath::from_svg("M0 0 L9 9").unwrap(), 1).is_none());
    }
}

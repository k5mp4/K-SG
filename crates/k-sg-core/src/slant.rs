//! Slanting the end of a stroke. Its corners slide along the sides that lead to
//! them, so these sides keep their directions while the end turns.
use crate::deform::{CORNER, direction};
use kurbo::{Affine, BezPath, CubicBez, Line, PathEl, PathSeg, Point, Vec2};

/// The end never gets closer to the direction of its sides than this.
const STEEP: f64 = 0.17;
/// How much of a side may be used up.
const USED: f64 = 0.98;

#[derive(Clone, Copy)]
struct Corner {
    at: Point,
    /// Along the side, out of the stroke.
    way: Vec2,
    /// From the neighboring anchor.
    length: f64,
}
/// Neighboring anchors with a side at both ends.
pub(crate) struct Slant {
    corners: [Corner; 2],
    first: usize,
    /// Anchors of the contour, without the repeated one of a closed contour.
    count: usize,
    joined: bool,
    /// Position of the first chosen anchor in the contour, and how many follow.
    from: usize,
    steps: usize,
    /// The sides run alike and meet the end at corners, like those of a stroke.
    pub stroke: bool,
}
impl Slant {
    pub fn new(path: &BezPath, anchors: &[usize]) -> Option<Self> {
        let el = path.elements();
        let &some = anchors.first()?;
        if some >= el.len() {
            return None;
        }
        let (first, last, joined) = crate::curve::contour(el, some);
        let closed = el.get(last + 1) == Some(&PathEl::ClosePath);
        let count = last - first + usize::from(!joined);
        let mut chosen = vec![false; count];
        for &k in anchors {
            if !(first..=last).contains(&k) {
                return None;
            }
            chosen[(k - first) % count] = true
        }
        let steps = chosen.iter().filter(|c| **c).count().checked_sub(1)?;
        if steps == 0 || steps + 1 >= count {
            return None;
        }
        let begins = |k: &usize| chosen[*k] && !chosen[(k + count - 1) % count];
        let mut starts = (0..count).filter(begins);
        let from = starts.next().filter(|_| starts.next().is_none())?;
        // The ends of an open path have no side beyond them.
        if !closed && (from == 0 || from + steps + 1 >= count) {
            return None;
        }
        let mut new = Self {
            corners: [Corner {
                at: Point::ZERO,
                way: Vec2::ZERO,
                length: 0.,
            }; 2],
            first,
            count,
            joined,
            from,
            steps,
            stroke: false,
        };
        let side = |k: usize| new.segment(el, k);
        let (before, after) = (side(from + count - 1)?, side(from + steps)?);
        let corner = |s: PathSeg, end: bool| {
            let c = s.to_cubic();
            Corner {
                at: if end { c.p3 } else { c.p0 },
                way: direction(&s, end) * if end { 1. } else { -1. },
                length: c.p0.distance(c.p3),
            }
        };
        let corners = [corner(before, true), corner(after, false)];
        let [a, b] = corners;
        let chord = b.at - a.at;
        let steep = |c: &Corner| c.way.cross(chord).abs() <= STEEP * chord.hypot();
        if chord.hypot() < 1e-9 || corners.iter().any(steep) {
            return None;
        }
        // Both sides have to lie on the same side of the end.
        if a.way.cross(chord) * b.way.cross(chord) < 0. {
            return None;
        }
        let bent = |u: Vec2, v: Vec2| u.cross(v).atan2(u.dot(v)).abs() > CORNER;
        new.stroke = a.way.dot(b.way) > 0.85
            && bent(a.way, direction(&side(from)?, false))
            && bent(-b.way, direction(&side(from + steps - 1)?, true));
        new.corners = corners;
        Some(new)
    }
    /// The element that leads from an anchor to the next one. None for the
    /// implied line that closes a contour.
    fn element(&self, k: usize) -> Option<usize> {
        let k = k % self.count;
        (k + 1 < self.count || self.joined).then_some(self.first + k + 1)
    }
    fn segment(&self, el: &[PathEl], k: usize) -> Option<PathSeg> {
        let at = |k: usize| el[self.first + k % self.count].end_point();
        let (a, b) = (at(k)?, at(k + 1)?);
        let line = PathSeg::Line(Line::new(a, b));
        let s = match self.element(k).map(|i| el[i]) {
            Some(PathEl::CurveTo(p, q, _)) => PathSeg::Cubic(CubicBez::new(a, p, q, b)),
            Some(PathEl::QuadTo(q, _)) => PathSeg::Quad(kurbo::QuadBez::new(a, q, b)),
            _ => line,
        };
        (direction(&s, false) != Vec2::ZERO).then_some(s)
    }
    /// How far both corners slide for an angle. None if a side would be used up
    /// or run along the end.
    fn slides(&self, angle: f64) -> Option<[f64; 2]> {
        let [a, b] = self.corners;
        let chord = b.at - a.at;
        let end = Vec2::from_angle(chord.atan2() + angle);
        let middle = a.at.midpoint(b.at);
        let mut out = [0.; 2];
        for (s, c) in out.iter_mut().zip([a, b]) {
            let slope = c.way.cross(end);
            if slope * c.way.cross(chord) <= 0. || slope.abs() < STEEP {
                return None;
            }
            *s = -(c.at - middle).cross(end) / slope;
            if *s < -c.length * USED {
                return None;
            }
        }
        Some(out)
    }
    /// The direction from the first corner to the second.
    pub fn chord(&self) -> Vec2 {
        self.corners[1].at - self.corners[0].at
    }
    /// The turn that mirrors the end across the direction of its stroke.
    pub fn mirrored(&self) -> f64 {
        let [a, b] = self.corners;
        let along = (a.way + b.way).normalize();
        let old = self.chord();
        let new = old - along * (2. * old.dot(along));
        old.cross(new).atan2(old.dot(new))
    }
    /// The nearest angle that is possible.
    pub fn limit(&self, angle: f64) -> f64 {
        if self.slides(angle).is_some() {
            return angle;
        }
        let (mut low, mut high) = (0., angle);
        for _ in 0..50 {
            let middle = (low + high) * 0.5;
            if self.slides(middle).is_some() {
                low = middle
            } else {
                high = middle
            }
        }
        low
    }
    pub fn apply(&self, path: &BezPath, angle: f64) -> BezPath {
        let mut out = path.clone();
        let Some(slides) = self.slides(self.limit(angle)) else {
            return out;
        };
        let [a, b] = self.corners;
        let (p, q) = (a.at + a.way * slides[0], b.at + b.way * slides[1]);
        // Whatever lies between the corners is sheared along the sides.
        let along = (a.way + b.way).normalize();
        let base = |u: Vec2| Affine::new([u.x, u.y, along.x, along.y, 0., 0.]);
        let map = Affine::translate(p.to_vec2())
            * base(q - p)
            * base(b.at - a.at).inverse()
            * Affine::translate(-a.at.to_vec2());
        let el = path.elements();
        let new = out.elements_mut();
        for k in 0..=self.steps {
            let place = (self.from + k) % self.count;
            let to = match k {
                0 => p,
                _ if k == self.steps => q,
                _ => map * el[self.first + place].end_point().unwrap(),
            };
            set_end(&mut new[self.first + place], to);
            if place == 0 && self.joined {
                set_end(&mut new[self.first + self.count], to)
            }
        }
        for k in 0..self.steps {
            let Some(i) = self.element(self.from + k) else {
                continue;
            };
            match &mut new[i] {
                PathEl::CurveTo(u, v, _) => {
                    *u = map * *u;
                    *v = map * *v
                }
                PathEl::QuadTo(u, _) => *u = map * *u,
                _ => (),
            }
        }
        // The handles of curved sides stay, unless a corner comes too close.
        let hold = |h: Point, c: Corner, to: Point| {
            let arm = (c.at - h).dot(c.way);
            if arm <= c.length * 1e-9 {
                h + (to - c.at)
            } else {
                to - c.way * (to - h).dot(c.way).max(arm * 0.1)
            }
        };
        for (k, c, to, end) in [
            (self.from + self.count - 1, a, p, true),
            (self.from + self.steps, b, q, false),
        ] {
            let Some(i) = self.element(k) else { continue };
            let start = el[self.first + k % self.count].end_point().unwrap();
            if let PathEl::QuadTo(m, e) = el[i] {
                let far = new[i].end_point().unwrap();
                new[i] = PathEl::CurveTo(start.lerp(m, 2. / 3.), e.lerp(m, 2. / 3.), far)
            }
            if let PathEl::CurveTo(u, v, _) = &mut new[i] {
                let h = if end { v } else { u };
                *h = hold(*h, c, to)
            }
        }
        out
    }
}
fn set_end(e: &mut PathEl, to: Point) {
    match e {
        PathEl::MoveTo(p) | PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => {
            *p = to
        }
        PathEl::ClosePath => (),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(p: &BezPath, k: usize) -> Point {
        p.elements()[k].end_point().unwrap()
    }
    #[test]
    fn corners_slide_along_parallel_sides() {
        // Drawn with and without a line back to the start.
        for data in [
            "M0 0H200V40H0Z",
            "M0 0H200V40H0V0Z",
            "M0 0L200 0C200 10 200 30 200 40L0 40Z",
        ] {
            let bar = BezPath::from_svg(data).unwrap();
            for (points, x) in [([0, 3], 0.), ([1, 2], 200.)] {
                let s = Slant::new(&bar, &points).unwrap();
                assert!(s.stroke, "{data}");
                let new = s.apply(&bar, 45_f64.to_radians());
                let [a, b] = points.map(|k| at(&new, k));
                assert!(a.y.abs() < 1e-9 && (b.y - 40.).abs() < 1e-9, "{data}");
                assert!((a.x - x - 20.).abs() < 1e-9 && (b.x - x + 20.).abs() < 1e-9);
                assert_eq!(new.elements().len(), bar.elements().len());
                assert!((kurbo::Shape::area(&new) - 8000.).abs() < 1e-6);
            }
        }
    }
    #[test]
    fn an_end_never_crosses_the_shape() {
        let bar = BezPath::from_svg("M0 0H60V40H0Z").unwrap();
        let s = Slant::new(&bar, &[1, 2]).unwrap();
        for angle in [-3.1, -1.4, 1.2, 1.5, 3.1] {
            let new = s.apply(&bar, angle);
            let (a, b) = (at(&new, 1), at(&new, 2));
            assert!(a.x > 0. && b.x > 0. && a.y == 0. && b.y == 40.);
            assert!((a.x - b.x) * angle > 0.);
        }
    }
    #[test]
    fn curved_sides_keep_their_directions() {
        let blade = BezPath::from_svg("M0 0C80 0 150 20 200 60L180 95C130 60 80 40 0 40Z").unwrap();
        let s = Slant::new(&blade, &[1, 2]).unwrap();
        assert!(s.stroke);
        let ways = |p: &BezPath| {
            let all: Vec<_> = p.segments().collect();
            [direction(&all[0], true), direction(&all[2], false)]
        };
        for angle in [-0.7, 0.5] {
            let new = s.apply(&blade, angle);
            for (u, v) in ways(&blade).into_iter().zip(ways(&new)) {
                assert!((u - v).hypot() < 1e-9)
            }
            let turn =
                (at(&new, 2) - at(&new, 1)).atan2() - (at(&blade, 2) - at(&blade, 1)).atan2();
            assert!((turn - angle).abs() < 1e-9)
        }
    }
    #[test]
    fn other_selections_have_no_end() {
        let bar = BezPath::from_svg("M0 0H200V40H0Z").unwrap();
        for points in [&[0][..], &[0, 2], &[0, 1, 2, 3], &[]] {
            assert!(Slant::new(&bar, points).is_none())
        }
        let open = BezPath::from_svg("M0 0H100V50H0").unwrap();
        assert!(Slant::new(&open, &[0, 1]).is_none());
        assert!(Slant::new(&open, &[1, 2]).unwrap().stroke);
        // The top of an arch goes over smoothly into its sides.
        let arch =
            BezPath::from_svg("M0 100V40C0 20 10 0 30 0H70C90 0 100 20 100 40V100Z").unwrap();
        assert!(!Slant::new(&arch, &[1, 4]).is_some_and(|s| s.stroke));
        assert!(!Slant::new(&arch, &[2, 3]).is_some_and(|s| s.stroke));
    }
}

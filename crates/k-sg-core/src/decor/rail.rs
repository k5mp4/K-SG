//! One way to look at a curve for everything that decorates it: places by arc
//! length, with their direction, side and curvature.
use super::*;
use kurbo::{ParamCurve, ParamCurveDeriv, PathSeg};

/// A place on a curve. Distances are in units of the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveSample {
    pub position: Point,
    pub tangent: Vec2,
    /// To the right of the direction of the curve.
    pub normal: Vec2,
    /// Positive where the curve bends to the side of the normal.
    pub curvature: f64,
    pub arc_length: f64,
    /// The arc length as a part of the whole curve.
    pub normalized_length: f64,
    /// Of the line there, if one is drawn.
    pub width: f64,
}

const CELLS: usize = 12;
/// Gauss-Legendre with five nodes, on 0 to 1.
const NODES: [(f64, f64); 5] = [
    (0.5, 0.284_444_444_444_444_4),
    (0.230_765_344_947_158_46, 0.239_314_335_249_683_24),
    (0.769_234_655_052_841_5, 0.239_314_335_249_683_24),
    (0.046_910_077_030_668, 0.118_463_442_528_094_54),
    (0.953_089_922_969_332, 0.118_463_442_528_094_54),
];

struct Span {
    curve: CubicBez,
    ends: [Vec2; 2],
    start: f64,
    /// Arc lengths at even steps of the parameter, from 0.
    table: [f64; CELLS + 1],
}
impl Span {
    fn new(seg: &PathSeg, start: f64) -> Option<Self> {
        let curve = match seg {
            // Handles of a third keep the speed even.
            PathSeg::Line(l) => {
                let third = (l.p1 - l.p0) / 3.;
                CubicBez::new(l.p0, l.p0 + third, l.p1 - third, l.p1)
            }
            _ => seg.to_cubic(),
        };
        let ends = [direction(seg, false), direction(seg, true)];
        let mut span = Self {
            curve,
            ends,
            start,
            table: [0.; CELLS + 1],
        };
        for k in 0..CELLS {
            let (a, b) = (k as f64 / CELLS as f64, (k + 1) as f64 / CELLS as f64);
            span.table[k + 1] = span.table[k] + span.length(a, b)
        }
        (span.table[CELLS] > 1e-9 && ends[0] != Vec2::ZERO).then_some(span)
    }
    fn speed(&self, t: f64) -> f64 {
        self.curve.deriv().eval(t).to_vec2().hypot()
    }
    fn length(&self, a: f64, b: f64) -> f64 {
        let part = |(x, w): (f64, f64)| self.speed(a + (b - a) * x) * w;
        (b - a) * NODES.into_iter().map(part).sum::<f64>()
    }
    fn total(&self) -> f64 {
        self.table[CELLS]
    }
    /// The parameter at a distance from the start.
    fn place(&self, s: f64) -> f64 {
        if s <= 0. {
            return 0.;
        }
        if s >= self.total() {
            return 1.;
        }
        let k = self.table.partition_point(|&v| v <= s).clamp(1, CELLS) - 1;
        let (low, high) = (k as f64 / CELLS as f64, (k + 1) as f64 / CELLS as f64);
        let (from, to) = (self.table[k], self.table[k + 1]);
        let mut t = low + (high - low) * (s - from) / (to - from).max(1e-300);
        for _ in 0..6 {
            let speed = self.speed(t);
            if speed < 1e-12 {
                break;
            }
            let step = (from + self.length(low, t) - s) / speed;
            t = (t - step).clamp(low, high);
            if step.abs() < 1e-13 {
                break;
            }
        }
        t
    }
}

/// One contour, measured once.
pub struct Rail {
    spans: Vec<Span>,
    length: f64,
    closed: bool,
    /// Arc lengths where the direction jumps. In a closed contour 0 may be one.
    corners: Vec<f64>,
    /// Both sides are exchanged in artwork that was mirrored.
    mirrored: bool,
}
impl Rail {
    pub fn all(path: &BezPath, mirrored: bool) -> Vec<Self> {
        let mut out = Vec::new();
        for part in crate::deform::split(path) {
            let closed = matches!(part.elements().last(), Some(PathEl::ClosePath));
            let mut spans: Vec<Span> = Vec::new();
            let mut length = 0.;
            for seg in part.segments() {
                if let Some(span) = Span::new(&seg, length) {
                    length += span.total();
                    spans.push(span)
                }
            }
            if spans.is_empty() || !length.is_finite() {
                continue;
            }
            let sharp = |a: &Span, b: &Span| a.ends[1].dot(b.ends[0]) < 0.998;
            let mut corners = Vec::new();
            if closed && sharp(&spans[spans.len() - 1], &spans[0]) {
                corners.push(0.)
            }
            let inner = spans.windows(2).filter(|w| sharp(&w[0], &w[1]));
            corners.extend(inner.map(|w| w[1].start));
            out.push(Self {
                spans,
                length,
                closed,
                corners,
                mirrored,
            })
        }
        out
    }
    pub fn length(&self) -> f64 {
        self.length
    }
    pub fn closed(&self) -> bool {
        self.closed
    }
    pub(crate) fn corners(&self) -> &[f64] {
        &self.corners
    }
    /// Where one curve goes over into the next.
    pub(crate) fn joints(&self) -> impl Iterator<Item = f64> {
        self.spans.iter().map(|s| s.start)
    }
    /// The place at an arc length. A closed curve starts over, and an open one
    /// goes straight on beyond its ends.
    pub fn sample(&self, s: f64) -> CurveSample {
        self.beside(s, false)
    }
    /// At a corner, look at the curve that ends there instead of the next one.
    pub(crate) fn beside(&self, s: f64, before: bool) -> CurveSample {
        let whole = self.length;
        let mut at = if self.closed {
            s.rem_euclid(whole)
        } else {
            s.clamp(0., whole)
        };
        if before && self.closed && at <= 1e-9 * whole {
            at = whole
        }
        // Rounding must not fall back behind a joint.
        let near = 1e-9 * whole;
        let found = self.spans.partition_point(|v| {
            if before {
                v.start < at - near
            } else {
                v.start <= at + near
            }
        });
        let span = &self.spans[found.clamp(1, self.spans.len()) - 1];
        let local = at - span.start;
        let t = span.place(local);
        let (d, dd) = (span.curve.deriv(), span.curve.deriv().deriv());
        let v = d.eval(t).to_vec2();
        let speed = v.hypot();
        let slow = speed < 1e-6 * span.total();
        let tangent = if t <= 0. {
            span.ends[0]
        } else if t >= 1. {
            span.ends[1]
        } else if slow {
            span.ends[usize::from(t > 0.5)]
        } else {
            v / speed
        };
        let bend = if slow {
            0.
        } else {
            v.cross(dd.eval(t).to_vec2()) / speed.powi(3)
        };
        let side = if self.mirrored { -1. } else { 1. };
        let past = if self.closed { 0. } else { s - at };
        CurveSample {
            position: span.curve.eval(t) + tangent * past,
            tangent,
            normal: Vec2::new(-tangent.y, tangent.x) * side,
            curvature: if past == 0. { bend * side } else { 0. },
            arc_length: s,
            normalized_length: s / whole,
            width: 0.,
        }
    }
    /// Turn over a distance at a corner instead of at once. The normal is longer
    /// there, so that lines beside the curve keep their distance.
    pub(crate) fn soft(&self, s: f64, over: f64) -> CurveSample {
        let mut out = self.sample(s);
        let whole = self.length;
        for &c in &self.corners {
            let mut away = s - c;
            if self.closed {
                away -= (away / whole).round() * whole
            }
            if away.abs() >= over {
                continue;
            }
            let (a, b) = (
                self.beside(c, true).tangent,
                self.beside(c + 1e-9 * whole, false).tangent,
            );
            let turn = a.cross(b).atan2(a.dot(b));
            let x = 0.5 + 0.5 * away / over;
            let part = x * x * (3. - 2. * x);
            let angle = a.atan2() + turn * part;
            let gap = angle - if away < 0. { a.atan2() } else { b.atan2() };
            let longer = 1. / gap.cos().abs().max(0.45);
            let side = if self.mirrored { -1. } else { 1. };
            out.tangent = Vec2::from_angle(angle);
            out.normal = Vec2::new(-out.tangent.y, out.tangent.x) * (side * longer);
            out.curvature = 0.
        }
        out
    }
    /// The arc length of the closest place, and how far away it is.
    pub fn nearest(&self, p: Point) -> (f64, f64) {
        use kurbo::ParamCurveNearest;
        let mut best = (0., f64::INFINITY);
        for span in &self.spans {
            let hit = span.curve.nearest(p, 1e-6);
            if hit.distance_sq < best.1 {
                let k = ((hit.t * CELLS as f64) as usize).min(CELLS - 1);
                let low = k as f64 / CELLS as f64;
                best = (
                    span.start + span.table[k] + span.length(low, hit.t),
                    hit.distance_sq,
                )
            }
        }
        (best.0, best.1.sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::ParamCurveArclen;

    fn rail(d: &str) -> Rail {
        Rail::all(&BezPath::from_svg(d).unwrap(), false).remove(0)
    }
    #[test]
    fn places_follow_the_arc_length() {
        // Very uneven handles, and points close together at the end.
        let d = "M0 0C2 90 300 -80 310 40C311 42 312 44 314 45L320 46";
        let r = rail(d);
        let path = BezPath::from_svg(d).unwrap();
        let whole: f64 = path.segments().map(|s| s.arclen(1e-9)).sum();
        assert!((r.length() - whole).abs() < 1e-4, "{}", r.length() - whole);
        let step = whole / 40.;
        let mut last = r.sample(0.).position;
        for k in 1..=40 {
            let next = r.sample(step * k as f64).position;
            let chord = last.distance(next);
            assert!(chord <= step + 1e-9 && chord > step * 0.75, "{k}: {chord}");
            last = next
        }
        let (s, away) = r.nearest(r.sample(123.).position);
        assert!((s - 123.).abs() < 1e-3 && away < 1e-3)
    }
    #[test]
    fn samples_know_direction_side_and_bend() {
        let circle = Kind::Ellipse.path(Rect::new(0., 0., 100., 100.));
        let r = Rail::all(&circle, false).remove(0);
        assert!(r.closed() && r.corners().is_empty());
        for k in 0..12 {
            let c = r.sample(r.length() * k as f64 / 12.);
            assert!((c.curvature.abs() - 0.02).abs() < 6e-4);
            let center = c.position + c.normal / c.curvature;
            assert!(center.distance(Point::new(50., 50.)) < 1.5);
        }
        let twin = Rail::all(&circle, true).remove(0);
        assert_eq!(twin.sample(9.).normal, -r.sample(9.).normal);
        assert_eq!(twin.sample(9.).position, r.sample(9.).position);
    }
    #[test]
    fn corners_show_both_directions() {
        let r = rail("M0 0L100 0L100 100");
        assert_eq!(r.corners(), [100.]);
        assert!(r.beside(100., true).tangent.distance_to(Vec2::new(1., 0.)) < 1e-9);
        assert!(r.beside(100., false).tangent.distance_to(Vec2::new(0., 1.)) < 1e-9);
        // An open curve goes straight on.
        let past = r.sample(210.);
        assert!(past.position.distance(Point::new(100., 110.)) < 1e-9);
        let c = r.soft(100., 10.);
        assert!((c.normal - Vec2::new(-1., 1.)).hypot() < 1e-6, "{c:?}");
    }
    trait Near {
        fn distance_to(self, other: Self) -> f64;
    }
    impl Near for Vec2 {
        fn distance_to(self, other: Self) -> f64 {
            (self - other).hypot()
        }
    }
}

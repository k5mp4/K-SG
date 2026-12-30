//! Lines whose width and distance change along a curve, as closed outlines.
use super::*;
use i_overlay::{core::fill_rule::FillRule, float::simplify::SimplifyShape};
use kurbo::{CurveFitSample, ParamCurveFit, fit_to_bezpath};

/// A line beside a part of a curve. Distances go to the side of the normal, for
/// a place given by its arc length.
pub(crate) struct Ribbon<'a> {
    pub rail: &'a Rail,
    pub from: f64,
    pub to: f64,
    /// The two edges at an arc length.
    pub edges: &'a dyn Fn(f64) -> [f64; 2],
    /// Arc lengths where the edges bend.
    pub breaks: Vec<f64>,
    pub round: bool,
    pub tolerance: f64,
    pub draft: bool,
}
/// An edge between two breaks, for the fit.
struct Way<'a, P, S> {
    place: &'a P,
    speed: &'a S,
}
impl<P: Fn(f64) -> Vec2, S: Fn(f64) -> Vec2> ParamCurveFit for Way<'_, P, S> {
    fn sample_pt_tangent(&self, t: f64, _: f64) -> CurveFitSample {
        CurveFitSample {
            p: (self.place)(t).to_point(),
            tangent: (self.speed)(t),
        }
    }
    fn sample_pt_deriv(&self, t: f64) -> (Point, Vec2) {
        ((self.place)(t).to_point(), (self.speed)(t))
    }
    fn break_cusp(&self, _: std::ops::Range<f64>) -> Option<f64> {
        None
    }
}
/// An edge cannot go beyond the center around which the curve bends.
pub(crate) fn within(distance: f64, curvature: f64) -> f64 {
    let reach = distance * curvature;
    if reach <= 0.2 {
        return distance;
    }
    distance / (1. + reach.powi(6)).powf(1. / 6.)
}
fn fall(x: f64) -> f64 {
    (1. - x).max(0.).powi(3)
}
impl Ribbon<'_> {
    fn whole(&self) -> bool {
        self.rail.closed() && self.to - self.from >= self.rail.length() * (1. - 1e-9)
    }
    /// Corners strictly inside of the part.
    fn stops(&self) -> Vec<f64> {
        let near = self.rail.length() * 1e-7;
        let mut all: Vec<f64> = self.rail.corners().to_vec();
        all.retain(|&s| s > self.from + near && s < self.to - near);
        all
    }
    /// Where an edge passes a corner.
    fn miter(&self, corner: f64, edge: usize) -> Point {
        let (a, b) = (
            self.rail.beside(corner, true),
            self.rail.beside(corner, false),
        );
        let distance = (self.edges)(corner)[edge];
        let way = a.normal + b.normal;
        let long = 1. + a.normal.dot(b.normal);
        // Very sharp corners would reach too far.
        a.position + way * (distance / long.max(0.4))
    }
    fn edge(&self, edge: usize) -> Vec<PathEl> {
        let rail = self.rail;
        let whole = self.whole();
        let round = whole && rail.corners().first().is_some_and(|&c| c == 0.);
        let mut runs = vec![self.from];
        runs.extend(self.stops());
        runs.push(self.to);
        let plain = |s: f64, before: bool| {
            let c = rail.beside(s, before);
            let d = (self.edges)(s)[edge];
            c.position + c.normal * within(d, c.curvature)
        };
        let near = rail.length() * 1e-7;
        let mut out: Vec<PathEl> = Vec::new();
        let last = runs.len() - 1;
        for (k, w) in runs.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            let size = b - a;
            if size <= near {
                continue;
            }
            let shift = |on: bool, corner: f64, s: f64, before: bool| {
                if !on {
                    return (Vec2::ZERO, 1.);
                }
                let v = self.miter(corner, edge) - plain(s, before);
                (v, (v.hypot() * 4.).clamp(size * 1e-3, size))
            };
            let (head, first) = shift(k > 0 || round, if k > 0 { a } else { 0. }, a, false);
            let (tail, second) = shift(
                k + 1 < last || round,
                if k + 1 < last { b } else { 0. },
                b,
                true,
            );
            let at = |s: f64| {
                plain(s, s >= b - near)
                    + head * fall((s - a) / first)
                    + tail * fall((b - s) / second)
            };
            let mut cuts: Vec<f64> = rail.joints().collect();
            cuts.extend(&self.breaks);
            if head != Vec2::ZERO {
                cuts.push(a + first)
            }
            if tail != Vec2::ZERO {
                cuts.push(b - second)
            }
            cuts.retain(|&s| s > a + near * 10. && s < b - near * 10.);
            cuts.push(b);
            cuts.sort_by(f64::total_cmp);
            cuts.dedup_by(|x, y| (*x - *y).abs() < near * 10.);
            if out.is_empty() {
                out.push(PathEl::MoveTo(at(a)))
            }
            let mut start = a;
            for end in cuts {
                let long = end - start;
                // Both ends belong to this curve, not to its neighbors.
                let place = |t: f64| {
                    let s = if t <= 0. && start == a {
                        a
                    } else if t >= 1. && end == b {
                        b
                    } else {
                        start + long * t.clamp(1e-7, 1. - 1e-7)
                    };
                    at(s).to_vec2()
                };
                let speed = |t: f64| {
                    const H: f64 = 1e-3;
                    if t < H {
                        (place(t + H) * 4. - place(t) * 3. - place(t + 2. * H)) / (2. * H)
                    } else if t > 1. - H {
                        (place(t) * 3. - place(t - H) * 4. + place(t - 2. * H)) / (2. * H)
                    } else {
                        (place(t + H) - place(t - H)) / (2. * H)
                    }
                };
                let mut els = if self.draft {
                    trace(&|t| place(t).to_point(), &speed, self.tolerance, 0)
                } else {
                    // Slower, but with as few points as possible.
                    let way = Way {
                        place: &place,
                        speed: &speed,
                    };
                    let path = fit_to_bezpath(&way, self.tolerance);
                    path.elements()[1..].to_vec()
                };
                straighten(place(0.).to_point(), &mut els);
                out.extend(els);
                start = end
            }
        }
        out
    }
    pub fn path(&self) -> BezPath {
        let mut out = BezPath::new();
        if self.to - self.from <= self.rail.length() * 1e-6 {
            return out;
        }
        let sides = [self.edge(0), self.edge(1)].map(BezPath::from_vec);
        if sides
            .iter()
            .any(|s| s.elements().len() < 2 || !s.is_finite())
        {
            return out;
        }
        if self.whole() {
            let [a, b] = sides;
            out.extend(a);
            out.close_path();
            out.extend(b.reverse_subpaths());
            out.close_path();
            return out;
        }
        let [a, b] = sides;
        let ends = |p: &BezPath| {
            let el = p.elements();
            (
                el[0].end_point().unwrap(),
                el[el.len() - 1].end_point().unwrap(),
            )
        };
        let ((a0, a1), (b0, b1)) = (ends(&a), ends(&b));
        out.extend(a);
        let tail = self.rail.beside(self.to, true).tangent;
        let head = -self.rail.beside(self.from, false).tangent;
        self.cap(&mut out, a1, b1, tail);
        out.extend(b.reverse_subpaths().elements()[1..].iter().copied());
        if self.round {
            self.cap(&mut out, b0, a0, head)
        }
        out.close_path();
        out
    }
    /// Go over to the other edge.
    fn cap(&self, out: &mut BezPath, from: Point, to: Point, way: Vec2) {
        let wide = from.distance(to);
        if wide < self.tolerance.min(1e-3) {
            return;
        }
        if !self.round {
            out.line_to(to);
            return;
        }
        let half = wide * 0.5;
        let k = 0.552_284_75 * half;
        let across = (to - from) / wide;
        let top = from.midpoint(to) + way * half;
        out.curve_to(from + way * k, top - across * k, top);
        out.curve_to(top + across * k, to + way * k, to)
    }
}
/// A curve that is a line in truth becomes one.
fn straighten(from: Point, els: &mut [PathEl]) {
    let [el] = els else { return };
    if let PathEl::CurveTo(a, b, to) = *el {
        let way = to - from;
        let size = way.hypot();
        let off = |p: Point| (p - from).cross(way).abs() / size.max(1e-12);
        if size > 1e-9 && off(a) < 1e-5 * size.max(1.) && off(b) < 1e-5 * size.max(1.) {
            *el = PathEl::LineTo(to)
        }
    }
}

/// Lines that cross themselves would have holes under the even-odd rule.
pub(crate) fn solid(path: BezPath, draft: bool) -> BezPath {
    use kurbo::Shape;
    if path.elements().len() < 4 {
        return path;
    }
    let size = path.bounding_box().size().max_side();
    let flat = contours(&path, (size * 1e-3).clamp(1e-3, 0.5));
    let area = |data: &Contours| -> f64 {
        data.iter()
            .map(|ring| crate::metaball::ring_area(ring))
            .sum::<f64>()
            .abs()
    };
    let simple = |rule| -> Contours { flat.simplify_shape(rule).into_iter().flatten().collect() };
    let (all, odd) = (simple(FillRule::NonZero), simple(FillRule::EvenOdd));
    let whole = area(&all);
    if (whole - area(&odd)).abs() <= whole * 2e-3 {
        return path;
    }
    if !draft && let Some(exact) = planar::even(&[&path]) {
        return exact;
    }
    polygons(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Shape;

    fn ribbon(d: &str, half: f64) -> BezPath {
        let rail = Rail::all(&BezPath::from_svg(d).unwrap(), false).remove(0);
        Ribbon {
            rail: &rail,
            from: 0.,
            to: rail.length(),
            edges: &|_| [-half, half],
            breaks: vec![],
            round: false,
            tolerance: 0.02,
            draft: false,
        }
        .path()
    }
    #[test]
    fn a_straight_line_becomes_a_bar_of_four_points() {
        let bar = ribbon("M0 0L100 0", 4.);
        assert_eq!(bar.elements().len(), 5, "{}", bar.to_svg());
        assert!((bar.area().abs() - 800.).abs() < 1e-3)
    }
    #[test]
    fn corners_keep_their_width() {
        let bar = ribbon("M0 0L100 0L100 100", 5.);
        assert!((bar.area().abs() - 2000.).abs() < 1., "{}", bar.area());
        let r = bar.bounding_box();
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(
            near(r.y0, -5.) && near(r.x1, 105.) && near(r.y1, 100.),
            "{r}"
        );
        let ring = ribbon("M0 0H100V80H0Z", 5.);
        assert!(planar::covered(&ring, Point::new(-4., -4.)));
        assert!(!planar::covered(&ring, Point::new(50., 40.)));
        assert!((ring.area().abs() - 3600.).abs() < 1., "{}", ring.area());
    }
    #[test]
    fn a_curve_needs_few_points_and_keeps_its_distance() {
        let d = "M0 0C40 -60 120 -60 160 0";
        let bar = ribbon(d, 6.);
        assert!(bar.elements().len() <= 20, "{}", bar.elements().len());
        let rail = Rail::all(&BezPath::from_svg(d).unwrap(), false).remove(0);
        // The straight ends lie across the path.
        let curves = |s: &kurbo::PathSeg| matches!(s, kurbo::PathSeg::Cubic(_));
        for seg in bar.segments().filter(curves) {
            let p = kurbo::ParamCurve::eval(&seg, 0.4);
            let away = rail.nearest(p).1;
            assert!((away - 6.).abs() < 0.05, "{away}")
        }
    }
    #[test]
    fn a_loop_has_no_hole_where_it_crosses() {
        let d = "M0 0C160 -120 -60 -120 100 0";
        let plain = ribbon(d, 5.);
        let crossing = Point::new(50., -45.);
        let rail = Rail::all(&BezPath::from_svg(d).unwrap(), false).remove(0);
        let hit = (0..400)
            .map(|k| rail.sample(rail.length() * k as f64 / 800.).position)
            .min_by(|a, b| (a.x - 50.).abs().total_cmp(&(b.x - 50.).abs()))
            .unwrap_or(crossing);
        assert!(!planar::covered(&plain, hit));
        for draft in [false, true] {
            assert!(planar::covered(&solid(plain.clone(), draft), hit))
        }
    }
}

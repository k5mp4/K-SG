//! Rounding corners of paths with arcs that can be taken back.
use super::*;
use PathEl::*;
use kurbo::{CubicBez, ParamCurve, ParamCurveDeriv, PathSeg};
use std::f64::consts::PI;

/// A corner between two segments, in document units.
pub(crate) struct LineCorner {
    index: usize,
    point: Point,
    incoming: Vec2,
    outgoing: Vec2,
    turn: f64,
    closing_line: Option<usize>,
    pub max_radius: f64,
    /// Both segments, unless they are straight.
    bend: Option<Box<(CubicBez, CubicBez)>>,
}
impl LineCorner {
    pub fn point(&self) -> Point {
        self.point
    }
    pub fn visible(&self) -> bool {
        self.turn >= MIN_TURN
    }
    pub fn at(path: &BezPath, index: usize) -> Option<Self> {
        Self::straight(path, index).or_else(|| Self::curved(path, index))
    }
    fn straight(path: &BezPath, index: usize) -> Option<Self> {
        let el = path.elements();
        let point = el.get(index)?.end_point()?;
        let (first, last, joined) = contour(el, index);
        let closed = matches!(el.get(last + 1), Some(ClosePath));
        if last <= first || (index == last && joined) {
            return None;
        }
        let mut closing_line = None;
        let prev = match el[index] {
            LineTo(_) => el[index - 1].end_point()?,
            MoveTo(_) if closed && !joined => el[last].end_point()?,
            MoveTo(_) if closed && matches!(el[last], LineTo(_)) => {
                closing_line = Some(last);
                el[last - 1].end_point()?
            }
            _ => return None,
        };
        let next = match el.get(index + 1)? {
            LineTo(p) => *p,
            ClosePath => el[first].end_point()?,
            _ => return None,
        };
        let (a, b) = (point - prev, next - point);
        let available = a.hypot().min(b.hypot()) * 0.5;
        if available < 1e-8 {
            return None;
        }
        let (incoming, outgoing) = (a.normalize(), b.normalize());
        let turn = incoming.dot(outgoing).clamp(-1., 1.).acos();
        if !(1e-5..std::f64::consts::PI - 1e-5).contains(&turn) {
            return None;
        }
        Some(Self {
            index,
            point,
            incoming,
            outgoing,
            turn,
            closing_line,
            max_radius: available / (turn * 0.5).tan(),
            bend: None,
        })
    }
    pub fn apply(&self, path: &BezPath, radius: f64) -> BezPath {
        let radius = radius.min(self.max_radius);
        if let Some(bend) = &self.bend {
            return self
                .round_bend(path, bend, radius)
                .unwrap_or_else(|| path.clone());
        }
        let mut el = path.elements().to_vec();
        let trim = radius * (self.turn * 0.5).tan();
        let length = radius * (4. / 3.) * (self.turn * 0.25).tan();
        let a = self.point - self.incoming * trim;
        let b = self.point + self.outgoing * trim;
        if let Some(i) = self.closing_line {
            el.remove(i);
        }
        el[self.index] = if matches!(el[self.index], MoveTo(_)) {
            MoveTo(a)
        } else {
            LineTo(a)
        };
        el.insert(
            self.index + 1,
            CurveTo(a + self.incoming * length, b - self.outgoing * length, b),
        );
        BezPath::from_vec(el)
    }
}

/// The corner that a ring on the canvas belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundCorner {
    /// Element index of the anchor, or of the start of its arc.
    Path(usize),
    Rectangle(u32),
    /// Vertex of a radial shape. The radius is its part of the sides.
    Radial(u32),
}
#[derive(Clone, Copy, Debug)]
pub struct RoundGrip {
    /// The item, once an editor has looked it up.
    pub id: Id,
    pub corner: RoundCorner,
    pub origin: Point,
    pub axis: Vec2,
    pub radius: f64,
    pub limit: f64,
    /// Length of the shorter side.
    pub side: f64,
    /// Movement of the ring for each unit of the radius.
    pub(crate) gain: f64,
    pub(crate) turn: f64,
}
impl RoundGrip {
    /// Kinks from tracing curves are no corners to work with.
    pub(crate) fn visible(&self) -> bool {
        self.turn >= MIN_TURN
    }
    pub fn position(self, zoom: f64) -> Point {
        let far = self.side * 0.78 * (self.turn * 0.5).sin();
        let free = 19. / zoom + self.radius.max(0.) * self.gain;
        // A ring for a path may leave a small shape, but not cross to its other side.
        let far = if matches!(self.corner, RoundCorner::Path(_)) {
            f64::INFINITY
        } else {
            far
        };
        self.origin + self.axis * free.min(far)
    }
    pub(crate) fn new(corner: RoundCorner, [prev, at, next]: [Point; 3]) -> Option<Self> {
        let (a, b) = (at - prev, next - at);
        let side = a.hypot().min(b.hypot());
        if side < 1e-8 {
            return None;
        }
        let (u, v) = (a.normalize(), b.normalize());
        let axis = v - u;
        (axis.hypot() > 1e-5).then(|| Self {
            id: 0,
            corner,
            origin: at,
            axis: axis.normalize(),
            radius: 0.,
            limit: 0.,
            side,
            gain: 1.,
            turn: u.dot(v).clamp(-1., 1.).acos(),
        })
    }
    pub(crate) fn find(path: &BezPath, index: usize) -> Option<Self> {
        let (corner, _, radius) = LineCorner::source(path, index)?;
        let half = corner.max_radius * (corner.turn * 0.5).tan();
        Some(Self {
            id: 0,
            corner: RoundCorner::Path(index),
            origin: corner.point,
            axis: (corner.outgoing - corner.incoming).normalize(),
            radius,
            limit: corner.max_radius,
            side: half * 2.,
            gain: 1.,
            turn: corner.turn,
        })
    }
}
impl LineCorner {
    /// Recover a previous circular fillet only if its tangents intersect at
    /// equal distances and regenerating the arc reproduces both controls.
    pub(crate) fn source(
        path: &BezPath,
        index: usize,
    ) -> Option<(Self, std::borrow::Cow<'_, BezPath>, f64)> {
        use std::borrow::Cow;
        if let Some(corner) = Self::at(path, index) {
            return Some((corner, Cow::Borrowed(path), 0.));
        }
        let (corner, sharp, radius) =
            Self::straight_arc(path, index).or_else(|| Self::curved_arc(path, index))?;
        Some((corner, Cow::Owned(sharp), radius))
    }
    fn straight_arc(path: &BezPath, index: usize) -> Option<(Self, BezPath, f64)> {
        let el = path.elements();
        let a = el.get(index)?.end_point()?;
        let CurveTo(c, d, b) = *el.get(index + 1)? else {
            return None;
        };
        let (u, _, dist) = arc_tangents(CubicBez::new(a, c, d, b))?;
        let tolerance = (dist * 1e-6).max(1e-7);
        let tip = a + u * dist;
        let mut raw = el.to_vec();
        raw[index] = match raw[index] {
            MoveTo(_) => MoveTo(tip),
            LineTo(_) => LineTo(tip),
            _ => return None,
        };
        raw.remove(index + 1);
        let sharp = BezPath::from_vec(raw);
        let mut corner = Self::straight(&sharp, index)?;
        let radius = dist / (corner.turn * 0.5).tan();
        if !radius.is_finite() {
            return None;
        }
        // Rounding a neighbor can shorten the shared edge after this arc was
        // made. Allow the existing radius to shrink without a jump on re-grab.
        corner.max_radius = corner.max_radius.max(radius);
        let verify = corner.apply(&sharp, radius);
        let CurveTo(x, y, end) = verify.elements()[index + 1] else {
            return None;
        };
        if c.distance(x) > tolerance || d.distance(y) > tolerance || b.distance(end) > tolerance {
            return None;
        }
        Some((corner, sharp, radius))
    }
    /// A corner with a curve on at least one side.
    fn curved(path: &BezPath, index: usize) -> Option<Self> {
        let (ring, j) = Ring::at(path, index)?;
        let (before, after) = ring.around(j)?;
        if matches!((before, after), (PathSeg::Line(_), PathSeg::Line(_))) {
            return None;
        }
        Self::between(index, cubic(before), cubic(after))
    }
    fn between(index: usize, a: CubicBez, b: CubicBez) -> Option<Self> {
        let incoming = curve_direction(&a, 1.)?;
        let outgoing = curve_direction(&b, 0.)?;
        let turn = incoming.dot(outgoing).clamp(-1., 1.).acos();
        if !(MIN_TURN..PI - 1e-3).contains(&turn) {
            return None;
        }
        let size = a.p0.distance(a.p3).min(b.p0.distance(b.p3));
        let guess = size * 0.5 / (turn * 0.5).tan();
        if size.is_nan() || size < 1e-6 {
            return None;
        }
        let side = incoming.cross(outgoing).signum();
        // Follow the growing circle until it needs more than half of a side.
        let (mut radius, mut step) = (0., guess / 12.);
        let mut at = (1., 0.);
        for _ in 0..80 {
            if step < guess * 1e-4 {
                break;
            }
            match touch(&a, &b, side * (radius + step), at) {
                Some(next) if next.0 >= 0.5 && next.1 <= 0.5 => {
                    radius += step;
                    at = next
                }
                _ => step *= 0.5,
            }
        }
        (radius > 0.).then(|| Self {
            index,
            point: b.p0,
            incoming,
            outgoing,
            turn,
            closing_line: None,
            max_radius: radius,
            bend: Some(Box::new((a, b))),
        })
    }
    fn round_bend(
        &self,
        path: &BezPath,
        (a, b): &(CubicBez, CubicBez),
        radius: f64,
    ) -> Option<BezPath> {
        let side = self.incoming.cross(self.outgoing).signum();
        let mut at = (1., 0.);
        for k in 1..=24 {
            at = touch(a, b, side * radius * k as f64 / 24., at)?
        }
        let (start, end) = (a.eval(at.0), b.eval(at.1));
        let (u, v) = (curve_direction(a, at.0)?, curve_direction(b, at.1)?);
        let length = radius * (4. / 3.) * (u.dot(v).clamp(-1., 1.).acos() * 0.25).tan();
        let arc = CubicBez::new(start, start + u * length, end - v * length, end);
        let (mut ring, j) = Ring::at(path, self.index)?;
        let last = ring.before(j)?;
        ring.segs[last] = part(ring.segs[last], 0., at.0, None, Some(start));
        ring.segs[j] = part(ring.segs[j], at.1, 1., Some(end), None);
        ring.segs.insert(j, PathSeg::Cubic(arc));
        Some(ring.build(path))
    }
    /// A Bézier curve goes on beyond its ends. Both sides of an arc therefore
    /// still lead to the corner that it replaced.
    fn curved_arc(path: &BezPath, index: usize) -> Option<(Self, BezPath, f64)> {
        let (mut ring, j) = Ring::at(path, index)?;
        let PathSeg::Cubic(arc) = ring.segs[j] else {
            return None;
        };
        let after = ring.after(j)?;
        let before = ring.before(j)?;
        if before == after {
            return None;
        }
        let (a, b) = (cubic(ring.segs[before]), cubic(ring.segs[after]));
        let (u, v, dist) = arc_tangents(arc)?;
        let bend = u.dot(v).clamp(-1., 1.).acos();
        let radius = dist / (bend * 0.5).tan();
        let length = radius * (4. / 3.) * (bend * 0.25).tan();
        let tolerance = (dist * 1e-5).max(1e-6);
        let smooth = |x: Vec2, y: Vec2| x.dot(y) > 0. && x.cross(y).abs() < 1e-5;
        if arc.p1.distance(arc.p0 + u * length) > tolerance
            || arc.p2.distance(arc.p3 - v * length) > tolerance
            || !smooth(curve_direction(&a, 1.)?, u)
            || !smooth(curve_direction(&b, 0.)?, v)
        {
            return None;
        }
        let (t, s) = meet(&a, &b, dist)?;
        let tip = a.eval(t);
        ring.segs[before] = part(ring.segs[before], 0., t, None, Some(tip));
        ring.segs[after] = part(ring.segs[after], s, 1., Some(tip), None);
        ring.segs.remove(j);
        let sharp = ring.build(path);
        let mut corner = Self::curved(&sharp, index)?;
        // Round shapes have arcs, too, but their sides do not form a corner.
        if corner.turn < bend * 0.3 {
            return None;
        }
        corner.max_radius = corner.max_radius.max(radius);
        let bend = corner.bend.as_deref()?;
        let again = Ring::at(&corner.round_bend(&sharp, bend, radius)?, index)?
            .0
            .segs[j];
        let again = again.to_cubic();
        (again.p0.distance(arc.p0) < tolerance * 10. && again.p3.distance(arc.p3) < tolerance * 10.)
            .then_some((corner, sharp, radius))
    }
}
/// Smaller kinks between curves come from tracing and are no corners.
const MIN_TURN: f64 = 8. * PI / 180.;

/// Directions at both ends of an arc and the distance to where they cross.
fn arc_tangents(arc: CubicBez) -> Option<(Vec2, Vec2, f64)> {
    let (a, b) = (arc.p0, arc.p3);
    let (u, v) = (arc.p1 - a, b - arc.p2);
    if u.hypot() < 1e-8 || v.hypot() < 1e-8 {
        return None;
    }
    let (u, v) = (u.normalize(), v.normalize());
    let det = u.cross(v);
    if det.abs() < 1e-6 {
        return None;
    }
    let dist = (b - a).cross(v) / det;
    let other = u.cross(b - a) / det;
    (dist > 0. && (dist - other).abs() <= (dist * 1e-6).max(1e-7)).then_some((u, v, dist))
}
/// Moves evenly along straight segments, unlike the conversion of kurbo.
fn cubic(seg: PathSeg) -> CubicBez {
    match seg {
        PathSeg::Line(l) => CubicBez::new(
            l.p0,
            l.p0.lerp(l.p1, 1. / 3.),
            l.p0.lerp(l.p1, 2. / 3.),
            l.p1,
        ),
        _ => seg.to_cubic(),
    }
}
/// Unit tangent, also where a handle has no length.
fn curve_direction(c: &CubicBez, t: f64) -> Option<Vec2> {
    let v = c.deriv().eval(t).to_vec2();
    let size = c.p0.distance(c.p3) + c.p1.distance(c.p2);
    let v = if v.hypot() > size * 1e-6 {
        v
    } else if t < 0.5 {
        [c.p2, c.p3]
            .into_iter()
            .map(|p| p - c.p0)
            .find(|v| v.hypot() > size * 1e-6)?
    } else {
        [c.p1, c.p0]
            .into_iter()
            .map(|p| c.p3 - p)
            .find(|v| v.hypot() > size * 1e-6)?
    };
    (v.hypot() > 1e-12).then(|| v.normalize())
}
fn solve2(x: Vec2, y: Vec2, z: Vec2) -> Option<(f64, f64)> {
    let det = x.cross(y);
    (det.abs() > 1e-12 * x.hypot() * y.hypot()).then(|| (z.cross(y) / det, x.cross(z) / det))
}
/// Parameters where a circle on the inside touches both curves. The sign of the
/// radius chooses the side.
fn touch(a: &CubicBez, b: &CubicBez, radius: f64, start: (f64, f64)) -> Option<(f64, f64)> {
    let (mut t, mut s) = start;
    let size = a.p0.distance(a.p3) + b.p0.distance(b.p3);
    let side = |c: &CubicBez, t: f64| {
        let v = c.deriv().eval(t).to_vec2();
        let speed = v.hypot().max(size * 1e-9);
        let u = curve_direction(c, t)?;
        let bend = v.cross(c.deriv().deriv().eval(t).to_vec2()) / (speed * speed);
        let center = c.eval(t) + Vec2::new(-u.y, u.x) * radius;
        Some((center, u * (speed - radius * bend), speed - radius * bend))
    };
    for _ in 0..30 {
        let (p, u, _) = side(a, t)?;
        let (q, v, _) = side(b, s)?;
        let gap = q - p;
        if gap.hypot() < size * 1e-13 {
            break;
        }
        let (dt, ds) = solve2(u, -v, gap)?;
        t += dt.clamp(-0.2, 0.2);
        s += ds.clamp(-0.2, 0.2);
        if !(-0.2..=1.2).contains(&t) || !(-0.2..=1.2).contains(&s) {
            return None;
        }
    }
    let (p, _, free) = side(a, t)?;
    let (q, _, room) = side(b, s)?;
    // A circle that is larger than the bend of a side would cut through it.
    (p.distance(q) < size * 1e-9 && free > 0. && room > 0.).then_some((t, s))
}
/// Where the continuation of one curve meets the start of another, traced back.
fn meet(a: &CubicBez, b: &CubicBez, dist: f64) -> Option<(f64, f64)> {
    let speed = |c: &CubicBez, t: f64| c.deriv().eval(t).to_vec2().hypot().max(1e-9);
    let mut t = 1. + (dist / speed(a, 1.)).min(1.5);
    let mut s = -(dist / speed(b, 0.)).min(1.5);
    let size = a.p0.distance(a.p3) + b.p0.distance(b.p3);
    for _ in 0..40 {
        let gap = b.eval(s) - a.eval(t);
        if gap.hypot() < size * 1e-13 {
            break;
        }
        let (dt, ds) = solve2(
            a.deriv().eval(t).to_vec2(),
            -b.deriv().eval(s).to_vec2(),
            gap,
        )?;
        t += dt.clamp(-0.3, 0.3);
        s += ds.clamp(-0.3, 0.3);
        if !(0.8..6.).contains(&t) || !(-5. ..0.2).contains(&s) {
            return None;
        }
    }
    (a.eval(t).distance(b.eval(s)) < size * 1e-9 && t > 1. && s < 0.).then_some((t, s))
}
/// Part of a segment, or its continuation, with exact ends.
fn part(seg: PathSeg, from: f64, to: f64, start: Option<Point>, end: Option<Point>) -> PathSeg {
    match seg {
        PathSeg::Line(l) => {
            PathSeg::Line(kurbo::Line::new(start.unwrap_or(l.p0), end.unwrap_or(l.p1)))
        }
        _ => {
            let c = seg.to_cubic();
            let mut c = c.subsegment(from..to);
            c.p0 = start.unwrap_or(c.p0);
            c.p3 = end.unwrap_or(c.p3);
            PathSeg::Cubic(c)
        }
    }
}
/// One contour as a list of segments. Segment k starts at the k-th anchor.
struct Ring {
    segs: Vec<PathSeg>,
    closed: bool,
    first: usize,
    end: usize,
}
impl Ring {
    fn at(path: &BezPath, index: usize) -> Option<(Self, usize)> {
        let el = path.elements();
        el.get(index)?.end_point()?;
        let (first, last, joined) = contour(el, index);
        let closed = matches!(el.get(last + 1), Some(ClosePath));
        if last <= first || (index == last && joined) {
            return None;
        }
        let mut segs: Vec<_> = (first + 1..=last).map_while(|k| path.get_seg(k)).collect();
        if closed && !joined {
            segs.push(PathSeg::Line(kurbo::Line::new(
                el[last].end_point()?,
                el[first].end_point()?,
            )))
        }
        let j = index - first;
        (j < segs.len()).then_some((
            Self {
                segs,
                closed,
                first,
                end: last + 1 + usize::from(closed),
            },
            j,
        ))
    }
    fn before(&self, j: usize) -> Option<usize> {
        j.checked_sub(1)
            .or(self.closed.then(|| self.segs.len() - 1))
            .filter(|&k| k != j)
    }
    fn after(&self, j: usize) -> Option<usize> {
        if j + 1 < self.segs.len() {
            Some(j + 1)
        } else {
            self.closed.then_some(0)
        }
    }
    fn around(&self, j: usize) -> Option<(PathSeg, PathSeg)> {
        Some((self.segs[self.before(j)?], self.segs[j]))
    }
    fn build(&self, path: &BezPath) -> BezPath {
        let el = path.elements();
        let mut out = el[..self.first].to_vec();
        out.push(MoveTo(self.segs[0].start()));
        let count = self.segs.len();
        for (k, s) in self.segs.iter().enumerate() {
            // Closing the path draws this line.
            if self.closed && k + 1 == count && matches!(s, PathSeg::Line(_)) {
                break;
            }
            out.push(s.as_path_el())
        }
        if self.closed {
            out.push(ClosePath)
        }
        out.extend_from_slice(&el[self.end..]);
        BezPath::from_vec(out)
    }
}

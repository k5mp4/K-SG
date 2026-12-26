//! Fit fewer cubic segments to an outline, one anchor at a time.
use super::*;
use kurbo::{CubicBez, ParamCurve, ParamCurveArclen, ParamCurveDeriv, PathSeg};
use std::collections::BTreeSet;

const MAX_ANCHORS: usize = 4000;

/// Least-squares cubic through both ends with fixed unit tangents, both
/// pointing forward. Returns the largest distance of the samples from it.
pub(crate) fn fit(p: &[Point], start: Vec2, end: Vec2) -> (CubicBez, f64) {
    let (a, b) = (p[0], p[p.len() - 1]);
    let mut u = vec![0.; p.len()];
    for i in 1..p.len() {
        u[i] = u[i - 1] + p[i].distance(p[i - 1])
    }
    let length = u[p.len() - 1];
    if length <= 0. {
        return (CubicBez::new(a, a, b, b), 0.);
    }
    u.iter_mut().for_each(|v| *v /= length);
    let mut best: Option<(CubicBez, f64)> = None;
    for _ in 0..10 {
        let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0., 0., 0., 0., 0.);
        for (&q, &t) in p.iter().zip(&u) {
            let s = 1. - t;
            let (near, far) = (s * s * (1. + 2. * t), t * t * (1. + 2. * s));
            let (f, g) = (start * (3. * s * s * t), end * (-3. * s * t * t));
            let rest = q.to_vec2() - a.to_vec2() * near - b.to_vec2() * far;
            c00 += f.dot(f);
            c01 += f.dot(g);
            c11 += g.dot(g);
            x0 += f.dot(rest);
            x1 += g.dot(rest);
        }
        let det = c00 * c11 - c01 * c01;
        let mut arms = ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det);
        let usable = |v: f64| v > length * 1e-3 && v < length * 1.5;
        // Parallel tangents and nearly straight runs leave the arms undefined.
        if det <= 1e-12 * c00 * c11 || !usable(arms.0) || !usable(arms.1) {
            arms = (length / 3., length / 3.)
        }
        let c = CubicBez::new(a, a + start * arms.0, b - end * arms.1, b);
        let (d1, d2) = (c.deriv(), c.deriv().deriv());
        let mut error: f64 = 0.;
        for (&q, t) in p.iter().zip(&mut u) {
            for _ in 0..2 {
                let gap = c.eval(*t) - q;
                let (v, w) = (d1.eval(*t).to_vec2(), d2.eval(*t).to_vec2());
                let slope = v.dot(v) + gap.dot(w);
                if slope > 0. {
                    *t = (*t - gap.dot(v) / slope).clamp(0., 1.)
                }
            }
            error = error.max(c.eval(*t).distance(q))
        }
        if best.is_none_or(|(_, e)| error < e) {
            best = Some((c, error))
        }
    }
    best.unwrap()
}

/// An anchor between two segments.
struct Joint {
    at: Point,
    /// Shared direction. Corners and free ends have none and always stay.
    tangent: Option<Vec2>,
    /// The tangent was guessed from straight facets of a former curve.
    facet: bool,
    fixed: bool,
}
struct Contour {
    item: usize,
    closed: bool,
    segs: Vec<PathSeg>,
    /// Points of each segment, without its end.
    samples: Vec<Vec<Point>>,
    joints: Vec<Joint>,
    limit: f64,
}
fn unit(v: Vec2) -> Option<Vec2> {
    let n = v.hypot();
    (n > 1e-12).then(|| v / n)
}
/// Forward direction at one end, also when a handle has no length.
fn direction(s: &PathSeg, at_end: bool) -> Vec2 {
    let c = s.to_cubic();
    let size = c.p0.distance(c.p1) + c.p1.distance(c.p2) + c.p2.distance(c.p3);
    let candidates = if at_end {
        [c.p3 - c.p2, c.p3 - c.p1, c.p3 - c.p0]
    } else {
        [c.p1 - c.p0, c.p2 - c.p0, c.p3 - c.p0]
    };
    candidates
        .into_iter()
        .find(|v| v.hypot() > size * 1e-6)
        .and_then(unit)
        .unwrap_or(Vec2::new(1., 0.))
}
impl Joint {
    fn new(a: &PathSeg, b: &PathSeg, locked: bool) -> Self {
        let (u, v) = (direction(a, true), direction(b, false));
        let turn = u.cross(v).atan2(u.dot(v)).abs().to_degrees();
        let line = |s: &PathSeg| match s {
            PathSeg::Line(l) => Some(l.p0.distance(l.p1)),
            _ => None,
        };
        let (tangent, facet) = match (line(a), line(b)) {
            // Many small turns between lines describe a curve. Follow the
            // circle through the three points, unless one line is much longer.
            (Some(x), Some(y)) if turn < 20. => {
                let t = if x > y * 4. {
                    u
                } else if y > x * 4. {
                    v
                } else {
                    u * y + v * x
                };
                (unit(t), turn > 0.01)
            }
            (Some(_), None) if turn < 3. => (Some(u), false),
            (None, Some(_)) if turn < 3. => (Some(v), false),
            (None, None) if turn < 3. => (unit(u + v), false),
            _ => (None, false),
        };
        Self {
            at: b.start(),
            tangent,
            facet,
            fixed: locked || tangent.is_none(),
        }
    }
    fn end(at: Point) -> Self {
        Self {
            at,
            tangent: None,
            facet: false,
            fixed: true,
        }
    }
}
impl Contour {
    fn new(item: usize, segs: Vec<PathSeg>, closed: bool, locked: &[Point], limit: f64) -> Self {
        let n = segs.len();
        let is_locked = |p: Point| locked.iter().any(|q| q.distance(p) < limit * 1e-4);
        let mut joints: Vec<_> = (0..n)
            .map(|i| {
                if i == 0 && !closed {
                    Joint::end(segs[0].start())
                } else {
                    let p = segs[i].start();
                    Joint::new(&segs[(i + n - 1) % n], &segs[i], is_locked(p))
                }
            })
            .collect();
        if !closed {
            joints.push(Joint::end(segs[n - 1].end()))
        }
        let lengths: Vec<_> = segs.iter().map(|s| s.arclen(limit * 0.01)).collect();
        let total: f64 = lengths.iter().sum();
        let samples = segs
            .iter()
            .zip(&lengths)
            .map(|(s, length)| {
                let count = (length / total * 96.).ceil().clamp(3., 24.) as usize;
                (0..count)
                    .map(|k| s.eval(k as f64 / count as f64))
                    .collect()
            })
            .collect();
        Self {
            item,
            closed,
            segs,
            samples,
            joints,
            limit,
        }
    }
    /// Direction at a joint, for the segment that leaves or enters it.
    fn tangent(&self, joint: usize, entering: bool) -> Vec2 {
        if let Some(t) = self.joints[joint].tangent {
            return t;
        }
        let n = self.segs.len();
        let k = if entering { (joint + n - 1) % n } else { joint };
        let v = direction(&self.segs[k], entering);
        let other = if entering {
            k
        } else {
            (k + 1) % self.joints.len()
        };
        // A chord of a circle makes the same angle with both end tangents.
        match &self.joints[other] {
            Joint {
                tangent: Some(t),
                facet: true,
                ..
            } if matches!(self.segs[k], PathSeg::Line(_)) => v * (2. * v.dot(*t)) - *t,
            _ => v,
        }
    }
    /// Replace the segments between two joints. `from == to` means all of them.
    fn run(&self, from: usize, to: usize) -> (PathSeg, f64) {
        let n = self.segs.len();
        let mut points = Vec::new();
        let mut k = from;
        loop {
            points.extend_from_slice(&self.samples[k % n]);
            k += 1;
            if k % n == to % n {
                break;
            }
        }
        let end = self.joints[to].at;
        let stride = points.len().div_ceil(96);
        points = points.into_iter().step_by(stride).collect();
        points.push(end);
        let (u, v) = (self.tangent(from, false), self.tangent(to, true));
        let chord = end - points[0];
        let flat = chord.hypot() * 1e-6;
        let straight = unit(chord).is_some_and(|c| {
            c.dot(u) > 1. - 1e-7
                && c.dot(v) > 1. - 1e-7
                && points
                    .iter()
                    .all(|p| (*p - points[0]).cross(c).abs() < flat)
        });
        if straight {
            return (PathSeg::Line(kurbo::Line::new(points[0], end)), 0.);
        }
        let (c, error) = fit(&points, u, v);
        (PathSeg::Cubic(c), error)
    }
    fn build(&self, removed: &BTreeSet<usize>, path: &mut BezPath) {
        let kept: Vec<_> = (0..self.joints.len())
            .filter(|j| !removed.contains(j))
            .collect();
        path.move_to(self.joints[kept[0]].at);
        let count = if self.closed {
            kept.len()
        } else {
            kept.len() - 1
        };
        for i in 0..count {
            let (a, b) = (kept[i], kept[(i + 1) % kept.len()]);
            let single = (a + 1) % self.segs.len() == b % self.segs.len();
            // A facet left alone beside fitted curves would show as a kink.
            let facet = matches!(self.segs[a], PathSeg::Line(_))
                && (self.joints[a].facet || self.joints[b].facet)
                && !removed.is_empty();
            let s = if single && !facet {
                self.segs[a]
            } else {
                self.run(a, b).0
            };
            let last = self.closed && i + 1 == count;
            match s {
                // Closing the path draws the last line.
                PathSeg::Line(_) if last => (),
                PathSeg::Line(l) => path.line_to(l.p1),
                PathSeg::Quad(q) => path.quad_to(q.p1, q.p2),
                PathSeg::Cubic(c) => path.curve_to(c.p1, c.p2, c.p3),
            }
        }
        if self.closed {
            path.close_path()
        }
    }
}

pub fn anchor_count(path: &BezPath) -> usize {
    curve_handles(path)
        .iter()
        .filter(|h| h.origin.is_none())
        .count()
}

/// The order in which anchors can disappear, least visible first.
pub(crate) struct Ladder {
    pub items: Vec<(Id, BezPath)>,
    contours: Vec<Contour>,
    /// Contour, joint and the largest error so far relative to its item.
    order: Vec<(usize, usize, f64)>,
    count: usize,
}
impl Ladder {
    /// Outlines with the locked anchors that must remain.
    pub fn new(items: Vec<(Id, BezPath, Vec<Point>)>) -> Option<Self> {
        let count = items.iter().map(|i| anchor_count(&i.1)).sum();
        if count > MAX_ANCHORS {
            return None;
        }
        let mut contours = Vec::new();
        for (item, (_, path, locked)) in items.iter().enumerate() {
            let b = kurbo::Shape::bounding_box(path);
            let limit = b.width().max(b.height());
            let el = path.elements();
            let mut start = 0;
            while start < el.len() {
                let end = (start + 1..el.len())
                    .find(|&i| matches!(el[i], PathEl::MoveTo(_)))
                    .unwrap_or(el.len());
                let segs: Vec<_> = (start + 1..end)
                    .filter_map(|i| path.get_seg(i))
                    .filter(|s| {
                        let c = s.to_cubic();
                        [c.p1, c.p2, c.p3]
                            .iter()
                            .any(|p| p.distance(c.p0) > limit * 1e-9)
                    })
                    .collect();
                let closed = el[start..end].contains(&PathEl::ClosePath);
                if !segs.is_empty() {
                    contours.push(Contour::new(item, segs, closed, locked, limit))
                }
                start = end;
            }
        }
        let mut result = Self {
            items: items.into_iter().map(|(id, p, _)| (id, p)).collect(),
            contours,
            order: vec![],
            count,
        };
        result.rank();
        Some(result)
    }
    fn rank(&mut self) {
        struct Entry {
            contour: usize,
            joint: usize,
            before: usize,
            after: usize,
            cost: f64,
        }
        // Each contour keeps its own ring of remaining joints.
        let mut rings: Vec<Vec<Option<Entry>>> = Vec::new();
        let mut left = Vec::new();
        for (k, c) in self.contours.iter().enumerate() {
            let n = c.joints.len();
            left.push(n);
            rings.push(
                (0..n)
                    .map(|j| {
                        Some(Entry {
                            contour: k,
                            joint: j,
                            before: (j + n - 1) % n,
                            after: (j + 1) % n,
                            cost: f64::INFINITY,
                        })
                    })
                    .collect(),
            );
        }
        let cost = |c: &Contour, e: &Entry| {
            if c.joints[e.joint].fixed || e.before == e.after {
                f64::INFINITY
            } else {
                c.run(e.before, e.after).1 / c.limit
            }
        };
        for e in rings.iter_mut().flatten().flatten() {
            e.cost = cost(&self.contours[e.contour], e)
        }
        let mut worst: f64 = 0.;
        loop {
            let next = rings
                .iter()
                .flatten()
                .flatten()
                .filter(|e| left[e.contour] > 2)
                .min_by(|a, b| a.cost.total_cmp(&b.cost));
            // Beyond this the result no longer resembles the shape.
            let Some(e) = next.filter(|e| e.cost < 0.03) else {
                break;
            };
            let (k, j, before, after) = (e.contour, e.joint, e.before, e.after);
            worst = worst.max(e.cost);
            self.order.push((k, j, worst));
            left[k] -= 1;
            rings[k][j] = None;
            let c = &self.contours[k];
            if let Some(e) = &mut rings[k][before] {
                e.after = after;
                e.cost = cost(c, e)
            }
            if let Some(e) = &mut rings[k][after] {
                e.before = before;
                e.cost = cost(c, e)
            }
        }
    }
    /// Number of anchors after every step with at most this relative error.
    pub fn count_within(&self, error: f64) -> usize {
        self.count - self.order.iter().take_while(|s| s.2 <= error).count()
    }
    /// Outlines with about this many anchors in total. None keeps the source.
    pub fn at(&self, count: usize) -> Option<Vec<BezPath>> {
        let steps = self.count.saturating_sub(count).min(self.order.len());
        if steps == 0 {
            return None;
        }
        let mut removed = vec![BTreeSet::new(); self.contours.len()];
        for &(k, j, _) in &self.order[..steps] {
            removed[k].insert(j);
        }
        let mut paths = vec![BezPath::new(); self.items.len()];
        let mut touched = vec![false; self.items.len()];
        for (c, removed) in self.contours.iter().zip(&removed) {
            touched[c.item] |= !removed.is_empty();
            c.build(removed, &mut paths[c.item])
        }
        for (k, path) in paths.iter_mut().enumerate() {
            if !touched[k] {
                *path = self.items[k].1.clone()
            }
        }
        Some(paths)
    }
}

/// |x|^n + |y|^n = 1 in as few cubics as its curvature needs.
pub(crate) fn superellipse(n: f64, r: Rect) -> BezPath {
    let map = |p: Point| r.center() + Vec2::new(p.x * r.width() * 0.5, p.y * r.height() * 0.5);
    let mut path = BezPath::new();
    path.move_to(map(Point::new(1., 0.)));
    if n <= 1. {
        for p in [(0., 1.), (-1., 0.), (0., -1.)] {
            path.line_to(map(p.into()))
        }
        path.close_path();
        return path;
    }
    // From the right end to the diagonal. Symmetry gives the other seven parts.
    let diagonal = 0.5_f64.powf(n.recip());
    let at = |y: f64| Point::new((1. - y.powf(n)).powf(n.recip()), y);
    let slope = |y: f64| {
        let v = Vec2::new(-(y / at(y).x).powf(n - 1.), 1.);
        v / v.hypot()
    };
    let mut part: Vec<CubicBez> = Vec::new();
    let mut stack = vec![(0., diagonal, 0)];
    while let Some((a, b, depth)) = stack.pop() {
        let points: Vec<_> = (0..=32)
            .map(|i| at(a + (b - a) * f64::from(i) / 32.))
            .collect();
        let (c, error) = fit(&points, slope(a), slope(b));
        if error > 1e-4 && depth < 8 {
            let middle = (a + b) * 0.5;
            stack.push((middle, b, depth + 1));
            stack.push((a, middle, depth + 1));
        } else {
            part.push(c)
        }
    }
    for quarter in 0..4 {
        let turn = |p: Point| match quarter {
            0 => p,
            1 => Point::new(-p.y, p.x),
            2 => Point::new(-p.x, -p.y),
            _ => Point::new(p.y, -p.x),
        };
        let mirror = |p: Point| turn(Point::new(p.y, p.x));
        for c in &part {
            path.curve_to(map(turn(c.p1)), map(turn(c.p2)), map(turn(c.p3)))
        }
        for c in part.iter().rev() {
            path.curve_to(map(mirror(c.p2)), map(mirror(c.p1)), map(mirror(c.p0)))
        }
    }
    path.close_path();
    path
}

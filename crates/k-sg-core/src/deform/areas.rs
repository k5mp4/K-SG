//! Effects that need more than a mapping of the plane: moving the sides between
//! anchors, growing an area, copies, and the sides of a block.
use super::*;
use crate::appearance::{Contours, contours, overlay, polygons};
use crate::metaball::{oriented, ring_area};
use crate::simplify::fit;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::simplify::SimplifyShape,
};
use kurbo::Shape;

/// Contours as segments that know whether they end between two anchors.
fn runs(layer: &Layer) -> Vec<(Vec<(PathSeg, bool)>, bool)> {
    let mut out: Vec<(Vec<(PathSeg, bool)>, bool)> = Vec::new();
    let (mut start, mut last) = (Point::ZERO, Point::ZERO);
    for (&el, &soft) in layer.path.elements().iter().zip(&layer.soft) {
        let seg = match el {
            PathEl::MoveTo(p) => {
                (start, last) = (p, p);
                out.push((vec![], false));
                continue;
            }
            PathEl::LineTo(p) => PathSeg::Line(kurbo::Line::new(last, p)),
            PathEl::QuadTo(a, p) => PathSeg::Quad(kurbo::QuadBez::new(last, a, p)),
            PathEl::CurveTo(a, b, p) => PathSeg::Cubic(CubicBez::new(last, a, b, p)),
            PathEl::ClosePath => {
                if let Some((segs, closed)) = out.last_mut() {
                    if last != start {
                        segs.push((PathSeg::Line(kurbo::Line::new(last, start)), false))
                    }
                    *closed = true
                }
                last = start;
                continue;
            }
        };
        last = seg.end();
        if let Some((segs, _)) = out.last_mut() {
            segs.push((seg, soft))
        }
    }
    out
}
/// Anchors stay, and the middle between two of them moves away from the center
/// or towards it.
pub(super) fn pucker(layer: &Layer, center: Point, amount: f64, tolerance: f64) -> Layer {
    use std::f64::consts::PI;
    let strength = amount * 0.75;
    let mut out = Layer::default();
    for (segs, closed) in runs(layer) {
        let Some((first, _)) = segs.first() else {
            continue;
        };
        out.push(PathEl::MoveTo(first.start()), false);
        for run in segs.split_inclusive(|(_, soft)| !soft) {
            let lengths: Vec<f64> = run.iter().map(|(s, _)| s.arclen(tolerance)).collect();
            let total = lengths.iter().sum::<f64>().max(1e-12);
            let mut before = 0.;
            for (k, ((seg, soft), own)) in run.iter().zip(&lengths).enumerate() {
                let cubic = seg.to_cubic();
                // How far along the way between the anchors, as half a turn.
                let place = |t: f64| {
                    let part = if t <= 0. {
                        0.
                    } else if t >= 1. {
                        *own
                    } else {
                        cubic.subsegment(0.0..t).arclen(tolerance)
                    };
                    PI * (before + part) / total
                };
                let last = k + 1 == run.len();
                let at = |t: f64| {
                    if t <= 0. && k == 0 {
                        return seg.start();
                    }
                    if t >= 1. && last {
                        return seg.end();
                    }
                    let p = cubic.eval(t);
                    center + (p - center) * (1. + strength * place(t).sin())
                };
                let tangent = |t: f64| {
                    let v = cubic.deriv().eval(t).to_vec2();
                    let (sin, cos) = place(t).sin_cos();
                    let speed = v.hypot() * PI / total;
                    v * (1. + strength * sin) + (cubic.eval(t) - center) * (strength * cos * speed)
                };
                let fit = Fit {
                    at: &at,
                    tangent: &tangent,
                    tolerance,
                    soft: *soft,
                };
                fit.part(0., 1., 0, u32::from(run.len() == 1), &mut out);
                before += own
            }
        }
        if closed {
            out.push(PathEl::ClosePath, false)
        }
    }
    out
}

/// Curves are followed much closer than they are shown, so that short edges of
/// a curve can be told from corners afterwards.
pub(super) fn fine(path: &BezPath) -> f64 {
    let b = path.bounding_box();
    (b.width().max(b.height()) * 2.5e-6).clamp(1e-7, 0.0025)
}
/// Turn polygons that came from curves back into few curves. Much faster than
/// ranking every point, because it runs on each step of a drag.
pub(super) fn curves(data: &Contours) -> BezPath {
    let mut out = BezPath::new();
    let mut extent: Option<Rect> = None;
    for p in data.iter().flatten() {
        let p = Point::new(p[0], p[1]);
        let b = Rect::from_points(p, p);
        extent = Some(extent.map_or(b, |e| e.union(b)))
    }
    let Some(extent) = extent else {
        return out;
    };
    let size = extent.width().max(extent.height());
    for ring in data {
        trace_ring(ring, size, &mut out)
    }
    out
}
fn trace_ring(ring: &[[f64; 2]], size: f64, out: &mut BezPath) {
    let mut p: Vec<Point> = ring.iter().map(|p| Point::new(p[0], p[1])).collect();
    p.dedup_by(|a, b| a.distance(*b) < size * 1e-8);
    while p.len() > 1 && p[0].distance(p[p.len() - 1]) < size * 1e-8 {
        p.pop();
    }
    // Crossings leave points on straight edges.
    let m = p.len();
    let mut k = 0;
    let all = p.clone();
    p.retain(|&q| {
        let (a, b) = (all[(k + m - 1) % m], all[(k + 1) % m]);
        k += 1;
        let side = b - a;
        (q - a).cross(side).abs() > side.hypot() * size * 1e-9 || (q - a).dot(b - q) < 0.
    });
    let n = p.len();
    if n < 3 {
        return;
    }
    let edge = |k: usize| p[(k + 1) % n] - p[k % n];
    let lengths: Vec<f64> = (0..n).map(|k| edge(k).hypot()).collect();
    // The turn at the start of each edge.
    let turns: Vec<f64> = (0..n)
        .map(|k| {
            let (a, b) = (edge(k + n - 1), edge(k));
            a.cross(b).atan2(a.dot(b)).abs()
        })
        .collect();
    // An edge of a curve never rises this far over its chord.
    let rise = size * 8. * 4e-5;
    let corner = |k: usize| {
        let near = lengths[k].min(lengths[(k + n - 1) % n]);
        // Where two curves cross, the edges may be cut short.
        let around = turns[(k + n - 1) % n].max(turns[(k + 1) % n]);
        turns[k] > 0.5 || turns[k] * near > rise || (turns[k] > 0.05 && turns[k] > around * 3.)
    };
    let line = |k: usize| {
        let turn = turns[k].min(turns[(k + 1) % n]);
        lengths[k] * turn > rise || (corner(k) && corner((k + 1) % n))
    };
    let mut stops: Vec<usize> = (0..n)
        .filter(|&k| corner(k) || line(k) || line((k + n - 1) % n))
        .collect();
    if stops.is_empty() {
        // A smooth ring gets its anchors where it reaches furthest.
        for key in [Vec2::new(0., -1.), Vec2::new(1., 0.)] {
            for sign in [1., -1.] {
                let far = |k: &usize| p[*k].to_vec2().dot(key) * sign;
                stops.extend((0..n).max_by(|a, b| far(a).total_cmp(&far(b))))
            }
        }
        stops.sort_unstable();
        stops.dedup()
    }
    // The direction of the circle through a point and its neighbors.
    let along = |k: usize| {
        let (a, b) = ((k + n - 1) % n, k % n);
        (edge(a) / lengths[a].powi(2) + edge(b) / lengths[b].powi(2)).normalize()
    };
    out.move_to(p[stops[0]]);
    for (i, &from) in stops.iter().enumerate() {
        let to = stops.get(i + 1).copied().unwrap_or(stops[0] + n);
        if to == from + 1 {
            if i + 1 < stops.len() {
                out.line_to(p[to])
            } else if !line(from) {
                out.line_to(p[to % n])
            }
            continue;
        }
        let points: Vec<Point> = (from..=to).map(|k| p[k % n]).collect();
        let tangent = |k: usize, end: bool| {
            let k = k % n;
            let before = (k + n - 1) % n;
            if line(before) && !corner(k) {
                return edge(before).normalize();
            }
            if line(k) && !corner(k) {
                return edge(k).normalize();
            }
            if !corner(k) {
                return along(k);
            }
            // Continue the bend of the first or last three points.
            let m = points.len();
            let (a, b, c) = if end {
                (points[m - 1], points[m - 2], points[m - 3])
            } else {
                (points[0], points[1], points[2])
            };
            let near = (b - a).normalize();
            let next = (c - b).normalize();
            let v = (near + (near - next) * (a.distance(b) / a.distance(c))).normalize();
            if end { -v } else { v }
        };
        let (start, end) = (tangent(from, false), tangent(to, true));
        let whole = Trace {
            points: &points,
            along: &|k| along(from + k),
            error: size * 1.2e-4,
        };
        whole.part(0, points.len() - 1, start, end, out)
    }
    out.close_path()
}
struct Trace<'a, F> {
    points: &'a [Point],
    along: &'a F,
    error: f64,
}
impl<F: Fn(usize) -> Vec2> Trace<'_, F> {
    fn part(&self, a: usize, b: usize, start: Vec2, end: Vec2, out: &mut BezPath) {
        const MANY: usize = 24;
        let m = b - a;
        // Even steps also check the middle of long edges.
        let run = &self.points[a..=b];
        let total: f64 = run.windows(2).map(|w| w[0].distance(w[1])).sum();
        let mut sample = vec![run[0]];
        let (mut before, mut next) = (0., 1);
        for w in run.windows(2) {
            let length = w[0].distance(w[1]);
            while next < MANY && total * next as f64 / MANY as f64 <= before + length {
                let at = total * next as f64 / MANY as f64 - before;
                sample.push(w[0].lerp(w[1], at / length));
                next += 1
            }
            before += length
        }
        sample.push(run[m]);
        let (curve, error) = fit(&sample, start, end);
        if m < 2 {
            // The curve was already as good as straight here.
            let side = curve.p3 - curve.p0;
            let off = |p: Point| (p - curve.p0).cross(side).abs() / side.hypot();
            if off(curve.p1).max(off(curve.p2)) > self.error {
                out.line_to(curve.p3);
                return;
            }
        }
        if m < 2 || error <= self.error {
            out.curve_to(curve.p1, curve.p2, curve.p3);
            return;
        }
        let mid = (a + b) / 2;
        let v = (self.along)(mid);
        self.part(a, mid, start, v, out);
        self.part(mid, b, v, end, out)
    }
}
fn size(data: &Contours) -> f64 {
    data.iter().map(|r| ring_area(r)).sum::<f64>().abs()
}
/// Move every edge to its side. What the raw outline goes around at least once
/// is the result, because loops at tight bends run backwards.
fn shifted(data: &Contours, distance: f64, round: bool, tolerance: f64) -> Contours {
    let sign = data.iter().map(|r| ring_area(r)).sum::<f64>().signum();
    let mut raw = Contours::new();
    for ring in data {
        let mut p: Vec<Point> = ring.iter().map(|p| Point::new(p[0], p[1])).collect();
        if sign < 0. {
            p.reverse()
        }
        p.dedup();
        while p.len() > 1 && p.first() == p.last() {
            p.pop();
        }
        let n = p.len();
        if n < 3 {
            continue;
        }
        let out = |k: usize| {
            let v = (p[(k + 1) % n] - p[k % n]).normalize();
            Vec2::new(v.y, -v.x)
        };
        let mut moved = Vec::with_capacity(n * 2);
        for (k, &at) in p.iter().enumerate() {
            let (a, b) = (out(k + n - 1), out(k));
            let turn = a.cross(b).atan2(a.dot(b));
            let mut add = |v: Vec2| {
                let q = at + v * distance;
                moved.push([q.x, q.y])
            };
            let open = turn * distance > 0.;
            // Tips narrower than this are cut, or they would reach too far.
            let sharp = std::f64::consts::PI - turn.abs() > 0.2;
            if turn.abs() < 0.3 || (open && !round && sharp) {
                add((a + b) / (1. + a.dot(b)));
                continue;
            }
            add(a);
            if !open {
                add(Vec2::ZERO)
            } else if round {
                let step = (8. * tolerance / distance.abs()).sqrt().clamp(0.02, 0.5);
                let parts = (turn.abs() / step).ceil().max(1.);
                for i in 1..parts as usize {
                    let (sin, cos) = (turn * i as f64 / parts).sin_cos();
                    add(Vec2::new(a.x * cos - a.y * sin, a.x * sin + a.y * cos))
                }
            }
            add(b)
        }
        raw.push(moved)
    }
    let whole = raw.simplify_shape(FillRule::Positive);
    whole.into_iter().flatten().collect()
}
/// Grow or shrink the closed contours. Open ones have no inside and stay.
pub(super) fn grow(layer: &Layer, distance: f64, round: bool) -> Layer {
    let (mut closed, mut open) = (BezPath::new(), BezPath::new());
    for part in split(&layer.path) {
        if matches!(part.elements().last(), Some(PathEl::ClosePath)) {
            closed.extend(part)
        } else {
            open.extend(part)
        }
    }
    if closed.elements().is_empty() {
        return layer.clone();
    }
    let tolerance = fine(&closed);
    let data = oriented(contours(&closed, tolerance), FillRule::EvenOdd);
    let moved = |d: f64| shifted(&data, d, round, tolerance * 8.);
    let least = size(&data) * 1e-4;
    let mut result = moved(distance);
    if distance < 0. && size(&result) < least {
        // Stop just before nothing is left.
        let (mut low, mut high) = (0., -distance);
        for _ in 0..16 {
            let mid = (low + high) * 0.5;
            if size(&moved(-mid)) < least {
                high = mid
            } else {
                low = mid
            }
        }
        result = moved(-low)
    }
    let mut out = curves(&result);
    out.extend(open);
    Layer::new(out)
}

/// Place copies. The first one stays where it is.
pub(super) fn copies(layer: &Layer, motions: &[Affine], filled: bool) -> Layer {
    if filled && all_closed(&layer.path) {
        let data = contours(&layer.path, fine(&layer.path));
        let whole = size(&oriented(data.clone(), FillRule::EvenOdd));
        let moved = |m: &Affine| -> Contours {
            let point = |p: &[f64; 2]| {
                let p = *m * Point::new(p[0], p[1]);
                [p.x, p.y]
            };
            data.iter().map(|r| r.iter().map(point).collect()).collect()
        };
        let b = layer.path.bounding_box();
        // Copies the same number of steps apart always overlap alike.
        let overlaps = motions[1..].iter().any(|m| {
            let other = m.transform_rect_bbox(b).intersect(b);
            other.width() > 0.
                && other.height() > 0.
                && size(&overlay(&data, &moved(m), OverlayRule::Intersect)) > whole * 1e-6
        });
        if overlaps {
            // An area that is covered twice would turn into a hole.
            let all = motions
                .iter()
                .flat_map(|m| oriented(moved(m), FillRule::EvenOdd))
                .collect();
            return Layer::new(curves(&oriented(all, FillRule::NonZero)));
        }
    }
    let mut out = Layer::default();
    for m in motions {
        out.path.extend(*m * &layer.path);
        out.soft.extend(&layer.soft)
    }
    out
}

/// Everything that areas cover on their way along a direction.
pub(super) fn sweep(areas: &[&BezPath], way: Vec2) -> Option<BezPath> {
    let mut data = Contours::new();
    let mut extent: Option<Rect> = None;
    for area in areas {
        let b = area.bounding_box();
        extent = Some(extent.map_or(b, |e| e.union(b)));
        data.extend(oriented(contours(area, fine(area)), FillRule::EvenOdd))
    }
    if areas.len() > 1 {
        data = oriented(data, FillRule::NonZero)
    }
    let extent = extent?;
    if data.is_empty() {
        return None;
    }
    let sign = data.iter().map(|r| ring_area(r)).sum::<f64>().signum();
    // Begin a little inside, so that nothing shows along the near edges.
    let depth = way.hypot();
    let inset = (extent.width().max(extent.height()) * 0.005).min(depth * 0.3);
    let near = way * (inset / depth);
    let shift = |p: &[f64; 2], v: Vec2| [p[0] + v.x, p[1] + v.y];
    let mut all = Contours::new();
    for ring in &data {
        for v in [near, way] {
            all.push(ring.iter().map(|p| shift(p, v)).collect())
        }
        let n = ring.len();
        let side = |k: usize| {
            let (a, b) = (ring[k % n], ring[(k + 1) % n]);
            Vec2::new(b[0] - a[0], b[1] - a[1]).cross(way) > 0.
        };
        // Neighboring edges that face the same way sweep one simple strip.
        let first = (0..n).find(|&k| side(k) != side(k + n - 1)).unwrap_or(0);
        let mut k = first;
        while k < first + n {
            let end = (k + 1..first + n)
                .find(|&m| side(m) != side(k))
                .unwrap_or(first + n);
            let line: Vec<_> = (k..=end).map(|m| ring[m % n]).collect();
            let mut strip: Vec<_> = line.iter().map(|p| shift(p, near)).collect();
            strip.extend(line.iter().rev().map(|p| shift(p, way)));
            if ring_area(&strip) * sign < 0. {
                strip.reverse()
            }
            all.push(strip);
            k = end
        }
    }
    let joined: Contours = all
        .simplify_shape(FillRule::NonZero)
        .into_iter()
        .flatten()
        .collect();
    (!joined.is_empty()).then(|| curves(&joined))
}
/// The part of an area that another one leaves free.
pub(super) fn without(area: &BezPath, front: &BezPath) -> BezPath {
    let [a, b] = [area, front].map(|p| contours(p, fine(p)));
    polygons(overlay(&a, &b, OverlayRule::Difference))
}

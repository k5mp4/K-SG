//! Turn a freehand stroke into a few editable curves.
use super::*;
use crate::simplify::fit;
use kurbo::ParamCurveNearest;

/// Sharper turns stay corners.
const CORNER: f64 = 55.;

/// Curves through a stroke that stay within the tolerance, and whether the
/// stroke came back to its start. Distances are in units of the canvas.
pub fn freehand(stroke: &[Point], tolerance: f64) -> Option<(BezPath, bool)> {
    let step = tolerance * 0.5;
    let mut p: Vec<Point> = Vec::with_capacity(stroke.len());
    for &q in stroke.iter().filter(|q| q.is_finite()) {
        if p.last().is_none_or(|l| l.distance(q) >= step) {
            p.push(q)
        }
    }
    let length: f64 = p.windows(2).map(|w| w[0].distance(w[1])).sum();
    if p.len() < 2 || length < tolerance * 4. {
        return None;
    }
    let closed = p.len() > 4 && p[0].distance(p[p.len() - 1]) <= (tolerance * 5.).min(length * 0.1);
    if closed {
        let first = p[0];
        *p.last_mut().unwrap() = first
    }
    let corners = corners(&p, tolerance * 5.);
    // A hand trembles by about the tolerance. Corners stay where they are.
    for _ in 0..2 {
        let old = p.clone();
        for i in 1..p.len() - 1 {
            if !corners.contains(&i) {
                p[i] = ((old[i - 1].to_vec2() + old[i].to_vec2() * 2. + old[i + 1].to_vec2())
                    * 0.25)
                    .to_point()
            }
        }
    }
    let mut path = BezPath::new();
    path.move_to(p[0]);
    let mut cuts = vec![0];
    cuts.extend(corners);
    cuts.push(p.len() - 1);
    // A ring without a corner goes on smoothly over its start.
    let seam = (closed && cuts.len() == 2)
        .then(|| unit(ahead(&p, tolerance * 3.) + behind(&p, tolerance * 3.)));
    for w in cuts.windows(2) {
        let run = &p[w[0]..=w[1]];
        let start = seam.unwrap_or_else(|| unit(ahead(run, tolerance * 3.)));
        let end = seam.unwrap_or_else(|| unit(behind(run, tolerance * 3.)));
        curves(run, start, end, tolerance, 0, &mut path)
    }
    if closed {
        path.close_path()
    }
    path.is_finite().then_some((path, closed))
}
fn unit(v: Vec2) -> Vec2 {
    if v.hypot() > 1e-12 {
        v.normalize()
    } else {
        Vec2::new(1., 0.)
    }
}
/// The direction at the start, from as much of the run as given.
fn ahead(p: &[Point], reach: f64) -> Vec2 {
    let far = p.iter().find(|q| q.distance(p[0]) >= reach);
    *far.unwrap_or(&p[p.len() - 1]) - p[0]
}
fn behind(p: &[Point], reach: f64) -> Vec2 {
    let last = p[p.len() - 1];
    let far = p.iter().rev().find(|q| q.distance(last) >= reach);
    last - *far.unwrap_or(&p[0])
}
fn corners(p: &[Point], reach: f64) -> Vec<usize> {
    let turn = |i: usize| {
        let (a, b) = (behind(&p[..=i], reach), ahead(&p[i..], reach));
        // Close to the ends there is too little to tell.
        if a.hypot() < reach * 0.6 || b.hypot() < reach * 0.6 {
            return 0.;
        }
        a.cross(b).atan2(a.dot(b)).abs().to_degrees()
    };
    let turns: Vec<f64> = (0..p.len()).map(turn).collect();
    let mut out: Vec<usize> = vec![];
    for i in 1..p.len().saturating_sub(1) {
        if turns[i] < CORNER {
            continue;
        }
        // Only the sharpest place of each turn.
        match out.last().copied() {
            Some(k) if p[k].distance(p[i]) < reach => {
                if turns[i] > turns[k] {
                    *out.last_mut().unwrap() = i
                }
            }
            _ => out.push(i),
        }
    }
    out
}
fn curves(p: &[Point], start: Vec2, end: Vec2, tolerance: f64, depth: usize, path: &mut BezPath) {
    let last = p[p.len() - 1];
    if p.len() <= 2 {
        let arm = p[0].distance(last) / 3.;
        path.curve_to(p[0] + start * arm, last - end * arm, last);
        return;
    }
    let (c, error) = fit(p, start, end);
    if error <= tolerance || depth >= 24 {
        path.curve_to(c.p1, c.p2, c.p3);
        return;
    }
    let far = |q: Point| c.nearest(q, tolerance * 0.05).distance_sq;
    let middle = (1..p.len() - 1)
        .max_by(|&a, &b| far(p[a]).total_cmp(&far(p[b])))
        .unwrap_or(p.len() / 2);
    let (left, right) = (&p[..=middle], &p[middle..]);
    let way = unit(unit(behind(left, tolerance * 3.)) + unit(ahead(right, tolerance * 3.)));
    curves(left, start, way, tolerance, depth + 1, path);
    curves(right, way, end, tolerance, depth + 1, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trembling(at: impl Fn(f64) -> Point, n: usize) -> Vec<Point> {
        (0..=n)
            .map(|i| {
                let k = i as f64;
                at(k / n as f64) + Vec2::new((k * 2.3).sin(), (k * 1.7).cos()) * 0.3
            })
            .collect()
    }
    fn farthest(stroke: &[Point], path: &BezPath) -> f64 {
        let near = |p: &Point| {
            path.segments()
                .map(|s| s.nearest(*p, 1e-3).distance_sq)
                .fold(f64::MAX, f64::min)
        };
        stroke.iter().map(near).fold(0., f64::max).sqrt()
    }
    #[test]
    fn a_wave_needs_few_curves() {
        let stroke = trembling(|t| Point::new(t * 300., (t * 9.).sin() * 40.), 300);
        let (path, closed) = freehand(&stroke, 1.5).unwrap();
        assert!(!closed);
        assert!(path.segments().count() <= 8, "{}", path.segments().count());
        assert!(
            farthest(&stroke, &path) < 2.5,
            "{}",
            farthest(&stroke, &path)
        );
    }
    #[test]
    fn rings_close_smoothly_and_corners_stay() {
        let ring = trembling(
            |t| Point::ORIGIN + Vec2::from_angle(t * std::f64::consts::TAU) * 80.,
            240,
        );
        let (path, closed) = freehand(&ring, 1.5).unwrap();
        assert!(closed && path.segments().count() <= 8);
        let segs: Vec<_> = path.segments().collect();
        let (kurbo::PathSeg::Cubic(a), kurbo::PathSeg::Cubic(b)) = (segs[0], segs[segs.len() - 1])
        else {
            panic!()
        };
        let (out, back) = ((a.p1 - a.p0).normalize(), (b.p3 - b.p2).normalize());
        assert!(out.dot(back) > 0.999);

        let hook = trembling(
            |t| {
                if t < 0.5 {
                    Point::new(t * 200., 0.)
                } else {
                    Point::new(100., (t - 0.5) * 200.)
                }
            },
            200,
        );
        let (path, _) = freehand(&hook, 1.5).unwrap();
        let ends = path.segments().map(|s| kurbo::ParamCurve::end(&s));
        assert!(
            ends.map(|p| p.distance(Point::new(100., 0.)))
                .any(|d| d < 2.5)
        );
    }
    #[test]
    fn clicks_draw_nothing() {
        assert!(freehand(&[], 1.).is_none());
        assert!(freehand(&[Point::ZERO, Point::new(1., 1.)], 1.).is_none());
    }
}

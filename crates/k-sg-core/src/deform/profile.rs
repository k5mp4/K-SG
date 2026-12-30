//! Smooth width profiles along selected regions of closed shapes.
//!
//! Each `WidthRegion` stores a spine (centerline) and baseline half-widths in
//! the item's unit box `[0, 1] x [0, 1]`, plus ordered `WidthStop`s along the
//! spine parameter `t in [0, 1]`. Applying a region maps the outline smoothly
//! via monotone cubic Hermite interpolation (PCHIP) and `deform::remap`, so the
//! source geometry stays intact and curves remain G1 smooth.
use super::*;
use crate::appearance::contours;
use crate::metaball::{oriented, ring_area};
use i_overlay::core::fill_rule::FillRule;
use kurbo::Shape;

/// One control point along a `WidthRegion`'s spine.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WidthStop {
    /// Position along the spine (`0.0..=1.0`).
    pub t: f64,
    /// Relative width on the left side of the spine (`1.0` = original half-width).
    pub left: f64,
    /// Relative width on the right side of the spine (`1.0` = original half-width).
    pub right: f64,
}
impl WidthStop {
    pub const MIN_SCALE: f64 = 0.04;
    pub const MAX_SCALE: f64 = 5.0;
    pub fn neutral(t: f64) -> Self {
        Self {
            t: t.clamp(0., 1.),
            left: 1.,
            right: 1.,
        }
    }
    pub fn valid(&self) -> bool {
        (0.0..=1.0).contains(&self.t)
            && (-Self::MAX_SCALE..=Self::MAX_SCALE).contains(&self.left)
            && (-Self::MAX_SCALE..=Self::MAX_SCALE).contains(&self.right)
    }
    pub fn is_neutral(&self) -> bool {
        (self.left - 1.).abs() < 1e-6 && (self.right - 1.).abs() < 1e-6
    }
}

/// A selected region of a closed shape with a centerline and width stops.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WidthRegion {
    /// Centerline samples in the item's unit box `[0, 1] x [0, 1]`.
    pub spine: Vec<Point>,
    /// Baseline half-width at each spine sample, in the unit box's metric.
    pub half: Vec<f64>,
    /// Optional bindings from each spine sample to the left and right contour
    /// segments `(segment_index, t)` of the source outline so vertex moves and
    /// rotations carry the spine automatically without drift.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub binds: Vec<[(usize, f64); 2]>,
    /// Whether the start / end of the region reaches the outer tip of the shape.
    #[serde(default)]
    pub open_ends: [bool; 2],
    /// Width stops sorted by `t`.
    pub stops: Vec<WidthStop>,
}
impl WidthRegion {
    pub const MANY: usize = 16;
    pub const MAX_SPINE: usize = 64;
    pub const MAX_STOPS: usize = 32;

    pub fn valid(&self) -> bool {
        self.spine.len() >= 2
            && self.spine.len() <= Self::MAX_SPINE
            && self.half.len() == self.spine.len()
            && (self.binds.is_empty()
                || self.binds.len() == self.spine.len()
                    && self.binds.iter().all(|pair| {
                        pair.iter()
                            .all(|&(_, t)| t.is_finite() && (0.0..=1.0).contains(&t))
                    }))
            && self
                .spine
                .iter()
                .all(|p| p.x.is_finite() && p.y.is_finite())
            && self
                .half
                .iter()
                .all(|h| h.is_finite() && *h > 0. && *h <= 100.)
            && self.stops.len() >= 2
            && self.stops.len() <= Self::MAX_STOPS
            && self.stops.iter().all(WidthStop::valid)
            && self.stops.windows(2).all(|w| w[0].t <= w[1].t)
    }
    pub fn neutral(&self) -> bool {
        self.stops.iter().all(WidthStop::is_neutral)
    }
    /// Carry the spine through a box or rigid-motion change in unit-box space.
    pub(crate) fn carry(&mut self, by: Affine) {
        let scale = by.determinant().abs().sqrt().max(1e-6);
        for p in &mut self.spine {
            *p = by * *p;
        }
        for h in &mut self.half {
            *h *= scale;
        }
    }
    /// Sort stops by `t` and keep them within `[0, 1]`.
    pub(crate) fn sort_stops(&mut self) {
        for s in &mut self.stops {
            s.t = s.t.clamp(0., 1.);
            s.left = s.left.clamp(-WidthStop::MAX_SCALE, WidthStop::MAX_SCALE);
            s.right = s.right.clamp(-WidthStop::MAX_SCALE, WidthStop::MAX_SCALE);
        }
        self.stops.sort_by(|a, b| a.t.total_cmp(&b.t));
    }
    /// Evaluate `(left, right)` relative scales at `u in [0, 1]` using monotone
    /// cubic Hermite interpolation (PCHIP) so segments stay smooth without overshoot.
    pub fn profile(&self, u: f64) -> (f64, f64) {
        let u = u.clamp(0., 1.);
        let n = self.stops.len();
        if n == 0 {
            return (1., 1.);
        }
        if n == 1 || u <= self.stops[0].t {
            return (self.stops[0].left, self.stops[0].right);
        }
        if u >= self.stops[n - 1].t {
            return (self.stops[n - 1].left, self.stops[n - 1].right);
        }
        let ts: Vec<f64> = self.stops.iter().map(|s| s.t).collect();
        let ls: Vec<f64> = self.stops.iter().map(|s| s.left).collect();
        let rs: Vec<f64> = self.stops.iter().map(|s| s.right).collect();
        (
            pchip(&ts, &ls, u, self.open_ends),
            pchip(&ts, &rs, u, self.open_ends),
        )
    }
}

/// Evaluate a monotone cubic Hermite spline (Fritsch-Carlson) at `u`.
pub(crate) fn pchip(xs: &[f64], ys: &[f64], u: f64, open_ends: [bool; 2]) -> f64 {
    let n = xs.len();
    if n == 1 {
        return ys[0];
    }
    let mut hi = n - 1;
    let mut lo = 0;
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if xs[mid] <= u {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let h = xs[hi] - xs[lo];
    if h <= 1e-12 {
        return ys[lo];
    }
    let mut d = vec![0.; n - 1];
    for i in 0..n - 1 {
        let dx = xs[i + 1] - xs[i];
        d[i] = if dx > 1e-12 {
            (ys[i + 1] - ys[i]) / dx
        } else {
            0.
        };
    }
    let mut m = vec![0.; n];
    for i in 1..n - 1 {
        if d[i - 1] * d[i] > 0. {
            let h0 = xs[i] - xs[i - 1];
            let h1 = xs[i + 1] - xs[i];
            let w1 = 2. * h1 + h0;
            let w2 = h1 + 2. * h0;
            m[i] = (w1 + w2) / (w1 / d[i - 1] + w2 / d[i]);
        }
    }
    // At closed region boundaries, zero slope blends smoothly into the untouched outline.
    if open_ends[0] {
        m[0] = endpoint_slope(
            xs[1] - xs[0],
            xs.get(2).map(|x| x - xs[1]),
            d[0],
            d.get(1).copied(),
        );
    }
    if open_ends[1] {
        m[n - 1] = endpoint_slope(
            xs[n - 1] - xs[n - 2],
            if n >= 3 {
                Some(xs[n - 2] - xs[n - 3])
            } else {
                None
            },
            d[n - 2],
            if n >= 3 { Some(d[n - 3]) } else { None },
        );
    }
    let s = (u - xs[lo]) / h;
    let s2 = s * s;
    let s3 = s2 * s;
    let h00 = 2. * s3 - 3. * s2 + 1.;
    let h10 = s3 - 2. * s2 + s;
    let h01 = -2. * s3 + 3. * s2;
    let h11 = s3 - s2;
    h00 * ys[lo] + h10 * h * m[lo] + h01 * ys[hi] + h11 * h * m[hi]
}

fn endpoint_slope(h0: f64, h1: Option<f64>, d0: f64, d1: Option<f64>) -> f64 {
    let Some((h1, d1)) = h1.zip(d1) else {
        return d0;
    };
    let mut s = ((2. * h0 + h1) * d0 - h0 * d1) / (h0 + h1).max(1e-12);
    if s * d0 <= 0. {
        s = 0.;
    } else if d0 * d1 <= 0. && s.abs() > 3. * d0.abs() {
        s = 3. * d0;
    }
    s
}

/// World-space evaluated spine for fast projection, painting, and deformation.
#[derive(Clone, Debug)]
pub struct WorldSpine {
    pub points: Vec<Point>,
    pub tangents: Vec<Vec2>,
    pub normals: Vec<Vec2>,
    pub half: Vec<f64>,
    /// Cumulative arc-length fraction in `[0, 1]`.
    pub arc: Vec<f64>,
    pub length: f64,
}
impl WorldSpine {
    pub fn new(region: &WidthRegion, item: Affine) -> Option<Self> {
        if region.spine.len() < 2 {
            return None;
        }
        let points: Vec<Point> = region.spine.iter().map(|&p| item * p).collect();
        let linear = item.as_coeffs();
        let unit_dir = |n_world: Vec2| {
            let inv = item.inverse().as_coeffs();
            let v = Vec2::new(
                inv[0] * n_world.x + inv[2] * n_world.y,
                inv[1] * n_world.x + inv[3] * n_world.y,
            );
            let len = v.hypot();
            if len > 1e-9 {
                1. / len
            } else {
                (linear[0] * linear[3] - linear[1] * linear[2]).abs().sqrt()
            }
        };
        Self::from_samples(
            points,
            |i, n| (region.half[i] * unit_dir(n)).max(1e-4),
            None,
        )
    }

    /// Evaluate the spine directly on the current `source` outline using its
    /// segment bindings when available, so moving or rotating source vertices
    /// carries the spine and width handles smoothly with zero drift.
    pub fn on_path(region: &WidthRegion, source: &BezPath, item: Affine) -> Option<Self> {
        if !region.binds.is_empty() && region.binds.len() == region.spine.len() {
            let segs: Vec<PathSeg> = source.segments().collect();
            if region
                .binds
                .iter()
                .all(|pair| pair[0].0 < segs.len() && pair[1].0 < segs.len())
            {
                let mut points = Vec::with_capacity(region.binds.len());
                let mut halves = Vec::with_capacity(region.binds.len());
                let mut left_dirs = Vec::with_capacity(region.binds.len());
                for &[(sl, tl), (sr, tr)] in &region.binds {
                    let ql = segs[sl].eval(tl);
                    let qr = segs[sr].eval(tr);
                    let diff = ql - qr;
                    let dist = diff.hypot();
                    points.push(ql.midpoint(qr));
                    halves.push((dist * 0.5).max(1e-3));
                    left_dirs.push(if dist > 1e-6 { diff / dist } else { Vec2::ZERO });
                }
                if let Some(spine) = Self::from_samples(points, |i, _| halves[i], Some(&left_dirs))
                {
                    return Some(spine);
                }
            }
        }
        Self::new(region, item)
    }

    fn from_samples(
        points: Vec<Point>,
        half_at: impl Fn(usize, Vec2) -> f64,
        left_hint: Option<&[Vec2]>,
    ) -> Option<Self> {
        let n = points.len();
        if n < 2 {
            return None;
        }
        let mut arc = vec![0.; n];
        let mut total = 0.;
        for i in 1..n {
            total += points[i - 1].distance(points[i]);
            arc[i] = total;
        }
        if total < 1e-6 {
            return None;
        }
        for a in &mut arc {
            *a /= total;
        }
        let mut tangents = vec![Vec2::ZERO; n];
        for i in 0..n {
            let v = if i == 0 {
                points[1] - points[0]
            } else if i + 1 == n {
                points[n - 1] - points[n - 2]
            } else {
                let a = points[i] - points[i - 1];
                let b = points[i + 1] - points[i];
                let a = if a.hypot() > 1e-9 {
                    a.normalize()
                } else {
                    Vec2::ZERO
                };
                let b = if b.hypot() > 1e-9 {
                    b.normalize()
                } else {
                    Vec2::ZERO
                };
                let sum = a + b;
                if sum.hypot() > 1e-6 { sum } else { b }
            };
            tangents[i] = if v.hypot() > 1e-9 {
                v.normalize()
            } else {
                Vec2::new(1., 0.)
            };
        }
        let flip_normal = if let Some(hints) = left_hint {
            let score: f64 = tangents
                .iter()
                .zip(hints)
                .map(|(t, h)| Vec2::new(-t.y, t.x).dot(*h))
                .sum();
            score < 0.
        } else {
            false
        };
        let normals: Vec<Vec2> = tangents
            .iter()
            .map(|t| {
                let n = Vec2::new(-t.y, t.x);
                if flip_normal { -n } else { n }
            })
            .collect();
        let half: Vec<f64> = (0..n).map(|i| half_at(i, normals[i])).collect();
        Some(Self {
            points,
            tangents,
            normals,
            half,
            arc,
            length: total,
        })
    }

    /// Evaluate `(position, tangent, normal, half_width)` at `u in [0, 1]`.
    pub fn eval(&self, u: f64) -> (Point, Vec2, Vec2, f64) {
        let u = u.clamp(0., 1.);
        let n = self.points.len();
        let mut lo = 0;
        let mut hi = n - 1;
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if self.arc[mid] <= u {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let span = self.arc[hi] - self.arc[lo];
        let s = if span > 1e-12 {
            (u - self.arc[lo]) / span
        } else {
            0.
        };
        let seg_len = span * self.length;
        // Cubic Hermite interpolation on position for a C1 smooth centerline.
        let s2 = s * s;
        let s3 = s2 * s;
        let h00 = 2. * s3 - 3. * s2 + 1.;
        let h10 = s3 - 2. * s2 + s;
        let h01 = -2. * s3 + 3. * s2;
        let h11 = s3 - s2;
        let p = (self.points[lo].to_vec2() * h00
            + self.tangents[lo] * (h10 * seg_len)
            + self.points[hi].to_vec2() * h01
            + self.tangents[hi] * (h11 * seg_len))
            .to_point();
        let dh00 = 6. * s2 - 6. * s;
        let dh10 = 3. * s2 - 4. * s + 1.;
        let dh01 = -6. * s2 + 6. * s;
        let dh11 = 3. * s2 - 2. * s;
        let deriv = self.points[lo].to_vec2() * dh00
            + self.tangents[lo] * (dh10 * seg_len)
            + self.points[hi].to_vec2() * dh01
            + self.tangents[hi] * (dh11 * seg_len);
        let t = if deriv.hypot() > 1e-9 {
            deriv.normalize()
        } else {
            (self.tangents[lo] * (1. - s) + self.tangents[hi] * s).normalize()
        };
        let normal = {
            let raw = Vec2::new(-t.y, t.x);
            let ref_n = self.normals[lo] * (1. - s) + self.normals[hi] * s;
            if raw.dot(ref_n) < 0. { -raw } else { raw }
        };
        let half = self.half[lo] * (1. - s) + self.half[hi] * s;
        (p, t, normal, half)
    }

    /// Build a smooth `BezPath` for displaying the spine on the canvas.
    pub fn to_path(&self) -> BezPath {
        let mut path = BezPath::new();
        if self.points.is_empty() {
            return path;
        }
        path.move_to(self.points[0]);
        for i in 0..self.points.len() - 1 {
            let len = (self.arc[i + 1] - self.arc[i]) * self.length / 3.;
            let c1 = self.points[i] + self.tangents[i] * len;
            let c2 = self.points[i + 1] - self.tangents[i + 1] * len;
            path.curve_to(c1, c2, self.points[i + 1]);
        }
        path
    }

    /// Project world point `p` onto the spine.
    /// Returns `(u, center, normal, half, signed_normal_dist, past_end_dist)`.
    pub fn project(&self, p: Point) -> (f64, Point, Vec2, f64, f64, f64) {
        let n = self.points.len();
        let mut best_u = 0.;
        let mut best_d2 = f64::MAX;
        for i in 0..n - 1 {
            let a = self.points[i];
            let b = self.points[i + 1];
            let ab = b - a;
            let len2 = ab.hypot2();
            let s = if len2 > 1e-12 {
                ((p - a).dot(ab) / len2).clamp(0., 1.)
            } else {
                0.
            };
            let q = a + ab * s;
            let d2 = p.distance_squared(q);
            if d2 < best_d2 {
                best_d2 = d2;
                best_u = self.arc[i] + (self.arc[i + 1] - self.arc[i]) * s;
            }
        }
        // Refine with two Gauss-Newton steps on the Hermite curve so the
        // projection has no kinks at polyline vertices.
        let mut u = best_u;
        for _ in 0..3 {
            let (c, t, _, _) = self.eval(u);
            let step = (p - c).dot(t) / self.length;
            let next = (u + step).clamp(0., 1.);
            if (next - u).abs() < 1e-7 {
                u = next;
                break;
            }
            u = next;
        }
        let (c, t, normal, half) = self.eval(u);
        let rel = p - c;
        let along = rel.dot(t);
        let past = if u <= 1e-9 && along < 0. {
            -along
        } else if u >= 1. - 1e-9 && along > 0. {
            along
        } else {
            0.
        };
        let signed = rel.dot(normal);
        (u, c, normal, half, signed, past)
    }
}

/// Apply all non-neutral width regions to `layer`.
pub(super) fn apply_all(layer: &Layer, regions: &[WidthRegion], item: Affine) -> Option<Layer> {
    let active: Vec<&WidthRegion> = regions.iter().filter(|r| !r.neutral()).collect();
    if active.is_empty() {
        return None;
    }
    let source = layer.path.clone();
    let mut out = layer.clone();
    for region in active {
        if let Some(next) = apply_one(&out, &source, region, item)
            && next.usable()
        {
            out = next;
        }
    }
    Some(out)
}

fn smoothstep(x: f64) -> f64 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn apply_one(layer: &Layer, source: &BezPath, region: &WidthRegion, item: Affine) -> Option<Layer> {
    let spine = WorldSpine::on_path(region, source, item)?;
    let bounds = layer.path.bounding_box();
    let reach = bounds
        .width()
        .hypot(bounds.height())
        .max(spine.length)
        .max(1.);
    let tolerance = reach * 4e-5;
    let least = (region.stops.len() as u32).clamp(2, 8).ilog2() + 1;
    let map = |p: Point| {
        let (u, _, normal, half, signed, past) = spine.project(p);
        let at_start = u < 0.5;
        let open = if at_start {
            region.open_ends[0]
        } else {
            region.open_ends[1]
        };
        let w_end = if past <= 0. {
            1.
        } else if open {
            let keep = half * 1.1;
            let fade = half * 1.4;
            if past <= keep {
                1.
            } else {
                smoothstep(1. - (past - keep) / fade.max(1e-6))
            }
        } else {
            let fade = (half * 1.1).max(spine.length * 0.08);
            smoothstep(1. - past / fade.max(1e-6))
        };
        if w_end <= 1e-6 {
            return p;
        }
        let abs_d = signed.abs();
        let lim_in = half * 1.9;
        let lim_out = half * 3.2;
        let w_dist = if abs_d <= lim_in {
            1.
        } else {
            smoothstep(1. - (abs_d - lim_in) / (lim_out - lim_in).max(1e-6))
        };
        let w = w_end * w_dist;
        if w <= 1e-6 {
            return p;
        }
        let (mut left, mut right) = region.profile(u);
        // Prevent the left and right contours from crossing each other.
        let min_total = WidthStop::MIN_SCALE * 2.;
        if left + right < min_total {
            let bump = 0.5 * (min_total - (left + right));
            left += bump;
            right += bump;
        }
        let dl = (left - 1.) * half;
        let dr = (right - 1.) * half;
        let shift = 0.5 * (dl - dr);
        let spread = 0.5 * (dl + dr);
        // C1 smooth sign function that equals `x` inside `[-1, 1]` and saturates outside.
        let x = signed / half;
        let s = if x.abs() <= 1. {
            x
        } else {
            x.signum() * (1. + (x.abs() - 1.).tanh())
        };
        p + normal * (w * (shift + spread * s))
    };
    Some(remap(layer, map, reach, tolerance, least))
}

// ---------------------------------------------------------------------------
// Centerline (spine) extraction from closed shapes
// ---------------------------------------------------------------------------

struct Seg {
    a: Point,
    b: Point,
    along: Vec2,
    length: f64,
    inner: Vec2,
}

struct Outline {
    segs: Vec<Seg>,
    size: f64,
}
impl Outline {
    fn from_path(path: &BezPath) -> Option<Self> {
        let mut closed = BezPath::new();
        for part in split(path) {
            if matches!(part.elements().last(), Some(PathEl::ClosePath)) {
                closed.extend(part);
            }
        }
        if closed.elements().is_empty() {
            return None;
        }
        let bounds = closed.bounding_box();
        let size = bounds.width().max(bounds.height());
        if size <= 1e-6 {
            return None;
        }
        let rings = oriented(contours(&closed, size * 4e-4), FillRule::EvenOdd);
        let sign = rings.iter().map(|r| ring_area(r)).sum::<f64>().signum();
        if sign == 0. {
            return None;
        }
        let mut segs = Vec::new();
        for ring in &rings {
            let n = ring.len();
            for k in 0..n {
                let a = Point::new(ring[k][0], ring[k][1]);
                let b = Point::new(ring[(k + 1) % n][0], ring[(k + 1) % n][1]);
                let len = a.distance(b);
                if len > size * 1e-7 {
                    let along = (b - a) / len;
                    let inner = Vec2::new(-along.y, along.x) * sign;
                    segs.push(Seg {
                        a,
                        b,
                        along,
                        length: len,
                        inner,
                    });
                }
            }
        }
        (!segs.is_empty()).then_some(Self { segs, size })
    }

    fn contains(&self, p: Point) -> bool {
        // Ray cast along +X using even-odd rule.
        let mut inside = false;
        for s in &self.segs {
            let (a, b) = (s.a, s.b);
            if (a.y > p.y) != (b.y > p.y) {
                let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
                if p.x < x {
                    inside = !inside;
                }
            }
        }
        inside
    }

    /// Nearest point on the outline to `p`, returning `(point, distance, inner_normal)`.
    fn nearest(&self, p: Point) -> Option<(Point, f64, Vec2)> {
        let mut best: Option<(Point, f64, Vec2)> = None;
        for s in &self.segs {
            let t = ((p - s.a).dot(s.along) / s.length).clamp(0., 1.);
            let q = s.a + s.along * (t * s.length);
            let d = p.distance(q);
            if best.is_none_or(|b| d < b.1) {
                best = Some((q, d, s.inner));
            }
        }
        best
    }

    /// Distance from `p` along unit vector `dir` to the first outline hit.
    fn ray(&self, p: Point, dir: Vec2) -> Option<(f64, Point, Vec2)> {
        let mut best: Option<(f64, Point, Vec2)> = None;
        let eps = self.size * 1e-6;
        for s in &self.segs {
            let det = dir.cross(s.along);
            if det.abs() < 1e-9 {
                continue;
            }
            let v = s.a - p;
            let dist = v.cross(s.along) / det;
            let u = v.cross(dir) / det;
            if dist > eps && u >= -eps && u <= s.length + eps && best.is_none_or(|b| dist < b.0) {
                best = Some((dist, p + dir * dist, s.inner));
            }
        }
        best
    }

    /// Probe the local cross-section at an interior point `p`.
    /// Returns `(center, half_width, normal, tangent)`.
    fn probe(&self, p: Point, hint_tangent: Option<Vec2>) -> Option<(Point, f64, Vec2, Vec2)> {
        if !self.contains(p) {
            return None;
        }
        // Choose a normal direction across the stroke.
        let mut normal = if let Some(ht) = hint_tangent.filter(|v| v.hypot() > 1e-6) {
            let t = ht.normalize();
            Vec2::new(-t.y, t.x)
        } else {
            let (q1, d1, n1) = self.nearest(p)?;
            let dir = if d1 > self.size * 1e-5 {
                (p - q1) / d1
            } else {
                n1
            };
            // For nearly symmetric shapes (like circles or squares), pick the narrower axis
            // so the spine runs along the longer dimension.
            let perp = Vec2::new(-dir.y, dir.x);
            let span_a = self.span_along(p, dir).unwrap_or(f64::MAX);
            let span_b = self.span_along(p, perp).unwrap_or(f64::MAX);
            if span_b < span_a * 0.99 { perp } else { dir }
        };

        let mut center = p;
        let mut half = 0.;
        // Two iterations of midpoint centering.
        for iter in 0..2 {
            let (d_pos, q_pos, _) = self.ray(center, normal)?;
            let (d_neg, q_neg, _) = self.ray(center, -normal)?;
            center = q_pos.midpoint(q_neg);
            half = 0.5 * (d_pos + d_neg);
            if !self.contains(center) {
                return None;
            }
            if iter == 0 && hint_tangent.is_none() {
                // Refine normal using nearest wall from the centered point.
                if let Some((q, d, _)) = self.nearest(center)
                    && d > self.size * 1e-5
                    && d < half * 0.98
                {
                    let n = (center - q) / d;
                    if n.dot(normal).abs() > 0.5 {
                        normal = if n.dot(normal) >= 0. { n } else { -n };
                    }
                }
            }
        }
        if half <= self.size * 1e-4 {
            return None;
        }
        let mut tangent = Vec2::new(normal.y, -normal.x);
        if let Some(ht) = hint_tangent
            && tangent.dot(ht) < 0.
        {
            tangent = -tangent;
            normal = -normal;
        }
        Some((center, half, normal, tangent))
    }

    fn span_along(&self, p: Point, dir: Vec2) -> Option<f64> {
        let a = self.ray(p, dir)?.0;
        let b = self.ray(p, -dir)?.0;
        Some(a + b)
    }

    /// March along the centerline from `(start_c, start_h, dir)` until reaching
    /// an end of the shape or a target point.
    /// Returns `(samples, reached_tip)`.
    fn march(
        &self,
        start_c: Point,
        start_h: f64,
        mut dir: Vec2,
        goal: Option<Point>,
    ) -> (Vec<(Point, f64)>, bool) {
        let mut pts = Vec::new();
        let mut cur = start_c;
        let mut half = start_h;
        let min_step = self.size * 0.012;
        let max_step = self.size * 0.055;
        let mut reached_tip = false;

        for _ in 0..240 {
            let step = (half * 0.35).clamp(min_step, max_step);
            if let Some(g) = goal {
                let to_goal = g - cur;
                let dist = to_goal.hypot();
                if dist <= step * 1.1 {
                    if let Some((gc, gh, _, _)) = self.probe(g, Some(dir)) {
                        pts.push((gc, gh));
                    }
                    break;
                }
                // Gently steer toward the goal while staying aligned with the stroke.
                let g_dir = to_goal / dist;
                if g_dir.dot(dir) > 0.25 {
                    let blended = dir * 0.7 + g_dir * 0.3;
                    if blended.hypot() > 1e-6 {
                        dir = blended.normalize();
                    }
                }
            }
            // Stop if a wall is directly ahead.
            if let Some((ahead, _, _)) = self.ray(cur, dir)
                && ahead < step * 0.85
            {
                reached_tip = true;
                break;
            }
            let next_p = cur + dir * step;
            if !self.contains(next_p) {
                reached_tip = true;
                break;
            }
            // Probe cross-section perpendicular to the current tangent.
            let Some((nc, nh, _, nt)) = self.probe(next_p, Some(dir)) else {
                reached_tip = true;
                break;
            };
            // Also try refining tangent from the actual step direction so curved shapes bend smoothly.
            let moved = nc - cur;
            let moved_len = moved.hypot();
            if moved_len < min_step * 0.2 {
                reached_tip = true;
                break;
            }
            let step_dir = moved / moved_len;
            if step_dir.dot(dir) < 0.2 {
                reached_tip = true;
                break;
            }
            // Stop if we looped back near the start (ring-shaped outlines).
            if pts.len() > 8 && nc.distance(start_c) < step * 1.5 {
                break;
            }
            // Stop if half-width collapsed near a rounded/pointed tip so end handles stay usable.
            if nh < self.size * 0.008 || nh < start_h * 0.35 {
                reached_tip = true;
                break;
            }
            // If we have a goal, stop if we passed it.
            if let Some(g) = goal
                && (g - nc).dot(step_dir) < 0.
                && nc.distance(g) < half * 1.8
            {
                pts.push((nc, nh));
                break;
            }
            pts.push((nc, nh));
            cur = nc;
            half = nh;
            dir = (step_dir * 0.65 + nt * 0.35).normalize();
        }
        (pts, reached_tip)
    }
}

/// Pull a point inside the shape if it lies slightly outside (e.g. clicked near the edge).
fn interior_point(outline: &Outline, p: Point, tolerance: f64) -> Option<Point> {
    if outline.contains(p) {
        return Some(p);
    }
    let (q, d, inner) = outline.nearest(p)?;
    if d > tolerance {
        return None;
    }
    let inside = q + inner * (outline.size * 0.005);
    outline.contains(inside).then_some(inside)
}

/// Extract a `WidthRegion` from a closed shape.
/// - If `from` and `to` are close (a click), traces the entire branch passing through `from`.
/// - If `from` and `to` are separated (a drag), traces the segment between them.
pub fn extract_region(
    path: &BezPath,
    rect: Rect,
    from: Point,
    to: Point,
    tolerance: f64,
) -> Option<WidthRegion> {
    let outline = Outline::from_path(path)?;
    let p0 = interior_point(&outline, from, tolerance)?;
    let drag = to - from;
    let is_drag = drag.hypot() > tolerance * 0.5;

    let (samples, open_ends) = if is_drag {
        let p1 = interior_point(&outline, to, tolerance.max(outline.size * 0.25)).unwrap_or(p0);
        let hint = (p1 - p0).normalize();
        let (c0, h0, _, t0) = outline.probe(p0, Some(hint))?;
        let (mut forward, end_tip) = outline.march(c0, h0, t0, Some(p1));
        let mut all = Vec::with_capacity(forward.len() + 1);
        all.push((c0, h0));
        all.append(&mut forward);
        if all.len() < 2 {
            // Fallback to full branch if drag stayed on one spot.
            let (mut fwd, tip_b) = outline.march(c0, h0, t0, None);
            let (mut bwd, tip_a) = outline.march(c0, h0, -t0, None);
            bwd.reverse();
            bwd.push((c0, h0));
            bwd.append(&mut fwd);
            (bwd, [tip_a, tip_b])
        } else {
            // Check whether the start point itself sits near a tip.
            let start_tip = outline.ray(c0, -t0).is_some_and(|(d, _, _)| d < h0 * 1.15);
            (all, [start_tip, end_tip])
        }
    } else {
        let (c0, h0, _, t0) = outline.probe(p0, None)?;
        let (mut fwd, tip_b) = outline.march(c0, h0, t0, None);
        let (mut bwd, tip_a) = outline.march(c0, h0, -t0, None);
        bwd.reverse();
        bwd.push((c0, h0));
        bwd.append(&mut fwd);
        (bwd, [tip_a, tip_b])
    };

    if samples.len() < 2 {
        return None;
    }
    let smoothed = resample_and_smooth(&samples, 24);
    if smoothed.len() < 2 {
        return None;
    }
    let inv = unit(rect).inverse();
    let unit_scale = |n_world: Vec2| {
        let c = inv.as_coeffs();
        let v = Vec2::new(
            c[0] * n_world.x + c[2] * n_world.y,
            c[1] * n_world.x + c[3] * n_world.y,
        );
        v.hypot().max(1e-6)
    };
    let n = smoothed.len();
    let mut spine = Vec::with_capacity(n);
    let mut half = Vec::with_capacity(n);
    let mut normals = Vec::with_capacity(n);
    for i in 0..n {
        let (p, h) = smoothed[i];
        let t = if i == 0 {
            smoothed[1].0 - p
        } else if i + 1 == n {
            p - smoothed[i - 1].0
        } else {
            smoothed[i + 1].0 - smoothed[i - 1].0
        };
        let t = if t.hypot() > 1e-9 {
            t.normalize()
        } else {
            Vec2::new(1., 0.)
        };
        let normal = Vec2::new(-t.y, t.x);
        spine.push(inv * p);
        half.push((h * unit_scale(normal)).max(1e-4));
        normals.push(normal);
    }
    let binds = bind_samples(path, &smoothed, &normals);
    Some(WidthRegion {
        spine,
        half,
        binds,
        open_ends,
        stops: vec![
            WidthStop::neutral(0.),
            WidthStop::neutral(0.5),
            WidthStop::neutral(1.),
        ],
    })
}

/// Bind each world-space spine sample to its opposing left (`+normal`) and right
/// (`-normal`) contour segments `(segment_index, t)` on `path`.
fn bind_samples(
    path: &BezPath,
    samples: &[(Point, f64)],
    normals: &[Vec2],
) -> Vec<[(usize, f64); 2]> {
    use kurbo::ParamCurveNearest;
    let segs: Vec<PathSeg> = path.segments().collect();
    if segs.is_empty() {
        return vec![];
    }
    let mut out = Vec::with_capacity(samples.len());
    for (&(p, h), &n) in samples.iter().zip(normals) {
        let find_side = |dir: Vec2| -> Option<(usize, f64)> {
            let ray = kurbo::Line::new(p, p + dir * (h * 4. + 1.));
            let mut best_hit: Option<(f64, usize, f64)> = None;
            for (si, seg) in segs.iter().enumerate() {
                for hit in seg.intersect_line(ray) {
                    if hit.line_t > 1e-5 {
                        let d = hit.line_t;
                        if best_hit.is_none_or(|b| d < b.0) {
                            best_hit = Some((d, si, hit.segment_t.clamp(0., 1.)));
                        }
                    }
                }
            }
            if let Some((_, si, t)) = best_hit {
                return Some((si, t));
            }
            let target = p + dir * h;
            let mut best_near: Option<(f64, usize, f64)> = None;
            for (si, seg) in segs.iter().enumerate() {
                let near = seg.nearest(target, 1e-4);
                if best_near.is_none_or(|b| near.distance_sq < b.0) {
                    best_near = Some((near.distance_sq, si, near.t.clamp(0., 1.)));
                }
            }
            best_near.map(|(_, si, t)| (si, t))
        };
        let Some(left) = find_side(n) else {
            return vec![];
        };
        let Some(right) = find_side(-n) else {
            return vec![];
        };
        out.push([left, right]);
    }
    out
}

/// Rebind all width regions when a path's topology (segment count) changes,
/// preserving their current world-space spine and reattaching to the new path.
pub(crate) fn rebind_all(
    regions: &mut [WidthRegion],
    old_path: &BezPath,
    old_rect: Rect,
    new_path: &BezPath,
    new_rect: Rect,
) {
    let old_world = unit(old_rect);
    let new_inv = unit(new_rect).inverse();
    let unit_scale = |n_world: Vec2| {
        let c = new_inv.as_coeffs();
        Vec2::new(
            c[0] * n_world.x + c[2] * n_world.y,
            c[1] * n_world.x + c[3] * n_world.y,
        )
        .hypot()
        .max(1e-6)
    };
    for reg in regions {
        let Some(sp) = WorldSpine::on_path(reg, old_path, old_world) else {
            reg.binds.clear();
            continue;
        };
        let samples: Vec<(Point, f64)> = sp
            .points
            .iter()
            .copied()
            .zip(sp.half.iter().copied())
            .collect();
        reg.spine = sp.points.iter().map(|&p| new_inv * p).collect();
        reg.half = sp
            .half
            .iter()
            .zip(&sp.normals)
            .map(|(&h, &n)| (h * unit_scale(n)).max(1e-4))
            .collect();
        reg.binds = bind_samples(new_path, &samples, &sp.normals);
    }
}

fn resample_and_smooth(samples: &[(Point, f64)], max_count: usize) -> Vec<(Point, f64)> {
    let n = samples.len();
    if n <= 2 {
        return samples.to_vec();
    }
    let mut arc = vec![0.; n];
    let mut total = 0.;
    for i in 1..n {
        total += samples[i - 1].0.distance(samples[i].0);
        arc[i] = total;
    }
    if total < 1e-6 {
        return vec![samples[0], samples[n - 1]];
    }
    let target = ((total / (samples[0].1.max(1.) * 0.5)).ceil() as usize).clamp(4, max_count);
    let mut out = Vec::with_capacity(target);
    let mut seg = 0;
    for k in 0..target {
        let want = total * k as f64 / (target - 1) as f64;
        while seg + 1 < n - 1 && arc[seg + 1] < want {
            seg += 1;
        }
        let span = arc[seg + 1] - arc[seg];
        let t = if span > 1e-12 {
            ((want - arc[seg]) / span).clamp(0., 1.)
        } else {
            0.
        };
        let p = samples[seg].0.lerp(samples[seg + 1].0, t);
        let h = samples[seg].1 * (1. - t) + samples[seg + 1].1 * t;
        out.push((p, h));
    }
    // Two gentle smoothing passes on interior points to eliminate marching jitter.
    for _ in 0..2 {
        let prev = out.clone();
        for i in 1..out.len() - 1 {
            out[i].0 = Point::new(
                0.25 * prev[i - 1].0.x + 0.5 * prev[i].0.x + 0.25 * prev[i + 1].0.x,
                0.25 * prev[i - 1].0.y + 0.5 * prev[i].0.y + 0.25 * prev[i + 1].0.y,
            );
            out[i].1 = 0.25 * prev[i - 1].1 + 0.5 * prev[i].1 + 0.25 * prev[i + 1].1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_full_spine_from_bar_and_ellipse() {
        let r = Rect::new(0., 0., 200., 40.);
        let bar = Kind::Rectangle { radius: 0. }.path(r);
        let region = extract_region(&bar, r, Point::new(100., 20.), Point::new(100., 20.), 8.)
            .expect("region from bar");
        assert!(region.valid());
        assert_eq!(region.stops.len(), 3);
        let spine = WorldSpine::new(&region, unit(r)).unwrap();
        assert!(spine.length > 150., "length={}", spine.length);
        let (mid, _, _, half) = spine.eval(0.5);
        assert!((mid.y - 20.).abs() < 2., "{mid:?}");
        assert!((half - 20.).abs() < 2., "{half}");

        let er = Rect::new(0., 0., 200., 80.);
        let ellipse = Kind::Ellipse.path(er);
        let ereg = extract_region(
            &ellipse,
            er,
            Point::new(100., 40.),
            Point::new(100., 40.),
            8.,
        )
        .expect("region from ellipse");
        assert!(ereg.valid());
    }

    #[test]
    fn extract_subregion_by_dragging() {
        let r = Rect::new(0., 0., 300., 40.);
        let bar = Kind::Rectangle { radius: 0. }.path(r);
        let region = extract_region(&bar, r, Point::new(80., 20.), Point::new(220., 20.), 8.)
            .expect("subregion");
        let spine = WorldSpine::new(&region, unit(r)).unwrap();
        assert!(
            spine.length > 110. && spine.length < 170.,
            "length={}",
            spine.length
        );
        assert!(!region.open_ends[0] && !region.open_ends[1]);
    }

    #[test]
    fn symmetric_and_asymmetric_widening_deform_smoothly() {
        let r = Rect::new(0., 0., 200., 40.);
        let bar = Kind::Rectangle { radius: 0. }.path(r);
        let mut region =
            extract_region(&bar, r, Point::new(100., 20.), Point::new(100., 20.), 8.).unwrap();
        // Bulge the middle symmetrically to 200% width.
        region.stops[1].left = 2.0;
        region.stops[1].right = 2.0;
        let out = apply_all(&Layer::new(bar.clone()), &[region.clone()], unit(r))
            .unwrap()
            .path;
        let bb = out.bounding_box();
        assert!(bb.height() > 70. && bb.height() < 85., "bb={bb:?}");
        // Asymmetric: only left side grows, right side stays near original.
        region.stops[1].left = 2.0;
        region.stops[1].right = 1.0;
        let asym = apply_all(&Layer::new(bar), &[region], unit(r))
            .unwrap()
            .path;
        let abb = asym.bounding_box();
        assert!(abb.height() > 54. && abb.height() < 65., "abb={abb:?}");
    }

    #[test]
    fn pinching_never_inverts_or_produces_non_finite() {
        let r = Rect::new(0., 0., 200., 40.);
        let bar = Kind::Rectangle { radius: 0. }.path(r);
        let mut region =
            extract_region(&bar, r, Point::new(100., 20.), Point::new(100., 20.), 8.).unwrap();
        region.stops[1].left = -0.5;
        region.stops[1].right = -0.5;
        let out = apply_all(&Layer::new(bar), &[region], unit(r))
            .unwrap()
            .path;
        assert!(out.is_finite());
        assert!(out.area().abs() > 100.);
    }
}

//! Shape interpolation (Blend) between two outlines with automatic start/winding
//! alignment and intermediate kink detection.
use kurbo::{BezPath, PathEl, Point, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Morph {
    /// Blend position between the first (0.0) and second (1.0) shape.
    pub weight: f64,
}
impl Default for Morph {
    fn default() -> Self {
        Self { weight: 0.5 }
    }
}
impl Morph {
    pub fn valid(self) -> bool {
        (0.0..=1.0).contains(&self.weight)
    }
}

/// A junction that is smooth in both masters but develops a tangent break when
/// interpolated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kink {
    pub at: Point,
    /// Deviation from a straight tangent, in degrees.
    pub angle: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MorphStatus {
    Ready { kinks: Vec<Kink> },
    Incompatible { a: usize, b: usize },
}
impl MorphStatus {
    pub fn kinks(&self) -> &[Kink] {
        match self {
            Self::Ready { kinks } => kinks,
            Self::Incompatible { .. } => &[],
        }
    }
    pub fn compatible(&self) -> bool {
        matches!(self, Self::Ready { .. })
    }
}

#[derive(Clone, Debug)]
pub struct MorphResult {
    pub path: BezPath,
    pub status: MorphStatus,
}

#[derive(Clone, Debug)]
struct Contour {
    closed: bool,
    /// Cubic control points: anchor, ctrl1, ctrl2, anchor, ...
    /// For closed contours, the final anchor is omitted (length is 3 * segments).
    points: Vec<Point>,
}
impl Contour {
    fn anchors(&self) -> usize {
        if self.closed {
            self.points.len() / 3
        } else if self.points.is_empty() {
            0
        } else {
            (self.points.len() - 1) / 3 + 1
        }
    }
    fn center(&self) -> Point {
        let mut sum = Vec2::ZERO;
        let mut count = 0usize;
        for i in (0..self.points.len()).step_by(3) {
            sum += self.points[i].to_vec2();
            count += 1;
        }
        if count == 0 {
            Point::ZERO
        } else {
            (sum / count as f64).to_point()
        }
    }
    fn reordered(&self, shift: usize, reversed: bool) -> Self {
        let n = self.points.len();
        let mut out = Vec::with_capacity(n);
        if self.closed {
            for j in 0..n {
                let idx = if reversed {
                    (shift + n - j) % n
                } else {
                    (shift + j) % n
                };
                out.push(self.points[idx]);
            }
        } else if reversed {
            out.extend(self.points.iter().rev().copied());
        } else {
            out.extend_from_slice(&self.points);
        }
        Self {
            closed: self.closed,
            points: out,
        }
    }
}

fn extract(path: &BezPath) -> Vec<Contour> {
    let mut contours = Vec::new();
    let mut current: Option<Vec<Point>> = None;
    for e in path.elements() {
        match *e {
            PathEl::MoveTo(p) => {
                if let Some(pts) = current.take()
                    && pts.len() >= 4
                {
                    contours.push(Contour {
                        closed: false,
                        points: pts,
                    });
                }
                current = Some(vec![p]);
            }
            PathEl::LineTo(p) => {
                if let Some(pts) = &mut current {
                    let s = *pts.last().unwrap();
                    pts.extend([s.lerp(p, 1. / 3.), p.lerp(s, 1. / 3.), p]);
                }
            }
            PathEl::QuadTo(q, p) => {
                if let Some(pts) = &mut current {
                    let s = *pts.last().unwrap();
                    pts.extend([s.lerp(q, 2. / 3.), p.lerp(q, 2. / 3.), p]);
                }
            }
            PathEl::CurveTo(a, b, p) => {
                if let Some(pts) = &mut current {
                    pts.extend([a, b, p]);
                }
            }
            PathEl::ClosePath => {
                if let Some(mut pts) = current.take() {
                    if pts.len() < 4 {
                        continue;
                    }
                    let first = pts[0];
                    let last = *pts.last().unwrap();
                    if last.distance_squared(first) <= 1e-12 {
                        pts.pop();
                    } else {
                        pts.extend([last.lerp(first, 1. / 3.), first.lerp(last, 1. / 3.)]);
                    }
                    if pts.len() >= 3 && pts.len().is_multiple_of(3) {
                        contours.push(Contour {
                            closed: true,
                            points: pts,
                        });
                    }
                }
            }
        }
    }
    if let Some(pts) = current
        && pts.len() >= 4
    {
        contours.push(Contour {
            closed: false,
            points: pts,
        });
    }
    contours
}

fn anchor_total(contours: &[Contour]) -> usize {
    contours.iter().map(Contour::anchors).sum()
}

/// Match contours of `a` to `b` with identical closure and point count,
/// minimizing centroid-to-centroid squared distance.
fn match_contours(a: &[Contour], b: &[Contour]) -> Option<Vec<usize>> {
    if a.len() != b.len() {
        return None;
    }
    let ca: Vec<_> = a.iter().map(Contour::center).collect();
    let cb: Vec<_> = b.iter().map(Contour::center).collect();
    let mut used = vec![false; b.len()];
    let mut order = Vec::with_capacity(a.len());
    for (i, contour_a) in a.iter().enumerate() {
        let best = (0..b.len())
            .filter(|&j| {
                !used[j]
                    && b[j].closed == contour_a.closed
                    && b[j].points.len() == contour_a.points.len()
            })
            .min_by(|&j1, &j2| {
                ca[i]
                    .distance_squared(cb[j1])
                    .total_cmp(&ca[i].distance_squared(cb[j2]))
            })?;
        used[best] = true;
        order.push(best);
    }
    Some(order)
}

/// Find the start index and winding direction of `b` that best matches `a`
/// relative to their centroids.
fn align_contour(a: &Contour, b: &Contour) -> Contour {
    let n = a.points.len();
    let ca = a.center().to_vec2();
    let cb = b.center().to_vec2();
    let score = |shift: usize, reversed: bool| -> f64 {
        let mut total = 0.;
        for j in 0..n {
            let idx = if a.closed {
                if reversed {
                    (shift + n - j) % n
                } else {
                    (shift + j) % n
                }
            } else if reversed {
                n - 1 - j
            } else {
                j
            };
            let pa = a.points[j] - ca;
            let pb = b.points[idx] - cb;
            let w = if j % 3 == 0 { 1.0 } else { 0.25 };
            total += w * pa.distance_squared(pb);
        }
        total
    };

    if a.closed {
        let mut best = (0usize, false, f64::INFINITY);
        for shift in (0..n).step_by(3) {
            for reversed in [false, true] {
                let s = score(shift, reversed);
                if s < best.2 {
                    best = (shift, reversed, s);
                }
            }
        }
        b.reordered(best.0, best.1)
    } else if score(0, true) < score(0, false) {
        b.reordered(0, true)
    } else {
        b.clone()
    }
}

fn is_straight(p0: Point, c1: Point, c2: Point, p3: Point) -> bool {
    let chord = p3 - p0;
    let len = chord.hypot();
    if len <= 1e-9 {
        return true;
    }
    let tol = (len * 1e-6).max(1e-9);
    let dist = |p: Point| {
        let v = p - p0;
        let cross = chord.cross(v).abs() / len;
        let t = chord.dot(v) / (len * len);
        cross <= tol && (-1e-6..=1. + 1e-6).contains(&t)
    };
    dist(c1) && dist(c2)
}

fn to_bez_path(contours: &[Contour]) -> BezPath {
    let mut path = BezPath::new();
    for c in contours {
        if c.points.is_empty() {
            continue;
        }
        path.move_to(c.points[0]);
        let n = c.points.len();
        if c.closed {
            for i in (0..n).step_by(3) {
                let p0 = c.points[i];
                let c1 = c.points[i + 1];
                let c2 = c.points[i + 2];
                let p3 = c.points[(i + 3) % n];
                if is_straight(p0, c1, c2, p3) {
                    path.line_to(p3);
                } else {
                    path.curve_to(c1, c2, p3);
                }
            }
            path.close_path();
        } else {
            for i in (0..n - 1).step_by(3) {
                let p0 = c.points[i];
                let c1 = c.points[i + 1];
                let c2 = c.points[i + 2];
                let p3 = c.points[i + 3];
                if is_straight(p0, c1, c2, p3) {
                    path.line_to(p3);
                } else {
                    path.curve_to(c1, c2, p3);
                }
            }
        }
    }
    path
}

fn tangent_break_deg(c: &Contour, anchor: usize) -> Option<f64> {
    let n = c.points.len();
    let prev = if anchor > 0 {
        c.points[anchor - 1]
    } else if c.closed {
        c.points[n - 1]
    } else {
        return None;
    };
    let next = if anchor + 1 < n {
        c.points[anchor + 1]
    } else {
        return None;
    };
    let p = c.points[anchor];
    let vin = p - prev;
    let vout = next - p;
    if vin.hypot() < 1e-9 || vout.hypot() < 1e-9 {
        return None;
    }
    let u = vin.normalize();
    let v = vout.normalize();
    Some(u.cross(v).atan2(u.dot(v)).abs().to_degrees())
}

fn detect_kinks(a: &Contour, b: &Contour, mid: &Contour, out: &mut Vec<Kink>) {
    const MASTER_SMOOTH_DEG: f64 = 1.0;
    const KINK_THRESHOLD_DEG: f64 = 2.0;

    let n = mid.points.len();
    for i in (0..n).step_by(3) {
        if !mid.closed && (i == 0 || i + 1 >= n) {
            continue;
        }
        let (Some(da), Some(db), Some(dm)) = (
            tangent_break_deg(a, i),
            tangent_break_deg(b, i),
            tangent_break_deg(mid, i),
        ) else {
            continue;
        };
        if da <= MASTER_SMOOTH_DEG && db <= MASTER_SMOOTH_DEG && dm > KINK_THRESHOLD_DEG {
            out.push(Kink {
                at: mid.points[i],
                angle: dm,
            });
        }
    }
}

/// Check whether two outlines can be interpolated.
pub fn compatibility(a: &BezPath, b: &BezPath) -> Result<(), (usize, usize)> {
    let ca = extract(a);
    let cb = extract(b);
    if !ca.is_empty() && match_contours(&ca, &cb).is_some() {
        Ok(())
    } else {
        Err((anchor_total(&ca), anchor_total(&cb)))
    }
}

/// Interpolate between `a` (weight 0.0) and `b` (weight 1.0).
pub fn interpolate(a: &BezPath, b: &BezPath, weight: f64) -> MorphResult {
    let t = weight.clamp(0., 1.);
    let ca = extract(a);
    let cb = extract(b);
    let Some(order) = (!ca.is_empty()).then(|| match_contours(&ca, &cb)).flatten() else {
        return MorphResult {
            path: a.clone(),
            status: MorphStatus::Incompatible {
                a: anchor_total(&ca),
                b: anchor_total(&cb),
            },
        };
    };

    let mut blended = Vec::with_capacity(ca.len());
    let mut kinks = Vec::new();
    for (contour_a, b_idx) in ca.iter().zip(order) {
        let contour_b = align_contour(contour_a, &cb[b_idx]);
        let points = contour_a
            .points
            .iter()
            .zip(&contour_b.points)
            .map(|(&pa, &pb)| pa.lerp(pb, t))
            .collect();
        let mid = Contour {
            closed: contour_a.closed,
            points,
        };
        detect_kinks(contour_a, &contour_b, &mid, &mut kinks);
        blended.push(mid);
    }

    MorphResult {
        path: to_bez_path(&blended),
        status: MorphStatus::Ready { kinks },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Shape;

    fn rect_path(x0: f64, y0: f64, x1: f64, y1: f64, reversed: bool, shift: usize) -> BezPath {
        let mut pts = [
            Point::new(x0, y0),
            Point::new(x1, y0),
            Point::new(x1, y1),
            Point::new(x0, y1),
        ];
        if reversed {
            pts.reverse();
        }
        pts.rotate_left(shift % 4);
        let mut p = BezPath::new();
        p.move_to(pts[0]);
        for &q in &pts[1..] {
            p.line_to(q);
        }
        p.close_path();
        p
    }

    #[test]
    fn aligns_reversed_and_shifted_closed_contours() {
        let a = rect_path(0., 0., 100., 100., false, 0);
        let b = rect_path(200., 0., 340., 140., true, 2);
        let res = interpolate(&a, &b, 0.5);
        assert!(res.status.compatible());
        assert!(res.status.kinks().is_empty());
        let bb = res.path.bounding_box();
        // Midpoint between [0..100]x[0..100] and [200..340]x[0..140] is [100..220]x[0..120].
        assert!((bb.x0 - 100.).abs() < 1e-6);
        assert!((bb.x1 - 220.).abs() < 1e-6);
        assert!((bb.y0 - 0.).abs() < 1e-6);
        assert!((bb.y1 - 120.).abs() < 1e-6);
    }

    #[test]
    fn reports_incompatible_anchor_counts() {
        let a = rect_path(0., 0., 100., 100., false, 0);
        let mut tri = BezPath::new();
        tri.move_to((0., 0.));
        tri.line_to((100., 0.));
        tri.line_to((50., 100.));
        tri.close_path();
        let res = interpolate(&a, &tri, 0.5);
        assert_eq!(res.status, MorphStatus::Incompatible { a: 4, b: 3 });
    }

    #[test]
    fn detects_kink_when_handle_ratios_mismatch() {
        // Master A: smooth junction at (100, 50), tangent horizontal, ratio 1:4.
        let mut a = BezPath::new();
        a.move_to((0., 100.));
        a.curve_to((30., 100.), (80., 50.), (100., 50.));
        a.curve_to((180., 50.), (220., 80.), (260., 100.));
        // Master B: smooth junction at (100, 90), tangent tilted 45 deg, ratio 4:1.
        let mut b = BezPath::new();
        b.move_to((0., 100.));
        b.curve_to((10., 110.), (20., 10.), (100., 90.));
        b.curve_to((120., 110.), (220., 110.), (260., 100.));

        let res = interpolate(&a, &b, 0.5);
        assert!(res.status.compatible());
        assert_eq!(res.status.kinks().len(), 1);
        assert!(res.status.kinks()[0].angle > 5.0);
    }

    #[test]
    fn no_kink_when_handle_ratios_match() {
        let mut a = BezPath::new();
        a.move_to((0., 100.));
        a.curve_to((30., 100.), (60., 50.), (100., 50.));
        a.curve_to((140., 50.), (220., 80.), (260., 100.));
        let mut b = BezPath::new();
        b.move_to((0., 100.));
        b.curve_to((10., 110.), (60., 50.), (100., 90.));
        b.curve_to((140., 130.), (220., 110.), (260., 100.));

        let res = interpolate(&a, &b, 0.5);
        assert!(res.status.compatible());
        assert!(res.status.kinks().is_empty());
    }
}

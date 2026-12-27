//! Keep strokes from getting too thin. A circle that touches both sides of the
//! shape tells how wide it is there. Where the circle is too small, the area
//! around its center grows to both sides alike.
use super::areas::{curves, fine};
use super::*;
use crate::appearance::contours;
use crate::metaball::{oriented, ring_area};
use i_overlay::core::fill_rule::FillRule;
use kurbo::Shape;

/// Both sides of a stroke face each other. Seen from the center of the circle,
/// a corner of 80 degrees is no stroke, and one of 40 degrees is.
const FACING: [f64; 2] = [100., 140.];

struct Wall {
    a: Point,
    along: Vec2,
    length: f64,
    /// The direction of the wall before.
    before: Vec2,
    /// Into the shape.
    inner: Vec2,
    /// The same at both ends. On a curve it changes along the wall.
    ends: [Vec2; 2],
}
impl Wall {
    fn normal(&self, place: f64) -> Vec2 {
        let t = place / self.length;
        (self.ends[0] * (1. - t) + self.ends[1] * t).normalize()
    }
}
/// The widest circle that touches the outline at a place.
#[derive(Clone, Copy)]
struct Touch {
    center: Point,
    radius: f64,
    /// Half of the width that the stroke gets here.
    half: f64,
    /// From the other side to this one.
    across: Vec2,
    /// The outline here, in its order.
    along: Vec2,
    /// The other side is a dent, which has no places of its own.
    dent: bool,
    full: bool,
}
struct Walls {
    all: Vec<Wall>,
    cell: f64,
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
}
impl Walls {
    fn new(all: Vec<Wall>, cell: f64) -> Self {
        let mut out = Self {
            all,
            cell,
            cells: Default::default(),
        };
        for (k, w) in out.all.iter().enumerate() {
            let r = Rect::from_points(w.a, w.a + w.along * w.length);
            for key in Self::keys(cell, r) {
                out.cells.entry(key).or_default().push(k)
            }
        }
        out
    }
    fn keys(cell: f64, r: Rect) -> impl Iterator<Item = (i64, i64)> {
        let at = |v: f64| (v / cell).floor() as i64;
        let (rows, y) = (at(r.y0)..=at(r.y1), (at(r.x0), at(r.x1)));
        rows.flat_map(move |j| (y.0..=y.1).map(move |i| (i, j)))
    }
    fn near(&self, r: Rect) -> Vec<usize> {
        let mut out: Vec<usize> = Self::keys(self.cell, r)
            .filter_map(|k| self.cells.get(&k))
            .flatten()
            .copied()
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
    fn touch(&self, own: &Wall, place: f64, half: f64) -> Option<Touch> {
        let p = own.a + own.along * place;
        let n = own.normal(place);
        let mut best: Option<(f64, Point, Option<Vec2>)> = None;
        let least = FACING[0].to_radians().cos();
        // Wider places next to a thin one show where it begins.
        let limit = half * 1.2;
        let near = self.near(Rect::from_center_size(p, (limit * 4., limit * 4.)));
        for w in near.iter().map(|&k| &self.all[k]) {
            let mut offer = |radius: f64, q: Point, normal: Option<Vec2>| {
                if !(radius > 0. && radius < limit) || best.is_some_and(|b| b.0 <= radius) {
                    return;
                }
                let c = p + n * radius;
                if (p - c).dot(q - c) < least * radius * radius {
                    best = Some((radius, q, normal))
                }
            };
            let d = p - w.a;
            let facing = 1. - n.dot(w.inner);
            if facing > 1e-6 {
                let radius = d.dot(w.inner) / facing;
                let place = (d + n * radius).dot(w.along);
                if (0.0..=w.length).contains(&place) {
                    offer(radius, w.a + w.along * place, Some(w.normal(place)))
                }
            }
            let v = w.a - p;
            let radius = v.hypot2() / (2. * v.dot(n));
            // A circle only rests on a corner that points into the shape.
            let rest = n * radius - v;
            if rest.dot(w.along) <= 0. && rest.dot(w.before) >= 0. {
                offer(radius, w.a, None)
            }
        }
        let (radius, q, normal) = best?;
        let center = p + n * radius;
        // Nothing may lie in between, or this would bridge a gap.
        let way = q - p;
        let crossed = near.iter().map(|&k| &self.all[k]).any(|w| {
            let det = way.cross(w.along);
            if det.abs() < way.hypot() * 1e-9 {
                return false;
            }
            let v = w.a - p;
            let (s, t) = (v.cross(w.along) / det, v.cross(way) / det);
            (1e-6..1. - 1e-6).contains(&s) && (0.0..=w.length).contains(&t)
        });
        if crossed {
            return None;
        }
        let open = (p - center)
            .dot(q - center)
            .clamp(-radius * radius, radius * radius);
        let angle = (open / (radius * radius)).acos().to_degrees();
        let s = ((angle - FACING[0]) / (FACING[1] - FACING[0])).clamp(0., 1.);
        Some(Touch {
            center,
            radius,
            half: radius + (half - radius).max(0.) * s * s * (3. - 2. * s),
            across: normal.map_or(p - q, |m| m - n).normalize(),
            along: own.along,
            dent: normal.is_none(),
            full: s >= 1.,
        })
    }
    /// How far the shape goes on in a direction, up to a limit.
    fn ahead(&self, p: Point, way: Vec2, limit: f64) -> Option<f64> {
        let near = self.near(Rect::from_center_size(p, (limit * 2., limit * 2.)));
        near.iter()
            .map(|&k| &self.all[k])
            .filter_map(|w| {
                let det = way.cross(w.along);
                let v = w.a - p;
                let (s, t) = (v.cross(w.along) / det, v.cross(way) / det);
                let slack = w.length * 1e-6;
                (way.dot(w.inner) < 0.
                    && s >= -limit * 1e-6
                    && s <= limit
                    && (-slack..=w.length + slack).contains(&t))
                .then_some(s.max(0.))
            })
            .min_by(f64::total_cmp)
    }
}

/// Every stroke of the closed contours gets at least this width. None if all of
/// them are wide enough.
pub(super) fn widen(path: &BezPath, width: f64) -> Option<BezPath> {
    let (mut closed, mut open) = (BezPath::new(), BezPath::new());
    for part in split(path) {
        if matches!(part.elements().last(), Some(PathEl::ClosePath)) {
            closed.extend(part)
        } else {
            open.extend(part)
        }
    }
    if closed.elements().is_empty() || width <= 0. {
        return None;
    }
    let extent = closed.bounding_box();
    let size = extent.width().max(extent.height());
    if size <= 0. {
        return None;
    }
    let half = width * 0.5;
    let rough = oriented(contours(&closed, size * 2e-5), FillRule::EvenOdd);
    let sign = rough.iter().map(|r| ring_area(r)).sum::<f64>().signum();
    let mut rings = Vec::new();
    let mut walls = Vec::new();
    for ring in &rough {
        let first = walls.len();
        for (k, a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            let (a, b) = (Point::new(a[0], a[1]), Point::new(b[0], b[1]));
            let length = a.distance(b);
            if length > size * 1e-9 {
                let along = (b - a) / length;
                walls.push(Wall {
                    a,
                    along,
                    length,
                    before: along,
                    inner: turned(along) * sign,
                    ends: [turned(along) * sign; 2],
                })
            }
        }
        for k in first..walls.len() {
            let last = if k == first { walls.len() } else { k } - 1;
            let (a, b) = (walls[last].along, walls[k].along);
            walls[k].before = a;
            if a.dot(b) > 0. && a.cross(b).abs() < CORNER {
                let normal = (walls[last].inner + walls[k].inner).normalize();
                walls[last].ends[1] = normal;
                walls[k].ends[0] = normal
            }
        }
        rings.push(first..walls.len())
    }
    let total: f64 = walls.iter().map(|w| w.length).sum();
    let step = (half * 0.25).clamp(total / 4000., total / 400.);
    let walls = Walls::new(walls, (half * 2.).max(size / 64.));
    let mut pieces: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut add = |points: &[Point]| {
        let mut ring: Vec<_> = points.iter().map(|p| [p.x, p.y]).collect();
        let area = ring_area(&ring);
        if area.abs() > size * size * 1e-14 {
            if area * sign < 0. {
                ring.reverse()
            }
            pieces.push(ring)
        }
    };
    let mut ends: Vec<(Point, Vec2, Vec2)> = Vec::new();
    for ring in rings {
        let mut places = Vec::new();
        for w in &walls.all[ring] {
            let count = (w.length / step).ceil().max(1.) as usize;
            for k in 0..count {
                // Next to a corner, but never on it.
                let part = match k {
                    0 if count > 1 => 0.02,
                    _ if count > 1 && k + 1 == count => count as f64 - 0.02,
                    _ => k as f64 + 0.5,
                };
                let place = w.length * part / count as f64;
                places.push(walls.touch(w, place, half))
            }
        }
        let n = places.len();
        // Straight sides stay in one piece.
        let mut strip: Option<[Point; 4]> = None;
        let thin = |t: &Touch| t.half > t.radius + half * 1e-3;
        for k in 0..n {
            let (i, j) = (&places[k], &places[(k + 1) % n]);
            let joined = match (i, j) {
                (Some(i), Some(j)) => {
                    let gap = i.center.distance(j.center);
                    let turn = i.across.cross(j.across).atan2(i.across.dot(j.across));
                    let smooth =
                        turn.abs() < 0.6 && gap <= step * 2.5 + (i.radius - j.radius).abs();
                    // At a tip the outline comes back on the other side.
                    let corner = gap <= (i.radius + j.radius) * 2. && turn.abs() < 2.6;
                    if (smooth || corner) && (thin(i) || thin(j)) {
                        let end = |t: &Touch, s: f64| t.center + t.across * (t.half * s);
                        // Both sides overlap a little, or fine gaps would stay.
                        let past = |t: &Touch| t.center - t.across * (t.radius * 0.3);
                        let next = [past(i), end(i, 1.), end(j, 1.), past(j)];
                        let flat = |a: Point, b: Point, c: Point| {
                            let (u, v) = (b - a, c - b);
                            u.dot(v) > 0. && u.cross(v).abs() < size * 1e-8 * u.hypot()
                        };
                        strip = Some(match strip {
                            Some([a, b, c, d])
                                if d == next[0] && flat(a, d, next[3]) && flat(b, c, next[2]) =>
                            {
                                [a, b, next[2], next[3]]
                            }
                            last => {
                                last.iter().for_each(|s| add(s));
                                next
                            }
                        });
                        if !smooth || i.dent || j.dent {
                            // The outer side of a bend.
                            let (a, b) = (end(i, -1.), end(j, -1.));
                            add(&[i.center, a, b, j.center]);
                            let (u, v) = (turned(i.across), turned(j.across));
                            let det = u.cross(v);
                            if det.abs() > 0.05 {
                                let tip = a + u * ((b - a).cross(v) / det);
                                let middle = i.center.midpoint(j.center);
                                if tip.distance(middle) < (i.half + j.half) * 1.5 {
                                    add(&[a, tip, b])
                                }
                            }
                        }
                    }
                    smooth || corner
                }
                _ => false,
            };
            if joined {
                continue;
            }
            // Go on to the end of the stroke.
            for (t, way) in [(i, 1.), (j, -1.)] {
                let Some(t) = t.as_ref().filter(|t| t.full && thin(t)) else {
                    continue;
                };
                let mut way = turned(t.across) * way;
                if turned(t.across).dot(t.along) < 0. {
                    way = -way
                }
                if let Some(far) = walls.ahead(t.center, way, t.radius * 1.5 + step) {
                    let (a, b) = (t.across * t.half, way * far);
                    let c = t.center;
                    add(&[c + a, c - a, c - a + b, c + a + b]);
                    ends.push((c + b, a, way))
                }
            }
        }
        strip.iter().for_each(|s| add(s))
    }
    // Where an outline crosses itself, two strokes end at the same point.
    let close = half * 0.02 + size * 1e-5;
    for (k, &(p, a, u)) in ends.iter().enumerate() {
        for &(q, b, v) in &ends[k + 1..] {
            if p.distance(q) <= close && u.dot(v) < -0.5 {
                let b = if a.dot(b) < 0. { -b } else { b };
                for s in [1., -1.] {
                    // A little more, so that no seam shows.
                    let back = [p - u * close, q - v * close];
                    add(&[
                        back[0],
                        back[0] + a * s,
                        p + a * s,
                        q + b * s,
                        back[1] + b * s,
                        back[1],
                    ])
                }
            }
        }
    }
    if pieces.is_empty() {
        return None;
    }
    let mut data = oriented(contours(&closed, fine(&closed)), FillRule::EvenOdd);
    data.extend(pieces);
    let mut whole = oriented(data, FillRule::NonZero);
    for ring in &mut whole {
        // Tips leave points in the middle of blunt ends.
        let mut kept: Vec<[f64; 2]> = Vec::with_capacity(ring.len());
        for (k, &q) in ring.iter().enumerate() {
            let last = kept.last().copied().unwrap_or(ring[ring.len() - 1]);
            let at = |p: [f64; 2]| Point::new(p[0], p[1]);
            let (a, p, b) = (at(last), at(q), at(ring[(k + 1) % ring.len()]));
            let (u, v) = (p - a, b - p);
            if u.dot(v) <= 0. || u.cross(v).abs() > size * 1e-7 * (b - a).hypot() {
                kept.push(q)
            }
        }
        *ring = kept
    }
    // Where a side starts to move, slivers stay open along it.
    whole.retain(|r| {
        let next = r.iter().cycle().skip(1);
        let around: f64 = r
            .iter()
            .zip(next)
            .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
            .sum();
        let area = ring_area(r) * sign;
        r.len() > 2 && (area > 0. || -area * 2. > around * width * 0.01)
    });
    let mut out = curves(&whole);
    out.extend(open);
    Some(out)
}
fn turned(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(d: &str) -> BezPath {
        BezPath::from_svg(d).unwrap()
    }
    fn near(a: Rect, b: Rect, limit: f64) {
        let far = [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1];
        assert!(far.iter().all(|v| v.abs() < limit), "{a:?} {b:?}")
    }
    #[test]
    fn a_thin_bar_grows_to_both_sides_and_keeps_its_length() {
        let bar = path("M0 0H200V4H0Z");
        let out = widen(&bar, 20.).unwrap();
        near(out.bounding_box(), Rect::new(0., -8., 200., 12.), 0.01);
        assert!((out.area().abs() - 4000.).abs() < 1., "{}", out.area());
        assert!(widen(&bar, 4.).is_none() && widen(&bar, 2.).is_none());
    }
    #[test]
    fn wide_shapes_keep_their_corners() {
        for d in ["M0 0H200V100H0Z", "M0 0H200V100H100V200H0Z"] {
            assert!(widen(&path(d), 20.).is_none(), "{d}")
        }
        let circle = Kind::Ellipse.path(Rect::new(0., 0., 80., 80.));
        assert!(widen(&circle, 20.).is_none());
    }
    #[test]
    fn only_the_thin_arm_changes() {
        // A bar with a thin arm on its right side.
        let shape = path("M0 0H50V98H150V102H50V200H0Z");
        let out = widen(&shape, 20.).unwrap();
        near(out.bounding_box(), Rect::new(0., 0., 150., 200.), 0.01);
        assert!(
            (out.area().abs() - (10_000. + 2_000.)).abs() < 2.,
            "{}",
            out.area()
        );
    }
    #[test]
    fn corners_of_thin_frames_stay_square() {
        let frame = path("M0 0H100V100H0ZM4 4V96H96V4Z");
        let out = widen(&frame, 12.).unwrap();
        near(out.bounding_box(), Rect::new(-4., -4., 104., 104.), 0.01);
        let expected = 108. * 108. - 84. * 84.;
        assert!((out.area().abs() - expected).abs() < 5., "{}", out.area());
    }
    #[test]
    fn a_gap_between_two_parts_stays_open() {
        let two = path("M0 0H50V100H0ZM54 0H104V100H54Z");
        assert!(widen(&two, 20.).is_none())
    }
    #[test]
    fn crossing_outlines_have_no_seam() {
        let wave = path(
            "M360 560C420 440 480 440 540 510S660 580 760 470C680 560 620 560 545 503S420 450 360 560Z",
        );
        let out = widen(&wave, 14.).unwrap();
        assert_eq!(split(&out).len(), 1, "one contour without holes");
        let star = path("M0 -100L20 -20L100 0L20 20L0 100L-20 20L-100 0L-20 -20Z");
        let out = widen(&star, 14.).unwrap();
        // Four dents, and two shoulders and two corners at each tip.
        assert_eq!(out.segments().count(), 20);
    }
    #[test]
    fn a_ring_stays_smooth() {
        let ring = |r: f64| Kind::Ellipse.path(Rect::new(100. - r, 100. - r, 100. + r, 100. + r));
        let mut shape = ring(80.);
        shape.extend(ring(77.));
        let out = widen(&shape, 11.).unwrap();
        let half = 5.5;
        let expected = std::f64::consts::TAU * 78.5 * 2. * half;
        let hole: f64 = split(&out)
            .iter()
            .map(|p| p.area().abs())
            .fold(f64::MAX, f64::min);
        let whole: f64 = split(&out)
            .iter()
            .map(|p| p.area().abs())
            .fold(0., f64::max);
        assert!(
            (whole - hole - expected).abs() < expected * 0.002,
            "{whole} {hole}"
        );
        assert!(junctions(&out).iter().all(|j| j.angle.unwrap_or(0.) < 1.));
    }
}

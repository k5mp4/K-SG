//! Joins like those of a squircle. An arc meets a shape with a sudden change of
//! curvature. Here the join begins earlier, bends more and more up to its middle,
//! and then less and less.
use crate::{appearance::Contours, metaball::without_spikes};
use kurbo::{Point, Rect, Vec2};
use rstar::{PointDistance, RTree, primitives::Line};
use std::{collections::BTreeSet, f64::consts::TAU};

/// How far a full blend reaches beyond the arc, as a part of its length.
const BEYOND: f64 = 0.6;
/// A blend does not follow a shape around more than this.
const FOLLOW: f64 = 1.3;

/// Integrated turn of a linear curvature ramp, shared with Curl.
fn ramp_turn(a: f64, b: f64, length: f64, s: f64) -> f64 {
    s * (a + (b - a) * s / (2. * length))
}

/// Displacement and slope for a straight-to-curved entrance. The three
/// linear ramps cancel the initial curvature, with zero net displacement
/// and slope at the far end so the rest of the spiral stays fixed.
pub(crate) fn curl_ramp(angle: f64, length: f64) -> (f64, f64) {
    if angle >= length {
        return (0., 0.);
    }
    let h = length / 3.;
    let (mut offset, mut slope) = (0., 0.);
    for (i, (a, b)) in [(-1., 5. / 6.), (5. / 6., -1. / 3.), (-1. / 3., 0.)]
        .into_iter()
        .enumerate()
    {
        let s = (angle - i as f64 * h).clamp(0., h);
        offset += s * slope + s * s * (a * 0.5 + (b - a) * s / (6. * h));
        slope += ramp_turn(a, b, h, s);
    }
    (offset, slope)
}

/// Position, direction and curvature.
#[derive(Clone, Copy, Debug)]
struct Pose {
    at: Point,
    to: Vec2,
    bend: f64,
}
/// A closed ring with the distance travelled up to each point.
struct Track {
    points: Vec<Point>,
    along: Vec<f64>,
    tolerance: f64,
}
impl Track {
    fn new(points: Vec<Point>, tolerance: f64) -> Self {
        let mut along = vec![0.];
        for k in 0..points.len() {
            let step = points[k].distance(points[(k + 1) % points.len()]);
            along.push(along[k] + step)
        }
        Self {
            points,
            along,
            tolerance,
        }
    }
    fn len(&self) -> usize {
        self.points.len()
    }
    fn total(&self) -> f64 {
        self.along[self.len()]
    }
    /// Distance at a point counted on over the seam.
    fn position(&self, k: usize) -> f64 {
        self.along[k % self.len()] + (k / self.len()) as f64 * self.total()
    }
    fn point(&self, k: usize) -> Point {
        self.points[k % self.len()]
    }
    /// Signed turn at a point.
    fn turn(&self, k: usize) -> f64 {
        let (a, b) = (self.point(k + self.len() - 1), self.point(k));
        let (u, v) = (b - a, self.point(k + 1) - b);
        u.cross(v).atan2(u.dot(v))
    }
    /// More than the facets of a curve make up.
    fn corner(&self, k: usize) -> bool {
        let (a, b) = (self.point(k + self.len() - 1), self.point(k));
        let (before, after) = (a.distance(b), b.distance(self.point(k + 1)));
        let turn = self.turn(k).abs();
        // Facets of a curve turn alike, and half as much at its end.
        let across = if before < after { self.len() - 1 } else { 1 };
        let alike = self.turn(k + across).abs();
        let short = before.min(after);
        // A curve this tight looks like a corner as well.
        turn > 0.4 || turn > 0.14 && (turn > alike * 3. || short * turn / 8. > self.tolerance * 4.)
    }
    /// The point after a distance. Facets only touch the curve at their ends,
    /// so prefer those unless the edge is long and therefore straight.
    fn at(&self, s: f64, snap: f64) -> (Point, f64) {
        let s = s.rem_euclid(self.total());
        let k = self.along.partition_point(|&v| v <= s).clamp(1, self.len()) - 1;
        let (a, b) = (self.along[k], self.along[k + 1]);
        let near = if s - a < b - s { k } else { k + 1 };
        if (self.along[near] - s).abs() <= snap {
            return (self.point(near), self.along[near] - s);
        }
        let t = (s - a) / (b - a).max(1e-12);
        (self.point(k).lerp(self.point(k + 1), t), 0.)
    }
    /// Measure the curve with the circle through three points.
    fn pose(&self, s: f64, reach: f64) -> Pose {
        let snap = reach * 0.4;
        let (p, moved) = self.at(s, snap);
        let s = s + moved;
        let (a, b) = (self.at(s - reach, snap).0, self.at(s + reach, snap).0);
        let (u, v, w) = (p - a, b - p, b - a);
        let size = u.hypot() * v.hypot() * w.hypot();
        let bend = if size > 0. {
            2. * u.cross(v) / size
        } else {
            0.
        };
        let to = u * v.hypot2() + v * u.hypot2();
        let to = if to.hypot() > 0. { to.normalize() } else { w };
        Pose { at: p, to, bend }
    }
}

/// A curve whose bend changes evenly to a peak, may stay there for a while as an
/// arc, and changes evenly to that of the other end.
#[derive(Clone, Copy)]
struct Join {
    from: Pose,
    end: f64,
    peak: f64,
    /// Lengths of both halves, and the part of each that is not an arc.
    parts: [f64; 2],
    ramps: [f64; 2],
}
impl Join {
    /// Walk along both parts in small steps.
    fn walk(&self, steps: usize, mut visit: impl FnMut(Point)) -> (Point, f64) {
        let mut at = self.from.at;
        let mut angle = self.from.to.atan2();
        let pieces = [
            (self.from.bend, self.peak, self.parts[0] * self.ramps[0]),
            (self.peak, self.peak, self.parts[0] * (1. - self.ramps[0])),
            (self.peak, self.peak, self.parts[1] * (1. - self.ramps[1])),
            (self.peak, self.end, self.parts[1] * self.ramps[1]),
        ];
        for (a, b, length) in pieces {
            if length <= 0. {
                continue;
            }
            let direction = |s: f64| Vec2::from_angle(angle + ramp_turn(a, b, length, s));
            let h = length / steps as f64;
            for k in 0..steps {
                let s = k as f64 * h;
                let (u, v, w) = (direction(s), direction(s + h * 0.5), direction(s + h));
                at += (u + v * 4. + w) * (h / 6.);
                visit(at)
            }
            angle += (a + b) * 0.5 * length
        }
        (at, angle - self.from.to.atan2())
    }
    /// Find the peak and both lengths that lead to the other end.
    fn solve(
        from: Pose,
        to: Pose,
        turn: f64,
        length: f64,
        ramps: [f64; 2],
        tolerance: f64,
    ) -> Option<Self> {
        let ends = (from.bend * ramps[0] + to.bend * ramps[1]) * length * 0.25;
        let share = 1. - (ramps[0] + ramps[1]) * 0.25;
        let mut x = [(turn - ends) / share, 0.5, 0.5];
        let make = |x: [f64; 3]| Self {
            from,
            end: to.bend,
            peak: x[0] / length,
            parts: [x[1] * length, x[2] * length],
            ramps,
        };
        let miss = |x: [f64; 3]| {
            let (at, angle) = make(x).walk(8, |_| ());
            let d = (at - to.at) / length;
            [d.x, d.y, angle - turn]
        };
        let size = |f: [f64; 3]| f.iter().map(|v| v * v).sum::<f64>();
        let mut f = miss(x);
        for _ in 0..24 {
            if size(f) < 1e-14 {
                break;
            }
            let columns: [[f64; 3]; 3] = std::array::from_fn(|k| {
                let mut y = x;
                y[k] += 1e-6;
                let g = miss(y);
                std::array::from_fn(|i| (g[i] - f[i]) / 1e-6)
            });
            // Without a difference in curvature the split between both parts has
            // no effect. The damping leaves it alone then.
            let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            let normal: [[f64; 3]; 3] = std::array::from_fn(|i| {
                std::array::from_fn(|k| {
                    dot(columns[i], columns[k]) + if i == k { 1e-7 } else { 0. }
                })
            });
            let right = columns.map(|c| dot(c, f));
            let det = |[a, b, c]: [[f64; 3]; 3]| {
                a[0] * (b[1] * c[2] - b[2] * c[1]) - b[0] * (a[1] * c[2] - a[2] * c[1])
                    + c[0] * (a[1] * b[2] - a[2] * b[1])
            };
            let whole = det(normal);
            let step: [f64; 3] = std::array::from_fn(|k| {
                let mut c = normal;
                c[k] = right;
                det(c) / whole
            });
            // Far steps lead to loops.
            let scale = (0.4 / step[1].abs().max(step[2].abs()).max(step[0].abs() / 4.)).min(1.);
            for k in 0..3 {
                x[k] -= step[k] * scale
            }
            x[1] = x[1].clamp(0.02, 1.5);
            x[2] = x[2].clamp(0.02, 1.5);
            if !x[0].is_finite() {
                return None;
            }
            f = miss(x)
        }
        let close = f[0].hypot(f[1]) * length < tolerance * 2. && f[2].abs() < 0.02;
        (close && x[1] + x[2] < 1.5).then(|| make(x))
    }
}

/// Replace all arcs of the rings that are not a part of the original shapes.
pub(crate) fn soften_joins(
    rings: Contours,
    shapes: &Contours,
    amount: f64,
    tolerance: f64,
) -> Contours {
    let edges = shapes.iter().flat_map(|ring| {
        let next = ring.iter().cycle().skip(1);
        ring.iter().zip(next).map(|(&a, &b)| Line::new(a, b))
    });
    let edges = RTree::bulk_load(edges.collect());
    let near = (tolerance * 3.).powi(2);
    let original = |p: &[f64; 2]| edges.locate_within_distance(*p, near).next().is_some();
    let rings: Vec<_> = rings
        .into_iter()
        .map(|ring| {
            // Wider needles than elsewhere would count as corners here.
            let ring = without_spikes(ring, tolerance * 12.);
            let own = ring.iter().map(original).collect();
            let (ring, own) = without_steps(ring, own, tolerance * 8.);
            Ring::new(ring, &own, tolerance)
        })
        .collect();
    let mut spans: Vec<Vec<_>> = rings
        .iter()
        .map(|r| (0..r.arcs.len()).map(|i| r.span(i, amount, 0)).collect())
        .collect();
    // The more a join blends in, the closer it can come to the one on the other
    // side of a thin neck. Go back towards the arcs there.
    for _ in 0..PARTS.len() {
        let all: Vec<_> = (0..rings.len())
            .flat_map(|k| (0..spans[k].len()).map(move |i| (k, i)))
            .filter(|&(k, i)| spans[k][i].is_some())
            .collect();
        let mut tight = BTreeSet::new();
        for (n, &one) in all.iter().enumerate() {
            for &two in &all[..n] {
                let [a, b] = [one, two].map(|(k, i)| &spans[k][i].as_ref().unwrap().curve);
                let arcs = || {
                    let [a, b] = [one, two].map(|(k, i)| rings[k].arc(i));
                    distance(&a, &b).unwrap_or(0.)
                };
                if boxes_meet(a, b) && distance(a, b).is_none_or(|d| d < arcs() * 0.5) {
                    tight.extend([one, two])
                }
            }
        }
        if tight.is_empty() {
            break;
        }
        for (k, i) in tight {
            let level = spans[k][i].as_ref().unwrap().level + 1;
            spans[k][i] = rings[k].span(i, amount, level)
        }
    }
    let drawn = rings.iter().zip(&spans);
    drawn.map(|(r, spans)| r.draw(spans)).collect()
}
/// Shares of the full length to try. A shorter blend has a solution when the
/// long one has none.
const PARTS: [f64; 3] = [1., 0.6, 0.3];

fn boxes_meet(a: &[Point], b: &[Point]) -> bool {
    let [a, b] = [a, b].map(|c| {
        let first = Rect::from_points(c[0], c[0]);
        c.iter().fold(first, |r, &p| r.union_pt(p))
    });
    a.overlaps(b)
}
/// The smallest distance between two curves, or nothing if they cross.
fn distance(a: &[Point], b: &[Point]) -> Option<f64> {
    let side = |p: Point, q: Point, r: Point| (q - p).cross(r - p);
    let mut least = f64::INFINITY;
    for u in a.windows(2) {
        for v in b.windows(2) {
            if side(u[0], u[1], v[0]) * side(u[0], u[1], v[1]) < 0.
                && side(v[0], v[1], u[0]) * side(v[0], v[1], u[1]) < 0.
            {
                return None;
            }
            let line = Line::new([v[0].x, v[0].y], [v[1].x, v[1].y]);
            least = least.min(line.distance_2(&[u[0].x, u[0].y]))
        }
    }
    Some(least.sqrt())
}
/// Arcs miss the shapes by less than the tolerance. Leave out the tiny steps
/// where they meet, which would look like corners. Real corners stay.
fn without_steps(ring: Vec<[f64; 2]>, own: Vec<bool>, least: f64) -> (Vec<[f64; 2]>, Vec<bool>) {
    let at = |k: usize| Point::new(ring[k][0], ring[k][1]);
    let mut kept: Vec<usize> = (0..ring.len()).collect();
    let mut i = 0;
    while kept.len() > 3 && i < kept.len() {
        let n = kept.len();
        let [a, b, c, d] = [n - 1, 0, 1, 2].map(|k| at(kept[(i + k) % n]));
        if b.distance(c) >= least {
            i += 1;
            continue;
        }
        let turn = |u: Vec2, v: Vec2| u.cross(v).atan2(u.dot(v)).abs();
        // Leaving out one of both points, keep the one that bends more.
        let (first, second) = (turn(b - a, c - b), turn(c - b, d - c));
        let straight = turn(b - a, d - c) < 0.2;
        let (left, right) = (own[kept[i]], own[kept[(i + 1) % n]]);
        let drop_first = if straight {
            !left && right
        } else {
            first < second
        };
        kept.remove(if drop_first { i } else { (i + 1) % n });
    }
    (
        kept.iter().map(|&k| ring[k]).collect(),
        kept.iter().map(|&k| own[k]).collect(),
    )
}
/// A part of the ring from one distance to another, and the curve in its place.
struct Span {
    start: f64,
    stop: f64,
    curve: Vec<Point>,
    level: usize,
}
struct Ring {
    track: Track,
    /// First and last point, which can lie beyond the seam, and the length.
    arcs: Vec<(usize, usize, f64)>,
}
impl Ring {
    fn new(ring: Vec<[f64; 2]>, own: &[bool], tolerance: f64) -> Self {
        let n = ring.len();
        let points = ring.iter().map(|p| Point::new(p[0], p[1])).collect();
        let track = Track::new(points, tolerance);
        // Arcs run from one point of a shape to the next, or to a tip where two
        // arcs meet.
        let ends: Vec<_> = (0..n).filter(|&k| own[k] || track.corner(k)).collect();
        // A softened corner next to a join bends the other way, so it is a separate arc.
        let mut parts = Vec::new();
        for (i, &a) in ends.iter().enumerate() {
            let b = ends.get(i + 1).copied().unwrap_or(ends[0] + n);
            split(&track, a, b, &mut parts)
        }
        let mut arcs = Vec::new();
        for (a, b) in parts {
            let length = track.position(b) - track.position(a);
            let turn: f64 = (a + 1..b).map(|k| track.turn(k)).sum();
            if b > a + 3 && length > tolerance * 20. && turn.abs() > 0.05 {
                arcs.push((a, b, length))
            }
        }
        Self { track, arcs }
    }
    fn arc(&self, i: usize) -> Vec<Point> {
        let (a, b, _) = self.arcs[i];
        (a..=b).map(|k| self.track.point(k)).collect()
    }
    /// The blend for an arc, beginning with one of the shares.
    fn span(&self, i: usize, amount: f64, level: usize) -> Option<Span> {
        let Self { track, arcs } = self;
        let (n, count, tolerance) = (track.len(), arcs.len(), track.tolerance);
        let (a, b, length) = arcs[i];
        let (before, after) = (arcs[(i + count - 1) % count].1, arcs[(i + 1) % count].0);
        // The free outline on both sides, up to the next arc or corner.
        let back = {
            let stop = if i == 0 {
                before as isize - n as isize
            } else {
                before as isize
            };
            free(track, a, a as isize - stop, false)
        };
        let ahead = {
            let stop = if i + 1 == count { after + n } else { after };
            free(track, b, stop as isize - b as isize, true)
        };
        let (from, to) = (track.position(a), track.position(b));
        let arc: f64 = (a + 1..b).map(|k| track.turn(k)).sum();
        let round = circle(
            track.point(a + 1),
            track.point((a + b) / 2),
            track.point(b - 1),
        );
        // Two arcs that bend to different sides meet without any bend.
        let meeting = |other: usize, k: usize| {
            let (c, d, _) = arcs[other];
            let own = !track.corner(k) && other != i && (c % n == k % n || d % n == k % n);
            let around = circle(
                track.point(c + 1),
                track.point((c + d) / 2),
                track.point(d - 1),
            );
            let (one, two) = (round.filter(|_| own)?, around?);
            if one.1 * two.1 > 0. {
                return None;
            }
            let at = track.point(k);
            let to =
                |(center, bend): (Point, f64)| (at - center).turn_90().normalize() * bend.signum();
            let to = (to(one) + to(two)).normalize();
            Some(Pose { at, to, bend: 0. })
        };
        let (begun, ended) = (
            meeting((i + count - 1) % count, a),
            meeting((i + 1) % count, b),
        );
        for (level, part) in PARTS.into_iter().enumerate().skip(level) {
            let wanted = length * BEYOND * amount * part;
            // At a corner or a tip the arc itself has to be the beginning.
            let inside = length * 0.15;
            let measurable = (40. * tolerance * length).sqrt();
            let usable = |room: f64| {
                let used = wanted.min(room);
                if used < tolerance * 10. || room < measurable {
                    0.
                } else {
                    used
                }
            };
            // The bend moves towards the shorter side, but has to stay between
            // both ends. So one side cannot be much longer than the other.
            let least = usable(back).min(usable(ahead));
            let limit = length * 0.3 + least * 1.6;
            let end = |s: f64, room: f64, outwards: f64, met: Option<Pose>| {
                if let Some(pose) = met {
                    return (s, pose, 1.);
                }
                let used = usable(room).min(limit);
                if used == 0. {
                    let s = s - inside * outwards;
                    let (at, moved) = track.at(s, inside);
                    let pose = round.map_or_else(
                        || track.pose(s, inside * 0.8),
                        |(center, bend)| Pose {
                            at,
                            to: (at - center).turn_90().normalize() * bend.signum(),
                            bend,
                        },
                    );
                    return (s + moved, pose, 1.);
                }
                let s = s + used * outwards;
                let mut pose = track.pose(s, used * 0.5);
                let s = nearest(track, s, pose.at, used * 0.5);
                // Facets hide the bend of a short piece. Look a bit farther.
                let clear = measurable.min(room * 0.5);
                if used < clear {
                    pose.bend = track.pose(s + (clear - used) * outwards, clear * 0.8).bend
                }
                // Close to an arc its middle part stays an arc.
                (s, pose, (2. * used / (length * 0.5 + used)).min(1.))
            };
            let (start, first, ramp) = end(from, back, -1., begun);
            let (stop, last, other) = end(to, ahead, 1., ended);
            if start > from && stop < to {
                break;
            }
            let along: f64 = (a..2 * n + b)
                .rev()
                .map(|k| (k, track.position(k)))
                .filter(|&(_, s)| s - track.total() > start && s - track.total() < stop)
                .map(|(k, _)| track.turn(k))
                .sum();
            let turn = first.to.cross(last.to).atan2(first.to.dot(last.to));
            let turn = turn + ((along - turn) / TAU).round() * TAU;
            let Some(join) = Join::solve(first, last, turn, stop - start, [ramp, other], tolerance)
            else {
                continue;
            };
            if join.peak * arc <= 0. {
                continue;
            }
            let tight = join.peak.abs().max(first.bend.abs()).max(last.bend.abs());
            let steps = (stop - start) * 0.5 * (tight / (8. * tolerance)).sqrt();
            let mut curve = vec![first.at];
            join.walk(steps.ceil().clamp(6., 96.) as usize, |p| curve.push(p));
            // Spread what little is missing over the whole length.
            let count = curve.len() as f64 - 1.;
            let missing = last.at - curve[curve.len() - 1];
            for (k, p) in curve.iter_mut().enumerate() {
                *p += missing * (k as f64 / count)
            }
            return Some(Span {
                start,
                stop,
                curve,
                level,
            });
        }
        None
    }
    fn draw(&self, spans: &[Option<Span>]) -> Vec<[f64; 2]> {
        let track = &self.track;
        let (n, tolerance) = (track.len(), track.tolerance);
        let spans: Vec<_> = spans.iter().flatten().collect();
        if spans.is_empty() {
            return track.points.iter().map(|p| [p.x, p.y]).collect();
        }
        // Copy the ring between the new parts.
        let total = track.total();
        let mut result: Vec<[f64; 2]> = Vec::new();
        let mut push = |p: Point| {
            if result
                .last()
                .is_none_or(|q| p.distance(Point::new(q[0], q[1])) > tolerance * 1e-3)
            {
                result.push([p.x, p.y])
            }
        };
        for (
            i,
            Span {
                stop: end, curve, ..
            },
        ) in spans.iter().enumerate()
        {
            curve.iter().for_each(|&p| push(p));
            let next = spans.get(i + 1).map_or(spans[0].start + total, |s| s.start);
            let gap = tolerance * 1e-3;
            let first = (0..2 * n + 1).find(|&k| track.position(k) - total > end - gap);
            for k in first.unwrap_or(2 * n)..3 * n {
                let s = track.position(k) - total;
                if s >= next - gap {
                    break;
                }
                if s > end + gap {
                    push(track.point(k))
                }
            }
        }
        result
    }
}
/// Divide the points between two others where the outline begins to bend to the
/// other side.
fn split(track: &Track, a: usize, b: usize, parts: &mut Vec<(usize, usize)>) {
    let (mut sum, mut most, mut least) = (0., (0., a), (0., a));
    for k in a + 1..b {
        sum += track.turn(k);
        if sum > most.0 {
            most = (sum, k)
        }
        if sum < least.0 {
            least = (sum, k)
        }
    }
    let clear = 0.05;
    let k = if most.0.min(most.0 - sum) > clear {
        most.1
    } else if least.0.max(least.0 - sum) < -clear {
        least.1
    } else {
        return parts.push((a, b));
    };
    split(track, a, k, parts);
    split(track, k, b, parts)
}
/// Center and signed curvature of the circle through three points.
fn circle(a: Point, b: Point, c: Point) -> Option<(Point, f64)> {
    let (u, v) = (b - a, c - a);
    let area = u.cross(v);
    let size = u.hypot() * v.hypot() * (c - b).hypot();
    if area.abs() < 1e-9 * u.hypot() * v.hypot() || size == 0. {
        return None;
    }
    let center = a + (u.hypot2() * v - v.hypot2() * u).turn_90() * (-0.5 / area);
    Some((center, 2. * area / size))
}
/// Distance on the ring at a point that was found close to another one.
fn nearest(track: &Track, s: f64, p: Point, within: f64) -> f64 {
    let (q, moved) = track.at(s, within * 0.5);
    if q.distance(p) < 1e-9 { s + moved } else { s }
}
/// How far a blend may go on from the end of an arc along the shape. The next
/// arc needs its part as well.
fn free(track: &Track, from: usize, steps: isize, forward: bool) -> f64 {
    let n = track.len();
    let steps = steps.rem_euclid(n as isize) as usize;
    let key = |k: usize| if forward { from + k } else { from + 2 * n - k };
    if track.corner(key(0)) {
        return 0.;
    }
    let walked = |k: usize| (track.position(key(k)) - track.position(key(0))).abs();
    let (mut turn, mut follow) = (0., f64::INFINITY);
    for k in 1..=steps {
        // Measuring at the beginning of a blend looks half as far ahead.
        if k == steps {
            return follow.min(walked(k) * 0.5);
        }
        if track.corner(key(k)) {
            return follow.min(walked(k) * 0.65);
        }
        turn += track.turn(key(k));
        if f64::abs(turn) > FOLLOW {
            follow = follow.min(walked(k))
        }
    }
    0.
}

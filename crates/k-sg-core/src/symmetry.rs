//! Symmetry of outlines, compared by their control points.
use super::*;
mod build;
use PathEl::*;
pub(crate) use build::cut;
pub use build::{Axis, SymmetryKind};
use std::f64::consts::{FRAC_PI_2, PI};

/// Mirrors and half turns undo themselves when applied twice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Symmetry {
    /// Mirrored across a line. The angle is its direction in radians.
    Line { at: Point, angle: f64 },
    /// Turned by 180 degrees around a point.
    Point(Point),
    /// Turned in equal steps around a point. Only found where it was made.
    Turn { at: Point, count: u32 },
}
impl Symmetry {
    /// Directions within 0.05 degrees of an axis count as exact.
    fn line(at: Point, angle: f64) -> Self {
        let mut angle = angle.rem_euclid(PI);
        let quarter = (angle / FRAC_PI_2).round();
        if (angle - quarter * FRAC_PI_2).abs() < 0.05_f64.to_radians() {
            angle = quarter % 2. * FRAC_PI_2
        }
        Self::Line { at, angle }
    }
    pub fn affine(self) -> Affine {
        match self {
            Self::Turn { at, count } => build::turn(at, 1, count),
            Self::Point(c) => Affine::new([-1., 0., 0., -1., 2. * c.x, 2. * c.y]),
            Self::Line { at, angle } => {
                let (s, c) = if self.vertical() {
                    (0., -1.)
                } else if self.horizontal() {
                    (0., 1.)
                } else {
                    (2. * angle).sin_cos()
                };
                let (x, y) = (at.x - c * at.x - s * at.y, at.y - s * at.x + c * at.y);
                Affine::new([c, s, s, -c, x, y])
            }
        }
    }
    /// Everything that the outline looks the same after.
    pub fn maps(self) -> Vec<Affine> {
        match self {
            Self::Turn { at, count } => (1..count).map(|k| build::turn(at, k, count)).collect(),
            _ => vec![self.affine()],
        }
    }
    pub fn vertical(self) -> bool {
        matches!(self, Self::Line { angle, .. } if angle == FRAC_PI_2)
    }
    pub fn horizontal(self) -> bool {
        matches!(self, Self::Line { angle, .. } if angle == 0.)
    }
    /// Common symmetries first.
    pub(crate) fn rank(self) -> (u8, f64) {
        match self {
            _ if self.vertical() => (0, 0.),
            _ if self.horizontal() => (1, 0.),
            Self::Point(_) => (2, 0.),
            Self::Line { angle, .. } => (3, angle),
            Self::Turn { .. } => (4, 0.),
        }
    }
    /// Whether both can hold for the same artwork without demanding a third
    /// relation that is neither a mirror nor a half turn.
    pub(crate) fn fits(self, other: Self, tolerance: f64) -> bool {
        let near = |a: Affine| {
            let (a, b) = (a.as_coeffs(), Affine::IDENTITY.as_coeffs());
            (0..6).all(|k| (a[k] - b[k]).abs() < if k < 4 { 1e-3 } else { tolerance })
        };
        let both = self.affine() * other.affine();
        near(both * both) && !near(both)
    }
}

/// One contour as cubic control points: anchor, control, control, anchor and so
/// on. A closed contour is cyclic and does not repeat its first anchor.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Contour {
    pub closed: bool,
    pub points: Vec<Point>,
}
/// Contour and position in it.
pub(crate) type Slot = (usize, usize);
#[derive(Clone, Default, Debug)]
pub(crate) struct Net {
    pub contours: Vec<Contour>,
    /// For each path element, its end anchor and the start of its span.
    anchors: Vec<Option<Slot>>,
    spans: Vec<Option<Slot>>,
}
impl Net {
    const LIMIT: usize = 6000;

    pub fn new(path: &BezPath) -> Option<Self> {
        if path.elements().len() > Self::LIMIT / 3 {
            return None;
        }
        let mut net = Self::default();
        let mut open = false;
        for e in path.iter() {
            if let MoveTo(p) = e {
                net.anchors.push(Some((net.contours.len(), 0)));
                net.spans.push(None);
                net.contours.push(Contour {
                    closed: false,
                    points: vec![p],
                });
                open = true;
                continue;
            }
            if !open {
                return None;
            }
            let c = net.contours.len() - 1;
            let points = &mut net.contours[c].points;
            let from = points.len() - 1;
            let start = points[from];
            let (a, b, end) = match e {
                LineTo(p) => (start, p, p),
                QuadTo(q, p) => (start.lerp(q, 2. / 3.), p.lerp(q, 2. / 3.), p),
                CurveTo(a, b, p) => (a, b, p),
                _ => {
                    open = false;
                    net.contours[c].closed = true;
                    net.anchors.push(None);
                    let points = &mut net.contours[c].points;
                    if from > 0 && start == points[0] {
                        // The last element already returned to the start.
                        points.pop();
                        let last = net.anchors.len() - 2;
                        net.anchors[last] = Some((c, 0));
                        net.spans.push(None);
                    } else {
                        points.extend([start, points[0]]);
                        net.spans.push(Some((c, from)));
                    }
                    continue;
                }
            };
            points.extend([a, b, end]);
            net.anchors.push(Some((c, from + 3)));
            net.spans.push(Some((c, from)));
        }
        Some(net)
    }
    pub fn at(&self, (c, j): Slot) -> Point {
        self.contours[c].points[j]
    }
    pub fn anchor(&self, element: usize) -> Option<Slot> {
        *self.anchors.get(element)?
    }
    pub fn span(&self, element: usize) -> Option<Slot> {
        *self.spans.get(element)?
    }
    pub fn control(&self, element: usize, second: bool) -> Option<Slot> {
        let (c, j) = self.span(element)?;
        Some((c, j + 1 + usize::from(second)))
    }
    /// The first element that ends at an anchor. A closed start is its MoveTo.
    pub fn anchor_element(&self, slot: Slot) -> Option<usize> {
        self.anchors.iter().position(|&s| s == Some(slot))
    }
    pub fn span_element(&self, slot: Slot) -> Option<usize> {
        self.spans.iter().position(|&s| s == Some(slot))
    }
    /// The control points on both sides of an anchor.
    pub fn beside(&self, (c, j): Slot) -> [Option<Slot>; 2] {
        let contour = &self.contours[c];
        let n = contour.points.len();
        let wrap = contour.closed && n > 1;
        [
            if j > 0 {
                Some((c, j - 1))
            } else {
                wrap.then(|| (c, n - 1))
            },
            (j + 1 < n).then_some((c, j + 1)),
        ]
    }
    pub fn same_shape(&self, other: &Self) -> bool {
        self.contours.len() == other.contours.len()
            && self
                .contours
                .iter()
                .zip(&other.contours)
                .all(|(a, b)| a.closed == b.closed && a.points.len() == b.points.len())
    }
    pub fn slots(&self) -> impl Iterator<Item = Slot> {
        self.contours
            .iter()
            .enumerate()
            .flat_map(|(c, contour)| (0..contour.points.len()).map(move |j| (c, j)))
    }
    fn points(&self) -> impl Iterator<Item = Point> {
        self.contours.iter().flat_map(|c| c.points.iter().copied())
    }
    fn middle(&self) -> Point {
        let n = self.points().count().max(1);
        let sum: Vec2 = self.points().map(Point::to_vec2).sum();
        (sum / n as f64).to_point()
    }
    /// Differences that nobody sees, such as rounded numbers in an SVG.
    pub fn tolerance(&self) -> f64 {
        let first = self.points().next().unwrap_or_default();
        let r = self
            .points()
            .fold(Rect::from_points(first, first), |r, p| r.union_pt(p));
        (r.width().hypot(r.height()) * 5e-4).max(1e-9)
    }
    /// How the points of this outline land on another one.
    fn onto(&self, other: &Self, map: Affine, tolerance: f64) -> Option<Matching> {
        if self.contours.len() != other.contours.len() {
            return None;
        }
        let near = |a: Point, b: Point| (map * a).distance_squared(b) <= tolerance * tolerance;
        let mut used = vec![false; other.contours.len()];
        let mut result = Vec::new();
        for a in &self.contours {
            let n = a.points.len();
            let landing = other.contours.iter().enumerate().find_map(|(to, b)| {
                if used[to] || a.closed != b.closed || n != b.points.len() {
                    return None;
                }
                // Drawn from any anchor, and in either direction.
                (0..n)
                    .step_by(3)
                    .filter(|&k| a.closed || k == 0 || k == n - 1)
                    .filter(|&k| near(a.points[0], b.points[k]))
                    .flat_map(|shift| {
                        [true, false].map(|reversed| Landing {
                            to,
                            shift,
                            reversed,
                            n,
                        })
                    })
                    .filter(|l| a.closed || n == 1 || l.reversed == (l.shift > 0))
                    .find(|l| (0..n).all(|j| near(a.points[j], b.points[l.position(j)])))
            })?;
            used[landing.to] = true;
            result.push(landing);
        }
        Some(Matching(result))
    }
}
#[derive(Clone, Copy, Debug)]
struct Landing {
    to: usize,
    shift: usize,
    reversed: bool,
    n: usize,
}
impl Landing {
    fn position(&self, j: usize) -> usize {
        if self.reversed {
            (self.shift + self.n - j) % self.n
        } else {
            (self.shift + j) % self.n
        }
    }
}
/// Which control point is the image of which.
#[derive(Clone, Debug)]
pub(crate) struct Matching(Vec<Landing>);
impl Matching {
    pub fn image(&self, (c, j): Slot) -> Slot {
        let l = &self.0[c];
        (l.to, l.position(j))
    }
    /// The image of a span, given and returned by the position of its start.
    pub fn span(&self, (c, j): Slot) -> (Slot, bool) {
        let l = &self.0[c];
        let end = (j + if l.reversed { 3 } else { 0 }) % l.n;
        ((l.to, l.position(end)), l.reversed)
    }
}

/// Directions that could mirror a around its middle, so that its farthest point
/// lands on a point of b.
fn directions(a: &Net, b: &Net, tolerance: f64) -> Vec<f64> {
    let (from, to) = (a.middle(), b.middle());
    let Some(u) = a
        .points()
        .map(|p| p - from)
        .max_by(|u, v| u.hypot2().total_cmp(&v.hypot2()))
    else {
        return vec![];
    };
    let mut result: Vec<f64> = Vec::new();
    for v in b.points().map(|p| p - to) {
        if (u.hypot() - v.hypot()).abs() > 2. * tolerance {
            continue;
        }
        let angle = ((u.atan2() + v.atan2()) * 0.5).rem_euclid(PI);
        let known = |&old: &f64| {
            let d = (old - angle).abs();
            d.min(PI - d) < 1e-3
        };
        if !result.iter().any(known) {
            result.push(angle)
        }
    }
    result
}

/// Symmetries of one outline. Straight lines have none worth keeping.
pub(crate) fn own(net: &Net) -> Vec<(Symmetry, Matching)> {
    let tolerance = net.tolerance();
    let middle = net.middle();
    let far = net
        .points()
        .map(|p| p - middle)
        .max_by(|u, v| u.hypot2().total_cmp(&v.hypot2()));
    let Some(far) = far.filter(|v| v.hypot() > tolerance) else {
        return vec![];
    };
    let axis = far.normalize();
    if net
        .points()
        .all(|p| axis.cross(p - middle).abs() < tolerance)
    {
        return vec![];
    }
    let mut result: Vec<_> = directions(net, net, tolerance)
        .into_iter()
        .map(|angle| Symmetry::line(middle, angle))
        .chain([Symmetry::Point(middle)])
        .filter_map(|s| Some((s, net.onto(net, s.affine(), tolerance)?)))
        .filter(|(_, m)| net.slots().all(|slot| m.image(m.image(slot)) == slot))
        .collect();
    result.sort_by(|a, b| a.0.rank().partial_cmp(&b.0.rank()).unwrap());
    result
}

/// One way in which an outline lands on itself.
pub(crate) type Image = (Affine, Matching);
/// All of them for a symmetry, if it holds.
pub(crate) fn images(net: &Net, symmetry: Symmetry) -> Option<Vec<Image>> {
    let land = |map: Affine| Some((map, net.onto(net, map, net.tolerance())?));
    let all: Option<Vec<_>> = symmetry.maps().into_iter().map(land).collect();
    all.filter(|all| {
        let twice = |m: &Matching| net.slots().all(|s| m.image(m.image(s)) == s);
        all.len() != 1 || twice(&all[0].1)
    })
}
/// The movement, if an edit only moved everything alike.
pub(crate) fn moved(old: &Net, new: &Net) -> Option<Vec2> {
    if !old.same_shape(new) {
        return None;
    }
    let by = new.middle() - old.middle();
    let same = |s: Slot| (new.at(s) - old.at(s) - by).hypot() <= old.tolerance() * 0.01;
    old.slots().all(same).then_some(by)
}

/// Ways in which b is the mirror image of a, and whether it is also just a
/// moved copy. Such a copy only counts beside or above the original, because
/// duplicating a plain shape should not link the two.
pub(crate) fn between(a: &Net, b: &Net) -> (Vec<Symmetry>, bool) {
    let tolerance = a.tolerance();
    if !a.same_shape_in_any_order(b) {
        return (vec![], false);
    }
    let (from, to) = (a.middle(), b.middle());
    let gap = to - from;
    let copy = a.onto(b, Affine::translate(gap), tolerance).is_some();
    let middle = from.midpoint(to);
    let mut found = if gap.hypot() > 2. * tolerance {
        vec![Symmetry::line(middle, gap.atan2() + FRAC_PI_2)]
    } else if copy {
        return (vec![], true);
    } else {
        directions(a, b, tolerance)
            .into_iter()
            .map(|angle| Symmetry::line(middle, angle))
            .collect()
    };
    if copy {
        found.retain(|s| s.vertical() || s.horizontal())
    } else {
        found.push(Symmetry::Point(middle))
    }
    found.retain(|s| a.onto(b, s.affine(), tolerance).is_some());
    found.sort_by(|a, b| a.rank().partial_cmp(&b.rank()).unwrap());
    (found, copy)
}
impl Net {
    fn same_shape_in_any_order(&self, other: &Self) -> bool {
        let sizes = |net: &Self| {
            let mut v: Vec<_> = net
                .contours
                .iter()
                .map(|c| (c.closed, c.points.len()))
                .collect();
            v.sort_unstable();
            v
        };
        sizes(self) == sizes(other)
    }
}

/// What an edit moved on purpose. Everything else followed.
pub(crate) enum Lead<'a> {
    Anchors(&'a [usize]),
    Controls(&'a [CurveTarget]),
    Segment(usize),
}

/// Repeat an edit on the other side of a symmetric outline. None leaves the
/// edit alone: when it changed the structure, or chose both sides itself. An
/// outline that has to stay symmetric evens out such a choice.
pub(crate) fn repeat(
    old: &Net,
    edited: &BezPath,
    lead: &Lead,
    images: &[Image],
    always: bool,
) -> Option<BezPath> {
    let plain = Net::new(edited)?;
    let mut new = plain.clone();
    if !new.same_shape(old) {
        return None;
    }
    let heads: Vec<Slot> = match lead {
        Lead::Anchors(k) => k.iter().filter_map(|&k| old.anchor(k)).collect(),
        Lead::Controls(targets) => targets
            .iter()
            .filter_map(|t| match *t {
                CurveTarget::Control(i, second) => old.control(i, second),
                _ => None,
            })
            .collect(),
        Lead::Segment(_) => vec![],
    };
    let both = |&h: &Slot| {
        let mut twins = images.iter().map(|i| i.1.image(h));
        twins.any(|image| image != h && heads.contains(&image))
    };
    if !always && heads.iter().any(both) {
        return None;
    }
    let mut chosen: std::collections::HashSet<Slot> = heads.iter().copied().collect();
    match lead {
        Lead::Anchors(_) => {
            chosen.extend(heads.iter().flat_map(|&h| old.beside(h)).flatten());
        }
        Lead::Segment(i) => chosen.extend([false, true].iter().filter_map(|&b| old.control(*i, b))),
        Lead::Controls(_) => {
            let [(map, matching)] = images else {
                return finish(old, &new, &chosen, images, &plain, edited);
            };
            let map = *map;
            for &h in &heads {
                // On the axis, both handles are images of each other. A smooth
                // point stays smooth only while they lie square to the axis.
                let before = h.1 % 3 == 2;
                let n = old.contours[h.0].points.len();
                let hub = (h.0, if before { (h.1 + 1) % n } else { h.1 - 1 });
                let image = matching.image(h);
                if matching.image(hub) != hub || !old.beside(hub).contains(&Some(image)) {
                    continue;
                }
                let center = new.at(hub);
                let (u, v) = (new.at(h) - center, new.at(image) - center);
                if u.dot(v) < 0. && u.cross(v).abs() < 2e-3 * u.hypot() * v.hypot() {
                    let mirrored = map * new.at(h) - map * center;
                    new.contours[h.0].points[h.1] = center + (u - mirrored) * 0.5;
                }
            }
        }
    }
    finish(old, &new, &chosen, images, &plain, edited)
}
fn finish(
    old: &Net,
    new: &Net,
    chosen: &std::collections::HashSet<Slot>,
    images: &[Image],
    plain: &Net,
    edited: &BezPath,
) -> Option<BezPath> {
    let result = balance(old, new, chosen, images).write(plain, edited);
    // A closing line that became a curve shifts the elements of later contours.
    // The edit refers to its elements by index, so they must stay in place.
    let ends = Net::new(&result)?;
    let stays = |&(c, _): &Slot| ends.anchor_element((c, 0)) == new.anchor_element((c, 0));
    chosen.iter().all(stays).then_some(result)
}
/// Even out what small corrections on one side have left different.
pub(crate) fn settle(old: &Net, path: &BezPath, images: &[Image]) -> Option<BezPath> {
    let new = Net::new(path).filter(|n| n.same_shape(old))?;
    let none = Default::default();
    Some(balance(old, &new, &none, images).write(&new, path))
}
fn balance(
    old: &Net,
    new: &Net,
    chosen: &std::collections::HashSet<Slot>,
    images: &[Image],
) -> Net {
    // Storing a path in its box costs a few of the last digits.
    let noise = old.tolerance() * 1e-5;
    let moved = |s: Slot| old.at(s).distance(new.at(s)) > noise;
    let back: Vec<_> = images.iter().map(|i| i.0.inverse()).collect();
    let mut result = new.clone();
    for slot in new.slots() {
        // The slot itself and its images, each with where it wants the slot.
        let here = [(slot, new.at(slot))].into_iter();
        let there = images.iter().zip(&back).map(|((_, m), back)| {
            let image = m.image(slot);
            (image, *back * new.at(image))
        });
        let mut all: Vec<_> = here.chain(there).collect();
        let picked = all.iter().filter(|s| chosen.contains(&s.0)).count();
        let some = picked > 0 && picked < all.len();
        if some {
            all.retain(|s| chosen.contains(&s.0))
        }
        if all.iter().any(|s| moved(s.0)) {
            all.retain(|s| moved(s.0))
        } else if !some {
            continue;
        }
        let sum: Vec2 = all.iter().map(|s| s.1.to_vec2()).sum();
        result.contours[slot.0].points[slot.1] = (sum / all.len() as f64).to_point()
    }
    result
}
impl Net {
    /// Path elements for these points. Spans that stay equal to the base keep
    /// their type, and lines stay lines.
    fn write(&self, old: &Self, base: &BezPath) -> BezPath {
        let mut out = BezPath::new();
        for (i, e) in base.iter().enumerate() {
            if let MoveTo(_) = e {
                out.move_to(self.contours[old.anchors[i].unwrap().0].points[0]);
                continue;
            }
            let Some((c, j)) = old.span(i) else {
                out.push(e);
                continue;
            };
            let read = |net: &Self| {
                let p = &net.contours[c].points;
                [p[j], p[j + 1], p[j + 2], p[(j + 3) % p.len()]]
            };
            let (now, before) = (read(self), read(old));
            let flat = |p: [Point; 4]| p[0].distance(p[1]) < 1e-8 && p[2].distance(p[3]) < 1e-8;
            let line = matches!(e, LineTo(_) | ClosePath);
            let [_, a, b, end] = now;
            if now == before && !line {
                out.push(e)
            } else if flat(now) && (line || !flat(before)) {
                out.push(if e == ClosePath { e } else { LineTo(end) })
            } else {
                out.curve_to(a, b, end);
                if e == ClosePath {
                    out.close_path()
                }
            }
        }
        out
    }
}

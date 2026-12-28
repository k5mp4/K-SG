//! Make an outline symmetric out of one part of it. The part is cut out along
//! the axis, or as a sector around the center, and repeated.
use super::*;
use crate::deform::unit;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SymmetryKind {
    /// Mirrored across a line.
    Mirror,
    /// Turned by half around a point.
    Point,
    /// Turned in equal steps around a point.
    Radial,
}
impl SymmetryKind {
    pub const ALL: [Self; 3] = [Self::Mirror, Self::Point, Self::Radial];
    pub fn name(self) -> &'static str {
        match self {
            Self::Mirror => "Mirror",
            Self::Point => "Point",
            Self::Radial => "Radial",
        }
    }
}
/// A symmetry that an outline keeps.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Axis {
    pub kind: SymmetryKind,
    /// On the axis, or the center. Items store it in their unit box.
    pub at: Point,
    /// Direction to the part that stays when the others are made anew: square to
    /// an axis, or along the middle of a sector.
    pub toward: f64,
    pub count: u32,
}
const SPLIT: &str =
    "この向きでは切り口の数が合いません   ·   ポインターを別の向きへ動かしてください";
const EMPTY: &str = "この側には線がありません   ·   ポインターを反対側へ動かしてください";

impl Axis {
    pub const COUNT: std::ops::RangeInclusive<u32> = 3..=36;

    pub(crate) fn valid(&self) -> bool {
        self.at.is_finite()
            && self.at.to_vec2().hypot() < 1e9
            && self.toward.is_finite()
            && (self.kind != SymmetryKind::Radial || Self::COUNT.contains(&self.count))
    }
    /// How many parts there are.
    pub fn parts(&self) -> u32 {
        match self.kind {
            SymmetryKind::Radial => self.count,
            _ => 2,
        }
    }
    pub fn normal(&self) -> Vec2 {
        direction(self.toward)
    }
    /// Direction of a mirror line in degrees, from 0 to below 180.
    pub fn angle(&self) -> f64 {
        let angle = self.toward.to_degrees() - 90.;
        let angle = (angle * 1e9).round() / 1e9;
        angle.rem_euclid(180.)
    }
    pub fn symmetry(&self) -> Symmetry {
        match self.kind {
            SymmetryKind::Mirror => Symmetry::line(self.at, self.toward - FRAC_PI_2),
            SymmetryKind::Point => Symmetry::Point(self.at),
            SymmetryKind::Radial => Symmetry::Turn {
                at: self.at,
                count: self.count,
            },
        }
    }
    pub(crate) fn moved(self, by: Affine) -> Self {
        let at = by * self.at;
        Self { at, ..self }
    }
    pub(crate) fn placed(self, r: Rect) -> Self {
        self.moved(unit(r))
    }
    pub(crate) fn stored(self, r: Rect) -> Self {
        self.moved(unit(r).inverse())
    }
    pub(crate) fn turned(self, by: Affine) -> Self {
        let v = by * self.normal().to_point() - by * Point::ORIGIN;
        let toward = if v.hypot() > 1e-12 {
            v.atan2()
        } else {
            self.toward
        };
        Self { toward, ..self }
    }
    fn half_angle(&self) -> f64 {
        PI / f64::from(self.parts())
    }
}
/// Exact along the axes of the canvas.
fn direction(angle: f64) -> Vec2 {
    let quarter = (angle / FRAC_PI_2).round();
    if (angle - quarter * FRAC_PI_2).abs() < 1e-9 {
        return match quarter.rem_euclid(4.) as u32 {
            0 => Vec2::new(1., 0.),
            1 => Vec2::new(0., 1.),
            2 => Vec2::new(-1., 0.),
            _ => Vec2::new(0., -1.),
        };
    }
    Vec2::from_angle(angle)
}
pub(crate) fn turn(at: Point, part: u32, count: u32) -> Affine {
    let v = direction(2. * PI * f64::from(part) / f64::from(count));
    let (c, s) = (v.x, v.y);
    Affine::new([
        c,
        s,
        -s,
        c,
        at.x - c * at.x + s * at.y,
        at.y - s * at.x - c * at.y,
    ])
}
fn linear(map: Affine, v: Vec2) -> Vec2 {
    map * v.to_point() - map * Point::ORIGIN
}

#[derive(Clone, Copy, Debug)]
struct Node {
    at: Point,
    /// Incoming and outgoing handle, measured from the anchor. A span without
    /// handles is a line.
    arms: [Vec2; 2],
    /// Where parts meet.
    joint: bool,
}
impl Node {
    fn map(self, by: Affine) -> Self {
        Self {
            at: by * self.at,
            arms: self.arms.map(|v| linear(by, v)),
            ..self
        }
    }
    fn reversed(self) -> Self {
        let [a, b] = self.arms;
        Self {
            arms: [b, a],
            ..self
        }
    }
    fn smooth(&self) -> bool {
        let [a, b] = self.arms;
        let size = a.hypot() * b.hypot();
        size > 0. && a.dot(b) < 0. && a.cross(b).abs() < 0.02 * size
    }
}
/// Where a piece begins or ends.
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    Loose,
    /// On the first or second side of the part. The outline ran on smoothly.
    Cut {
        second: bool,
        smooth: bool,
    },
}
#[derive(Clone, Debug)]
struct Piece {
    nodes: Vec<Node>,
    ends: [End; 2],
}
/// The outline inside the part that stays.
#[derive(Clone, Debug, Default)]
pub(crate) struct Kept {
    pieces: Vec<Piece>,
    /// Closed contours that lie completely inside.
    whole: Vec<Vec<Node>>,
}

/// Inward normals of both sides, and the directions of the sides.
struct Sector {
    at: Point,
    sides: [(Vec2, Vec2); 2],
    near: f64,
}
impl Sector {
    fn new(axis: &Axis, near: f64) -> Self {
        let h = axis.half_angle();
        let side = |angle: f64, inward: f64| (direction(angle), direction(angle + inward));
        Self {
            at: axis.at,
            sides: [
                side(axis.toward - h, FRAC_PI_2),
                side(axis.toward + h, -FRAC_PI_2),
            ],
            near,
        }
    }
    fn inside(&self, p: Point) -> bool {
        let depth = |(_, n): &(Vec2, Vec2)| n.dot(p - self.at);
        self.sides.iter().all(|s| depth(s) > self.near * 1e-2)
    }
    /// The side on which a point lies.
    fn side(&self, p: Point) -> Option<usize> {
        let v = p - self.at;
        let on = |k: &usize| {
            let (d, n) = self.sides[*k];
            n.dot(v).abs() <= self.near && d.dot(v) >= -self.near
        };
        (0..2).filter(on).max_by(|&a, &b| {
            let along = |k: usize| self.sides[k].0.dot(v);
            along(a).total_cmp(&along(b))
        })
    }
    fn snap(&self, p: Point) -> Point {
        match self.side(p) {
            Some(k) => {
                let n = self.sides[k].1;
                p - n * n.dot(p - self.at)
            }
            None => p,
        }
    }
    /// Where a span crosses the sides.
    fn cuts(&self, a: &Node, b: &Node) -> Vec<f64> {
        let line = straight(a, b);
        let points = span(a, b);
        let mut all = Vec::new();
        for (d, n) in self.sides {
            let [p, q, r, s] = points.map(|p| n.dot(p - self.at));
            let roots: Vec<f64> = if line {
                vec![p / (p - s)]
            } else {
                let (b, c) = (3. * (q - p), 3. * (r - 2. * q + p));
                kurbo::common::solve_cubic(p, b, c, s - 3. * r + 3. * q - p).to_vec()
            };
            let there = |t: &f64| {
                (1e-6..1. - 1e-6).contains(t) && d.dot(at(points, line, *t) - self.at) >= -self.near
            };
            all.extend(roots.into_iter().filter(there))
        }
        all.sort_by(f64::total_cmp);
        all.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
        all
    }
}
fn straight(a: &Node, b: &Node) -> bool {
    a.arms[1] == Vec2::ZERO && b.arms[0] == Vec2::ZERO
}
fn span(a: &Node, b: &Node) -> [Point; 4] {
    [a.at, a.at + a.arms[1], b.at + b.arms[0], b.at]
}
fn at([a, b, c, d]: [Point; 4], line: bool, t: f64) -> Point {
    use kurbo::ParamCurve;
    if line {
        a.lerp(d, t)
    } else {
        kurbo::CubicBez::new(a, b, c, d).eval(t)
    }
}
/// Split a span. The first and last node get their new handles.
fn split(a: &mut Node, b: &mut Node, cuts: &[f64]) -> Vec<Node> {
    use kurbo::ParamCurve;
    let line = straight(a, b);
    let points = span(a, b);
    let node = |at| Node {
        at,
        arms: [Vec2::ZERO; 2],
        joint: false,
    };
    if line {
        return cuts.iter().map(|&t| node(at(points, true, t))).collect();
    }
    let curve = kurbo::CubicBez::new(points[0], points[1], points[2], points[3]);
    let mut new: Vec<Node> = Vec::new();
    let mut from = 0.;
    for &t in cuts.iter().chain(&[1.]) {
        let part = curve.subsegment(from..t);
        let start = new.last_mut().unwrap_or(a);
        start.arms[1] = part.p1 - part.p0;
        let back = part.p2 - part.p3;
        if t < 1. {
            let mut next = node(part.p3);
            next.arms[0] = back;
            new.push(next)
        } else {
            b.arms[0] = back
        }
        from = t
    }
    new
}
fn nodes(c: &Contour) -> Vec<Node> {
    let n = c.points.len();
    let arm = |anchor: Point, j: Option<usize>| j.map_or(Vec2::ZERO, |j| c.points[j] - anchor);
    (0..n)
        .step_by(3)
        .map(|j| {
            let at = c.points[j];
            let before = if j > 0 {
                Some(j - 1)
            } else {
                (c.closed && n > 1).then(|| n - 1)
            };
            Node {
                at,
                arms: [arm(at, before), arm(at, (j + 1 < n).then_some(j + 1))],
                joint: false,
            }
        })
        .collect()
}

/// Cut out the part that the axis keeps.
pub(crate) fn cut(path: &BezPath, axis: &Axis) -> Option<Kept> {
    let net = Net::new(path)?;
    let sector = Sector::new(axis, net.tolerance());
    let mut kept = Kept::default();
    for c in &net.contours {
        let mut old = nodes(c);
        for n in &mut old {
            n.at = sector.snap(n.at)
        }
        // All nodes with the new ones, and whether the span after each one stays.
        let mut all: Vec<Node> = Vec::new();
        let mut stays: Vec<bool> = Vec::new();
        let count = old.len();
        let spans = if c.closed { count } else { count - 1 };
        for k in 0..spans {
            let next = (k + 1) % count;
            let (mut a, mut b) = (old[k], old[next]);
            let (points, line) = (span(&a, &b), straight(&a, &b));
            let cuts = sector.cuts(&a, &b);
            let mut edges = vec![0.];
            edges.extend(&cuts);
            edges.push(1.);
            let inside: Vec<bool> = edges
                .windows(2)
                .map(|w| sector.inside(at(points, line, (w[0] + w[1]) * 0.5)))
                .collect();
            // A place that is only touched is no cut.
            let real = (1..inside.len()).filter(|&j| inside[j] != inside[j - 1]);
            let real: Vec<usize> = real.collect();
            let cuts: Vec<f64> = real.iter().map(|&j| edges[j]).collect();
            let new = split(&mut a, &mut b, &cuts);
            old[k] = a;
            old[next] = b;
            if k == 0 {
                all.push(a)
            } else {
                *all.last_mut().unwrap() = a
            }
            stays.push(inside[0]);
            for (n, j) in new.into_iter().zip(real) {
                all.push(n);
                stays.push(inside[j])
            }
            all.push(b);
        }
        if c.closed {
            // The first node came back at the end, with its last incoming handle.
            if let Some(last) = all.pop()
                && let Some(first) = all.first_mut()
            {
                first.arms[0] = last.arms[0]
            }
        }
        if all.is_empty() {
            continue;
        }
        kept.collect(&sector, &all, &stays, c.closed)?
    }
    Some(kept)
}
impl Kept {
    fn collect(&mut self, s: &Sector, all: &[Node], stays: &[bool], closed: bool) -> Option<()> {
        let n = all.len();
        if !stays.contains(&true) {
            return Some(());
        }
        if closed && !stays.contains(&false) {
            self.whole.push(all.to_vec());
            return Some(());
        }
        let first = if closed {
            (0..n).find(|&k| stays[k] && !stays[(k + n - 1) % n])?
        } else {
            0
        };
        let mut open: Vec<Node> = Vec::new();
        for j in 0..=stays.len() {
            let k = (first + j) % n;
            let stay = j < stays.len() && stays[(first + j) % stays.len()];
            if !open.is_empty() || stay {
                open.push(all[k])
            }
            if !stay && open.len() > 1 {
                let nodes = std::mem::take(&mut open);
                let end = |n: &Node, inner: &Node, free: bool| {
                    let side = s.side(n.at);
                    if free && side.is_none() {
                        return Some(End::Loose);
                    }
                    // At the center, the neighbor tells the side.
                    let mut side = side?;
                    if n.at.distance(s.at) <= s.near {
                        let v = inner.at - s.at;
                        side = usize::from(v.dot(s.sides[1].0) > v.dot(s.sides[0].0))
                    }
                    Some(End::Cut {
                        second: side == 1,
                        smooth: n.smooth(),
                    })
                };
                let last = nodes.len() - 1;
                let begins = !closed && k + 1 == nodes.len();
                let ends = !closed && k + 1 == n;
                let ends = [
                    end(&nodes[0], &nodes[1], begins)?,
                    end(&nodes[last], &nodes[last - 1], ends)?,
                ];
                self.pieces.push(Piece { nodes, ends })
            } else if !stay {
                open.clear()
            }
        }
        Some(())
    }
    /// A curve that crosses the axis right beside one of its anchors would bend
    /// within that short piece. Let the joint take over the place of the anchor.
    pub fn merge(&mut self, near: f64) {
        for p in &mut self.pieces {
            for end in 0..2 {
                let last = p.nodes.len() - 1;
                let (joint, next) = if end == 0 { (0, 1) } else { (last, last - 1) };
                let smooth = matches!(p.ends[end], End::Cut { smooth: true, .. });
                let (a, b) = (p.nodes[joint], p.nodes[next]);
                let gap = a.at.distance(b.at);
                if last < 2 || !smooth || !b.smooth() || gap > near {
                    continue;
                }
                let inner = 1 - end;
                let arm = a.arms[inner];
                p.nodes[joint].arms[inner] = arm.normalize() * (b.arms[inner].hypot() + gap);
                p.nodes.remove(next);
            }
        }
    }
    /// How far the axis may come closer before it touches what stays.
    pub fn room(&self, axis: &Axis) -> f64 {
        let n = axis.normal();
        let inner = self.pieces.iter().flat_map(|p| {
            let last = p.nodes.len() - 1;
            let cut = move |k: usize| {
                k == 0 && p.ends[0] != End::Loose || k == last && p.ends[1] != End::Loose
            };
            let nodes = p.nodes.iter().enumerate();
            nodes.filter(move |(k, _)| !cut(*k)).map(|(_, n)| n.at)
        });
        let whole = self.whole.iter().flatten().map(|n| n.at);
        inner
            .chain(whole)
            .map(|p| n.dot(p - axis.at))
            .fold(f64::INFINITY, f64::min)
    }
    /// Fit the part to another axis, or to another number of parts.
    fn adapt(&mut self, from: &Axis, to: &Axis) {
        if from.kind == SymmetryKind::Mirror {
            // Only what lies on the axis moves.
            let by = Affine::translate(to.at.to_vec2())
                * Affine::rotate(to.toward - from.toward)
                * Affine::translate(-from.at.to_vec2());
            let turned = to.toward != from.toward;
            for p in &mut self.pieces {
                let last = p.nodes.len() - 1;
                for (k, end) in [(0, p.ends[0]), (last, p.ends[1])] {
                    if end != End::Loose {
                        let n = &mut p.nodes[k];
                        n.at = if turned {
                            by * n.at
                        } else {
                            n.at + (to.at - from.at)
                        };
                        n.arms = n.arms.map(|v| linear(by, v))
                    }
                }
            }
            return;
        }
        let factor = to.half_angle() / from.half_angle();
        if factor == 1. {
            return;
        }
        let toward = direction(from.toward);
        // By how much a direction has to turn.
        let turn = |v: Vec2| toward.cross(v).atan2(toward.dot(v)) * (factor - 1.);
        for n in self.pieces.iter_mut().flat_map(|p| &mut p.nodes) {
            let v = n.at - from.at;
            if v.hypot() < 1e-12 {
                continue;
            }
            let (out, by) = (v.normalize(), Affine::rotate(turn(v)));
            n.at = from.at + linear(by, v);
            n.arms = n.arms.map(|a| {
                // Narrower parts get shorter handles around the center.
                let along = out * out.dot(a);
                linear(by, along + (a - along) * factor)
            })
        }
        for c in &mut self.whole {
            let sum: Vec2 = c.iter().map(|n| n.at - from.at).sum();
            let by = Affine::translate(from.at.to_vec2())
                * Affine::rotate(turn(sum))
                * Affine::translate(-from.at.to_vec2());
            c.iter_mut().for_each(|n| *n = n.map(by))
        }
    }
    /// The whole outline from the part that was cut out for the first axis.
    pub fn repeat(mut self, from: &Axis, to: &Axis) -> Result<BezPath, &'static str> {
        if self.pieces.is_empty() && self.whole.is_empty() {
            return Err(EMPTY);
        }
        self.adapt(from, to);
        let mut all = if to.kind == SymmetryKind::Mirror {
            self.mirror(to)
        } else {
            self.around(to)?
        };
        let mut path = BezPath::new();
        for (nodes, closed) in &mut all {
            tidy(nodes, *closed);
            write(nodes, *closed, &mut path)
        }
        if path.elements().is_empty() {
            return Err(EMPTY);
        }
        Ok(path)
    }
    fn mirror(&self, axis: &Axis) -> Vec<(Vec<Node>, bool)> {
        let map = axis.symmetry().affine();
        let n = axis.normal();
        let back = |nodes: &[Node]| -> Vec<Node> {
            let nodes = nodes.iter().rev();
            nodes.map(|n| n.map(map).reversed()).collect()
        };
        let mut all = Vec::new();
        for p in &self.pieces {
            let mut nodes = p.nodes.clone();
            let last = nodes.len() - 1;
            // On the axis, both handles become images of each other.
            for (k, end) in [(0, p.ends[0]), (last, p.ends[1])] {
                let End::Cut { smooth, .. } = end else {
                    continue;
                };
                let node = &mut nodes[k];
                node.at -= n * n.dot(node.at - axis.at);
                let inner = usize::from(k == 0);
                let arm = node.arms[inner];
                if smooth && arm.hypot() > 0. && n.dot(arm) > 0.7 * arm.hypot() {
                    node.arms[inner] = n * arm.hypot()
                }
                node.arms[1 - inner] = linear(map, node.arms[inner]);
                node.joint = true
            }
            let mut image = back(&nodes);
            match p.ends.map(|e| e != End::Loose) {
                [true, true] => {
                    nodes.extend_from_slice(&image[1..image.len() - 1]);
                    all.push((nodes, true))
                }
                [false, true] => {
                    nodes.extend_from_slice(&image[1..]);
                    all.push((nodes, false))
                }
                [true, false] => {
                    image.extend_from_slice(&nodes[1..]);
                    all.push((image, false))
                }
                [false, false] => all.extend([(nodes, false), (image, false)]),
            }
        }
        for c in &self.whole {
            all.extend([(c.clone(), true), (back(c), true)])
        }
        all
    }
    fn around(&self, axis: &Axis) -> Result<Vec<(Vec<Node>, bool)>, &'static str> {
        let count = axis.parts();
        let mut pieces = self.pieces.clone();
        // Ends on both sides, from the center outwards.
        let on = |side: bool| {
            let mut all: Vec<(usize, usize, f64)> = Vec::new();
            for (p, piece) in self.pieces.iter().enumerate() {
                for (e, end) in piece.ends.iter().enumerate() {
                    if matches!(end, End::Cut { second, .. } if *second == side) {
                        let k = e * (piece.nodes.len() - 1);
                        all.push((p, e, piece.nodes[k].at.distance(axis.at)))
                    }
                }
            }
            all.sort_by(|a, b| a.2.total_cmp(&b.2));
            all
        };
        let (first, second) = (on(false), on(true));
        // Ends in the same place can stand in either order.
        let fits = first.len() == second.len();
        if !fits || first.iter().zip(&second).any(|(a, b)| a.1 == b.1) {
            return Err(SPLIT);
        }
        let mut partner = std::collections::HashMap::new();
        let step = turn(axis.at, 1, count);
        let h = axis.half_angle();
        let sides = [direction(axis.toward - h), direction(axis.toward + h)];
        for (&(p, e, r), &(q, f, s)) in first.iter().zip(&second) {
            partner.insert((p, e), (q, f));
            partner.insert((q, f), (p, e));
            let r = (r + s) * 0.5;
            let place = |pieces: &mut Vec<Piece>, p: usize, e: usize, side: usize| {
                let k = e * (pieces[p].nodes.len() - 1);
                let node = &mut pieces[p].nodes[k];
                node.at = axis.at + sides[side] * r;
                node.joint = true;
                // The handle that points into the piece.
                (k, 1 - e)
            };
            let (j, a) = place(&mut pieces, p, e, 0);
            let (k, b) = place(&mut pieces, q, f, 1);
            // The same place, seen from the first side.
            let u = pieces[p].nodes[j].arms[a];
            let v = linear(step.inverse(), pieces[q].nodes[k].arms[b]);
            let smooth = |p: usize, e: usize| {
                matches!(self.pieces[p].ends[e], End::Cut { smooth: true, .. })
            };
            if smooth(p, e) && smooth(q, f) && u.dot(v) < 0. {
                let along = (u.normalize() - v.normalize()).normalize();
                pieces[p].nodes[j].arms[a] = along * u.hypot();
                pieces[q].nodes[k].arms[b] = linear(step, -along * v.hypot())
            }
        }
        let mut all: Vec<(Vec<Node>, bool)> = Vec::new();
        let mut used: HashSet<(usize, u32)> = HashSet::new();
        let loose = |p: usize| self.pieces[p].ends[0] == End::Loose;
        let mut starts: Vec<usize> = (0..pieces.len()).collect();
        starts.sort_by_key(|&p| !loose(p));
        for start in starts.iter().flat_map(|&p| (0..count).map(move |s| (p, s))) {
            if used.contains(&start) {
                continue;
            }
            let mut contour: Vec<Node> = Vec::new();
            let (mut p, mut s) = start;
            let closed = loop {
                used.insert((p, s));
                let map = turn(axis.at, s, count);
                let mut next = pieces[p].nodes.iter().map(|n| n.map(map));
                if let Some(last) = contour.last_mut() {
                    last.arms[1] = next.next().map_or(Vec2::ZERO, |n| n.arms[1])
                }
                contour.extend(next);
                let Some(&(q, _)) = partner.get(&(p, 1)) else {
                    break false;
                };
                let End::Cut { second, .. } = pieces[p].ends[1] else {
                    break false;
                };
                s = if second { s + 1 } else { s + count - 1 } % count;
                p = q;
                if (p, s) == start {
                    let last = contour.pop();
                    contour[0].arms[0] = last.map_or(Vec2::ZERO, |n| n.arms[0]);
                    break true;
                }
                if used.contains(&(p, s)) {
                    return Err(SPLIT);
                }
            };
            all.push((contour, closed))
        }
        for c in &self.whole {
            all.extend((0..count).map(|s| {
                let map = turn(axis.at, s, count);
                (c.iter().map(|n| n.map(map)).collect(), true)
            }))
        }
        Ok(all)
    }
}
/// Joints in the middle of a line are not needed.
fn tidy(nodes: &mut Vec<Node>, closed: bool) {
    let mut k = 0;
    while k < nodes.len() {
        let n = nodes.len();
        let inner = closed && n > 3 || k > 0 && k + 1 < n;
        if inner && nodes[k].joint {
            let (a, b, c) = (nodes[(k + n - 1) % n], nodes[k], nodes[(k + 1) % n]);
            let (u, v) = (b.at - a.at, c.at - b.at);
            let level = u.dot(v) > 0. && u.cross(v).abs() < 1e-7 * u.hypot() * v.hypot();
            if straight(&a, &b) && straight(&b, &c) && level {
                nodes.remove(k);
                continue;
            }
        }
        k += 1
    }
}
fn write(nodes: &[Node], closed: bool, path: &mut BezPath) {
    let n = nodes.len();
    let flat = |k: usize| straight(&nodes[k], &nodes[(k + 1) % n]);
    if n < 2 || closed && n == 2 && flat(0) && flat(1) {
        return;
    }
    path.move_to(nodes[0].at);
    for k in 0..if closed { n } else { n - 1 } {
        let [_, a, b, end] = span(&nodes[k], &nodes[(k + 1) % n]);
        if !flat(k) {
            path.curve_to(a, b, end)
        } else if k + 1 < n {
            path.line_to(end)
        }
    }
    if closed {
        path.close_path()
    }
}

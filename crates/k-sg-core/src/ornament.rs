//! Takes the ornaments of Mincho letters off their strokes: the triangles at the
//! right ends and corners, and the heads of vertical strokes. Only the outline
//! is needed. An ornament is where the border leaves the edge of a stroke to the
//! outside and comes back to an edge after a short way.
use crate::planar::covered;
use kurbo::{
    Affine, BezPath, CubicBez, Line, ParamCurve, ParamCurveArclen, ParamCurveExtrema,
    ParamCurveNearest, PathEl, PathSeg, Point, Vec2,
};
use std::ops::Range;

/// How far edges may lean, as a cosine: 12 degrees.
const STRAIGHT: f64 = 0.978;
/// Brushed vertical strokes widen towards their ends: 20 degrees.
const UPRIGHT: f64 = 0.94;
/// Lengths are in units of the em size.
const LONGEST: f64 = 0.45;
const THICKEST: f64 = 0.25;
const LOWEST: f64 = 0.01;
/// A round bend may take this long.
const NEAR: f64 = 0.03;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ornament {
    /// The right end of a horizontal stroke.
    Uroko,
    /// Where a horizontal stroke turns down.
    Corner,
    /// The start of a vertical stroke.
    Head,
}
impl Ornament {
    pub fn name(self) -> &'static str {
        match self {
            Self::Uroko => "Uroko",
            Self::Corner => "Corner",
            Self::Head => "Head",
        }
    }
}

/// A place on a contour: a segment and how far along it.
type Place = (usize, f64);
/// A segment, or the part of one that is straight like its edge.
#[derive(Clone, Copy)]
struct Piece {
    seg: PathSeg,
    of: usize,
    part: (f64, f64),
}
struct Contour<'a> {
    ink: &'a BezPath,
    em: f64,
    segs: Vec<PathSeg>,
    pieces: Vec<Piece>,
}
struct Cut {
    from: Place,
    to: Place,
    /// What the stroke has instead.
    plain: Vec<PathSeg>,
    kind: Ornament,
    shape: Vec<PathSeg>,
}

fn head(seg: &PathSeg) -> Vec2 {
    let c = seg.to_cubic();
    let ways = [c.p1 - c.p0, c.p2 - c.p0, c.p3 - c.p0];
    let way = ways.into_iter().find(|v| v.hypot() > 1e-9);
    way.map_or(Vec2::ZERO, |v| v.normalize())
}
fn tail(seg: &PathSeg) -> Vec2 {
    -head(&seg.reverse())
}
/// How far a direction turns away from the ink, in degrees.
fn outward(from: Vec2, to: Vec2) -> f64 {
    -from.cross(to).atan2(from.dot(to)).to_degrees()
}
fn line(a: Point, b: Point) -> PathSeg {
    PathSeg::Line(Line::new(a, b))
}
fn highest(segs: &[PathSeg]) -> f64 {
    let tops = segs.iter().map(|s| s.bounding_box().y0);
    tops.fold(f64::INFINITY, f64::min)
}
fn rightmost(segs: &[PathSeg]) -> f64 {
    let ends = segs.iter().map(|s| s.bounding_box().x1);
    ends.fold(f64::NEG_INFINITY, f64::max)
}
/// Where two lines meet, which are given by a point and a direction.
fn meet(a: Point, u: Vec2, b: Point, v: Vec2) -> Option<Point> {
    let cross = u.cross(v);
    (cross.abs() > 0.2).then(|| a + u * ((b - a).cross(v) / cross))
}
/// Where a segment crosses a line: how far along the line, and where on the
/// segment. The solver of kurbo is not exact enough for curves of this size.
fn crossings(seg: &PathSeg, from: Point, way: Vec2) -> Vec<(f64, f64)> {
    const STEPS: u32 = 16;
    let side = |t: f64| (seg.eval(t) - from).cross(way);
    let mut out = Vec::new();
    for k in 0..STEPS {
        let (mut a, mut b) = [k, k + 1].map(|k| f64::from(k) / f64::from(STEPS)).into();
        let low = side(a) < 0.;
        if low == (side(b) < 0.) {
            continue;
        }
        for _ in 0..48 {
            let middle = (a + b) / 2.;
            if (side(middle) < 0.) == low {
                a = middle
            } else {
                b = middle
            }
        }
        out.push(((seg.eval(a) - from).dot(way), a))
    }
    out
}
/// Curves that start or end along an edge are divided where they leave it.
fn divide(of: usize, seg: PathSeg, em: f64, out: &mut Vec<Piece>) {
    let along = |v: Vec2| v.x.abs().max(v.y.abs()) > STRAIGHT;
    let (first, last) = (head(&seg), tail(&seg));
    let mut stops = vec![0., 1.];
    if !matches!(seg, PathSeg::Line(_)) && outward(first, last).abs() > 20. {
        let way = |t: f64| tail(&seg.subsegment(0. ..t));
        let mut find = |from: Vec2, reverse: bool| {
            let (mut near, mut far) = if reverse { (1., 0.) } else { (0., 1.) };
            for _ in 0..24 {
                let middle = (near + far) / 2.;
                if outward(from, way(middle)).abs() < 2. {
                    near = middle
                } else {
                    far = middle
                }
            }
            // Not for a tiny rest, where the point of the font is better.
            let end = if reverse { seg.end() } else { seg.start() };
            if seg.eval(near).distance(end) > LOWEST * em {
                stops.push(near)
            }
        };
        if along(first) {
            find(first, false)
        }
        if along(last) {
            find(last, true)
        }
        stops.sort_by(f64::total_cmp);
        stops.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    }
    for w in stops.windows(2) {
        let whole = w[0] == 0. && w[1] == 1.;
        out.push(Piece {
            seg: if whole {
                seg
            } else {
                seg.subsegment(w[0]..w[1])
            },
            of,
            part: (w[0], w[1]),
        })
    }
}

impl<'a> Contour<'a> {
    fn new(path: &BezPath, ink: &'a BezPath, em: f64) -> Option<Self> {
        let mut segs: Vec<PathSeg> = path.segments().collect();
        let (first, last) = (segs.first()?.start(), segs.last()?.end());
        segs.push(line(last, first));
        let short = |s: &PathSeg| {
            let c = s.to_cubic();
            [c.p1, c.p2, c.p3]
                .iter()
                .all(|p| p.distance(c.p0) < 1e-5 * em)
        };
        segs.retain(|s| !short(s));
        let longest = segs.iter().max_by(|a, b| {
            let size = |s: &PathSeg| s.start().distance(s.end());
            size(a).total_cmp(&size(b))
        })?;
        let way = tail(&longest.subsegment(0. ..0.5));
        let side = longest.eval(0.5) + Vec2::new(-way.y, way.x) * (1e-3 * em);
        if !covered(ink, side) {
            segs.reverse();
            for s in &mut segs {
                *s = s.reverse()
            }
        }
        let mut pieces = Vec::new();
        for (k, &seg) in segs.iter().enumerate() {
            divide(k, seg, em, &mut pieces)
        }
        Some(Self {
            ink,
            em,
            segs,
            pieces,
        })
    }
    fn piece(&self, k: usize) -> &Piece {
        &self.pieces[k % self.pieces.len()]
    }
    fn border(&self, range: Range<usize>) -> Vec<PathSeg> {
        range.map(|k| self.piece(k).seg).collect()
    }
    /// The place where a piece starts.
    fn place(&self, k: usize) -> Place {
        let p = self.piece(k);
        (p.of, p.part.0)
    }
    /// How many pieces before one go straight on in a direction.
    fn run(&self, k: usize, way: Vec2, least: f64) -> usize {
        let n = self.pieces.len();
        let straight = |s: &PathSeg| head(s).dot(way) > least && tail(s).dot(way) > least;
        (1..n)
            .take_while(|&b| straight(&self.piece(k + n - b).seg))
            .last()
            .unwrap_or(0)
    }
    /// How far the border goes on to the left from the start of a piece.
    fn bottom(&self, k: usize) -> f64 {
        let start = self.piece(k).seg.start();
        let left = |s: &PathSeg| -head(s).x > STRAIGHT && -tail(s).x > STRAIGHT;
        let pieces = (k..k + self.pieces.len()).map(|k| self.piece(k).seg);
        let last = pieces.take_while(left).last();
        last.map_or(0., |s| s.end().distance(start))
    }
    fn run_length(&self, k: usize, run: usize) -> f64 {
        let n = self.pieces.len();
        let start = self.piece(k + n - run).seg.start();
        start.distance(self.piece(k).seg.start())
    }
    /// How far the border turns outward where a piece starts. The turn may be
    /// spread over the next pieces.
    fn turn_out(&self, k: usize) -> f64 {
        let way = tail(&self.piece(k + self.pieces.len() - 1).seg);
        self.near(k, false)
            .map(|v| outward(way, v))
            .fold(0., f64::max)
    }
    /// The same for the pieces before one, with the steepest direction there.
    fn turn_back(&self, k: usize) -> (f64, Vec2) {
        let way = head(&self.piece(k).seg);
        self.near(k, true)
            .map(|v| (outward(v, way), v))
            .filter(|t| t.0 < 120.)
            .fold((0., way), |a, b| if b.0 > a.0 { b } else { a })
    }
    /// Directions of the border close to the start of a piece.
    fn near(&self, k: usize, back: bool) -> impl Iterator<Item = Vec2> {
        let n = self.pieces.len();
        let start = self.piece(k).seg.start();
        let mut out = Vec::new();
        for step in 0..n {
            let p = self.piece(if back { k + n - 1 - step } else { k + step });
            let (first, last) = if back {
                (p.seg.end(), p.seg.start())
            } else {
                (p.seg.start(), p.seg.end())
            };
            if step > 0 && first.distance(start) > NEAR * self.em {
                break;
            }
            out.extend([head(&p.seg), tail(&p.seg)]);
            if last.distance(start) > NEAR * self.em {
                break;
            }
        }
        out.into_iter()
    }
    /// The edge that goes up to the start of a piece, at a height.
    fn edge(&self, k: usize, run: usize, y: f64) -> (Place, Point, Vec<PathSeg>) {
        let n = self.pieces.len();
        let mut above = Vec::new();
        for b in 1..=run {
            let p = self.piece(k + n - b);
            if p.seg.start().y < y && b < run {
                above.insert(0, p.seg);
                continue;
            }
            let (mut low, mut high) = (0., 1.);
            if p.seg.start().y > y {
                for _ in 0..48 {
                    let middle = (low + high) / 2.;
                    if p.seg.eval(middle).y > y {
                        low = middle
                    } else {
                        high = middle
                    }
                }
            }
            if low < 1. - 1e-9 {
                above.insert(0, p.seg.subsegment(low..1.))
            }
            let part = p.part.0 + (p.part.1 - p.part.0) * low;
            return ((p.of, part), p.seg.eval(low), above);
        }
        (self.place(k), self.piece(k).seg.start(), above)
    }
    /// Go to a corner and on, but never beyond the border that was there.
    fn within(&self, a: Point, corner: Point, b: Point, border: &[PathSeg]) -> Vec<PathSeg> {
        let straight = vec![line(a, corner), line(corner, b)];
        let near = |s: &PathSeg| s.nearest(corner, 1e-6).distance_sq;
        if border.iter().map(near).fold(f64::INFINITY, f64::min).sqrt() < 2e-3 * self.em {
            return straight;
        }
        let crossing = |from: Point| {
            let far = from.distance(corner);
            let way = (corner - from) / far;
            let hits = border.iter().enumerate().flat_map(|(k, s)| {
                let all = crossings(s, from, way).into_iter();
                all.map(move |(along, t)| (along, k, t))
            });
            hits.filter(|h| h.0 > 1e-3 * self.em && h.0 < far)
                .min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let (Some((_, i, s)), Some((_, j, t))) = (crossing(a), crossing(b)) else {
            return straight;
        };
        if (i, s) >= (j, t) {
            return straight;
        }
        let mut out = vec![line(a, border[i].eval(s))];
        if i == j {
            out.push(border[i].subsegment(s..t))
        } else {
            out.push(border[i].subsegment(s..1.));
            out.extend(&border[i + 1..j]);
            out.push(border[j].subsegment(0. ..t))
        }
        out.push(line(border[j].eval(t), b));
        out
    }
    /// Close an ornament through the ink, so that it overlaps its stroke.
    fn close(&self, shape: &mut Vec<PathSeg>, corner: Point) {
        let (a, b) = (shape[0].start(), shape[shape.len() - 1].end());
        let inside =
            |p: Point, q: Point| (1..12).all(|k| covered(self.ink, p.lerp(q, f64::from(k) / 12.)));
        if inside(a, b) {
            shape.push(line(b, a));
            return;
        }
        let bend = |part: f64| corner.lerp(a.midpoint(b), part);
        let middle = [0.75, 0.5, 0.25]
            .into_iter()
            .map(bend)
            .find(|&m| inside(a, m) && inside(m, b))
            .unwrap_or(corner);
        shape.extend([line(b, middle), line(middle, a)])
    }

    /// An ornament at the end of a horizontal edge.
    fn after_right(&self, i: usize) -> Option<Cut> {
        let (em, n) = (self.em, self.pieces.len());
        let run = self.run(i, Vec2::new(1., 0.), STRAIGHT);
        if run == 0
            || self.run_length(i, run) < 0.02 * em
            || !(20. ..75.).contains(&self.turn_out(i))
        {
            return None;
        }
        let (a, way) = (self.piece(i).seg.start(), tail(&self.piece(i + n - 1).seg));
        let mut length = 0.;
        for j in i + 1..i + n {
            length += self.piece(j - 1).seg.arclen(1e-3 * em);
            if length > LONGEST * em {
                break;
            }
            let (b, down) = (self.piece(j).seg.start(), head(&self.piece(j).seg));
            let border = self.border(i..j);
            let rise = a.y - highest(&border);
            if b.y <= a.y || rise < LOWEST * em {
                continue;
            }
            let (corner, kind) = if down.x < -STRAIGHT && self.bottom(j) > 0.06 * em {
                // Hooks and the arms of Latin letters rise higher than wide.
                if rise > 0.9 * (b.x - a.x) || b.y - a.y > THICKEST * em {
                    return None;
                }
                (a + way * (b - a).dot(way), Ornament::Uroko)
            } else if down.y > 0.5 && down.x < 0.5 && self.turn_back(j).0 > 15. {
                let corner = meet(a, way, b, down)?;
                let beyond = rightmost(&border) - corner.x.max(b.x);
                if corner.x < a.x - 1e-3 * em
                    || corner.y > b.y
                    || corner.distance(a).max(corner.distance(b)) > THICKEST * em
                    || beyond < LOWEST / 2. * em
                {
                    return None;
                }
                (corner, Ornament::Corner)
            } else {
                continue;
            };
            let plain = self.within(a, corner, b, &border);
            let mut shape = border;
            self.close(&mut shape, corner);
            return Some(Cut {
                from: self.place(i),
                to: self.place(j),
                plain,
                kind,
                shape,
            });
        }
        None
    }
    /// An ornament on top of a vertical edge.
    fn after_up(&self, i: usize) -> Option<Cut> {
        let (em, n) = (self.em, self.pieces.len());
        let run = self.run(i, Vec2::new(0., -1.), UPRIGHT);
        if run == 0
            || self.run_length(i, run) < 0.05 * em
            || self.run(i + 1, Vec2::new(0., -1.), UPRIGHT) > 0
        {
            return None;
        }
        let top = self.piece(i).seg.start();
        let mut length = 0.;
        for j in i + 1..i + n {
            length += self.piece(j - 1).seg.arclen(1e-3 * em);
            if length > LONGEST * em {
                break;
            }
            let (b, way) = (self.piece(j).seg.start(), head(&self.piece(j).seg));
            let border = self.border(i..j);
            let left = border.iter().map(|s| s.bounding_box().x0);
            if left.fold(f64::INFINITY, f64::min) < top.x - LOWEST * em {
                break;
            }
            let wide = b.x - top.x;
            if wide <= 0.01 * em || wide > THICKEST * em {
                continue;
            }
            let (turn, before) = self.turn_back(j);
            if way.x > STRAIGHT && turn > 12. && before.x > 0.25 {
                let rise = b.y - highest(&border);
                if rise < LOWEST * em {
                    return None;
                }
                // The horizontal edge goes on to the vertical one.
                let back = b - way * (wide / way.x);
                let (from, corner, _) = self.edge(i, run, back.y);
                let (_, _, mut shape) = self.edge(i, run, back.y + rise);
                shape.extend(border);
                self.close(&mut shape, corner);
                return Some(Cut {
                    from,
                    to: self.place(j),
                    plain: vec![line(corner, b)],
                    kind: Ornament::Head,
                    shape,
                });
            }
            if way.y > UPRIGHT && turn > 15. {
                if rightmost(&border) - b.x < LOWEST * em || b.y <= top.y {
                    return None;
                }
                // The right edge goes on up to the old top.
                let mut hits = border.iter().enumerate().flat_map(|(k, s)| {
                    let all = crossings(s, b, -way).into_iter();
                    all.filter(|h| h.0 > 1e-3 * em).map(move |h| (k, h.1))
                });
                let (k, t) = hits.next()?;
                let lowest = |s: &PathSeg| s.bounding_box().y1;
                let crown = border[..k].iter().map(lowest);
                let crown = crown.fold(border[k].eval(t).y.max(top.y), f64::max);
                let crown = crown.max(lowest(&border[k].subsegment(0. ..t)));
                if crown >= b.y {
                    return None;
                }
                let (from, left, _) = self.edge(i, run, crown);
                let right = b - way * ((b.y - crown) / way.y);
                let (_, _, mut shape) = self.edge(i, run, b.y);
                shape.extend(border);
                self.close(&mut shape, left);
                return Some(Cut {
                    from,
                    to: self.place(j),
                    plain: vec![line(left, right), line(right, b)],
                    kind: Ornament::Head,
                    shape,
                });
            }
        }
        None
    }

    fn cuts(&self) -> Vec<Cut> {
        let mut cuts: Vec<Cut> = Vec::new();
        for i in 0..self.pieces.len() {
            cuts.extend(self.after_right(i).or_else(|| self.after_up(i)))
        }
        cuts.sort_by(|a, b| a.from.partial_cmp(&b.from).unwrap());
        // Never take the same part of the border twice.
        let count = self.segs.len() as f64;
        let at = |p: Place| p.0 as f64 + p.1;
        let mut free: Vec<Cut> = Vec::new();
        for cut in cuts {
            let end = |c: &Cut| {
                let (from, to) = (at(c.from), at(c.to));
                if to > from { to } else { to + count }
            };
            let clear = free.last().is_none_or(|l| end(l) <= at(cut.from) + 1e-9)
                && free
                    .first()
                    .is_none_or(|f| end(&cut) <= at(f.from) + count + 1e-9);
            if clear {
                free.push(cut)
            }
        }
        free
    }
    /// The border between two places.
    fn slice(&self, from: Place, to: Place, out: &mut Vec<PathSeg>) {
        let n = self.segs.len();
        let (mut k, mut t) = from;
        if t >= 1. {
            (k, t) = ((k + 1) % n, 0.)
        }
        let (end, last) = if to.1 <= 0. {
            ((to.0 + n - 1) % n, 1.)
        } else {
            to
        };
        if (k, t) == ((end + 1) % n, 0.) && last == 1. {
            return;
        }
        loop {
            let stop = if k == end && last >= t { last } else { 1. };
            if stop - t > 1e-9 {
                let whole = t == 0. && stop == 1.;
                let s = self.segs[k];
                out.push(if whole { s } else { s.subsegment(t..stop) })
            }
            if k == end && last >= t {
                return;
            }
            (k, t) = ((k + 1) % n, 0.)
        }
    }
    fn plain(&self, cuts: &[Cut]) -> BezPath {
        let mut segs = Vec::new();
        for (k, cut) in cuts.iter().enumerate() {
            segs.extend(&cut.plain);
            self.slice(cut.to, cuts[(k + 1) % cuts.len()].from, &mut segs)
        }
        closed(&segs)
    }
}

/// A closed path, in which straight lines have no points in the middle.
fn closed(segs: &[PathSeg]) -> BezPath {
    let mut out: Vec<PathSeg> = Vec::new();
    let joined = |a: &PathSeg, b: &PathSeg| match (a, b) {
        (PathSeg::Line(a), PathSeg::Line(b)) => {
            let (u, v) = (a.p1 - a.p0, b.p1 - b.p0);
            let level = u.cross(v).abs() < 1e-4 * u.hypot() * v.hypot() && u.dot(v) > 0.;
            level.then(|| line(a.p0, b.p1))
        }
        _ => None,
    };
    for s in segs {
        if s.start().distance(s.end()) < 1e-9 && matches!(s, PathSeg::Line(_)) {
            continue;
        }
        match out.last_mut() {
            Some(l) if joined(l, s).is_some() => *l = joined(l, s).unwrap(),
            _ => out.push(*s),
        }
    }
    if out.len() > 2
        && let Some(s) = joined(&out[out.len() - 1], &out[0])
    {
        out.pop();
        out[0] = s
    }
    let mut path = BezPath::new();
    let Some(first) = out.first() else {
        return path;
    };
    path.move_to(first.start());
    let last = out.len() - 1;
    for (k, s) in out.iter().enumerate() {
        match s {
            // Closing the path draws the last line.
            PathSeg::Line(_) if k == last => {}
            PathSeg::Line(l) => path.line_to(l.p1),
            PathSeg::Quad(q) => path.quad_to(q.p1, q.p2),
            PathSeg::Cubic(CubicBez { p1, p2, p3, .. }) => path.curve_to(*p1, *p2, *p3),
        }
    }
    path.close_path();
    path
}

/// The strokes without ornaments, and the ornaments. Together they cover the
/// same area as before. None if there are no ornaments.
pub(crate) fn separate(ink: &BezPath, em: f64) -> Option<(BezPath, Vec<(Ornament, BezPath)>)> {
    let mut plain = BezPath::new();
    let mut found = Vec::new();
    for path in crate::deform::split(ink) {
        let contour = Contour::new(&path, ink, em);
        let cuts = contour.as_ref().map_or(vec![], Contour::cuts);
        if let Some(contour) = contour.filter(|_| !cuts.is_empty()) {
            plain.extend(contour.plain(&cuts));
            found.extend(cuts.iter().map(|c| (c.kind, closed(&c.shape))))
        } else {
            plain.extend(path)
        }
    }
    (!found.is_empty()).then_some((plain, found))
}

/// Moves and scales one shape onto another one that differs in nothing else.
pub(crate) fn fit(from: &BezPath, to: &BezPath) -> Option<Affine> {
    let points = |p: &BezPath| -> Vec<Point> {
        let of = |el: &PathEl| match *el {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => vec![p],
            PathEl::QuadTo(a, p) => vec![a, p],
            PathEl::CurveTo(a, b, p) => vec![a, b, p],
            PathEl::ClosePath => vec![],
        };
        p.elements().iter().flat_map(of).collect()
    };
    let kind = std::mem::discriminant::<PathEl>;
    let kinds = |p: &BezPath| p.elements().iter().map(kind).collect::<Vec<_>>();
    if kinds(from) != kinds(to) {
        return None;
    }
    let (a, b) = (points(from), points(to));
    let count = a.len() as f64;
    let middle = |all: &[Point]| all.iter().fold(Vec2::ZERO, |s, p| s + p.to_vec2()) / count;
    let (ma, mb) = (middle(&a), middle(&b));
    let pairs = || {
        a.iter()
            .zip(&b)
            .map(|(p, q)| (p.to_vec2() - ma, q.to_vec2() - mb))
    };
    let spread = pairs().fold(0., |s: f64, (_, q)| s.max(q.hypot()));
    let sums = pairs().fold([0.; 4], |s, (p, q)| {
        [
            s[0] + p.x * q.x,
            s[1] + p.x * p.x,
            s[2] + p.y * q.y,
            s[3] + p.y * p.y,
        ]
    });
    let scaled = Vec2::new(sums[0] / sums[1], sums[2] / sums[3]);
    [Vec2::new(1., 1.), scaled]
        .into_iter()
        .filter(|s| s.is_finite() && s.x > 0.1 && s.y > 0.1)
        .find(|s| {
            pairs().all(|(p, q)| (Vec2::new(p.x * s.x, p.y * s.y) - q).hypot() < 0.03 * spread)
        })
        .map(|s| {
            Affine::translate(mb) * Affine::scale_non_uniform(s.x, s.y) * Affine::translate(-ma)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 十 and 口, as Mincho fonts draw them, in thousandths of an em.
    const CROSS: &str = "M450 60 L530 72 C560 78 545 100 512 112 L512 400 L800 400 \
        C815 385 835 362 858 340 C880 356 935 390 950 415 C952 422 948 428 936 428 \
        L512 428 L512 900 L450 900 L450 428 L60 428 L50 400 L450 400 Z";
    const BOX: &str = "M170 120 L250 160 L750 160 L790 122 C810 135 845 158 850 178 \
        C852 190 840 200 822 206 L822 860 L757 860 L757 800 L235 800 L235 860 L170 860 Z \
        M235 188 L235 772 L757 772 L757 188 Z";

    fn path(d: &str) -> BezPath {
        let mut p = BezPath::from_svg(d).unwrap();
        p.apply_affine(Affine::scale(1e-3));
        p
    }
    fn check(ink: &BezPath, kinds: &[Ornament]) -> BezPath {
        let (plain, found) = separate(ink, 1.).unwrap();
        let mut names: Vec<_> = found.iter().map(|f| f.0.name()).collect();
        let mut wanted: Vec<_> = kinds.iter().map(|k| k.name()).collect();
        names.sort_unstable();
        wanted.sort_unstable();
        assert_eq!(names, wanted);
        // Nothing is lost, and nothing is added.
        for (x, y) in (0..200).flat_map(|x| (0..200).map(move |y| (x, y))) {
            let p = Point::new(f64::from(x) * 5e-3 + 1.3e-3, f64::from(y) * 5e-3 + 1.7e-3);
            let now = covered(&plain, p) || found.iter().any(|f| covered(&f.1, p));
            if now != covered(ink, p) {
                let far = |s: PathSeg| s.nearest(p, 1e-9).distance_sq.sqrt();
                let off = ink.segments().map(far).fold(1., f64::min);
                assert!(off < 2e-3, "{p:?} is {off} from the outline")
            }
        }
        plain
    }
    fn near(a: &BezPath, points: &[(f64, f64)]) {
        let found: Vec<Point> = a.elements().iter().filter_map(PathEl::end_point).collect();
        assert_eq!(found.len(), points.len(), "{found:?}");
        for &(x, y) in points {
            let p = Point::new(x * 1e-3, y * 1e-3);
            assert!(
                found.iter().any(|q| q.distance(p) < 2e-3),
                "{p:?} in {found:?}"
            )
        }
    }
    #[test]
    fn strokes_become_plain_bars() {
        let plain = check(&path(CROSS), &[Ornament::Uroko, Ornament::Head]);
        let bars = [
            (450., 68.7),
            (512., 69.3),
            (512., 400.),
            (936., 400.),
            (936., 428.),
            (512., 428.),
            (512., 900.),
            (450., 900.),
            (450., 428.),
            (60., 428.),
            (50., 400.),
            (450., 400.),
        ];
        near(&plain, &bars);
        // The direction of the outline makes no difference.
        check(
            &path(CROSS).reverse_subpaths(),
            &[Ornament::Uroko, Ornament::Head],
        );
    }
    #[test]
    fn corners_become_square() {
        let plain = check(&path(BOX), &[Ornament::Corner, Ornament::Head]);
        let frame = [
            (170., 160.),
            (822., 160.),
            (822., 860.),
            (757., 860.),
            (757., 800.),
            (235., 800.),
            (235., 860.),
            (170., 860.),
            (235., 188.),
            (235., 772.),
            (757., 772.),
            (757., 188.),
        ];
        near(&plain, &frame)
    }
    #[test]
    fn other_shapes_stay_whole() {
        for d in [
            // Without ornaments, with a hook, and the foot of a Latin letter.
            "M450 60 L512 60 L512 400 L950 400 L950 428 L512 428 L512 900 L450 900 Z",
            "M200 100 L260 100 L260 800 L700 800 C720 760 730 700 740 640 L755 860 L200 860 Z",
            "M200 100 L260 100 L260 840 L500 840 L520 700 L560 700 L545 870 L200 870 Z",
            "M400 100 L460 100 L460 200 L560 200 L560 230 L300 230 L300 200 L400 200 Z",
        ] {
            assert!(separate(&path(d), 1.).is_none(), "{d}")
        }
    }
    #[test]
    fn shapes_fit_when_only_place_and_size_differ() {
        let a = path("M0 40 L50 0 C70 10 90 40 80 60 Z");
        let m = Affine::translate((0.3, 0.2)) * Affine::scale_non_uniform(1.4, 0.8);
        let found = fit(&a, &(m * &a)).unwrap();
        for (x, y) in found.as_coeffs().into_iter().zip(m.as_coeffs()) {
            assert!((x - y).abs() < 1e-9)
        }
        assert!(fit(&a, &path("M0 40 L50 0 C70 10 90 40 60 90 Z")).is_none());
        assert!(fit(&a, &path("M0 40 L50 0 L80 60 Z")).is_none());
        assert!(fit(&a, &(Affine::FLIP_X * &a)).is_none())
    }
}

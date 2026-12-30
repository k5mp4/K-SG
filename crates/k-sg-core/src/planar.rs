//! Split outlines at their crossings and trace the areas between them.
//! Curves keep their degree and are never flattened.
use super::*;
use PathEl::*;
use kurbo::{
    Affine, ParamCurve, ParamCurveArea, ParamCurveDeriv, ParamCurveExtrema, ParamCurveNearest,
    PathSeg, Shape,
};
use std::collections::{BTreeMap, HashMap};

const MAX_ELEMENTS: usize = 4000;

pub(crate) struct Source<'a> {
    pub path: &'a BezPath,
    /// Open contours of a filled shape are painted as if closed by a line.
    pub filled: bool,
}
struct Seg {
    elem: usize,
    /// The closing line of an open contour exists for its area, not for editing.
    implied: bool,
    curve: PathSeg,
    ends: [usize; 2],
    /// Sorted parameters and vertices, including both ends.
    cuts: Vec<(f64, usize)>,
}
struct Contour {
    item: usize,
    elements: std::ops::Range<usize>,
    closed: bool,
    segs: Vec<usize>,
}
struct Edge {
    seg: usize,
    t: [f64; 2],
    v: [usize; 2],
    curve: PathSeg,
}
pub struct Region {
    pub path: BezPath,
    /// Sources painted here, back to front.
    pub(crate) covers: Vec<usize>,
    area: f64,
    /// A point clear of the border. None for slivers.
    probe: Option<Point>,
}
impl Region {
    pub fn contains(&self, p: Point) -> bool {
        covered(&self.path, p)
    }
}
#[derive(Default)]
pub(crate) struct Planar {
    eps: f64,
    paths: Vec<BezPath>,
    segs: Vec<Seg>,
    contours: Vec<Contour>,
    points: Vec<Point>,
    edges: Vec<Edge>,
    /// Previous outgoing half-edge by angle. 2e runs forward, 2e + 1 backward.
    turn: Vec<usize>,
    owner: Vec<Option<usize>>,
    pub regions: Vec<Region>,
    /// Contours and positions passing through each vertex shared by several strands.
    passes: BTreeMap<usize, Vec<(usize, Vec<f64>)>>,
}

/// Merge coordinates closer than eps. The first point, usually an anchor, wins.
struct Points {
    eps: f64,
    list: Vec<Point>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}
impl Points {
    fn id(&mut self, p: Point) -> usize {
        let cell = |v: f64| (v / (self.eps * 4.)).floor() as i64;
        let (x, y) = (cell(p.x), cell(p.y));
        for i in x - 1..=x + 1 {
            for j in y - 1..=y + 1 {
                for &k in self.cells.get(&(i, j)).into_iter().flatten() {
                    if self.list[k].distance(p) <= self.eps {
                        return k;
                    }
                }
            }
        }
        self.list.push(p);
        let id = self.list.len() - 1;
        self.cells.entry((x, y)).or_default().push(id);
        id
    }
}

/// Even-odd containment. Kurbo splits curves into monotone copies whose rounded
/// ends may not meet, which loses crossings. Here neighbors share exact values.
pub(crate) fn covered(path: &BezPath, p: Point) -> bool {
    winding(path, p) % 2 != 0
}
fn winding(path: &BezPath, p: Point) -> i32 {
    let mut turns = 0;
    for seg in path.segments() {
        let b = ParamCurveExtrema::bounding_box(&seg);
        if p.y < b.y0 || p.y > b.y1 || p.x > b.x1 {
            continue;
        }
        let mut last = (0., seg.start().y);
        let stops = seg.extrema().into_iter().map(|t| (t, seg.eval(t).y));
        for next in stops.chain([(1., seg.end().y)]) {
            if (last.1 > p.y) != (next.1 > p.y) {
                let up = next.1 > last.1;
                let (mut a, mut b) = (last.0, next.0);
                let x = if let PathSeg::Line(l) = seg {
                    l.p0.x + (l.p1.x - l.p0.x) * (p.y - l.p0.y) / (l.p1.y - l.p0.y)
                } else {
                    for _ in 0..48 {
                        let t = (a + b) * 0.5;
                        if (seg.eval(t).y > p.y) == up {
                            b = t
                        } else {
                            a = t
                        }
                    }
                    seg.eval((a + b) * 0.5).x
                };
                if x > p.x {
                    turns += if up { 1 } else { -1 }
                }
            }
            last = next;
        }
    }
    turns
}
fn velocity(c: &PathSeg, t: f64) -> Vec2 {
    match c {
        // Kurbo's cubic form of a line does not move at a constant speed.
        PathSeg::Line(l) => l.p1 - l.p0,
        _ => c.to_cubic().deriv().eval(t).to_vec2(),
    }
}
fn closest(c: &PathSeg, p: Point, eps: f64) -> (f64, f64) {
    let mut t = c.nearest(p, eps).t;
    if !matches!(c, PathSeg::Line(_)) {
        for _ in 0..8 {
            let v = velocity(c, t);
            if v.hypot2() < 1e-18 {
                break;
            }
            t = (t - (c.eval(t) - p).dot(v) / v.hypot2()).clamp(0., 1.);
        }
    }
    (t, c.eval(t).distance(p))
}
/// Newton steps toward one crossing, held inside both curves.
fn meet(a: &PathSeg, b: &PathSeg, mut s: f64, mut t: f64) -> (f64, f64) {
    for _ in 0..24 {
        let f = a.eval(s) - b.eval(t);
        let (u, v) = (velocity(a, s), velocity(b, t));
        let det = u.cross(v);
        if det == 0. {
            break;
        }
        // a(s) + u ds = b(t) + v dt
        let next = (
            (s - f.cross(v) / det).clamp(0., 1.),
            (t - f.cross(u) / det).clamp(0., 1.),
        );
        let step = (next.0 - s).abs().max((next.1 - t).abs());
        (s, t) = next;
        if step < 1e-15 {
            break;
        }
    }
    (s, t)
}

/// A stretch of a curve, bounded by its chord and the largest distance from it.
struct Chord {
    from: f64,
    to: f64,
    p: Point,
    q: Point,
    bend: f64,
    velocity: Vec2,
    /// How far the velocity can move away from its value in the middle.
    spread: f64,
}
impl Chord {
    fn new(c: &PathSeg, from: f64, to: f64) -> Self {
        let h = to - from;
        let acceleration = match c {
            PathSeg::Line(_) => 0.,
            _ => {
                let second = c.to_cubic().deriv().deriv();
                second
                    .start()
                    .to_vec2()
                    .hypot()
                    .max(second.end().to_vec2().hypot())
            }
        };
        Self {
            from,
            to,
            p: c.eval(from),
            q: c.eval(to),
            bend: acceleration * h * h / 8.,
            velocity: velocity(c, (from + to) * 0.5),
            spread: acceleration * h * 0.5,
        }
    }
    fn size(&self) -> f64 {
        self.p.distance(self.q) + self.bend
    }
    fn halves(&self, c: &PathSeg) -> [Self; 2] {
        let middle = (self.from + self.to) * 0.5;
        [
            Self::new(c, self.from, middle),
            Self::new(c, middle, self.to),
        ]
    }
    /// Both stretches stay on their own side of this chord's line.
    fn separates(&self, other: &Self, margin: f64) -> bool {
        let v = self.q - self.p;
        let length = v.hypot();
        let (a, b) = (v.cross(other.p - self.p), v.cross(other.q - self.p));
        length > 0. && a.abs().min(b.abs()) > margin * length && (a > 0.) == (b > 0.)
    }
}

/// All crossings of two curves. Discard stretches that cannot meet, and divide
/// the rest until their directions differ enough to allow only one crossing.
fn crossings(a: &PathSeg, b: &PathSeg, eps: f64, extent: f64) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    let mut contacts: Vec<(f64, f64)> = Vec::new();
    let near = |(s, t): (f64, f64)| a.eval(s).distance(b.eval(t)) <= eps;
    let mut stack = vec![(Chord::new(a, 0., 1.), Chord::new(b, 0., 1.))];
    for _ in 0..20_000 {
        let Some((u, v)) = stack.pop() else { break };
        let margin = u.bend + v.bend + eps;
        let bounds = |c: &Chord| Rect::from_points(c.p, c.q).inflate(margin, margin);
        if !overlaps(bounds(&u), Rect::from_points(v.p, v.q))
            || u.separates(&v, margin)
            || v.separates(&u, margin)
        {
            continue;
        }
        let middle = ((u.from + u.to) * 0.5, (v.from + v.to) * 0.5);
        let (x, y) = (u.velocity.hypot(), v.velocity.hypot());
        // Leave room so that a stretch ending in a contact still counts as parallel.
        let spread = 1.5 * (u.spread * y + v.spread * x + u.spread * v.spread);
        let crossing = u.velocity.cross(v.velocity).abs() > spread + 1e-9 * x * y;
        if crossing {
            let hit = meet(a, b, middle.0, middle.1);
            let slack = 1e-9;
            if near(hit)
                && (u.from - slack..=u.to + slack).contains(&hit.0)
                && (v.from - slack..=v.to + slack).contains(&hit.1)
            {
                found.push(hit);
                continue;
            }
        }
        let tiny = u.size().max(v.size()) <= eps;
        let together = u.size() < extent * 0.3
            // Uneven steps: an S-curve meets its chord at both ends and halfway.
            && [0., 0.31, 0.5, 0.77, 1.].iter().all(|f| {
                let s = u.from + (u.to - u.from) * f;
                closest(b, a.eval(s), eps).1 <= eps
            });
        if tiny || together {
            if together {
                contacts.push((u.from, u.to))
            }
            continue;
        }
        if crossing {
            continue;
        }
        for u in u.halves(a) {
            for v in v.halves(b) {
                stack.push((Chord { ..u }, v))
            }
        }
    }
    // A tangent contact becomes one shared point. Overlaps and contacts that
    // include an anchor or a crossing are already divided there.
    contacts.sort_by(|a, b| a.0.total_cmp(&b.0));
    contacts.dedup_by(|next, last| {
        let joined = next.0 <= last.1;
        if joined {
            last.1 = last.1.max(next.1)
        }
        joined
    });
    let ends = [a.start(), a.end(), b.start(), b.end()];
    for (from, to) in contacts {
        let edges = [a.eval(from), a.eval(to)];
        let anchored = |e: &Point| edges.iter().any(|p| p.distance(*e) <= eps * 4.);
        let crossed = found.iter().any(|(s, _)| (from..=to).contains(s));
        if !crossed && !ends.iter().any(anchored) {
            let s = (from + to) * 0.5;
            found.push((s, closest(b, a.eval(s), eps).0))
        }
    }
    found
}
/// A cubic crosses itself at most once. Solve B(s) = B(t) for s + t and st.
pub(crate) fn own_crossing(c: &PathSeg) -> Option<(f64, f64)> {
    let PathSeg::Cubic(c) = c else { return None };
    let (u, v, w) = (c.p1 - c.p0, c.p2 - c.p1, c.p3 - c.p2);
    let (k1, k2, k3) = (u * 3., (v - u) * 3., w - v * 2. + u);
    let det = k3.cross(k2);
    if det.abs() < 1e-12 * k3.hypot() * k2.hypot() {
        return None;
    }
    let sum = k3.cross(k1) / -det;
    let product = sum * sum + k1.cross(k2) / det;
    let root = (sum * sum - 4. * product).sqrt();
    let (s, t) = ((sum - root) * 0.5, (sum + root) * 0.5);
    (s >= 0. && t <= 1. && t - s > 1e-6).then_some((s, t))
}
/// Representative of a set, with path halving.
fn root(group: &mut [usize], mut v: usize) -> usize {
    while group[v] != v {
        group[v] = group[group[v]];
        v = group[v]
    }
    v
}
fn overlaps(a: Rect, b: Rect) -> bool {
    a.x0 <= b.x1 && b.x0 <= a.x1 && a.y0 <= b.y1 && b.y0 <= a.y1
}
fn with_end(curve: PathSeg, end: Point) -> PathEl {
    match curve {
        PathSeg::Line(_) => LineTo(end),
        PathSeg::Quad(q) => QuadTo(q.p1, end),
        PathSeg::Cubic(c) => CurveTo(c.p1, c.p2, end),
    }
}
fn slice(curve: PathSeg, from: f64, to: f64) -> PathSeg {
    let (a, b) = (from.min(to), from.max(to));
    let c = if a == 0. && b == 1. {
        curve
    } else {
        curve.subsegment(a..b)
    };
    if from > to { c.reverse() } else { c }
}

/// Union of areas that each follow the nonzero rule. The limit keeps only the
/// part inside (true) or outside an even-odd area.
pub(crate) fn union(pieces: &[BezPath], limit: Option<(&BezPath, bool)>) -> Option<BezPath> {
    let sources: Vec<_> = pieces
        .iter()
        .chain(limit.map(|(path, _)| path))
        .map(|path| Source { path, filled: true })
        .collect();
    let planar = Planar::new(&sources)?;
    let chosen: Vec<_> = planar
        .regions
        .iter()
        .map(|r| {
            r.probe.is_some_and(|p| {
                pieces.iter().any(|path| winding(path, p) != 0)
                    && limit.is_none_or(|(path, inside)| covered(path, p) == inside)
            })
        })
        .collect();
    Some(planar.outline(|r| chosen[r]))
}

/// The outline of areas that each follow the nonzero rule, for painting with the
/// even-odd rule. None if they already look the same, or are too complex.
pub(crate) fn even(pieces: &[&BezPath]) -> Option<BezPath> {
    let sources: Vec<_> = pieces
        .iter()
        .map(|path| Source { path, filled: true })
        .collect();
    let planar = Planar::new(&sources)?;
    let mut differs = false;
    let chosen: Vec<_> = planar
        .regions
        .iter()
        .map(|r| {
            r.probe.is_some_and(|p| {
                let turns = || pieces.iter().map(|path| winding(path, p));
                let inside = turns().any(|t| t != 0);
                differs |= inside != (turns().sum::<i32>() % 2 != 0);
                inside
            })
        })
        .collect();
    differs.then(|| planar.outline(|r| chosen[r]))
}

/// Whether outlines may cross or touch themselves or each other. This only
/// compares polygons, so it is much faster than dividing the plane.
pub(crate) fn touches(pieces: &[&BezPath], tolerance: f64) -> bool {
    struct Edge {
        p: Point,
        q: Point,
        contour: usize,
    }
    let mut edges = Vec::new();
    let mut contour = 0;
    for piece in pieces {
        let mut last = Point::ZERO;
        let mut start = Point::ZERO;
        kurbo::flatten(piece.iter(), tolerance, |el| {
            let to = match el {
                MoveTo(p) => {
                    contour += 1;
                    (start, last) = (p, p);
                    return;
                }
                ClosePath => start,
                _ => el.end_point().unwrap_or(last),
            };
            if to != last {
                edges.push(Edge {
                    p: last,
                    q: to,
                    contour,
                })
            }
            last = to
        });
    }
    edges.sort_by(|a, b| a.p.x.min(a.q.x).total_cmp(&b.p.x.min(b.q.x)));
    edges.iter().enumerate().any(|(k, a)| {
        let right = a.p.x.max(a.q.x);
        let (low, high) = (a.p.y.min(a.q.y), a.p.y.max(a.q.y));
        let ahead = edges[k + 1..].iter();
        ahead
            .take_while(|b| b.p.x.min(b.q.x) <= right)
            .filter(|b| b.p.y.min(b.q.y) <= high && b.p.y.max(b.q.y) >= low)
            .any(|b| {
                let neighbors = a.contour == b.contour && (a.q == b.p || b.q == a.p);
                let side = |e: &Edge, p: Point| (e.q - e.p).cross(p - e.p);
                !neighbors && side(a, b.p) * side(a, b.q) <= 0. && side(b, a.p) * side(b, a.q) <= 0.
            })
    })
}

/// The outline of what the first area covers in the direction that most of it
/// turns, and of any other piece. Loops the other way round are left out. None
/// if the first area alone looks the same.
pub(crate) fn solid(pieces: &[&BezPath]) -> Option<BezPath> {
    let sources: Vec<_> = pieces
        .iter()
        .map(|path| Source { path, filled: true })
        .collect();
    let planar = Planar::new(&sources)?;
    let sign = if pieces[0].area() < 0. { -1 } else { 1 };
    // Area and winding do not have to agree on the direction.
    let probe = planar
        .regions
        .iter()
        .filter_map(|r| Some((r.area.abs(), winding(pieces[0], r.probe?))))
        .fold([0.; 2], |mut sum, (area, turns)| {
            sum[usize::from(turns * sign > 0)] += if turns == 0 { 0. } else { area };
            sum
        });
    let sign = if probe[0] > probe[1] { -sign } else { sign };
    let mut differs = pieces.len() > 1;
    let chosen: Vec<_> = planar
        .regions
        .iter()
        .map(|r| {
            r.probe.is_some_and(|p| {
                let turns = winding(pieces[0], p);
                let inside =
                    turns * sign > 0 || pieces[1..].iter().any(|path| winding(path, p) != 0);
                differs |= inside != (turns % 2 != 0);
                inside
            })
        })
        .collect();
    differs.then(|| planar.outline(|r| chosen[r]))
}

impl Planar {
    pub fn new(sources: &[Source]) -> Option<Self> {
        let count: usize = sources.iter().map(|s| s.path.elements().len()).sum();
        if count > MAX_ELEMENTS {
            return None;
        }
        let bounds = sources
            .iter()
            .map(|s| s.path.bounding_box())
            .reduce(|a, b| a.union(b))?;
        let extent = bounds.width().max(bounds.height());
        if !extent.is_finite() || extent <= 0. {
            return None;
        }
        // Stay above the rounding of coordinates far from the origin.
        let far = [bounds.x0, bounds.y0, bounds.x1, bounds.y1]
            .into_iter()
            .fold(0., |a: f64, v| a.max(v.abs()));
        let eps = (extent * 1e-7).max(far * 1e-12);
        let mut points = Points {
            eps,
            list: vec![],
            cells: HashMap::new(),
        };
        let mut result = Self {
            eps,
            ..Self::default()
        };
        for (item, source) in sources.iter().enumerate() {
            result.read(item, source, &mut points);
        }
        result.cross(&mut points, extent);
        result.points = points.list;
        result.connect();
        result.trace(extent);
        result.find_passes();
        Some(result)
    }

    fn read(&mut self, item: usize, source: &Source, points: &mut Points) {
        let el = source.path.elements();
        let mut area = BezPath::new();
        let mut start = 0;
        while start < el.len() {
            let end = (start + 1..el.len())
                .find(|&i| matches!(el[i], MoveTo(_)))
                .unwrap_or(el.len());
            let closed = el[start..end].contains(&ClosePath);
            let mut segs = Vec::new();
            let mut add = |elem, curve: PathSeg, implied| {
                let c = curve.to_cubic();
                if [c.p1, c.p2, c.p3]
                    .iter()
                    .all(|p| p.distance(c.p0) <= points.eps)
                {
                    return;
                }
                let ends = [points.id(c.p0), points.id(c.p3)];
                segs.push(self.segs.len());
                self.segs.push(Seg {
                    elem,
                    implied,
                    curve,
                    ends,
                    cuts: vec![(0., ends[0]), (1., ends[1])],
                });
            };
            for i in start + 1..end {
                if let Some(curve) = source.path.get_seg(i) {
                    add(i, curve, false)
                }
            }
            if closed || source.filled {
                area.extend(el[start..end].iter().copied());
            }
            if !closed && source.filled {
                area.close_path();
                let ends = el[end - 1].end_point().zip(el[start].end_point());
                if let Some((a, b)) = ends {
                    add(end, PathSeg::Line(kurbo::Line::new(a, b)), true)
                }
            }
            self.contours.push(Contour {
                item,
                elements: start..end,
                closed,
                segs,
            });
            start = end;
        }
        self.paths.push(area);
    }

    fn cross(&mut self, points: &mut Points, extent: f64) {
        let eps = self.eps;
        let boxes: Vec<_> = self
            .segs
            .iter()
            .map(|s| ParamCurveExtrema::bounding_box(&s.curve).inflate(eps, eps))
            .collect();
        let mut order: Vec<_> = (0..self.segs.len()).collect();
        order.sort_by(|&a, &b| boxes[a].x0.total_cmp(&boxes[b].x0));
        let mut cuts: Vec<(usize, f64, usize)> = Vec::new();
        for (k, &a) in order.iter().enumerate() {
            if let Some((s, t)) = own_crossing(&self.segs[a].curve) {
                let v = points.id(self.segs[a].curve.eval(s));
                cuts.extend([(a, s, v), (a, t, v)])
            }
            for &b in &order[k + 1..] {
                if boxes[b].x0 > boxes[a].x1 {
                    break;
                }
                if !overlaps(boxes[a], boxes[b]) {
                    continue;
                }
                let (u, v) = (&self.segs[a].curve, &self.segs[b].curve);
                // Anchors touching another curve, including the ends of overlaps.
                for (host, guest) in [(a, b), (b, a)] {
                    for end in self.segs[guest].ends {
                        let p = points.list[end];
                        if self.segs[host].ends.contains(&end) || !boxes[host].contains(p) {
                            continue;
                        }
                        let (t, d) = closest(&self.segs[host].curve, p, eps);
                        if d <= eps {
                            cuts.push((host, t, end))
                        }
                    }
                }
                if self.coincide(a, b) || self.parts(a, b) {
                    continue;
                }
                for (s, t) in crossings(u, v, eps, extent) {
                    let v = points.id(u.eval(s));
                    cuts.extend([(a, s, v), (b, t, v)])
                }
            }
        }
        for (seg, t, v) in cuts {
            let s = &mut self.segs[seg];
            if (t < 0.01 && v == s.ends[0]) || (t > 0.99 && v == s.ends[1]) {
                continue;
            }
            s.cuts.push((t, v));
        }
        for s in &mut self.segs {
            s.cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let curve = s.curve;
            // The same crossing can be found from several neighboring pairs.
            s.cuts.dedup_by(|b, a| {
                a.1 == b.1
                    && b.0 < 1.
                    && [0.25, 0.5, 0.75].iter().all(|f| {
                        curve.eval(a.0 + (b.0 - a.0) * f).distance(points.list[a.1]) <= eps * 2.
                    })
            });
        }
    }

    /// Whether two neighbors only meet at the anchor between them, because a line
    /// through it has one on each side. Searching such a pair for crossings is
    /// slow, since smooth curves stay close to each other there.
    fn parts(&self, a: usize, b: usize) -> bool {
        let (a, b) = (&self.segs[a], &self.segs[b]);
        let shared = |v: &usize| a.ends.contains(v);
        let mut both = b.ends.iter().filter(|v| shared(v));
        let (Some(&at), None) = (both.next(), both.next()) else {
            return false;
        };
        let arms = |s: &Seg| {
            let c = s.curve.to_cubic();
            if s.ends[0] == at {
                [c.p1 - c.p0, c.p2 - c.p0, c.p3 - c.p0]
            } else {
                [c.p2 - c.p3, c.p1 - c.p3, c.p0 - c.p3]
            }
        };
        let (u, v) = (arms(a), arms(b));
        // Handles without a length lie on the anchor.
        let long = |p: &&Vec2| p.hypot() > self.eps * 4.;
        let [Some(x), Some(y)] = [&u, &v].map(|arms| arms.iter().find(long)) else {
            return false;
        };
        let across = x.normalize() - y.normalize();
        let clear = self.eps * 2. * across.hypot();
        u.iter().filter(long).all(|p| p.dot(across) > clear)
            && v.iter().filter(long).all(|p| p.dot(across) < -clear)
    }
    /// Duplicated shapes repeat whole curves. Merge them later without searching.
    fn coincide(&self, a: usize, b: usize) -> bool {
        let (a, b) = (&self.segs[a], &self.segs[b]);
        let mut ends = b.ends;
        ends.reverse();
        (a.ends == b.ends || a.ends == ends)
            && [0.3, 0.5, 0.7]
                .iter()
                .all(|&t| closest(&b.curve, a.curve.eval(t), self.eps).1 <= self.eps)
    }

    fn connect(&mut self) {
        let mut spans: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for (seg, s) in self.segs.iter().enumerate() {
            for w in s.cuts.windows(2) {
                let [(a, v), (b, u)] = [w[0], w[1]];
                let curve = slice(s.curve, a, b);
                let c = curve.to_cubic();
                if v == u
                    && [c.p1, c.p2]
                        .iter()
                        .all(|p| p.distance(c.p0) <= self.eps * 2.)
                {
                    continue;
                }
                let same = spans.entry((v.min(u), v.max(u))).or_default();
                let middle = curve.eval(0.5);
                if same
                    .iter()
                    .any(|&e| closest(&self.edges[e].curve, middle, self.eps).1 <= self.eps * 4.)
                {
                    continue;
                }
                same.push(self.edges.len());
                self.edges.push(Edge {
                    seg,
                    t: [a, b],
                    v: [v, u],
                    curve,
                });
            }
        }
    }

    fn half(&self, h: usize) -> PathSeg {
        let c = self.edges[h / 2].curve;
        if h.is_multiple_of(2) { c } else { c.reverse() }
    }

    /// Sort the edges around each vertex where they leave a small common circle.
    /// Tangents alone cannot separate curves that touch.
    fn arrange(&mut self) {
        let mut out = vec![Vec::new(); self.points.len()];
        for (e, edge) in self.edges.iter().enumerate() {
            out[edge.v[0]].push(2 * e);
            out[edge.v[1]].push(2 * e + 1);
        }
        self.turn = vec![0; self.edges.len() * 2];
        for list in &out {
            let curves: Vec<_> = list.iter().map(|&h| (h, self.half(h))).collect();
            let radius = 0.02
                * curves
                    .iter()
                    .map(|(_, c)| {
                        (1..=8)
                            .map(|i| c.eval(i as f64 / 8.).distance(c.start()))
                            .fold(0., f64::max)
                    })
                    .fold(f64::INFINITY, f64::min);
            let mut around: Vec<_> = curves
                .iter()
                .map(|(h, c)| {
                    let (mut a, mut b) = (0., 1.);
                    for k in (0..24).rev() {
                        let t = 0.5_f64.powi(k);
                        if c.eval(t).distance(c.start()) >= radius {
                            b = t;
                            break;
                        }
                        a = t;
                    }
                    for _ in 0..50 {
                        let t = (a + b) * 0.5;
                        if c.eval(t).distance(c.start()) >= radius {
                            b = t
                        } else {
                            a = t
                        }
                    }
                    ((c.eval(b) - c.start()).atan2(), *h)
                })
                .collect();
            around.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (i, (_, h)) in around.iter().enumerate() {
                self.turn[*h] = around[(i + around.len() - 1) % around.len()].1;
            }
        }
    }

    fn cycles(&self) -> (Vec<Vec<usize>>, Vec<usize>) {
        let mut owner = vec![usize::MAX; self.turn.len()];
        let mut cycles = Vec::new();
        for first in 0..owner.len() {
            if owner[first] != usize::MAX {
                continue;
            }
            let mut cycle = Vec::new();
            let mut h = first;
            while owner[h] == usize::MAX {
                owner[h] = cycles.len();
                cycle.push(h);
                h = self.turn[h ^ 1];
            }
            cycles.push(cycle);
        }
        (cycles, owner)
    }

    fn trace(&mut self, extent: f64) {
        self.arrange();
        let (mut cycles, mut owner) = self.cycles();
        // An edge with one area on both sides ends freely or links separate parts.
        let keep: Vec<_> = owner.chunks(2).map(|h| h[0] != h[1]).collect();
        if keep.contains(&false) {
            let mut flags = keep.into_iter();
            self.edges.retain(|_| flags.next().unwrap());
            self.arrange();
            (cycles, owner) = self.cycles();
        }
        let mut group: Vec<_> = (0..self.points.len()).collect();
        for e in &self.edges {
            let (a, b) = (root(&mut group, e.v[0]), root(&mut group, e.v[1]));
            group[a] = b;
        }
        let mut region_of = vec![None; cycles.len()];
        let mut component = Vec::new();
        let mut outsides = Vec::new();
        for (k, cycle) in cycles.iter().enumerate() {
            let area: f64 = cycle.iter().map(|&h| self.half(h).signed_area()).sum();
            let connected = root(&mut group, self.edges[cycle[0] / 2].v[0]);
            let mut path = BezPath::new();
            path.move_to(self.half(cycle[0]).start());
            for &h in cycle {
                let c = self.half(h);
                path.push(with_end(c, c.end()));
            }
            path.close_path();
            if area > extent * self.eps {
                region_of[k] = Some(self.regions.len());
                component.push(connected);
                self.regions.push(Region {
                    path,
                    covers: vec![],
                    area,
                    probe: None,
                });
            } else if area < 0. {
                outsides.push((k, connected, path));
            }
        }
        // The outside of one connected part is a hole of the smallest area around it.
        let mut holes = Vec::new();
        for (k, connected, path) in outsides {
            let p = self.half(cycles[k][0]).eval(0.5);
            let outer = (0..self.regions.len())
                .filter(|&r| component[r] != connected && covered(&self.regions[r].path, p))
                .min_by(|&a, &b| self.regions[a].area.total_cmp(&self.regions[b].area));
            if let Some(r) = outer {
                region_of[k] = Some(r);
                holes.push((r, path));
            }
        }
        for (r, path) in holes {
            self.regions[r].path.extend(path);
        }
        self.owner = owner.iter().map(|&k| region_of[k]).collect();
        let mut borders = vec![Vec::new(); self.regions.len()];
        for (h, r) in self.owner.iter().enumerate() {
            if let Some(r) = r {
                borders[*r].push(self.half(h))
            }
        }
        for (region, border) in self.regions.iter_mut().zip(&borders) {
            region.probe = inside(region, border, extent);
            if let Some(p) = region.probe {
                region.covers = (0..self.paths.len())
                    .filter(|&k| covered(&self.paths[k], p))
                    .collect();
            }
        }
    }

    /// What remains of one source, grouped into objects. Parts that a cut has
    /// separated become independent. Parts that never touched, such as the dot
    /// of an i, stay with the largest remaining part in the first group.
    pub fn islands(&self, source: usize, removed: &[usize]) -> Vec<Vec<usize>> {
        let n = self.regions.len();
        let covers = |r: usize| self.regions[r].covers.contains(&source);
        let gather = |links: &mut dyn Iterator<Item = (usize, usize)>| {
            let mut group: Vec<_> = (0..n).collect();
            for (a, b) in links {
                let (a, b) = (root(&mut group, a), root(&mut group, b));
                group[a] = b
            }
            (0..n).map(|r| root(&mut group, r)).collect::<Vec<_>>()
        };
        // Before the cut, meeting at a single point counts as connected.
        let mut at_vertex = HashMap::new();
        let before = gather(&mut self.owner.iter().enumerate().flat_map(|(h, r)| {
            let r = r.filter(|&r| covers(r));
            self.edges[h / 2]
                .v
                .into_iter()
                .filter_map(|v| r.map(|r| (r, *at_vertex.entry(v).or_insert(r))))
                .collect::<Vec<_>>()
        }));
        let left = |r: usize| covers(r) && !removed.contains(&r);
        let after = gather(&mut self.owner.chunks(2).filter_map(|h| {
            let (a, b) = (h[0]?, h[1]?);
            (left(a) && left(b)).then_some((a, b))
        }));
        let cut: Vec<_> = (0..n)
            .filter(|&r| covers(r) && removed.contains(&r))
            .map(|r| before[r])
            .collect();
        let mut whole = Vec::new();
        let mut islands: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for r in (0..n).filter(|&r| left(r)) {
            if cut.contains(&before[r]) {
                islands.entry(after[r]).or_default().push(r)
            } else {
                whole.push(r)
            }
        }
        let area = |list: &Vec<usize>| list.iter().map(|&r| self.regions[r].area).sum::<f64>();
        let mut result: Vec<_> = islands.into_values().collect();
        result.sort_by(|a, b| area(b).total_cmp(&area(a)));
        if result.is_empty() {
            result.push(vec![])
        }
        result[0].append(&mut whole);
        result.retain(|g| !g.is_empty());
        result
    }

    pub fn region_at(&self, p: Point) -> Option<usize> {
        self.regions.iter().position(|r| r.contains(p))
    }

    /// Boundary of a union. Areas meeting at one point remain separate contours,
    /// and cuts that no longer separate anything are removed again.
    pub fn outline(&self, chosen: impl Fn(usize) -> bool) -> BezPath {
        let within = |h: usize| self.owner[h].is_some_and(&chosen);
        let border = |h: usize| within(h) && !within(h ^ 1);
        let mut seen = vec![false; self.owner.len()];
        let mut path = BezPath::new();
        for first in 0..seen.len() {
            if seen[first] || !border(first) {
                continue;
            }
            // Segment, start and end parameters, end vertex.
            type Run = (usize, f64, f64, usize);
            let mut runs: Vec<Run> = Vec::new();
            let mut h = first;
            while !seen[h] {
                seen[h] = true;
                let e = &self.edges[h / 2];
                let d = h % 2;
                runs.push((e.seg, e.t[d], e.t[1 - d], e.v[1 - d]));
                h = self.turn[h ^ 1];
                while !border(h) {
                    h = self.turn[h]
                }
            }
            let follows = |a: &Run, b: &Run| a.0 == b.0 && a.2 == b.1 && (a.2 > a.1) == (b.2 > b.1);
            let n = runs.len();
            let begin = (0..n)
                .find(|&i| !follows(&runs[(i + n - 1) % n], &runs[i]))
                .unwrap_or(0);
            runs.rotate_left(begin);
            let mut merged: Vec<Run> = Vec::new();
            for r in runs {
                if let Some(last) = merged.last_mut()
                    && follows(last, &r)
                {
                    (last.2, last.3) = (r.2, r.3);
                } else {
                    merged.push(r)
                }
            }
            path.move_to(self.points[merged.last().unwrap().3]);
            let count = merged.len();
            for (i, (seg, a, b, v)) in merged.into_iter().enumerate() {
                let curve = self.segs[seg].curve;
                if i + 1 < count || !matches!(curve, PathSeg::Line(_)) {
                    path.push(with_end(slice(curve, a, b), self.points[v]));
                }
            }
            path.close_path();
        }
        path
    }

    fn find_passes(&mut self) {
        for (k, contour) in self.contours.iter().enumerate() {
            let mut own: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
            let n = self.length(k);
            for (i, s) in self.editable(k).enumerate() {
                for &(t, v) in &self.segs[s].cuts {
                    let at = i as f64 + t;
                    let at = if contour.closed && at == n { 0. } else { at };
                    let positions = own.entry(v).or_default();
                    if !positions.contains(&at) {
                        positions.push(at)
                    }
                }
            }
            for (v, mut positions) in own {
                positions.sort_by(f64::total_cmp);
                self.passes.entry(v).or_default().push((k, positions));
            }
        }
        self.passes
            .retain(|_, list| list.iter().map(|(_, p)| p.len()).sum::<usize>() > 1);
    }
    fn editable(&self, contour: usize) -> impl Iterator<Item = usize> {
        let segs = &self.contours[contour].segs;
        segs.iter().copied().filter(|&s| !self.segs[s].implied)
    }
    fn length(&self, contour: usize) -> f64 {
        self.editable(contour).count() as f64
    }

    /// Where the outlines cross or touch, and the element of the curve if a
    /// single one makes a loop.
    pub fn crossings(&self) -> Vec<(usize, Point, Option<usize>)> {
        let mut result = Vec::new();
        for (&v, passes) in &self.passes {
            let mut own = None;
            if let [(k, positions)] = &passes[..] {
                let n = self.length(*k);
                // The ends of a contour that was opened there.
                if !self.contours[*k].closed && positions[..] == [0., n] {
                    continue;
                }
                if let [a, b] = positions[..]
                    && a.floor() == b.floor()
                    && let Some(s) = self.editable(*k).nth(a as usize)
                {
                    own = Some(self.segs[s].elem)
                }
            }
            result.push((v, self.points[v], own));
        }
        result
    }
    /// Pieces of the outline of one item between its crossings.
    pub fn strands(&self, item: usize) -> Vec<Strand> {
        let mut result = Vec::new();
        for (k, c) in self.contours.iter().enumerate() {
            if c.item != item {
                continue;
            }
            for (from, to) in self.divide(k) {
                let outline = self.arc(k, from, to);
                if !outline.elements().is_empty() {
                    result.push(Strand {
                        item,
                        contour: k,
                        from,
                        to,
                        outline,
                    })
                }
            }
        }
        result
    }
    /// Stretches of a contour between its crossings, in order.
    fn divide(&self, contour: usize) -> Vec<(f64, f64)> {
        let n = self.length(contour);
        let own = self.passes.values().flatten().filter(|p| p.0 == contour);
        let mut stops: Vec<f64> = own.flat_map(|p| p.1.iter().copied()).collect();
        let closed = self.contours[contour].closed;
        if !closed || stops.is_empty() {
            stops.extend([0., n])
        }
        stops.sort_by(f64::total_cmp);
        stops.dedup();
        let mut arcs: Vec<_> = stops.windows(2).map(|w| (w[0], w[1])).collect();
        if closed
            && let [first, .., last] = stops[..]
            && last < n
        {
            arcs.push((last, first))
        } else if let [only] = stops[..] {
            arcs.push((only, only))
        }
        arcs
    }
    /// The outline of an item without some of its strands. Neighbors that stay
    /// are not divided at the crossing between them.
    pub fn without(&self, source: &BezPath, item: usize, gone: &[&Strand]) -> BezPath {
        let mut path = BezPath::new();
        for (k, c) in self.contours.iter().enumerate() {
            if c.item != item {
                continue;
            }
            let removed = |arc: &(f64, f64)| {
                gone.iter()
                    .any(|s| s.contour == k && (s.from, s.to) == *arc)
            };
            let mut arcs = self.divide(k);
            let Some(cut) = arcs.iter().position(removed) else {
                path.extend(source.elements()[c.elements.clone()].iter().copied());
                continue;
            };
            if c.closed {
                arcs.rotate_left(cut)
            }
            let mut kept: Option<(f64, f64)> = None;
            for arc in arcs {
                if !removed(&arc) {
                    kept = Some((kept.map_or(arc.0, |k| k.0), arc.1))
                } else if let Some((from, to)) = kept.take() {
                    path.extend(self.arc(k, from, to))
                }
            }
            if let Some((from, to)) = kept {
                path.extend(self.arc(k, from, to))
            }
        }
        path
    }
    /// Leave out the loop that starts and ends at a crossing. None if several
    /// contours meet there, or if the loop is a larger part of the shape.
    pub fn cut_loop(&self, source: &BezPath, vertex: usize, part: f64) -> Option<BezPath> {
        use kurbo::Shape;
        let [(k, positions)] = &self.passes.get(&vertex)?[..] else {
            return None;
        };
        let [a, b] = positions[..] else { return None };
        let size = |path: &BezPath| {
            let r = path.bounding_box();
            r.width().max(r.height())
        };
        let c = &self.contours[*k];
        let n = self.length(*k);
        let whole = size(&self.arc(*k, 0., n));
        let inner = self.arc(*k, a, b);
        let mut rest;
        if c.closed {
            let outer = self.arc(*k, b, a);
            rest = if size(&inner) <= size(&outer) {
                outer
            } else {
                inner.clone()
            };
            let small = size(&inner).min(size(&self.arc(*k, b, a)));
            if small > whole * part {
                return None;
            }
            let start = rest.elements().first()?.end_point()?;
            let last = rest.elements_mut().last_mut()?;
            *last = match *last {
                LineTo(_) => LineTo(start),
                QuadTo(q, _) => QuadTo(q, start),
                CurveTo(u, v, _) => CurveTo(u, v, start),
                e => e,
            };
            rest.close_path();
        } else {
            if size(&inner) > whole * part {
                return None;
            }
            rest = if a > 0. {
                self.arc(*k, 0., a)
            } else {
                BezPath::new()
            };
            if b < n {
                let end = self.arc(*k, b, n);
                let skip = usize::from(!rest.elements().is_empty());
                rest.extend(end.iter().skip(skip));
            }
        }
        let mut path = BezPath::new();
        for (j, other) in self.contours.iter().enumerate() {
            if j == *k {
                path.extend(rest.iter())
            } else {
                path.extend(source.elements()[other.elements.clone()].iter().copied())
            }
        }
        Some(path)
    }

    pub fn pivots(&self) -> impl Iterator<Item = (usize, Point)> {
        self.passes.keys().map(|&v| (v, self.points[v]))
    }

    /// Points where the outlines of the turning items meet any other item.
    pub fn contacts(&self, turning: &[usize]) -> Vec<Point> {
        let turns = |&(k, _): &(usize, Vec<f64>)| turning.contains(&self.contours[k].item);
        self.passes
            .iter()
            .filter(|(_, list)| list.iter().any(turns) && !list.iter().all(turns))
            .map(|(&v, _)| self.points[v])
            .collect()
    }

    /// Every piece of a single item that can turn around one of its own crossings.
    pub fn pivot_parts(&self, vertex: usize) -> Vec<PivotPart> {
        let Some(passes) = self.passes.get(&vertex) else {
            return vec![];
        };
        let at = self.points[vertex];
        let mut result = Vec::new();
        for (k, positions) in passes {
            let c = &self.contours[*k];
            let mut push = |scope, outline, area| {
                result.push(PivotPart {
                    item: c.item,
                    at,
                    scope,
                    outline,
                    area,
                })
            };
            let n = self.length(*k);
            if let [_] = positions[..] {
                let outline = self.arc(*k, 0., n);
                let area = if c.closed {
                    outline.clone()
                } else {
                    BezPath::new()
                };
                push(Scope::Contour(*k), outline, area);
                continue;
            }
            let mut arcs: Vec<_> = positions.windows(2).map(|w| (w[0], w[1])).collect();
            let (first, last) = (positions[0], positions[positions.len() - 1]);
            if c.closed {
                arcs.push((last, first));
            } else {
                arcs.extend((first > 0.).then_some((0., first)));
                arcs.extend((last < n).then_some((last, n)));
            }
            for (from, to) in arcs {
                let outline = self.arc(*k, from, to);
                // The free end of an open path has no area of its own.
                let area = if c.closed || positions.contains(&from) && positions.contains(&to) {
                    outline.clone()
                } else {
                    BezPath::new()
                };
                // Counters inside the turning loop belong to it.
                let rest = if c.closed {
                    self.arc(*k, to, from)
                } else {
                    BezPath::new()
                };
                let carried = (0..self.contours.len())
                    .filter(|&j| {
                        let other = &self.contours[j];
                        other.item == c.item
                            && j != *k
                            && other.segs.first().is_some_and(|&s| {
                                let p = self.segs[s].curve.start();
                                covered(&area, p) && !covered(&rest, p)
                            })
                    })
                    .collect();
                push(
                    Scope::Arc {
                        contour: *k,
                        from,
                        to,
                        carried,
                    },
                    outline,
                    area,
                );
            }
        }
        result
    }

    /// Pieces of one contour, divided at two positions. The flag marks the
    /// stretch running forward from the first position to the second.
    fn pieces(&self, contour: usize, from: f64, to: f64) -> Vec<(usize, f64, f64, bool)> {
        let mut result = Vec::new();
        for (i, s) in self.editable(contour).enumerate() {
            let i = i as f64;
            let mut stops = vec![0., 1.];
            stops.extend([from - i, to - i].iter().filter(|t| **t > 0. && **t < 1.));
            stops.sort_by(f64::total_cmp);
            stops.dedup();
            for w in stops.windows(2) {
                let u = i + (w[0] + w[1]) * 0.5;
                let inside = if from < to {
                    u > from && u < to
                } else {
                    u > from || u < to
                };
                result.push((s, w[0], w[1], inside));
            }
        }
        result
    }
    fn arc(&self, contour: usize, from: f64, to: f64) -> BezPath {
        let mut path = BezPath::new();
        let mut list = self.pieces(contour, from, to);
        // Start a wrapping stretch at its own beginning, not at the seam.
        if from > to
            && let Some(i) = list.iter().rposition(|p| !p.3)
        {
            let n = list.len();
            list.rotate_left((i + 1) % n);
        }
        for (s, a, b, _) in list.into_iter().filter(|p| p.3) {
            let c = slice(self.segs[s].curve, a, b);
            if path.elements().is_empty() {
                path.move_to(c.start())
            }
            path.push(with_end(c, c.end()));
        }
        path
    }

    /// Turn one part. Also returns the new location of each original anchor,
    /// except at the crossing of a turned loop, where the tangents now differ.
    pub fn rotate(
        &self,
        source: &BezPath,
        part: &PivotPart,
        angle: f64,
    ) -> (BezPath, HashMap<usize, Point>) {
        let turn = Affine::rotate_about(angle, part.at);
        let mut path = BezPath::new();
        let mut anchors = HashMap::new();
        for (k, contour) in self.contours.iter().enumerate() {
            if contour.item != part.item {
                continue;
            }
            let (whole, arc) = match &part.scope {
                Scope::Contour(c) => (*c == k, None),
                Scope::Arc {
                    contour: c,
                    from,
                    to,
                    carried,
                } => (carried.contains(&k), (*c == k).then_some((*from, *to))),
            };
            let first = contour.elements.start;
            let Some((from, to)) = arc else {
                for i in contour.elements.clone() {
                    let mut e = source.elements()[i];
                    if whole {
                        e = turn * e
                    }
                    if let Some(p) = e.end_point() {
                        anchors.insert(i, p);
                    }
                    path.push(e);
                }
                continue;
            };
            // The strands must meet exactly for the next turn to find them.
            let place = |p: Point, inside: bool| {
                if p.distance(part.at) <= self.eps * 2. {
                    part.at
                } else if inside {
                    turn * p
                } else {
                    p
                }
            };
            let pieces = self.pieces(k, from, to);
            let count = pieces.len();
            for (i, (s, a, b, inside)) in pieces.into_iter().enumerate() {
                let seg = &self.segs[s];
                let piece = slice(seg.curve, a, b);
                if i == 0 {
                    let p = place(piece.start(), inside);
                    path.move_to(p);
                    anchors.insert(first, p);
                }
                let end = place(piece.end(), inside);
                if b == 1. {
                    anchors.insert(seg.elem, end);
                }
                let c = if inside { turn * piece } else { piece };
                if i + 1 < count || !contour.closed || !matches!(c, PathSeg::Line(_)) {
                    path.push(with_end(c, end));
                }
            }
            if contour.closed {
                path.close_path()
            }
            anchors.retain(|_, p| *p != part.at);
        }
        (path, anchors)
    }
}

/// Step from an edge into the area on its left.
fn inside(region: &Region, border: &[PathSeg], extent: f64) -> Option<Point> {
    let mut step = extent * 0.01;
    while step > extent * 1e-7 {
        for c in border {
            for t in [0.5, 0.31, 0.77] {
                let v = velocity(c, t);
                if v.hypot() < 1e-12 {
                    continue;
                }
                let p = c.eval(t) + Vec2::new(-v.y, v.x) / v.hypot() * step;
                if region.contains(p)
                    && border
                        .iter()
                        .all(|e| e.nearest(p, step * 0.01).distance_sq > step * step * 0.2)
                {
                    return Some(p);
                }
            }
        }
        step *= 0.25;
    }
    None
}

/// A piece of an outline between two neighboring crossings.
#[derive(Clone, Debug)]
pub struct Strand {
    pub(crate) item: usize,
    contour: usize,
    from: f64,
    to: f64,
    pub outline: BezPath,
}
#[derive(Clone, Debug)]
enum Scope {
    Contour(usize),
    Arc {
        contour: usize,
        from: f64,
        to: f64,
        carried: Vec<usize>,
    },
}
/// A loop or a contour of one shape, held at one of its own crossings.
#[derive(Clone, Debug)]
pub struct PivotPart {
    pub(crate) item: usize,
    pub at: Point,
    scope: Scope,
    pub outline: BezPath,
    area: BezPath,
}
impl PivotPart {
    /// Whether the turned part is connected to a part that stays.
    pub(crate) fn joined(&self) -> bool {
        matches!(self.scope, Scope::Arc { .. })
    }
    pub(crate) fn contains(&self, p: Point) -> bool {
        covered(&self.area, p)
    }
    pub(crate) fn size(&self) -> f64 {
        let r = self.outline.bounding_box();
        r.width() * r.height()
    }
    pub(crate) fn distance(&self, p: Point) -> f64 {
        self.outline
            .segments()
            .map(|s| s.nearest(p, 0.01).distance_sq)
            .fold(f64::INFINITY, f64::min)
            .sqrt()
    }
}

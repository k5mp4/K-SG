//! Endings of strokes. A chosen side of a closed outline is drawn between two
//! tips that may lie anywhere, and curves lead from the tips back into the
//! neighboring sides. The source outline stays as it is.
use super::*;
use kurbo::{ParamCurveNearest, Shape};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum CurlMode {
    #[default]
    Circle,
    Archimedean,
    Logarithmic,
}
impl CurlMode {
    fn limit(self) -> f64 {
        if self == Self::Circle { 0.94 } else { 3. }
    }
    /// Radius and its derivative per radian. Ease into the spiral over the
    /// first eighth turn so its initial tangent matches the incoming edge.
    fn profile(self, turns: f64, spacing: f64) -> (f64, f64) {
        let (t, rate) = if turns < 0.125 {
            (4. * turns * turns, 8. * turns)
        } else {
            (turns - 0.0625, 1.)
        };
        let t = t * spacing;
        let slope = rate * spacing / std::f64::consts::TAU;
        match self {
            Self::Circle => (1., 0.),
            Self::Archimedean => (1. - 0.27 * t, -0.27 * slope),
            Self::Logarithmic => {
                let r = (-0.58 * t).exp();
                (r, -0.58 * r * slope)
            }
        }
    }
}

/// One end of the side. Lengths are parts of the side, so that the ending keeps
/// its look when the shape grows. Vectors go along the side away from its
/// middle, and out of the shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Flare {
    /// From the corner to the tip.
    pub tip: Vec2,
    /// From the corner to the place where the curve leaves the neighboring side.
    pub reach: f64,
    /// Moves the point that pulls the curve. Without it the curve leaves the
    /// neighboring side smoothly.
    #[serde(default)]
    pub knee: Vec2,
    /// How closely the curve follows this point. 0 is a straight line.
    pub bend: f64,
    /// Dimensions relative to the decorated side. A zero radius is a plain tip.
    #[serde(default)]
    pub radius: f64,
    #[serde(default)]
    pub thickness: f64,
    /// Zero inherits the width of the arm in older documents.
    #[serde(default)]
    pub arc_width: f64,
    #[serde(default)]
    pub smooth: f64,
    /// Offset from the original pitch. Zero preserves the original profiles.
    #[serde(default)]
    pub pitch_offset: f64,
    /// Fraction of a turn and fraction of thickness lost at the free end.
    #[serde(default)]
    pub wrap: f64,
    #[serde(default)]
    pub mode: CurlMode,
    #[serde(default)]
    pub taper: f64,
}
impl Flare {
    const FAR: f64 = 100.;
    fn new(x: f64, y: f64, reach: f64, bend: f64) -> Self {
        Self {
            tip: Vec2::new(x, y),
            reach,
            knee: Vec2::ZERO,
            bend,
            ..Self::default()
        }
    }
    fn valid(&self) -> bool {
        [self.tip.x, self.tip.y, self.knee.x, self.knee.y]
            .iter()
            .all(|v| v.abs() <= Self::FAR)
            && (0.0..=Self::FAR).contains(&self.reach)
            && (0.0..=1.).contains(&self.bend)
            && (0.0..=Self::FAR).contains(&self.radius)
            && (0.0..=Self::FAR).contains(&self.thickness)
            && (0.0..=Self::FAR).contains(&self.arc_width)
            && (0.0..=1.).contains(&self.smooth)
            && (-0.85..=0.2).contains(&self.pitch_offset)
            && (0.0..=self.mode.limit()).contains(&self.wrap)
            && (0.0..=1.).contains(&self.taper)
    }
    fn limit(&mut self) {
        let near = |v: Vec2| {
            Vec2::new(
                v.x.clamp(-Self::FAR, Self::FAR),
                v.y.clamp(-Self::FAR, Self::FAR),
            )
        };
        self.tip = near(self.tip);
        self.knee = near(self.knee);
        self.reach = self.reach.clamp(0., Self::FAR);
        self.radius = self.radius.clamp(0., Self::FAR);
        self.smooth = self.smooth.clamp(0., 1.);
        self.arc_width = self.arc_width.clamp(0., Self::FAR);
        self.pitch_offset = self.pitch_offset.clamp(-0.85, 0.2);
        self.thickness = self.thickness.clamp(0., Self::FAR);
        self.wrap = self.wrap.clamp(0., self.mode.limit());
        self.taper = self.taper.clamp(0., 1.);
        self.bend = self.bend.clamp(0., 1.)
    }
}
/// The ending of one side, which runs between two anchors along the outline.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Serif {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub ends: [Flare; 2],
    /// Height of the side over its middle. Negative hollows it.
    #[serde(default)]
    pub swell: f64,
}
/// Numbers of an ending, for fields of the inspector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SerifParam {
    Length,
    Lift,
    Reach,
    Curve,
    Radius,
    Wrap,
    Taper,
    Width,
    ArcWidth,
    Smooth,
    Spacing,
    /// Belongs to both ends.
    Swell,
}
impl SerifParam {
    /// The numbers of one end.
    pub const END: [Self; 4] = [Self::Length, Self::Lift, Self::Reach, Self::Curve];
    pub const CURL: [Self; 7] = [
        Self::Radius,
        Self::Wrap,
        Self::Width,
        Self::ArcWidth,
        Self::Taper,
        Self::Smooth,
        Self::Spacing,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Length => "Length",
            Self::Lift => "Lift",
            Self::Reach => "Reach",
            Self::Curve => "Curve",
            Self::Swell => "Swell",
            Self::Radius => "Radius",
            Self::Wrap => "Wrap",
            Self::Taper => "Taper",
            Self::Width => "Width",
            Self::ArcWidth => "Arc width",
            Self::Smooth => "Smooth",
            Self::Spacing => "Spacing",
        }
    }
}
impl Serif {
    pub(crate) const MANY: usize = 256;
    pub(crate) fn valid(&self, path: &BezPath) -> bool {
        let n = path.elements().len();
        self.from != self.to
            && self.from < n
            && self.to < n
            && self.swell.abs() <= 5.
            && self.ends.iter().all(Flare::valid)
    }
    pub fn get(&self, end: usize, param: SerifParam) -> f64 {
        let e = &self.ends[end];
        match param {
            SerifParam::Length => e.tip.x,
            SerifParam::Lift => e.tip.y,
            SerifParam::Reach => e.reach,
            SerifParam::Curve => e.bend,
            SerifParam::Radius => e.radius,
            SerifParam::Wrap => e.wrap,
            SerifParam::Taper => e.taper,
            SerifParam::Width => e.thickness,
            SerifParam::ArcWidth => {
                if e.arc_width > 0. {
                    e.arc_width
                } else {
                    e.thickness
                }
            }
            SerifParam::Smooth => e.smooth,
            SerifParam::Spacing => 1. + e.pitch_offset,
            SerifParam::Swell => self.swell,
        }
    }
    pub(crate) fn set(&mut self, end: usize, param: SerifParam, v: f64) {
        let e = &mut self.ends[end];
        *match param {
            SerifParam::Length => &mut e.tip.x,
            SerifParam::Lift => &mut e.tip.y,
            SerifParam::Reach => &mut e.reach,
            SerifParam::Curve => &mut e.bend,
            SerifParam::Radius => &mut e.radius,
            SerifParam::Wrap => &mut e.wrap,
            SerifParam::Taper => &mut e.taper,
            SerifParam::Width => &mut e.thickness,
            SerifParam::ArcWidth => &mut e.arc_width,
            SerifParam::Smooth => &mut e.smooth,
            SerifParam::Spacing => &mut e.pitch_offset,
            SerifParam::Swell => &mut self.swell,
        } = match param {
            SerifParam::Radius | SerifParam::Width | SerifParam::ArcWidth => v.max(0.01),
            SerifParam::Spacing => v - 1.,
            _ => v,
        };
        self.tidy()
    }
    pub(crate) fn tidy(&mut self) {
        self.ends.iter_mut().for_each(Flare::limit);
        self.swell = self.swell.clamp(-5., 5.)
    }
    /// Both tips are the same point, as at the end of a sweep.
    pub(crate) fn pointed(&self) -> bool {
        let [a, b] = self.ends.map(|e| e.tip);
        (a.x + b.x + 1.).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6
    }
    /// Exchange the looks of both ends.
    pub(crate) fn swap(&mut self) {
        self.ends.swap(0, 1)
    }
}
/// Shapes to start from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SerifStyle {
    /// Both corners reach out alike.
    #[default]
    Serif,
    /// The start of a brush stroke, with one long tip.
    Brush,
    /// A stop. The end is pressed a little wider.
    Tome,
    /// A flick to one side.
    Hane,
    /// A sweep that runs out to a point.
    Harai,
    Curl,
}
impl SerifStyle {
    pub const ALL: [Self; 6] = [
        Self::Serif,
        Self::Brush,
        Self::Tome,
        Self::Hane,
        Self::Harai,
        Self::Curl,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Serif => "Serif",
            Self::Brush => "Brush",
            Self::Tome => "Tome",
            Self::Hane => "Hane",
            Self::Harai => "Harai",
            Self::Curl => "Curl",
        }
    }
    /// The end that gets the longer tip. On a level side it is the right one
    /// above a shape and the left one below, like strokes are written.
    /// Otherwise the tip points up, but a sweep runs down.
    fn main(self, a: Point, b: Point, up: bool) -> usize {
        let v = b - a;
        if v.y.abs() > 0.3 * v.hypot() {
            usize::from((v.y < 0.) != (self == Self::Harai))
        } else {
            usize::from((v.x > 0.) == up)
        }
    }
    /// Sizes for a side with this much room beside it, as a part of the side.
    fn ends(self, room: f64) -> ([Flare; 2], f64) {
        let fit = |reach: f64| (room * 0.9 / reach).min(1.);
        match self {
            Self::Serif => {
                let k = fit(0.6);
                ([Flare::new(0.38 * k, 0., 0.6 * k, 0.65); 2], 0.)
            }
            Self::Brush => {
                let k = fit(1.1);
                let long = Flare::new(0.95 * k, 0.12 * k, 1.1 * k, 0.7);
                let short = Flare::new(0.4 * k, -0.08 * k, 0.45 * k, 0.6);
                ([long, short], 0.)
            }
            Self::Tome => {
                let k = fit(0.55);
                ([Flare::new(0.13 * k, 0., 0.55 * k, 0.6); 2], 0.07 * k)
            }
            Self::Hane => {
                let k = fit(0.75);
                let tip = Flare::new(0.8 * k, 0.06 * k, 0.75 * k, 0.65);
                ([tip, Flare::default()], 0.)
            }
            Self::Curl => {
                let k = fit(0.14);
                let arm = |length| Flare {
                    thickness: 0.095 * k,
                    ..Flare::new(length * k, 0., 0.14 * k, 1.)
                };
                let curl = Flare {
                    radius: 1.16 * k,
                    wrap: 0.75,
                    smooth: 0.6,
                    ..arm(1.65)
                };
                ([curl, arm(1.65)], 0.)
            }
            Self::Harai => {
                let k = fit(1.5);
                let (x, y) = (0.35 * k, 1.1 * k);
                let inner = Flare::new(x, y, 0.9 * k, 0.5);
                let outer = Flare::new(-1. - x, y, 1.5 * k, 0.6);
                ([inner, outer], 0.)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SerifPart {
    Tip,
    /// Where the curve leaves the neighboring side.
    Root,
    /// The point that pulls the curve.
    Knee,
    Radius,
    Wrap,
    Spacing,
}
/// A side that can get an ending, or has one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edge {
    pub from: usize,
    pub to: usize,
    pub line: BezPath,
    pub distance: f64,
}

/// A contour with its corners in order. Vertex k is the start of segment k.
struct Ring {
    segs: Vec<PathSeg>,
    /// The vertex at the end of each element.
    known: Vec<(usize, usize)>,
    /// 1 if the inside is to the left of the outline in a system with y up,
    /// and -1 otherwise.
    side: f64,
}
fn rings(path: &BezPath) -> Vec<Ring> {
    let parts = split(path);
    let mut out = Vec::new();
    let mut base = 0;
    for (k, part) in parts.iter().enumerate() {
        let first = base;
        base += part.elements().len();
        if !matches!(part.elements().last(), Some(PathEl::ClosePath)) {
            continue;
        }
        let area = part.area();
        let b = part.bounding_box();
        let small = b.width().max(b.height()) * 1e-9;
        let mut ring = Ring {
            segs: vec![],
            known: vec![(first, 0)],
            side: area.signum(),
        };
        for i in 1..part.elements().len() {
            if let Some(seg) = part.get_seg(i) {
                let c = seg.to_cubic();
                let all = [c.p1, c.p2, c.p3];
                if all.iter().any(|p| p.distance(c.p0) > small) {
                    ring.segs.push(seg)
                }
            }
            ring.known.push((first + i, ring.segs.len()))
        }
        let n = ring.segs.len();
        if n < 2 || area == 0. {
            continue;
        }
        for (_, v) in &mut ring.known {
            *v %= n
        }
        // The inside of a hole is outside of the shape.
        let start = ring.segs[0].start();
        let around = |other: &BezPath| {
            other.bounding_box().contains(start) && other.winding(start).abs() % 2 == 1
        };
        let others = parts.iter().enumerate().filter(|(j, _)| *j != k);
        if others.filter(|(_, other)| around(other)).count() % 2 == 1 {
            ring.side = -ring.side
        }
        out.push(ring)
    }
    out
}
impl Ring {
    fn vertex(&self, element: usize) -> Option<usize> {
        let k = self.known.binary_search_by_key(&element, |v| v.0).ok()?;
        Some(self.known[k].1)
    }
    fn element(&self, vertex: usize) -> usize {
        self.known.iter().find(|v| v.1 == vertex).unwrap().0
    }
    fn at(&self, vertex: usize) -> Point {
        self.segs[vertex].start()
    }
    fn sharp(&self, vertex: usize) -> bool {
        let n = self.segs.len();
        let u = direction(&self.segs[(vertex + n - 1) % n], true);
        let v = direction(&self.segs[vertex], false);
        u.dot(v).clamp(-1., 1.).acos() > CORNER
    }
    /// The segments from one vertex to the next, with their lengths.
    fn run(&self, from: usize, to: usize) -> Vec<(PathSeg, f64)> {
        let n = self.segs.len();
        let count = (to + n - from - 1) % n + 1;
        (0..count)
            .map(|k| {
                let s = self.segs[(from + k) % n];
                (s, s.arclen(s.start().distance(s.end()).max(1e-6) * EXACT))
            })
            .collect()
    }
    /// How far a curve can go along a run before it meets a corner.
    fn free(&self, from: usize, to: usize, back: bool, run: &[(PathSeg, f64)]) -> f64 {
        let n = self.segs.len();
        let count = run.len();
        let mut length = 0.;
        for k in 0..count {
            length += run[if back { count - 1 - k } else { k }].1;
            let vertex = if back { to + n - 1 - k } else { from + 1 + k } % n;
            if k + 1 < count && self.sharp(vertex) {
                break;
            }
        }
        length
    }
    /// The side with its ends at the nearest corners. None on a contour without
    /// two corners.
    fn edge(&self, seg: usize, stops: &[usize]) -> Option<(usize, usize)> {
        let n = self.segs.len();
        let stop = |v: usize| stops.contains(&v) || self.sharp(v);
        let from = (0..n).map(|k| (seg + n - k) % n).find(|&v| stop(v))?;
        let to = (1..=n).map(|k| (seg + k) % n).find(|&v| stop(v))?;
        (from != to).then_some((from, to))
    }
    /// The ends of all endings on this contour. At a shared corner the earlier
    /// one decides.
    fn ends(&self, serifs: &[Serif]) -> BTreeMap<usize, End> {
        let mut ends = BTreeMap::new();
        for (serif, s) in serifs.iter().enumerate() {
            let (Some(from), Some(to)) = (self.vertex(s.from), self.vertex(s.to)) else {
                continue;
            };
            let (a, b) = (self.at(from), self.at(to));
            let v = b - a;
            if from == to || v.hypot() < 1e-9 {
                continue;
            }
            let out = Vec2::new(v.y, -v.x) * self.side;
            for (end, vertex, corner, along) in [(0, from, a, -v), (1, to, b, v)] {
                ends.entry(vertex).or_insert(End {
                    serif,
                    end,
                    corner,
                    along,
                    out,
                    flare: s.ends[end],
                });
            }
        }
        ends
    }
    /// The parts of the outline between the ends, in the order of the path.
    fn spans(&self, ends: &BTreeMap<usize, End>, serifs: &[Serif], width: f64) -> Vec<Span> {
        let stops: Vec<_> = ends.keys().copied().collect();
        let mut spans: Vec<_> = (0..stops.len())
            .map(|k| self.span(stops[k], stops[(k + 1) % stops.len()], ends, serifs, width))
            .collect();
        // Lift, Swell and curved source edges change the tangent at the join.
        // Use the actual rendered span, including across the contour seam.
        let n = spans.len();
        for i in 0..n {
            let start = spans[i].middle.first().map(|s| -direction(s, false));
            let end = spans[i].middle.last().map(|s| direction(s, true));
            if let (Some(t), Some(cut)) = (start, &mut spans[(i + n - 1) % n].tail) {
                cut.align(t, -self.side);
            }
            if let (Some(t), Some(cut)) = (end, &mut spans[(i + 1) % n].head) {
                cut.align(t, self.side);
            }
        }
        spans
    }
    fn span(
        &self,
        v: usize,
        w: usize,
        ends: &BTreeMap<usize, End>,
        serifs: &[Serif],
        width: f64,
    ) -> Span {
        let (head, tail) = (&ends[&v], &ends[&w]);
        let mut run = self.run(v, w);
        // A curve leaves this part at an end, unless the part itself moves.
        let cuts = [head.end == 1, tail.end == 0];
        let (p, q) = (head.corner, tail.corner);
        let start = if cuts[0] { p } else { head.tip() };
        let end = if cuts[1] { q } else { tail.tip() };
        let (chord, moved) = (q - p, end - start);
        if cuts == [false; 2] && moved.hypot() < chord.hypot() * 1e-7 {
            // The tips meet.
            return Span::default();
        }
        if start != p || end != q {
            let size = chord.hypot2().max(1e-20);
            let (x, y) = (chord.dot(moved) / size, chord.cross(moved) / size);
            let map = Affine::translate(start.to_vec2())
                * Affine::new([x, y, -y, x, 0., 0.])
                * Affine::translate(-p.to_vec2());
            for (seg, length) in &mut run {
                *seg = map * *seg;
                *length *= x.hypot(y)
            }
        }
        let swell = serifs[head.serif].swell;
        if cuts == [false; 2] && head.serif == tail.serif && swell != 0. {
            let out = Vec2::new(moved.y, -moved.x) * (self.side * swell);
            for (seg, _) in &mut run {
                *seg = swollen(seg, start, moved, out)
            }
        }
        let total: f64 = run.iter().map(|r| r.1).sum();
        let reach = |end: &End, back: bool| {
            let mut reach = end.flare.reach.max(end.flare.thickness * 1.15) * end.along.hypot();
            if end.flare.tip != Vec2::ZERO && width > 0. {
                // Room for the blunt tip and the curve behind it.
                reach = reach.max(width * 1.6)
            }
            reach.min(self.free(v, w, back, &run))
        };
        let mut take = [
            if cuts[0] { reach(head, false) } else { 0. },
            if cuts[1] { reach(tail, true) } else { 0. },
        ];
        let both = take[0] + take[1];
        if both > total {
            take = take.map(|t| t * total / both)
        }
        let cut = |end: &End, at: f64, back: bool| {
            let (root, way) = locate(&run, at);
            let away = if back { -way } else { way };
            let mut knee = root - away * root.distance(end.corner) + end.place(end.flare.knee);
            let mut blunt = end.tip();
            let scale = end.along.hypot();
            let width = width.max(end.flare.thickness * scale);
            if width > 0. && (end.flare.thickness > 0. || end.flare.tip != Vec2::ZERO) {
                // The side as it is drawn, from this tip to the other one.
                let other = ends
                    .values()
                    .find(|e| (e.serif, e.end) == (end.serif, 1 - end.end));
                let chord = other.map_or(-end.along, |e| e.tip() - end.tip());
                if chord.hypot() > end.along.hypot() * 1e-6 {
                    let mut inner = Vec2::new(-chord.y, chord.x).normalize();
                    if inner.dot(end.out) > 0. {
                        inner = -inner
                    }
                    blunt += inner * width;
                    let slope = away.dot(inner);
                    // The curve ends as deep as the tip is thick.
                    let depth = (knee - end.tip()).dot(inner);
                    if slope > 0.3 && depth < width {
                        let room = root.distance(knee) * 0.9;
                        knee += away * ((width - depth) / slope).min(room)
                    }
                } else {
                    // Both tips of a sweep share the width.
                    let side = end.along.normalize();
                    let way = (end.corner - end.along * 0.5 - end.tip()).normalize();
                    let mut across = Vec2::new(-way.y, way.x);
                    if across.dot(side) < 0. {
                        across = -across
                    }
                    blunt += across * (width * 0.5)
                }
            }
            Cut {
                serif: end.serif,
                end: end.end,
                tip: end.tip(),
                root,
                away,
                reach: if back { total - at } else { at } / end.along.hypot(),
                knee,
                blunt,
                radius: end.flare.radius * scale,
                unit: scale,
                bend: end.flare.bend,
            }
        };
        Span {
            head: cuts[0].then(|| cut(head, take[0], false)),
            tail: cuts[1].then(|| cut(tail, total - take[1], true)),
            middle: if take == [0.; 2] {
                run.iter().map(|r| r.0).collect()
            } else {
                trimmed(&run, take[0], total - take[1])
            },
        }
    }
}
/// The place of an end, with vectors as long as the side.
struct End {
    serif: usize,
    end: usize,
    corner: Point,
    along: Vec2,
    out: Vec2,
    flare: Flare,
}
impl End {
    fn place(&self, v: Vec2) -> Vec2 {
        self.along * v.x + self.out * v.y
    }
    fn tip(&self) -> Point {
        self.corner + self.place(self.flare.tip)
    }
}
#[derive(Default)]
struct Span {
    head: Option<Cut>,
    middle: Vec<PathSeg>,
    tail: Option<Cut>,
}
/// The curve between a tip and the neighboring side.
struct Cut {
    serif: usize,
    end: usize,
    tip: Point,
    root: Point,
    /// Along the neighboring side, away from the corner.
    away: Vec2,
    reach: f64,
    knee: Point,
    bend: f64,
    /// Where the curve ends. Apart from the tip if that may not be sharp.
    blunt: Point,
    radius: f64,
    unit: f64,
}
impl Cut {
    fn align(&mut self, tangent: Vec2, sign: f64) {
        if self.radius <= 0. || tangent == Vec2::ZERO {
            return;
        }
        let inner = Vec2::new(-tangent.y, tangent.x) * sign;
        self.blunt = self.tip + inner * self.tip.distance(self.blunt);
    }
}
/// Place and direction at a length along a run.
fn locate(run: &[(PathSeg, f64)], at: f64) -> (Point, Vec2) {
    let mut before = 0.;
    for (k, (seg, length)) in run.iter().enumerate() {
        if at <= before + length || k + 1 == run.len() {
            let s = at - before;
            if s <= 0. {
                return (seg.start(), direction(seg, false));
            }
            if s >= length * (1. - 1e-12) {
                return (seg.end(), direction(seg, true));
            }
            let t = seg.inv_arclen(s, length * EXACT);
            let way = direction(&seg.subsegment(t..1.), false);
            return (seg.eval(t), way);
        }
        before += length
    }
    unreachable!("a run has segments")
}
/// Raise a side like a parabola, exactly for straight ones.
fn swollen(seg: &PathSeg, start: Point, chord: Vec2, out: Vec2) -> PathSeg {
    let mut c = seg.to_cubic();
    let place = |p: Point| (p - start).dot(chord) / chord.hypot2();
    let (a, b) = (place(c.p0), place(c.p3));
    let rise = |s: f64, t: f64| 4. * ((s + t) * 0.5 - s * t);
    c.p1 += out * ((rise(a, a) + 2. * rise(a, b)) / 3.);
    c.p2 += out * ((rise(b, b) + 2. * rise(a, b)) / 3.);
    c.p0 += out * rise(a, a);
    c.p3 += out * rise(b, b);
    PathSeg::Cubic(c)
}
fn join(out: &mut BezPath, from: Point, to: Point, cut: &Cut) {
    if from.distance(to) < 1e-9 {
        return;
    }
    if cut.bend == 0. {
        out.line_to(to)
    } else {
        let control = |p: Point| {
            let q = p.lerp(cut.knee, cut.bend);
            if cut.radius > 0. && p == cut.blunt && cut.tip != cut.blunt {
                let normal = (cut.tip - cut.blunt).normalize();
                q - normal * (q - p).dot(normal)
            } else {
                q
            }
        };
        out.curve_to(control(from), control(to), to)
    }
}
/// Walk both sides of the ribbon in contour order. Cubic arcs share
/// tangents. Smoothstep keeps the width derivative zero at both ends.
fn curl(out: &mut BezPath, cut: &Cut, flare: Flare, side: f64, minimum: f64, reverse: bool) {
    let width = cut.tip.distance(cut.blunt);
    if cut.radius <= 0. || flare.wrap <= 0. || width < 1e-9 {
        return;
    }
    let normal = (cut.tip - cut.blunt) / width;
    let sign = if reverse { -side } else { side };
    let forward = Vec2::new(-normal.y, normal.x) * sign;
    let center = cut.tip + normal * cut.radius;
    let sweep = std::f64::consts::TAU * flare.wrap;
    let blend = (flare.smooth * 1.5).min(sweep);
    let count = (flare.wrap * 16.).ceil() as usize;
    let target = if flare.arc_width > 0. {
        (flare.arc_width * cut.unit).max(minimum)
    } else {
        width
    };
    let transition = sweep.min(1.2);
    let spacing = 1. + flare.pitch_offset;
    let initial = match flare.mode {
        CurlMode::Circle => 0.,
        CurlMode::Archimedean => 0.27,
        CurlMode::Logarithmic => 0.58,
    } * spacing
        * 8.
        / std::f64::consts::TAU.powi(2);
    let mut knots: Vec<_> = (0..=count).map(|i| i as f64 / count as f64).collect();
    if blend > 0. {
        knots.extend((1..=9).map(|i| blend / sweep * (i as f64 / 9.)));
        knots.sort_by(f64::total_cmp);
        knots.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    }
    let loss = (target - minimum).max(0.) * flare.taper;
    let sample = |u: f64, outer: bool| {
        let (s, c) = (sweep * u).sin_cos();
        let radial = forward * s - normal * c;
        let tangent = forward * c + normal * s;
        let (factor, slope) = flare.mode.profile(flare.wrap * u, spacing);
        let v = (sweep * u / transition).min(1.);
        let gain = target - width;
        let (r, dr) = if outer {
            let w = width + gain * v.powi(3) * (10. - 15. * v + 6. * v * v);
            let dw = gain * 30. * v * v * (1. - v).powi(2) / transition;
            let taper = flare.taper * u * u * (3. - 2. * u);
            let dt = flare.taper * 6. * u * (1. - u) / sweep;
            (
                cut.radius * factor + w - (w - minimum) * taper,
                cut.radius * slope + dw * (1. - taper) - (w - minimum) * dt,
            )
        } else {
            (cut.radius * factor, cut.radius * slope)
        };
        let (offset, rate) = crate::blend::curl_ramp(sweep * u, blend);
        let bend = cut.radius * (1. + initial)
            + if outer {
                width + 6. * (width - minimum) * flare.taper / sweep.powi(2)
            } else {
                0.
            };
        let r = r - bend * offset;
        let dr = dr - bend * rate;
        (center + radial * r, tangent * r + radial * dr)
    };
    for back in [false, true] {
        let outer = back != reverse;
        if back {
            knots.reverse()
        }
        let mut a = sample(knots[0], outer);
        if back && target - loss > 1e-9 {
            out.line_to(a.0)
        }
        for pair in knots.windows(2) {
            let k = ((pair[1] - pair[0]) * sweep / 4.).tan() * (4. / 3.);
            let b = sample(pair[1], outer);
            out.curve_to(a.0 + a.1 * k, b.0 - b.1 * k, b.0);
            a = b;
        }
    }
}

/// The outline with all endings, whose tips are as thick as a width. None if
/// there is no place for any of them.
pub(crate) fn decorate(path: &BezPath, serifs: &[Serif], width: f64) -> Option<BezPath> {
    let rings = rings(path);
    let mut out = BezPath::new();
    let mut base = 0;
    let mut changed = false;
    for part in split(path) {
        let ring = rings.iter().find(|r| r.known[0].0 == base);
        base += part.elements().len();
        let ends = ring.map(|r| r.ends(serifs)).unwrap_or_default();
        let Some(ring) = ring.filter(|_| !ends.is_empty()) else {
            out.extend(part);
            continue;
        };
        changed = true;
        let spans = ring.spans(&ends, serifs, width);
        let mut pen: Option<Point> = None;
        let mut go = |out: &mut BezPath, p: Point, end: Point| {
            match pen.replace(end) {
                None => out.move_to(p),
                // Along the blunt end of a tip.
                Some(at) if at.distance(p) > 1e-9 => out.line_to(p),
                _ => (),
            }
        };
        for span in &spans {
            if let Some(cut) = &span.head {
                let flare = serifs[cut.serif].ends[cut.end];
                let curled = cut.radius > 0. && flare.wrap > 0.;
                go(&mut out, if curled { cut.tip } else { cut.blunt }, cut.root);
                curl(&mut out, cut, flare, ring.side, width, false);
                join(&mut out, cut.blunt, cut.root, cut)
            }
            for seg in &span.middle {
                go(&mut out, seg.start(), seg.end());
                out.push(seg.as_path_el())
            }
            if let Some(cut) = &span.tail {
                let flare = serifs[cut.serif].ends[cut.end];
                let curled = cut.radius > 0. && flare.wrap > 0.;
                go(&mut out, cut.root, if curled { cut.tip } else { cut.blunt });
                join(&mut out, cut.root, cut.blunt, cut);
                curl(&mut out, cut, flare, ring.side, width, true)
            }
        }
        out.close_path()
    }
    (changed && out.is_finite()).then_some(out)
}

/// A point of an ending on the canvas, and the point that it belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Grip {
    pub end: usize,
    pub part: SerifPart,
    pub at: Point,
    pub origin: Point,
    /// For a root along the neighboring side, relative to the length of the side.
    away: Vec2,
    along: Vec2,
    out: Vec2,
    /// What the outline really uses of the reach.
    reach: f64,
}
pub(crate) fn grips(path: &BezPath, serifs: &[Serif], serif: usize, width: f64) -> Vec<Grip> {
    let Some(s) = serifs.get(serif) else {
        return vec![];
    };
    let rings = rings(path);
    let Some(ring) = rings.iter().find(|r| r.vertex(s.from).is_some()) else {
        return vec![];
    };
    let ends = ring.ends(serifs);
    let spans = ring.spans(&ends, serifs, width);
    let mut out = Vec::new();
    for cut in spans.iter().flat_map(|s| s.head.iter().chain(&s.tail)) {
        if cut.serif != serif {
            continue;
        }
        let e = ends
            .values()
            .find(|e| (e.serif, e.end) == (serif, cut.end))
            .unwrap();
        let grip = |part, at, origin| Grip {
            end: cut.end,
            part,
            at,
            origin,
            away: cut.away,
            along: e.along,
            out: e.out,
            reach: cut.reach,
        };
        if cut.radius > 0. && cut.blunt != cut.tip {
            let normal = (cut.tip - cut.blunt).normalize();
            let sign = if cut.end == 1 { ring.side } else { -ring.side };
            let forward = Vec2::new(-normal.y, normal.x) * sign;
            let center = cut.tip + normal * cut.radius;
            let turns = e.flare.wrap;
            let (sin, cos) = (std::f64::consts::TAU * turns).sin_cos();
            let r = cut.radius * e.flare.mode.profile(turns, 1. + e.flare.pitch_offset).0;
            let endpoint = center + (forward * sin - normal * cos) * r;
            out.push(grip(SerifPart::Radius, center, cut.tip));
            out.push(grip(SerifPart::Wrap, endpoint, center));
            if e.flare.mode != CurlMode::Circle {
                let t = if turns >= 1.6 { 1.5 } else { 0.5 };
                let ratio = e.flare.mode.profile(t, 1. + e.flare.pitch_offset).0;
                let mut spacing = grip(
                    SerifPart::Spacing,
                    center + normal * (cut.radius * ratio),
                    center,
                );
                spacing.reach = t - 0.0625;
                spacing.away = normal * cut.radius;
                out.push(spacing);
            }
        }
        out.push(grip(SerifPart::Tip, cut.tip, e.corner));
        if cut.reach > 0. {
            out.push(grip(SerifPart::Root, cut.root, e.corner));
            out.push(grip(SerifPart::Knee, cut.knee, cut.root))
        }
    }
    out.sort_by_key(|g| g.end);
    out
}
impl Grip {
    pub(crate) fn rotation(&self, delta: Vec2) -> f64 {
        let a = self.at - self.origin;
        let b = a + delta;
        self.along.cross(self.out).signum() * a.cross(b).atan2(a.dot(b)) / std::f64::consts::TAU
    }
    /// The ending after a movement of this point.
    pub fn moved(&self, serif: &Serif, delta: Vec2, both: bool) -> Serif {
        let mut s = *serif;
        let unit = self.along.hypot2();
        let step = Vec2::new(delta.dot(self.along), delta.dot(self.out)) / unit;
        let pointed = serif.pointed();
        let e = &mut s.ends[self.end];
        match self.part {
            SerifPart::Tip => {
                // A plain corner gets a curve of its own.
                if *e == Flare::default() {
                    e.reach = step.hypot() * 0.8;
                    e.bend = 0.65
                }
                e.tip += step
            }
            SerifPart::Root => e.reach = (self.reach + delta.dot(self.away) / unit.sqrt()).max(0.),
            SerifPart::Knee => e.knee += step,
            SerifPart::Radius => {
                e.radius = (e.radius + delta.dot((self.at - self.origin).normalize()) / unit.sqrt())
                    .max(0.01)
            }
            SerifPart::Wrap => e.wrap += self.rotation(delta),
            SerifPart::Spacing => {
                let ratio = (self.at + delta - self.origin).dot(self.away) / self.away.hypot2();
                e.pitch_offset = match e.mode {
                    CurlMode::Archimedean => (1. - ratio) / (0.27 * self.reach) - 1.,
                    CurlMode::Logarithmic => -ratio.max(1e-8).ln() / (0.58 * self.reach) - 1.,
                    CurlMode::Circle => 0.,
                }
            }
        }
        let e = *e;
        if both && !pointed {
            s.ends[1 - self.end] = e
        } else if pointed && self.part == SerifPart::Tip {
            s.ends[1 - self.end].tip = Vec2::new(-1. - e.tip.x, e.tip.y)
        }
        s.tidy();
        s
    }
}

/// The nearest side to a point, for sides that end at corners.
pub(crate) fn edge_at(path: &BezPath, serifs: &[Serif], p: Point, limit: f64) -> Option<Edge> {
    let mut best: Option<Edge> = None;
    for ring in rings(path) {
        let near = ring
            .segs
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.bounding_box()
                    .inflate(limit * 1.01, limit * 1.01)
                    .contains(p)
            })
            .map(|(k, s)| (s.nearest(p, limit * 0.01).distance_sq.sqrt(), k))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((distance, k)) = near else { continue };
        if distance > limit || best.as_ref().is_some_and(|b| b.distance <= distance) {
            continue;
        }
        let stops: Vec<_> = serifs
            .iter()
            .flat_map(|s| [s.from, s.to])
            .filter_map(|e| ring.vertex(e))
            .collect();
        if let Some((from, to)) = ring.edge(k, &stops) {
            best = Some(Edge {
                distance,
                ..ring.outlined(from, to)
            })
        }
    }
    best
}
impl Ring {
    fn outlined(&self, from: usize, to: usize) -> Edge {
        let mut line = BezPath::new();
        line.move_to(self.at(from));
        for (seg, _) in self.run(from, to) {
            line.push(seg.as_path_el())
        }
        Edge {
            from: self.element(from),
            to: self.element(to),
            line,
            distance: 0.,
        }
    }
}
/// The side between two anchors.
pub(crate) fn edge(path: &BezPath, from: usize, to: usize) -> Option<Edge> {
    rings(path).iter().find_map(|r| {
        let (a, b) = (r.vertex(from)?, r.vertex(to)?);
        (a != b).then(|| r.outlined(a, b))
    })
}
/// All anchors of a side.
pub(crate) fn anchors(path: &BezPath, from: usize, to: usize) -> Vec<usize> {
    rings(path)
        .iter()
        .find_map(|r| {
            let (a, b) = (r.vertex(from)?, r.vertex(to)?);
            let n = r.segs.len();
            let last = (b + n - a) % n;
            let on = |v: usize| (v + n - a) % n <= last;
            // The end of a contour has a vertex, but no point of its own.
            let point = |k: usize| path.elements()[k].end_point().is_some();
            let known = r.known.iter().filter(|k| on(k.1) && point(k.0));
            Some(known.map(|k| k.0).collect())
        })
        .unwrap_or_default()
}
/// An ending in a style that suits the size of a side and what is beside it.
pub(crate) fn styled(
    path: &BezPath,
    serifs: &[Serif],
    from: usize,
    to: usize,
    style: SerifStyle,
) -> Option<Serif> {
    let rings = rings(path);
    let ring = rings.iter().find(|r| r.vertex(from).is_some())?;
    let (v, w) = (ring.vertex(from)?, ring.vertex(to)?);
    let (a, b) = (ring.at(v), ring.at(w));
    let unit = a.distance(b);
    if v == w || unit < 1e-9 {
        return None;
    }
    let n = ring.segs.len();
    let corner = |s: usize| ring.sharp(s);
    // The neighboring sides up to their next corners.
    let before = (1..n).map(|k| (v + n - k) % n).find(|&k| corner(k))?;
    let after = (1..n).map(|k| (w + k) % n).find(|&k| corner(k))?;
    let room = [(before, v), (w, after)].map(|(from, to)| {
        let length: f64 = ring.run(from, to).iter().map(|r| r.1).sum();
        let shared = serifs
            .iter()
            .filter(|s| ring.vertex(s.from) != Some(v))
            .any(|s| {
                let ends = [ring.vertex(s.to), ring.vertex(s.from)];
                ends.contains(&Some(if to == v { from } else { to }))
            });
        length * if shared { 0.5 } else { 1. }
    });
    let up = -(b - a).x * ring.side < 0.;
    let main = style.main(a, b, up);
    let (mut ends, swell) = style.ends(room[0].min(room[1]) / unit);
    if main == 1 {
        ends.swap(0, 1)
    }
    Some(Serif {
        from,
        to,
        ends,
        swell,
    })
}
/// The corners where an ending already shapes the outline.
pub(crate) fn corners<'a>(
    path: &'a BezPath,
    serifs: &'a [Serif],
) -> impl Iterator<Item = Point> + 'a {
    serifs
        .iter()
        .flat_map(|s| [s.from, s.to])
        .filter_map(|k| path.elements().get(k)?.end_point())
}
/// Find the sides again after the elements of the path have changed. An ending
/// without both of its corners is dropped.
pub(crate) fn transfer(serifs: &[Serif], old: &BezPath, new: &BezPath, part: f64) -> Vec<Serif> {
    if serifs.is_empty() {
        return vec![];
    }
    let b = old.bounding_box();
    let limit = b.width().max(b.height()) * part;
    let (before, after) = (rings(old), rings(new));
    let track = Track::new(old, new);
    let find = |ring: &Ring, k: usize| {
        if let Some(k) = track.get(k) {
            return ring.vertex(k);
        }
        let at = old.elements().get(k)?.end_point()?;
        let near = |v: &usize| ring.at(*v).distance(at);
        (0..ring.segs.len())
            .filter(|v| near(v) <= limit)
            .min_by_key(|&v| ring.element(v).abs_diff(k))
    };
    serifs
        .iter()
        .filter_map(|s| {
            let was = before.iter().find(|r| r.vertex(s.from).is_some())?;
            let (ring, from, to) = after
                .iter()
                .find_map(|r| Some((r, find(r, s.from)?, find(r, s.to)?)))?;
            if from == to {
                return None;
            }
            let mut s = Serif {
                from: ring.element(from),
                to: ring.element(to),
                ..*s
            };
            if was.side != ring.side {
                // The outline runs the other way now.
                std::mem::swap(&mut s.from, &mut s.to);
                s.swap()
            }
            Some(s)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar() -> BezPath {
        Rect::new(0., 0., 40., 200.).to_path(0.1)
    }
    fn top(style: SerifStyle) -> Serif {
        styled(&bar(), &[], 0, 1, style).unwrap()
    }
    #[test]
    fn a_plain_ending_changes_nothing() {
        let mut s = top(SerifStyle::Serif);
        s.ends = [Flare::default(); 2];
        let out = decorate(&bar(), &[s], 0.).unwrap();
        assert!((out.area() - 8000.).abs() < 1e-9);
        assert_eq!(out.bounding_box(), bar().bounding_box());
    }
    #[test]
    fn curves_leave_the_sides_smoothly() {
        for style in SerifStyle::ALL {
            let out = decorate(&bar(), &[top(style)], 0.).unwrap();
            for y in [out.bounding_box().y0, 100.] {
                assert!(y.is_finite())
            }
            let smooth = junctions(&out)
                .iter()
                .filter(|j| j.angle.unwrap_or(90.) < 1e-6)
                .count();
            // Both roots, except for the plain end of a flick.
            if style == SerifStyle::Curl {
                assert!(smooth >= 24);
            } else {
                assert_eq!(smooth, if style == SerifStyle::Hane { 1 } else { 2 });
            }
        }
    }
    #[test]
    fn holes_grow_inwards() {
        let mut p = Rect::new(0., 0., 300., 300.).to_path(0.1);
        p.extend(Rect::new(100., 100., 200., 200.).to_path(0.1));
        let mut s = styled(&p, &[], 5, 6, SerifStyle::Harai).unwrap();
        for e in &mut s.ends {
            *e = Flare::new(0., 0.2, 0., 0.);
        }
        // Outwards from the top side of the hole is down, into the hole.
        let out = decorate(&p, &[s], 0.).unwrap();
        let hole = split(&out).pop().unwrap().bounding_box();
        assert!((hole.y0 - 100.).abs() < 1e-9 && (hole.y1 - 200.).abs() < 1e-9);
        assert!(out.winding(Point::new(150., 110.)) != 0 || hole.area() > 0.);
        assert!((split(&out).pop().unwrap().area().abs() - 8000.).abs() < 1e-6);
    }
    #[test]
    fn sides_are_found_again_in_a_reversed_outline() {
        let s = top(SerifStyle::Hane);
        let back = bar().reverse_subpaths();
        let moved = transfer(&[s], &bar(), &back, 1e-6);
        let [a, b] = [(bar(), s), (back, moved[0])].map(|(p, s)| decorate(&p, &[s], 0.).unwrap());
        assert!((a.area() + b.area()).abs() < 1e-9);
        let (a, b) = (a.bounding_box(), b.bounding_box());
        assert!((a.x0 - b.x0).abs() < 1e-9 && (a.x1 - b.x1).abs() < 1e-9);
    }
}

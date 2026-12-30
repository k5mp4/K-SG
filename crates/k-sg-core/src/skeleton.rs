//! Letters that keep the outline of their font and follow editable centerlines.
//!
//! The outline is never drawn anew. Its curves are bound to the centerlines at
//! rest, and only what changed since then, a moved line or another width, bends
//! them. Without a change the outline is the one of the font.
use super::*;
use crate::track::same_order;
use kurbo::{ParamCurve, ParamCurveArclen, ParamCurveDeriv, ParamCurveNearest, PathSeg, Shape};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, OnceLock};

mod trace;

/// Distance of the samples along the centerlines, in em like everything here.
const STEP: f64 = 0.015;
/// Keeps the pull of single samples from showing in thin strokes.
const SOFT: f64 = 0.01;
/// How far curves may stay away from the exact result.
const TOLERANCE: f64 = 3e-4;
/// Smaller changes are rounding errors.
const SAME: f64 = 1e-8;
const WIDTHS: std::ops::RangeInclusive<f64> = 0.002..=2.;

/// The numbers of the panel. The widths are in the units of the document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkeletonStyle {
    pub vertical: f64,
    pub horizontal: f64,
    /// Endings compared with the font, where 0 leaves them alone.
    pub harai: f64,
    pub hane: f64,
    pub uroko: f64,
}
/// What the letters looked like before any change, in the units of their layout.
#[derive(Debug, Serialize, Deserialize)]
struct Rest {
    /// Has the same elements as the path of the item.
    lines: BezPath,
    /// The letter that each contour of the lines belongs to.
    owners: Vec<usize>,
    outlines: Vec<BezPath>,
    /// Usual width of the vertical and the horizontal strokes.
    widths: [f64; 2],
    #[serde(skip)]
    bound: OnceLock<Vec<Letter>>,
    /// What each letter looked like last, because a drag changes few of them.
    #[serde(skip)]
    last: Mutex<Vec<Option<Shown>>>,
}
/// An outline with everything that it was made of.
#[derive(Debug)]
struct Shown {
    numbers: [f64; 5],
    lines: Vec<PathSeg>,
    outline: BezPath,
}
impl PartialEq for Rest {
    fn eq(&self, other: &Self) -> bool {
        self.lines == other.lines
            && self.owners == other.owners
            && self.outlines == other.outlines
            && self.widths == other.widths
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Skeleton {
    rest: Arc<Rest>,
    /// From the layout to the unit box of the item.
    pub(crate) frame: Affine,
    widths: [f64; 2],
    #[serde(default)]
    harai: f64,
    #[serde(default)]
    hane: f64,
    #[serde(default)]
    uroko: f64,
}

/// A short piece of a centerline at rest.
#[derive(Clone, Debug)]
struct Sample {
    segment: usize,
    t: f64,
    contour: usize,
    /// Way from the start of the contour.
    along: f64,
    length: f64,
    at: Point,
    way: Vec2,
    /// Half of the width of the stroke here.
    half: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ending {
    /// The right end of a horizontal stroke.
    Right,
    /// The lower end of a vertical stroke.
    Down,
    /// The tip of a sweep.
    Sweep,
    /// The tip of a hook.
    Hook,
    Plain,
}
#[derive(Clone, Debug)]
struct End {
    ending: Ending,
    contour: usize,
    start: bool,
    /// The whole length of the stroke.
    stroke: f64,
    /// Where the centerline ends.
    line: Point,
    /// Where the ink ends, and the direction out of the stroke.
    tip: Point,
    out: Vec2,
    half: f64,
    /// Whether the font has the ornament already.
    ornate: bool,
}
#[derive(Clone, Debug)]
struct Letter {
    samples: Vec<Sample>,
    ends: Vec<End>,
}

/// One segment for each element except for the starts. A closing line without a
/// length counts too, so that lines with the same elements stay in step.
fn segments(path: &BezPath) -> Vec<(usize, usize, PathSeg)> {
    let (mut start, mut last) = (Point::ZERO, Point::ZERO);
    let mut contour = 0;
    let mut out = Vec::new();
    for (k, &el) in path.elements().iter().enumerate() {
        let seg = match el {
            PathEl::MoveTo(p) => {
                contour += usize::from(k > 0);
                (start, last) = (p, p);
                continue;
            }
            PathEl::LineTo(p) => PathSeg::Line(kurbo::Line::new(last, p)),
            PathEl::QuadTo(a, p) => PathSeg::Quad(kurbo::QuadBez::new(last, a, p)),
            PathEl::CurveTo(a, b, p) => PathSeg::Cubic(kurbo::CubicBez::new(last, a, b, p)),
            PathEl::ClosePath => PathSeg::Line(kurbo::Line::new(last, start)),
        };
        last = seg.end();
        out.push((k, contour, seg))
    }
    out
}
/// Whether lines are the same except for rounding errors.
fn alike(a: &[PathSeg], b: &[PathSeg]) -> bool {
    let near = |a: Point, b: Point| (a - b).hypot2() < SAME * SAME;
    let same = |(a, b): (&PathSeg, &PathSeg)| {
        let (a, b) = (a.to_cubic(), b.to_cubic());
        near(a.p0, b.p0) && near(a.p1, b.p1) && near(a.p2, b.p2) && near(a.p3, b.p3)
    };
    a.len() == b.len() && a.iter().zip(b).all(same)
}
/// The direction inside of a segment, even where its handles have no length.
fn way(seg: &PathSeg, t: f64) -> Option<Vec2> {
    let v = seg.to_cubic().deriv().eval(t).to_vec2();
    let v = if v.hypot() > 1e-9 {
        v
    } else {
        seg.end() - seg.start()
    };
    (v.hypot() > 1e-9).then(|| v.normalize())
}
fn ease(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
impl Rest {
    fn bound(&self) -> &[Letter] {
        self.bound.get_or_init(|| {
            let all = segments(&self.lines);
            let letters = 0..self.outlines.len();
            letters.map(|k| self.bind(k, &all)).collect()
        })
    }
    fn bind(&self, letter: usize, all: &[(usize, usize, PathSeg)]) -> Letter {
        let mut border: Vec<PathSeg> = Vec::new();
        let mut flat = BezPath::new();
        kurbo::flatten(self.outlines[letter].iter(), 1e-3, |el| flat.push(el));
        border.extend(flat.segments());
        let mut samples: Vec<Sample> = Vec::new();
        // First and last point, and the length, of each stroke.
        let mut strokes: Vec<(usize, Point, Point, f64)> = Vec::new();
        for (segment, &(_, contour, seg)) in all.iter().enumerate() {
            if self.owners.get(contour) != Some(&letter) {
                continue;
            }
            if strokes.last().is_none_or(|s| s.0 != contour) {
                strokes.push((contour, seg.start(), seg.start(), 0.))
            }
            let stroke = strokes.last_mut().unwrap();
            stroke.2 = seg.end();
            let length = seg.arclen(1e-4);
            if length < 1e-9 {
                continue;
            }
            let count = (length / STEP).ceil().clamp(1., 200.) as usize;
            for n in 0..count {
                let part = (n as f64 + 0.5) / count as f64;
                let at = seg.eval(part);
                let near = border.iter().map(|s| s.nearest(at, 1e-4).distance_sq);
                samples.push(Sample {
                    segment,
                    t: part,
                    contour,
                    along: stroke.3 + length * part,
                    length: (length / count as f64).max(1e-3),
                    at,
                    way: way(&seg, part).unwrap_or(Vec2::new(1., 0.)),
                    half: near.fold(1., f64::min).sqrt().max(0.004),
                })
            }
            stroke.3 += length
        }
        let ends = self.ends(letter, &samples, &strokes);
        Letter { samples, ends }
    }
    /// The free ends of the strokes.
    fn ends(
        &self,
        letter: usize,
        samples: &[Sample],
        strokes: &[(usize, Point, Point, f64)],
    ) -> Vec<End> {
        // Which stroke the parts of the outline belong to.
        let ink = self.outlines[letter].segments();
        let ink: Vec<_> = ink
            .flat_map(|s| [0., 0.25, 0.5, 0.75].map(|t| s.eval(t)))
            .filter_map(|p| Some((p, samples[nearest(samples, p)?].contour)))
            .collect();
        let mut out = Vec::new();
        for (k, &(contour, first, last, stroke)) in strokes.iter().enumerate() {
            if first.distance(last) < 1e-6 {
                continue;
            }
            for (start, tip) in [(true, first), (false, last)] {
                let touches = |s: &(usize, Point, Point, f64)| {
                    s.1.distance(tip) < 1e-3 || s.2.distance(tip) < 1e-3
                };
                if strokes
                    .iter()
                    .enumerate()
                    .any(|(j, s)| j != k && touches(s))
                {
                    continue;
                }
                let own: Vec<_> = samples.iter().filter(|s| s.contour == contour).collect();
                let before = |s: &Sample| if start { s.along } else { stroke - s.along };
                // Look back far enough to pass over the bends of the thinning.
                let back = |way: f64| {
                    let way = way.min(stroke * 0.45);
                    own.iter()
                        .min_by(|a, b| {
                            let far = |s: &Sample| (before(s) - way).abs();
                            far(a).total_cmp(&far(b))
                        })
                        .copied()
                };
                let Some(near) = back(0.1) else { continue };
                let out_way = (tip - near.at).normalize();
                if !out_way.is_finite() {
                    continue;
                }
                let (x, y) = (out_way.x, out_way.y);
                let earlier = |from: f64, to: f64| {
                    let part = own.iter().filter(move |s| (from..to).contains(&before(s)));
                    part.map(|s| if start { -s.way } else { s.way })
                };
                let falls = earlier(0.12, 0.4).any(|w| w.y > 0.8);
                let bends = earlier(0.1, 0.22).any(|w| w.dot(out_way) < 0.95);
                let ending = if x > 0.96 && !bends && stroke > 0.1 {
                    Ending::Right
                } else if y > 0.9 && stroke > 0.2 {
                    Ending::Down
                } else if x < -0.3 && y < 0.1 && falls {
                    Ending::Hook
                } else if x.abs() > 0.22 && (y > 0.25 || (bends && y > -0.2)) {
                    Ending::Sweep
                } else {
                    Ending::Plain
                };
                let up = across(out_way);
                let seen = ink.iter().filter(|i| i.1 == contour).map(|i| {
                    let v = i.0 - tip;
                    (v.dot(out_way), v.dot(up))
                });
                let close = seen.filter(|v| v.0.abs() < 0.15 && v.1.abs() < 0.2);
                let beyond = close.clone().fold(0., |a: f64, v| a.max(v.0));
                let highest = close.fold(0., |a: f64, v| a.max(v.1));
                out.push(End {
                    ending,
                    contour,
                    start,
                    stroke,
                    line: tip,
                    tip: tip + out_way * beyond,
                    out: out_way,
                    half: near.half,
                    ornate: ending == Ending::Right && highest > self.widths[1] * 0.5 * 1.5 + 0.01,
                })
            }
        }
        out
    }
}
impl Letter {
    /// How far the border moves for wider or thinner strokes. Vertical and
    /// horizontal ones do not get longer or shorter.
    fn swell(&self, p: Point, normal: Vec2, grow: [f64; 2]) -> Vec2 {
        let mut by = swell(normal, grow);
        // Slanted tips and those with an ornament grow like the rest.
        let square = |e: &&End| !e.ornate && e.out.x.abs().max(e.out.y.abs()) > 0.96;
        for end in self.ends.iter().filter(square) {
            let v = p - end.line;
            let aside = v.cross(end.out).abs() / end.half;
            // Only around the tip, not in the strokes that lie farther ahead.
            let ahead = v.dot(end.out) / end.half;
            let tip = (end.tip - end.line).dot(end.out) / end.half;
            let g = ease(ahead + 0.6) * ease(tip + 1.5 - ahead) * ease(2.6 - aside);
            by -= end.out * (by.dot(end.out) * g)
        }
        by
    }
}
/// Leave out contours that turned inside out, such as a counter that closed.
fn upright(before: &BezPath, after: BezPath) -> BezPath {
    let (old, new) = (deform::split(before), deform::split(&after));
    let same = |(a, b): (&BezPath, &BezPath)| a.area() * b.area() > 0.;
    if old.len() != new.len() || old.iter().zip(&new).all(same) {
        return after;
    }
    let left = old.iter().zip(&new).filter(|&(a, b)| same((a, b)));
    left.flat_map(|(_, b)| b.iter()).collect()
}
/// The upper side of a stroke.
fn across(way: Vec2) -> Vec2 {
    let n = Vec2::new(way.y, -way.x);
    if n.y > 0. { -n } else { n }
}
fn nearest(samples: &[Sample], p: Point) -> Option<usize> {
    let far = |s: &Sample| s.at.distance_squared(p) / (s.half * s.half + SOFT * SOFT);
    let all = samples.iter().enumerate();
    all.min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
        .map(|s| s.0)
}

/// How a sample changed since the rest.
struct Pull {
    at: Point,
    way: Vec2,
    half: f64,
    weight: f64,
    size: f64,
    to: Point,
    /// Cosine and sine of the turn.
    turn: Vec2,
    /// Changes the width in proportion.
    taper: f64,
    /// Stretches what rises above the stroke.
    lift: f64,
    up: Vec2,
}
/// The change of the plane around the strokes of one letter.
struct Field {
    pulls: Vec<Pull>,
    /// Half of the width of horizontal strokes.
    flat: f64,
}
impl Field {
    fn at(&self, p: Point) -> Point {
        let mut sum = 0.;
        let (mut to, mut turned, mut turn, mut push) =
            (Vec2::ZERO, Vec2::ZERO, Vec2::ZERO, Vec2::ZERO);
        for s in &self.pulls {
            let v = p - s.at;
            let w = weight(v, s.size, s.weight);
            sum += w;
            to += s.to.to_vec2() * w;
            turn += s.turn * w;
            turned += rotated(s.at.to_vec2(), s.turn) * w;
            if s.taper != 0. {
                let n = Vec2::new(-s.way.y, s.way.x);
                let off = v.dot(n).clamp(-1.2 * s.half, 1.2 * s.half);
                push += n * (w * s.taper * off)
            }
            if s.lift != 0. {
                let up = v.dot(s.up) - self.flat;
                if up > 0. {
                    let up = up * up / (up + 0.3 * self.flat);
                    push += s.up * (w * s.lift * up)
                }
            }
        }
        let from = p.to_vec2() + push / sum;
        ((to + rotated(from, turn) - turned) / sum).to_point()
    }
}
/// Near strokes count, compared with their width, so that a point on the border
/// of a thick stroke belongs to it as much as one on a thin stroke does.
fn weight(v: Vec2, size: f64, weight: f64) -> f64 {
    let far = (v.hypot2() + SOFT * SOFT) * size;
    let far = far * far;
    weight / (far * far)
}
/// How far the border with this normal moves out if vertical strokes grow by
/// twice the first and horizontal ones by twice the second number. This is the
/// border of two flat pens, so the direction of curves stays the same.
fn swell(normal: Vec2, grow: [f64; 2]) -> Vec2 {
    /// Height of the pens, compared with their width.
    const FLAT: f64 = 0.25;
    let pen = |x: f64, y: f64| {
        let r = x.hypot(FLAT * y);
        let across = x / r - FLAT * x;
        let along = FLAT * FLAT * y / r - FLAT * y;
        (across / (1. - FLAT), along / (1. - FLAT))
    };
    let (a, b) = (pen(normal.x, normal.y), pen(normal.y, normal.x));
    Vec2::new(a.0 * grow[0] + b.1 * grow[1], a.1 * grow[0] + b.0 * grow[1])
}
fn rotated(v: Vec2, turn: Vec2) -> Vec2 {
    Vec2::new(turn.x * v.x - turn.y * v.y, turn.y * v.x + turn.x * v.y)
}

impl Skeleton {
    /// Of the lowest and the highest number of an ending.
    pub(crate) const ENDINGS: [f64; 2] = [-1., 2.];

    /// The centerlines of letters in the units of their layout.
    pub(crate) fn analyze(letters: &[&BezPath]) -> (Self, BezPath) {
        let (all, widths) = trace::analyze(letters);
        let (mut lines, mut owners) = (BezPath::new(), vec![]);
        for (k, path) in all.into_iter().enumerate() {
            owners.resize(owners.len() + path_tools::contours(&path).len(), k);
            lines.extend(path)
        }
        let widths = widths.map(|w| w.clamp(*WIDTHS.start(), *WIDTHS.end()));
        let rest = Rest {
            lines: lines.clone(),
            owners,
            outlines: letters.iter().map(|&p| p.clone()).collect(),
            widths,
            bound: OnceLock::new(),
            last: Default::default(),
        };
        let skeleton = Self {
            rest: Arc::new(rest),
            frame: Affine::IDENTITY,
            widths,
            harai: 0.,
            hane: 0.,
            uroko: 0.,
        };
        (skeleton, lines)
    }
    /// Whether it fits a path of an item.
    pub(crate) fn valid(&self, path: &BezPath) -> bool {
        let rest = &self.rest;
        let size: usize = rest.outlines.iter().map(|p| p.elements().len()).sum();
        let ending = |v: &f64| (Self::ENDINGS[0]..=Self::ENDINGS[1]).contains(v);
        self.frame.is_finite()
            && self.frame.determinant().abs() > 1e-18
            && [self.widths, rest.widths]
                .iter()
                .flatten()
                .all(|w| WIDTHS.contains(w))
            && [self.harai, self.hane, self.uroko].iter().all(ending)
            && same_order(&rest.lines, path)
            && rest.lines.is_finite()
            && size <= Kind::ELEMENTS
            && rest.outlines.iter().all(BezPath::is_finite)
            && rest.owners.len() == path_tools::contours(&rest.lines).len()
            && rest.owners.iter().all(|&k| k < rest.outlines.len())
    }
    /// The outline around lines that moved, in the units of the layout.
    fn outline(&self, lines: &BezPath) -> BezPath {
        let letters = self.follow(lines, true);
        text::join(&letters.iter().collect::<Vec<_>>())
    }
    /// The outline of each letter, with or without the numbers of the style.
    fn follow(&self, lines: &BezPath, styled: bool) -> Vec<BezPath> {
        let now = segments(lines);
        let numbers = if styled {
            let [v, h] = self.widths;
            [v, h, self.harai, self.hane, self.uroko]
        } else {
            let [v, h] = self.rest.widths;
            [v, h, 0., 0., 0.]
        };
        let mut last = self.rest.last.lock().unwrap_or_else(|e| e.into_inner());
        last.resize_with(self.rest.outlines.len(), || None);
        let letters = self.rest.bound().iter().zip(&self.rest.outlines);
        letters
            .zip(last.iter_mut())
            .enumerate()
            .map(|(k, ((letter, outline), last))| {
                let own = now.iter().filter(|s| self.rest.owners.get(s.1) == Some(&k));
                let lines: Vec<_> = own.map(|s| s.2).collect();
                if let Some(shown) = last
                    && shown.numbers == numbers
                    && alike(&shown.lines, &lines)
                {
                    return shown.outline.clone();
                }
                let outline = self.bend(letter, outline, &now, styled);
                *last = Some(Shown {
                    numbers,
                    lines,
                    outline: outline.clone(),
                });
                outline
            })
            .collect()
    }
    fn bend(
        &self,
        letter: &Letter,
        outline: &BezPath,
        now: &[(usize, usize, PathSeg)],
        styled: bool,
    ) -> BezPath {
        let grow: [f64; 2] = if styled {
            std::array::from_fn(|k| (self.widths[k] - self.rest.widths[k]) * 0.5)
        } else {
            [0.; 2]
        };
        let mut moved = false;
        let mut pulls = Vec::with_capacity(letter.samples.len());
        for s in &letter.samples {
            let Some((_, _, seg)) = now.get(s.segment) else {
                return outline.clone();
            };
            let mut to = seg.eval(s.t);
            let heading = way(seg, s.t).unwrap_or(s.way);
            let turn = Vec2::new(s.way.dot(heading), s.way.cross(heading));
            let (mut taper, mut lift) = (0., 0.);
            for end in letter.ends.iter().filter(|e| e.contour == s.contour) {
                if !styled {
                    break;
                }
                let before = if end.start {
                    s.along
                } else {
                    end.stroke - s.along
                };
                let outward = rotated(end.out, turn);
                let near = |reach: f64| ease(1. - before / reach.min(end.stroke * 0.7));
                match end.ending {
                    Ending::Sweep if self.harai > 0. => {
                        let g = near(0.32);
                        taper -= 0.8 * self.harai.min(1.) * g;
                        to += outward * (self.harai * 0.07 * g)
                    }
                    Ending::Sweep => taper -= 0.7 * self.harai * near(0.25),
                    Ending::Hook => to += outward * (self.hane * 0.08 * near(0.14)),
                    Ending::Right if end.ornate => lift += self.uroko * near(0.3),
                    _ => (),
                }
            }
            moved |= to.distance(s.at) > SAME || taper != 0. || lift != 0.;
            let across_way = Vec2::new(-s.way.y, s.way.x);
            let half = (s.half + swell(across_way, grow).dot(across_way)).max(0.004);
            pulls.push(Pull {
                at: s.at,
                way: s.way,
                half,
                weight: s.length,
                size: 1. / (half * half + SOFT * SOFT),
                to,
                turn,
                taper,
                lift,
                up: across(s.way),
            })
        }
        let field = Field {
            pulls,
            flat: self.rest.widths[1] * 0.5 + grow[1],
        };
        let mut bent = outline.clone();
        let wide = grow.iter().any(|g| g.abs() > SAME);
        if wide {
            // Which side of the border lies outside depends on its direction.
            let out = if outline.area() > 0. { -1. } else { 1. };
            bent = deform::shift(&bent, |p, n| letter.swell(p, n * out, grow), TOLERANCE)
        }
        if moved {
            bent = deform::bend(&bent, |p| field.at(p), TOLERANCE)
        }
        let ornaments = if styled {
            self.ornaments(letter, &field)
        } else {
            vec![]
        };
        if !(moved || wide) && ornaments.is_empty() {
            return bent;
        }
        if ornaments.is_empty() && !planar::touches(&[&bent], TOLERANCE) {
            return upright(outline, bent);
        }
        // Strokes that cross each other now must not leave holes.
        let mut pieces = vec![&bent];
        pieces.extend(&ornaments);
        match planar::solid(&pieces) {
            // Thinned tips can leave specks behind.
            Some(all) => deform::split(&all)
                .into_iter()
                .filter(|p| p.area().abs() > 2e-5)
                .flatten()
                .collect(),
            None => bent,
        }
    }
    /// Ornaments of ends where the font has none.
    fn ornaments(&self, letter: &Letter, field: &Field) -> Vec<BezPath> {
        let mut out = Vec::new();
        for end in &letter.ends {
            let (strength, usual, now) = match end.ending {
                Ending::Right if !end.ornate => (self.uroko, self.rest.widths[1], self.widths[1]),
                Ending::Down => (self.hane, self.rest.widths[0], self.widths[0]),
                _ => continue,
            };
            if strength <= 0. {
                continue;
            }
            let tip = field.at(end.tip);
            let way = (tip - field.at(end.tip - end.out * 0.05)).normalize();
            if !way.is_finite() {
                continue;
            }
            let half = (end.half + (now - usual) * 0.5).max(0.002);
            let size = strength * self.widths[0].max(self.widths[1] * 1.35);
            let side = if end.ending == Ending::Right {
                across(way)
            } else {
                // To the left of a stroke that runs down.
                Vec2::new(-way.y, way.x)
            };
            let at = |x: f64, y: f64| tip + way * x + side * y;
            let mut p = BezPath::new();
            if end.ending == Ending::Right {
                p.move_to(at(-1.15 * size, half * 0.9));
                p.curve_to(
                    at(-0.8 * size, half + 0.08 * size),
                    at(-0.55 * size, half + 0.35 * size),
                    at(-0.36 * size, half + 0.62 * size),
                );
                p.curve_to(
                    at(-0.2 * size, half + 0.5 * size),
                    at(0.1 * size, half * 0.4),
                    at(0.16 * size, -half),
                );
                p.line_to(at(-1.15 * size, -half));
            } else {
                p.move_to(at(-0.6 * size - half, -half));
                p.line_to(at(0., -half));
                p.curve_to(
                    at(0.12 * size, -0.2 * half),
                    at(0., half + 0.3 * size),
                    at(-0.55 * size, half + 0.95 * size),
                );
                p.curve_to(
                    at(-0.3 * size, half + 0.45 * size),
                    at(-0.36 * size, half + 0.1 * size),
                    at(-0.6 * size - half, half * 0.9),
                );
            }
            p.close_path();
            out.push(p)
        }
        out
    }
    /// Go on from lines whose anchors were added, removed or connected in
    /// another way. The outline stays as it was shown.
    fn rebase(&mut self, old: &BezPath, new: &BezPath) {
        if same_order(old, new) {
            return;
        }
        let mut outlines = self.follow(old, false);
        let before = segments(old);
        let track = Track::new(old, new);
        let origin: std::collections::HashMap<usize, usize> = (0..old.elements().len())
            .filter_map(|k| Some((track.get(k)?, k)))
            .collect();
        let contours = path_tools::contours(old);
        let kept = |c: usize| contours[c].0.clone().any(|k| track.get(k).is_some());
        // Strokes that stand apart leave together with their ink.
        for (letter, outline) in self.rest.bound().iter().zip(&mut outlines) {
            if letter.samples.iter().all(|s| kept(s.contour)) {
                continue;
            }
            let mut left = BezPath::new();
            for part in deform::split(outline) {
                let stays = part.segments().any(|s| {
                    let found = nearest(&letter.samples, s.start());
                    found.is_none_or(|k| kept(letter.samples[k].contour))
                });
                if stays {
                    left.extend(part)
                }
            }
            *outline = left
        }
        let distance = |p: Point| {
            let far = |s: &PathSeg| s.nearest(p, 1e-9).distance_sq;
            let all = before.iter().map(|&(_, c, s)| (far(&s), c));
            all.min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let mut lines = BezPath::from_vec(new.elements().to_vec());
        let mut owners = Vec::new();
        for (range, _) in path_tools::contours(new) {
            let middle = new.elements()[range.start].end_point().unwrap_or_default();
            let next = new.elements().get(range.start + 1);
            let next = next.and_then(|e| e.end_point()).unwrap_or(middle);
            let from = distance(middle.midpoint(next)).map_or(0, |d| d.1);
            owners.push(self.rest.owners.get(from).copied().unwrap_or(0))
        }
        // Where an anchor is gone the line may run another way. The outline
        // follows it from the course that it had.
        let element = |k: usize| new.elements()[k].end_point().and(origin.get(&k)).copied();
        for (k, _, seg) in segments(new) {
            let on = |t: f64| distance(seg.eval(t)).is_some_and(|d| d.0 < 1e-12);
            if new.elements()[k].end_point().is_none() || [0.25, 0.5, 0.75].into_iter().all(on) {
                continue;
            }
            let (Some(a), Some(b)) = (element(k - 1), element(k)) else {
                continue;
            };
            let Some(first) = before.iter().position(|s| s.0 == a + 1) else {
                continue;
            };
            let Some(last) = before.iter().position(|s| s.0 == b) else {
                continue;
            };
            if first > last || before[first].1 != before[last].1 {
                continue;
            }
            let run = &before[first..=last];
            let reach: f64 = run.iter().map(|s| s.2.arclen(1e-4)).sum::<f64>() / 3.;
            let ways = way(&run[0].2, 0.).zip(way(&run[run.len() - 1].2, 1.));
            if let Some((u, v)) = ways {
                let (p, q) = (run[0].2.start(), run[run.len() - 1].2.end());
                lines.elements_mut()[k] = PathEl::CurveTo(p + u * reach, q - v * reach, q)
            }
        }
        self.rest = Arc::new(Rest {
            lines,
            owners,
            outlines,
            widths: self.rest.widths,
            bound: OnceLock::new(),
            last: Default::default(),
        })
    }
}

impl Item {
    fn skeleton_place(&self) -> Option<Affine> {
        Some(deform::unit(self.rect) * self.skeleton.as_ref()?.frame)
    }
    /// How much larger the widths of vertical and horizontal strokes are painted.
    fn skeleton_scale(&self) -> Option<[f64; 2]> {
        let [a, b, c, d, ..] = self.skeleton_place()?.as_coeffs();
        Some([a.hypot(b).max(1e-9), c.hypot(d).max(1e-9)])
    }
    pub fn skeleton(&self) -> Option<SkeletonStyle> {
        let (s, [x, y]) = (self.skeleton.as_ref()?, self.skeleton_scale()?);
        Some(SkeletonStyle {
            vertical: s.widths[0] * x,
            horizontal: s.widths[1] * y,
            harai: s.harai,
            hane: s.hane,
            uroko: s.uroko,
        })
    }
    pub(crate) fn set_skeleton(&mut self, f: super::Field, v: f64) {
        let Some(scale) = self.skeleton_scale() else {
            return;
        };
        let s = self.skeleton.as_mut().unwrap();
        let width = |k: usize| (v / scale[k]).clamp(*WIDTHS.start(), *WIDTHS.end());
        let ending = v.clamp(Skeleton::ENDINGS[0], Skeleton::ENDINGS[1]);
        match f {
            super::Field::SkeletonVertical => s.widths[0] = width(0),
            super::Field::SkeletonHorizontal => s.widths[1] = width(1),
            super::Field::SkeletonHarai => s.harai = ending,
            super::Field::SkeletonHane => s.hane = ending,
            super::Field::SkeletonUroko => s.uroko = ending,
            _ => (),
        }
    }
    /// The letters around their centerlines, which are given where they are.
    pub(crate) fn skeleton_outline(&self, lines: &BezPath, rect: Rect) -> Option<BezPath> {
        let s = self.skeleton.as_ref()?;
        let place = deform::unit(rect) * s.frame;
        Some(place * s.outline(&(place.inverse() * lines)))
    }
    /// Call it with the lines before and after an edit, while the item still has
    /// its old box.
    pub(crate) fn rebase_skeleton(&mut self, old: &BezPath, new: &BezPath) {
        if let Some(place) = self.skeleton_place()
            && let Some(s) = &mut self.skeleton
        {
            let back = place.inverse();
            s.rebase(&(back * old), &(back * new))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polygon(points: &[(f64, f64)]) -> BezPath {
        let mut path = BezPath::new();
        path.move_to(points[0]);
        points[1..].iter().for_each(|&p| path.line_to(p));
        path.close_path();
        path
    }
    /// A cross with a vertical stroke of 0.12 and a horizontal one of 0.04.
    fn cross() -> BezPath {
        polygon(&[
            (0.44, 0.),
            (0.56, 0.),
            (0.56, 0.48),
            (1., 0.48),
            (1., 0.52),
            (0.56, 0.52),
            (0.56, 1.),
            (0.44, 1.),
            (0.44, 0.52),
            (0., 0.52),
            (0., 0.48),
            (0.44, 0.48),
        ])
    }
    fn near(a: f64, b: f64, off: f64) {
        assert!((a - b).abs() < off, "{a} {b}")
    }
    #[test]
    fn branches_meet_in_the_middle_of_both_strokes() {
        let (s, lines) = Skeleton::analyze(&[&cross()]);
        let ends = lines.iter().filter_map(|e| e.end_point());
        let middle = Point::new(0.5, 0.5);
        assert_eq!(ends.filter(|p| p.distance(middle) < 0.02).count(), 4);
        near(s.widths[0], 0.12, 0.01);
        near(s.widths[1], 0.04, 0.01);
        assert_eq!(s.outline(&lines), cross())
    }
    #[test]
    fn each_width_only_changes_its_own_strokes() {
        let (mut s, lines) = Skeleton::analyze(&[&cross()]);
        s.widths[0] += 0.06;
        let wide = s.outline(&lines);
        assert_eq!(wide.elements().len(), cross().elements().len());
        let b = wide.bounding_box();
        near(b.width(), 1., 1e-6);
        near(b.height(), 1., 1e-6);
        let inside = |p: &BezPath, x: f64, y: f64| p.winding(Point::new(x, y)) != 0;
        assert!(inside(&wide, 0.415, 0.2) && !inside(&wide, 0.405, 0.2));
        assert!(!inside(&wide, 0.2, 0.475) && !inside(&wide, 0.2, 0.525));
        s.widths = s.rest.widths;
        s.widths[1] += 0.06;
        let tall = s.outline(&lines);
        assert!(inside(&tall, 0.2, 0.455) && !inside(&tall, 0.2, 0.445));
        assert!(!inside(&tall, 0.435, 0.2));
        s.widths = s.rest.widths;
        assert_eq!(s.outline(&lines), cross())
    }
    #[test]
    fn endings_add_ink_where_the_font_has_none() {
        let (mut s, lines) = Skeleton::analyze(&[&cross()]);
        let area = |s: &Skeleton| s.outline(&lines).area().abs();
        let plain = area(&s);
        s.uroko = 1.;
        assert!(area(&s) > plain + 0.002);
        (s.uroko, s.hane) = (0., 1.);
        assert!(area(&s) > plain + 0.002);
        s.hane = -1.;
        assert_eq!(area(&s), plain)
    }
    #[test]
    fn a_moved_stroke_takes_its_ink_along_and_leaves_no_holes() {
        let far = Affine::translate((1.5, 0.)) * cross();
        let (s, lines) = Skeleton::analyze(&[&cross(), &far]);
        // The right end of the first letter goes down, together with its handles.
        let tip = |p: Point| p.x > 0.9 && p.x < 1.2;
        let mut moved = lines.clone();
        for e in moved.elements_mut() {
            match e {
                PathEl::MoveTo(p) | PathEl::LineTo(p) if tip(*p) => p.y += 0.2,
                PathEl::CurveTo(_, _, p) if tip(*p) => p.y += 0.2,
                _ => (),
            }
        }
        let out = s.outline(&moved);
        assert_ne!(moved, lines);
        assert!(out.contains(Point::new(0.97, 0.69)), "{}", out.to_svg());
        assert!(!out.contains(Point::new(0.97, 0.5)));
        assert!(out.contains(Point::new(0.03, 0.5)));
        // The other letter keeps its outline to the last digit.
        assert!(out.to_svg().ends_with(&far.to_svg()));
        // Drag it over the vertical stroke.
        for e in moved.elements_mut() {
            match e {
                PathEl::MoveTo(p) | PathEl::LineTo(p) if tip(*p) => *p = Point::new(0.2, 0.8),
                PathEl::CurveTo(_, _, p) if tip(*p) => *p = Point::new(0.2, 0.8),
                _ => (),
            }
        }
        let out = s.outline(&moved);
        for k in 1..20 {
            let p = Point::new(0.5, k as f64 / 20.);
            assert!(out.winding(p) % 2 != 0, "{p}")
        }
    }
    #[test]
    fn new_and_removed_anchors_keep_the_ink() {
        let (mut s, lines) = Skeleton::analyze(&[&cross()]);
        let k = (1..lines.elements().len())
            .find(|&k| !matches!(lines.elements()[k], PathEl::MoveTo(_)))
            .unwrap();
        let more = split_segment(&lines, k, 0.4).unwrap();
        s.rebase(&lines, &more);
        assert!(s.valid(&more));
        assert_eq!(s.outline(&more), cross());
        let less = curve::remove_anchor(&more, k).unwrap();
        s.rebase(&more, &less);
        assert!(s.valid(&less));
        near(s.outline(&less).area().abs(), cross().area().abs(), 1e-3)
    }
    #[test]
    fn a_removed_stroke_that_stands_apart_leaves_with_its_ink() {
        let bar = |x: f64| polygon(&[(x, 0.), (x + 0.1, 0.), (x + 0.1, 1.), (x, 1.)]);
        let mut two = bar(0.);
        two.extend(bar(0.6));
        let (mut s, lines) = Skeleton::analyze(&[&two]);
        let parts = deform::split(&lines);
        assert_eq!(parts.len(), 2);
        s.rebase(&lines, &parts[1]);
        let left = s.outline(&parts[1]);
        assert_eq!(deform::split(&left).len(), 1);
        assert_eq!(
            left.bounding_box().x0 > 0.5,
            parts[1].bounding_box().x0 > 0.5
        )
    }
}

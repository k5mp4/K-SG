//! Look over an outline once, when it is asked for. Nothing here runs by itself
//! while a shape is edited.
use super::*;
use crate::planar::{Planar, Source};
use PathEl::*;
use kurbo::{CubicBez, ParamCurve, ParamCurveDeriv, ParamCurveExtrema, PathSeg, Shape};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProblemKind {
    /// The outline runs through itself.
    Crossing,
    /// A turn inside of a curve that is almost a corner.
    Tight,
    /// The outline nearly turns back at an anchor.
    Spike,
}
impl ProblemKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Crossing => "Crossing",
            Self::Tight => "Tight curve",
            Self::Spike => "Spike",
        }
    }
}
#[derive(Clone, Debug)]
pub struct Problem {
    pub kind: ProblemKind,
    pub at: Point,
    /// Meant to be like this, so it does not count.
    pub kept: bool,
    spot: Spot,
}
#[derive(Clone, Copy, Debug)]
enum Spot {
    /// A crossing of the outline, by its place in the arrangement.
    Vertex(usize),
    Span(usize),
    Anchor(usize),
}
/// A problem that was accepted, in the unit box of the item.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Kept {
    pub kind: ProblemKind,
    pub at: Point,
}
impl Kept {
    pub const MANY: usize = 1000;
}
/// What an inspection found, in document coordinates.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub problems: Vec<Problem>,
    /// Leftmost, rightmost, top and bottom places without an anchor.
    pub extremes: Vec<Point>,
    /// Where the curve starts to bend the other way.
    pub inflections: Vec<Point>,
    /// The smallest circle along the curves: the place, its center and radius.
    pub tightest: Option<(Point, Point, f64)>,
}
/// Radii below this part of the larger side count as too tight.
const TIGHT: f64 = 0.01;
/// Two sides closer together than this many degrees form a spike.
const SPIKE: f64 = 30.;
/// Problems of one kind that are closer than this part of the size are the same.
const SAME: f64 = 0.02;
/// Longer lists would not help anyone.
const MANY: usize = 200;

fn size(path: &BezPath) -> f64 {
    let r = path.bounding_box();
    r.width().max(r.height()).max(1e-6)
}
/// Signed curvature. None where the curve stands still.
fn curvature(c: &CubicBez, t: f64) -> Option<f64> {
    let d = c.deriv();
    let (v, a) = (d.eval(t).to_vec2(), d.deriv().eval(t).to_vec2());
    let speed = v.hypot();
    (speed > 1e-9 * (c.p3 - c.p0).hypot().max((c.p1 - c.p0).hypot()))
        .then(|| v.cross(a) / speed.powi(3))
}
/// The place of the strongest bend within a range.
fn sharpest(c: &CubicBez, from: f64, to: f64) -> (f64, f64) {
    let bend = |t: f64| curvature(c, t).map_or(f64::MAX, f64::abs);
    const STEPS: usize = 96;
    let at = |i: usize| from + (to - from) * i as f64 / STEPS as f64;
    let best = (0..=STEPS)
        .max_by(|&a, &b| bend(at(a)).total_cmp(&bend(at(b))))
        .unwrap_or(0);
    let (mut a, mut b) = (at(best.saturating_sub(1)), at((best + 1).min(STEPS)));
    for _ in 0..40 {
        let (u, v) = (a + (b - a) * 0.382, a + (b - a) * 0.618);
        if bend(u) > bend(v) { b = v } else { a = u }
    }
    let t = (a + b) * 0.5;
    if bend(t) >= bend(at(best)) {
        (t, bend(t))
    } else {
        (at(best), bend(at(best)))
    }
}
/// The arrangement of the outline alone, without the closing line of its fill.
fn arrange(path: &BezPath) -> Option<Planar> {
    Planar::new(&[Source {
        path,
        filled: false,
    }])
}

pub(crate) fn inspect(path: &BezPath, kept: &[Kept], rect: Rect) -> Report {
    let mut report = Report::default();
    let size = size(path);
    let mut problems = Vec::new();
    let mut looped = Vec::new();
    if let Some(planar) = arrange(path) {
        for (vertex, at, span) in planar.crossings() {
            looped.extend(span);
            let spot = span.map_or(Spot::Vertex(vertex), Spot::Span);
            problems.push((ProblemKind::Crossing, at, spot));
        }
    }
    let mut tightest = (0., None);
    for i in 1..path.elements().len() {
        let Some(seg) = path.get_seg(i).filter(|s| !matches!(s, PathSeg::Line(_))) else {
            continue;
        };
        let c = seg.to_cubic();
        let inside = |t: &f64| (0.005..0.995).contains(t);
        let places = |t: Vec<f64>| t.into_iter().filter(inside).map(|t| c.eval(t));
        report.extremes.extend(places(c.extrema().to_vec()));
        report.inflections.extend(places(c.inflections().to_vec()));
        let (t, k) = sharpest(&c, 0., 1.);
        if k > tightest.0 && k < f64::MAX {
            tightest = (k, Some((c, t)))
        }
        let (t, k) = sharpest(&c, 0.01, 0.99);
        // Both sides of an anchor in a tight turn are one place.
        let at = c.eval(t);
        let known = |&(kind, p, _): &(ProblemKind, Point, Spot)| {
            kind == ProblemKind::Tight && p.distance(at) < SAME * size
        };
        if k * size * TIGHT > 1. && !looped.contains(&i) && !problems.iter().any(known) {
            problems.push((ProblemKind::Tight, at, Spot::Span(i)))
        }
    }
    report.tightest = tightest.1.and_then(|(c, t)| {
        let (at, k) = (c.eval(t), curvature(&c, t)?);
        let v = c.deriv().eval(t).to_vec2().normalize();
        Some((at, at + Vec2::new(-v.y, v.x) / k, k.abs().recip()))
    });
    for j in junctions(path) {
        if j.angle.is_some_and(|a| a > 180. - SPIKE) {
            problems.push((ProblemKind::Spike, j.at, Spot::Anchor(j.index)))
        }
    }
    problems.truncate(MANY);
    let world = crate::deform::unit(rect);
    report.problems = problems
        .into_iter()
        .map(|(kind, at, spot)| Problem {
            kind,
            at,
            spot,
            kept: kept
                .iter()
                .any(|k| k.kind == kind && (world * k.at).distance(at) < SAME * size),
        })
        .collect();
    report
}

/// A small change that removes one problem. None if it would need a decision
/// about the shape.
pub(crate) fn fix(path: &BezPath, problem: &Problem) -> Option<BezPath> {
    match problem.spot {
        Spot::Vertex(v) => arrange(path)?.cut_loop(path, v, 0.25),
        Spot::Span(i) => {
            let mut new = relax(path, i, size(path) * TIGHT)?;
            // The other side of the anchor may be just as tight.
            for _ in 0..3 {
                let rest = inspect(&new, &[], new.bounding_box()).problems;
                let near = |p: &Problem| p.at.distance(problem.at) < SAME * size(path);
                let next = rest.into_iter().find_map(|p| match p.spot {
                    Spot::Span(k) if k != i && p.kind == problem.kind && near(&p) => Some(k),
                    _ => None,
                });
                let Some(k) = next else { break };
                match relax(&new, k, size(path) * TIGHT) {
                    Some(path) => new = path,
                    None => break,
                }
            }
            Some(new)
        }
        Spot::Anchor(k) => blunt(path, k, size(path) * TIGHT),
    }
}
/// Change the lengths of both handles as little as possible, until the curve has
/// no loop and no radius below the limit.
fn relax(path: &BezPath, i: usize, limit: f64) -> Option<BezPath> {
    const TRIES: [f64; 18] = [
        1., 0.93, 0.86, 0.78, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2, 1.08, 1.2, 1.4, 1.7, 2.2, 2.8, 3.6, 4.6,
    ];
    let c = path.get_seg(i)?.to_cubic();
    let mut best: Option<(f64, CubicBez)> = None;
    for a in TRIES {
        for b in TRIES {
            let cost = f64::hypot(a.ln(), b.ln());
            if best.is_some_and(|(least, _)| least <= cost) {
                continue;
            }
            let new = CubicBez::new(
                c.p0,
                c.p0 + (c.p1 - c.p0) * a,
                c.p3 + (c.p2 - c.p3) * b,
                c.p3,
            );
            let clear = planar::own_crossing(&PathSeg::Cubic(new)).is_none();
            if clear && sharpest(&new, 0.01, 0.99).1 * limit * 1.2 < 1. {
                best = Some((cost, new))
            }
        }
    }
    let (_, new) = best?;
    let mut path = path.clone();
    path.elements_mut()[i] = CurveTo(new.p1, new.p2, new.p3);
    Some(path)
}
/// Replace the tip of a spike with a small arc. The sides stay on their curves.
fn blunt(path: &BezPath, k: usize, radius: f64) -> Option<BezPath> {
    let (path, places) = anchors::close_explicitly(path);
    let k = places[k];
    let turn = TangentDrag::begin(&path, CurveTarget::Anchor(k), true, 1.)?;
    let [Some(right), Some(left)] = turn.spans() else {
        return None;
    };
    let tip = path.elements()[k].end_point()?;
    let (a, b) = (path.get_seg(left)?.reverse(), path.get_seg(right)?);
    let short = |s: &PathSeg| s.end().distance(tip);
    let angle = junctions(&path).iter().find(|j| j.index == k)?.angle?;
    let half = ((180. - angle) * 0.5).to_radians();
    let back = (radius * 1.5 / half.tan().max(1e-6)).min(0.3 * short(&a).min(short(&b)));
    // Where each side is that far away from the tip.
    let place = |s: &PathSeg| {
        let (mut from, mut to) = (0., 1.);
        for _ in 0..50 {
            let t = (from + to) * 0.5;
            if s.eval(t).distance(tip) < back {
                from = t
            } else {
                to = t
            }
        }
        to
    };
    let (s, t) = (place(&a), place(&b));
    let (from, to) = (a.eval(s), b.eval(t));
    let along = |c: &PathSeg, t: f64| match c {
        PathSeg::Line(l) => (l.p1 - l.p0).normalize(),
        _ => c.to_cubic().deriv().eval(t).to_vec2().normalize(),
    };
    // Both directions point away from the tip.
    let (u, v) = (along(&a, s), along(&b, t));
    let sweep = u.cross(v).abs().atan2(-u.dot(v));
    let arc = from.distance(to) / (2. * (sweep * 0.5).sin()).max(1e-6);
    let handle = 4. / 3. * (sweep * 0.25).tan() * arc;
    let cap = CurveTo(from - u * handle, to - v * handle, to);
    let path = split_segment(&path, right, t)?;
    let left = if left > right { left + 1 } else { left };
    let mut el = split_segment(&path, left, 1. - s)?.elements().to_vec();
    if left < right {
        // left, left to tip, tip to right, right
        el[left + 1] = cap;
        el.remove(left + 2);
    } else {
        // The tip is the seam of the contour.
        el[left + 1] = cap;
        el[right - 1] = MoveTo(to);
        el.remove(right);
    }
    Some(BezPath::from_vec(el))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(path: &BezPath) -> Report {
        inspect(path, &[], path.bounding_box())
    }
    fn of(r: &Report, kind: ProblemKind) -> Vec<&Problem> {
        r.problems.iter().filter(|p| p.kind == kind).collect()
    }
    #[test]
    fn a_clean_shape_has_no_problems() {
        let circle = Kind::Ellipse.path(Rect::new(0., 0., 200., 200.));
        let r = look(&circle);
        assert!(r.problems.is_empty() && r.extremes.is_empty() && r.inflections.is_empty());
        let (_, center, radius) = r.tightest.unwrap();
        assert!((radius - 100.).abs() < 1. && center.distance(Point::new(100., 100.)) < 1.);
        let star = Kind::Radial(Radial::default()).path(Rect::new(0., 0., 200., 200.));
        assert!(of(&look(&star), ProblemKind::Crossing).is_empty());
    }
    #[test]
    fn guides_show_places_without_anchors() {
        let path =
            BezPath::from_svg("M0 100 C50 0 150 0 200 100 C250 200 350 200 400 100").unwrap();
        let r = look(&path);
        assert_eq!(r.extremes.len(), 2);
        assert!((r.extremes[0].x - 100.).abs() < 1e-6 && (r.extremes[0].y - 25.).abs() < 1e-6);
        let wave = BezPath::from_svg("M0 0 C100 -120 100 120 200 0").unwrap();
        let r = look(&wave);
        assert_eq!(r.inflections.len(), 1);
        assert!(r.inflections[0].distance(Point::new(100., 0.)) < 1e-6);
    }
    #[test]
    fn small_loops_are_removed_and_large_ones_are_not() {
        let r = |data: &str| BezPath::from_svg(data).unwrap();
        // One curve with crossed handles.
        let own = r("M0 100 L0 -80 C260 60 -60 60 200 -80 L200 100 Z");
        // The outline passes through itself between two sides.
        let small = r("M0 0 L200 0 L200 100 L110 100 L90 130 L110 130 L90 100 L0 100 Z");
        for path in [own, small] {
            let report = look(&path);
            let found = of(&report, ProblemKind::Crossing);
            assert_eq!(found.len(), 1, "{path:?}");
            let fixed = fix(&path, found[0]).unwrap();
            assert!(of(&look(&fixed), ProblemKind::Crossing).is_empty());
            assert!(fixed.elements().last() == Some(&ClosePath));
        }
        let eight = r("M0 0 L200 200 L200 0 L0 200 Z");
        let report = look(&eight);
        assert!(fix(&eight, of(&report, ProblemKind::Crossing)[0]).is_none());
    }
    #[test]
    fn spikes_get_a_round_tip_at_any_anchor() {
        for data in [
            "M0 0 L200 90 L0 180 L190 90 Z",
            "M200 90 L0 180 L10 90 L0 0 Z M300 0 L400 0 L350 90 Z",
            "M0 200 L100 0 L112 200 C80 230 20 230 0 200 Z",
            "M100 0 C100 60 110 160 130 200 L80 200 C95 150 100 60 100 0 Z",
        ] {
            let mut path = BezPath::from_svg(data).unwrap();
            for _ in 0..6 {
                let report = look(&path);
                let Some(p) = of(&report, ProblemKind::Spike).first().copied() else {
                    break;
                };
                path = fix(&path, p).unwrap();
                assert!(path.is_finite());
            }
            assert!(of(&look(&path), ProblemKind::Spike).is_empty(), "{data}");
        }
    }
    #[test]
    fn a_tight_turn_opens_up() {
        let path = BezPath::from_svg("M0 100 C200 0 0 0 200 100 L200 200 L0 200 Z").unwrap();
        let report = look(&path);
        let found = of(&report, ProblemKind::Tight);
        assert_eq!(found.len(), 1);
        let fixed = fix(&path, found[0]).unwrap();
        assert!(look(&fixed).problems.is_empty());
    }
}

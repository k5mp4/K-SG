//! Sliding anchors along the outline beside them, as G twice does it.
use super::falloff::{Span, spans};
use crate::{deform::direction, simplify};
use kurbo::{BezPath, ParamCurve, ParamCurveArclen, ParamCurveNearest, PathEl, PathSeg, Vec2};

/// How much of a side may be used up.
const USED: f64 = 0.98;
/// Sides that meet with less than this angle, in radians, go on smoothly.
const SMOOTH: f64 = 0.01;
const EPS: f64 = 1e-6;

/// The outline on one side of an anchor, seen from the anchor.
struct Side {
    element: usize,
    seg: PathSeg,
    /// Whether the element ends at the anchor instead of beginning there.
    into: bool,
    length: f64,
    /// The anchor at the other end moves as well.
    chosen: bool,
}
struct Mover {
    anchor: usize,
    /// Before and after the anchor.
    sides: [Option<Side>; 2],
    smooth: bool,
}
pub(super) struct Slide {
    path: BezPath,
    movers: Vec<Mover>,
}
/// Where one anchor goes: which side, and the place on it.
#[derive(Clone, Copy)]
struct Way {
    side: usize,
    t: f64,
}

impl Side {
    fn new(path: &BezPath, span: &Span, into: bool, anchors: &[usize]) -> Option<Self> {
        let seg = path.get_seg(span.element)?;
        let far = if into { span.from } else { span.to };
        (span.length > 1e-9).then(|| Self {
            element: span.element,
            seg: if into { seg.reverse() } else { seg },
            into,
            length: span.length,
            chosen: anchors.contains(&far),
        })
    }
    fn write(&self, el: &mut [PathEl], from_anchor: PathSeg) {
        let s = if self.into {
            from_anchor.reverse()
        } else {
            from_anchor
        };
        // A closing line has no points of its own.
        if el[self.element] != PathEl::ClosePath {
            el[self.element] = s.as_path_el()
        }
    }
}
impl Slide {
    /// None if no chosen anchor has a neighbor that stays.
    pub fn new(path: &BezPath, anchors: &[usize]) -> Option<Self> {
        let spans = spans(path);
        let movers: Vec<_> = anchors
            .iter()
            .map(|&anchor| {
                let side = |into: bool| {
                    let here = |s: &&Span| anchor == if into { s.to } else { s.from };
                    Side::new(path, spans.iter().find(here)?, into, anchors)
                };
                let sides = [side(true), side(false)];
                let smooth = matches!(&sides, [Some(a), Some(b)] if {
                    let (u, v) = (direction(&a.seg, false), -direction(&b.seg, false));
                    u.cross(v).atan2(u.dot(v)).abs() < SMOOTH
                });
                Mover {
                    anchor,
                    sides,
                    smooth,
                }
            })
            .collect();
        let slides = |m: &Mover| m.sides.iter().flatten().any(|s| !s.chosen);
        movers.iter().any(slides).then(|| Self {
            path: path.clone(),
            movers,
        })
    }
    /// The place on the free sides that is closest to the moved anchor.
    fn way(&self, m: &Mover, delta: Vec2) -> Option<Way> {
        let near = |(side, s): (usize, &Side)| {
            let near = s.seg.nearest(s.seg.start() + delta, EPS);
            let end = s.seg.inv_arclen(s.length * USED, EPS * s.length.max(1.));
            let t = near.t.min(end);
            (Way { side, t }, near.distance_sq)
        };
        let sides = m.sides.iter().enumerate();
        sides
            .filter_map(|(k, s)| Some((k, s.as_ref().filter(|s| !s.chosen)?)))
            .map(near)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|v| v.0)
    }
    /// The sides in use, and which part of its side the first anchor has gone.
    pub fn along(&self, delta: Vec2) -> (BezPath, f64) {
        let mut rails = BezPath::new();
        let mut part = None;
        for m in &self.movers {
            let Some(way) = self.way(m, delta) else {
                continue;
            };
            let side = m.sides[way.side].as_ref().unwrap();
            // Before the first movement, both sides are possible.
            let free = m.sides.iter().flatten().filter(|s| !s.chosen);
            for s in free.filter(|s| way.t == 0. || s.element == side.element) {
                rails.move_to(s.seg.start());
                rails.push(s.seg.as_path_el())
            }
            let gone = || side.seg.subsegment(0.0..way.t).arclen(EPS) / side.length;
            part.get_or_insert_with(gone);
        }
        (rails, part.unwrap_or(0.))
    }
    /// Anchors between two sliding ones share their movements.
    fn between(&self, moves: &[Option<Vec2>], index: usize) -> Vec2 {
        let walk = |forward: bool| {
            let mut k = index;
            for steps in 0..=self.movers.len() {
                if let Some(v) = moves[k] {
                    return Some((v, steps as f64));
                }
                let side = self.movers[k].sides[usize::from(forward)].as_ref()?;
                let far = side.seg.end();
                let next = |m: &Mover| {
                    let back = m.sides[usize::from(!forward)].as_ref();
                    back.is_some_and(|b| b.element == side.element && b.seg.start() == far)
                };
                k = self.movers.iter().position(next)?
            }
            None
        };
        match (walk(false), walk(true)) {
            (Some((a, i)), Some((b, j))) if i + j > 0. => a.lerp(b, i / (i + j)),
            (Some((v, _)), _) | (_, Some((v, _))) => v,
            _ => Vec2::ZERO,
        }
    }
    pub fn apply(&self, delta: Vec2) -> BezPath {
        let ways: Vec<_> = self.movers.iter().map(|m| self.way(m, delta)).collect();
        let moves: Vec<_> = self
            .movers
            .iter()
            .zip(&ways)
            .map(|(m, way)| {
                let way = (*way)?;
                let s = m.sides[way.side].as_ref()?;
                Some(s.seg.eval(way.t) - s.seg.start())
            })
            .collect();
        let shift = |k: usize| {
            let index = self.movers.iter().position(|m| m.anchor == k);
            index.map_or(Vec2::ZERO, |i| self.between(&moves, i))
        };
        let mut path = crate::path_tools::shift_points(&self.path, shift);
        let el = path.elements_mut();
        for (m, way) in self.movers.iter().zip(ways) {
            let Some(way) = way.filter(|w| w.t > 0.) else {
                continue;
            };
            let side = m.sides[way.side].as_ref().unwrap();
            // The rest of the side keeps its form.
            let rest = side.seg.subsegment(way.t..1.);
            side.write(el, rest);
            let Some(other) = m.sides[1 - way.side].as_ref().filter(|_| m.smooth) else {
                continue;
            };
            let ahead = direction(&rest, false);
            if other.chosen {
                // Its far end moves too, so only the handle turns along.
                turn(el, other, rest.start(), -ahead);
            } else if !matches!((side.seg, other.seg), (PathSeg::Line(_), PathSeg::Line(_))) {
                // Where the outline goes on smoothly, the other side takes over
                // what the anchor has left behind.
                let gone = side.seg.subsegment(0.0..way.t);
                let back = other.seg.reverse();
                let mut points: Vec<_> = (0..=16).map(|i| back.eval(i as f64 / 16.)).collect();
                points.extend((1..=16).map(|i| gone.eval(i as f64 / 16.)));
                let (new, _) = simplify::fit(&points, direction(&back, false), ahead);
                other.write(el, PathSeg::Cubic(new).reverse());
            }
        }
        path
    }
}
/// Point the handle beside a moved anchor in this direction.
fn turn(el: &mut [PathEl], side: &Side, at: kurbo::Point, way: Vec2) {
    if let PathEl::CurveTo(a, b, _) = &mut el[side.element] {
        let h = if side.into { b } else { a };
        *h = at + way * h.distance(at)
    }
}

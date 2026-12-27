//! Shapes that flow into each other. The outlines grow by a distance, merge, and
//! shrink back by the same distance, so gaps and inner corners fill up with arcs
//! while everything else stays where it was.
use super::*;
use crate::appearance::{Contours, contours, fill_tolerance, overlay, polygons, stroke_contours};
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::simplify::SimplifyShape,
    mesh::{
        float::outline::offset::OutlineOffset,
        float::style::{LineJoin, OutlineStyle},
    },
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metaball {
    /// Shapes connect when their gap is a little less than twice this distance.
    pub reach: f64,
    /// Radius of the outer corners of every shape.
    #[serde(default)]
    pub soften: f64,
    /// How gradually the joins begin. 0 keeps circular arcs, 1 blends them into
    /// the shapes like the corners of a squircle.
    #[serde(default)]
    pub smooth: f64,
}
impl Metaball {
    pub const LIMIT: f64 = 1e5;
    pub(crate) fn valid(&self) -> bool {
        [self.reach, self.soften]
            .iter()
            .all(|v| (0.0..=Self::LIMIT).contains(v))
            && (0.0..=1.0).contains(&self.smooth)
    }
}
/// Accuracy of a draft as a part of the whole size. A shape that fills the
/// screen is off by a fraction of a pixel.
const DRAFT: f64 = 2e-4;
/// The result, and how far the outlines grew on the way.
#[derive(Clone, Default)]
pub(crate) struct Blob {
    sources: Vec<Contours>,
    settings: Option<Metaball>,
    draft: bool,
    pub area: BezPath,
    pub halo: BezPath,
}

/// The sign tells outer rings from holes.
pub(crate) fn ring_area(ring: &[[f64; 2]]) -> f64 {
    let next = ring.iter().cycle().skip(1);
    let sum: f64 = ring
        .iter()
        .zip(next)
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum();
    sum * 0.5
}
fn area(data: &Contours) -> f64 {
    data.iter().map(|c| ring_area(c)).sum::<f64>().abs()
}
/// Move every outline outwards, or inwards for a negative distance.
pub(crate) fn offset(data: &Contours, distance: f64, tolerance: f64) -> Contours {
    if data.is_empty() || distance == 0. {
        return data.clone();
    }
    let step = (8. * tolerance / distance.abs()).sqrt().clamp(0.032, 0.7);
    let style = OutlineStyle::new(distance).line_join(LineJoin::Round(step));
    data.outline(&style).into_iter().flatten().collect()
}
/// Outer rings run one way and holes the other, as offsetting expects.
pub(crate) fn oriented(data: Contours, rule: FillRule) -> Contours {
    if data.is_empty() {
        return data;
    }
    data.simplify_shape(rule).into_iter().flatten().collect()
}
/// Round outer corners without losing a shape that is thinner than the radius.
fn soften(data: Contours, radius: f64, tolerance: f64) -> Contours {
    if radius <= tolerance || data.is_empty() {
        return data;
    }
    let shrink = |r: f64| offset(&data, -r, tolerance);
    let mut inner = shrink(radius);
    let mut radius = radius;
    if area(&inner) <= 0. {
        let (mut low, mut high) = (0., radius);
        for _ in 0..18 {
            let mid = (low + high) * 0.5;
            if area(&shrink(mid)) > 0. {
                low = mid
            } else {
                high = mid
            }
        }
        radius = low * 0.999;
        inner = shrink(radius);
        if inner.is_empty() {
            return data;
        }
    }
    // Growing back never covers more than before, apart from rounding errors.
    overlay(
        &offset(&inner, radius, tolerance),
        &data,
        OverlayRule::Intersect,
    )
}
/// The outline that one item contributes.
pub(crate) fn source(i: &Item, fill: &BezPath, stroke: Option<&BezPath>) -> Contours {
    if i.fill.is_some() {
        contours(fill, fill_tolerance(i) * 0.5)
    } else if let Some(area) = stroke {
        contours(area, fill_tolerance(i) * 0.5)
    } else if i.stroke.is_some() {
        stroke_contours(i, fill)
    } else {
        vec![]
    }
}
impl Blob {
    pub fn fits(&self, sources: &[Contours], settings: Metaball, draft: bool) -> bool {
        (draft || !self.draft) && self.settings == Some(settings) && self.sources == sources
    }
    /// A draft has fewer points. It is for the steps of a drag, where the exact
    /// outline would arrive too late.
    pub fn new(sources: Vec<Contours>, settings: Metaball, draft: bool) -> Self {
        let points = || sources.iter().flatten().flatten();
        let mut b: Option<Rect> = None;
        for &[x, y] in points() {
            let p = Rect::new(x, y, x, y);
            b = Some(b.map_or(p, |b| b.union(p)))
        }
        let Some(b) = b else {
            return Self {
                sources,
                settings: Some(settings),
                draft,
                ..Self::default()
            };
        };
        let size = b.width().max(b.height());
        let tolerance = if draft {
            (size * DRAFT).max(1e-6)
        } else {
            (size * 5e-5).clamp(1e-6, 0.02)
        };
        let (mut all, mut shapes) = (Vec::new(), Vec::new());
        for s in &sources {
            let s = if draft {
                let thin = |ring: &Vec<[f64; 2]>| {
                    let ring: Vec<_> = ring.iter().map(|p| Point::new(p[0], p[1])).collect();
                    let kept = thin_out(&ring, tolerance);
                    kept.into_iter().map(|p| [p.x, p.y]).collect()
                };
                s.iter()
                    .map(thin)
                    .filter(|r: &Vec<_>| r.len() > 2)
                    .collect()
            } else {
                s.clone()
            };
            let s = oriented(s, FillRule::EvenOdd);
            if settings.smooth > 0. {
                shapes.extend(s.iter().cloned())
            }
            all.extend(soften(s, settings.soften, tolerance))
        }
        let all = oriented(all, FillRule::NonZero);
        let (mut result, mut halo) = (all.clone(), vec![]);
        if settings.reach > tolerance && !all.is_empty() {
            halo = offset(&all, settings.reach, tolerance);
            let back = offset(&halo, -settings.reach, tolerance);
            // Sharp corners come back exactly only from the source.
            let filled = overlay(&back, &all, OverlayRule::Difference);
            let filled = filled
                .into_iter()
                .filter(|c| thick(c, tolerance * 4.))
                .collect::<Vec<_>>();
            if !filled.is_empty() {
                let direction = all.iter().map(|c| ring_area(c)).sum::<f64>().signum();
                let merge = |filled: &Contours| {
                    let mut rings = overlay(&all, filled, OverlayRule::Union);
                    rings.retain(|c| thick(c, tolerance * 4.));
                    rings
                };
                let pieces = |rings: &Contours| {
                    let outer = |c: &&Vec<_>| ring_area(c) * direction > 0.;
                    rings.iter().filter(outer).count()
                };
                result = merge(&filled);
                // Rounding can leave a slit between a neck and its shape.
                if pieces(&result) > pieces(&back) {
                    result = merge(&offset(&filled, tolerance * 2., tolerance))
                }
                // Every outer ring contains a whole shape, and a circle with the
                // radius of the reach fits into every hole. What is smaller is
                // left over from edges that almost touch.
                let sign = |c: &Vec<[f64; 2]>| ring_area(c);
                let outer = |v: &f64| *v * direction > 0.;
                let shape = all.iter().map(sign).filter(outer).map(f64::abs);
                let shape = shape.fold(f64::INFINITY, f64::min) * 0.9;
                let hole = 3. * settings.reach * settings.reach;
                result.retain(|c| {
                    let v = ring_area(c);
                    v.abs() >= if outer(&v) { shape } else { hole }
                })
            }
        }
        let mut result: Contours = result
            .into_iter()
            .map(|ring| without_spikes(ring, tolerance * 1.5))
            .collect();
        if settings.smooth > 0. {
            result = blend::soften_joins(result, &shapes, settings.smooth, tolerance)
        }
        Self {
            area: polygons(result),
            halo: polygons(halo),
            sources,
            settings: Some(settings),
            draft,
        }
    }
}
/// Merging leaves needles where a neck meets an outline: the path runs along an
/// edge and straight back again.
pub(crate) fn without_spikes(mut ring: Vec<[f64; 2]>, width: f64) -> Vec<[f64; 2]> {
    let turns_back = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        let (u, v) = ((b[0] - a[0], b[1] - a[1]), (c[0] - b[0], c[1] - b[1]));
        let (cross, dot) = (u.0 * v.1 - u.1 * v.0, u.0 * v.0 + u.1 * v.1);
        let (long, short) = (u.0.hypot(u.1), v.0.hypot(v.1));
        let (long, short) = (long.max(short), long.min(short));
        if short < width * 0.01 {
            return true;
        }
        // The way back runs next to the way there.
        dot <= long * short * -0.7 && cross.abs() <= long * width
    };
    let mut k = 0;
    // Removing a tip can uncover the next one, so step back after each.
    while ring.len() > 3 && k < ring.len() {
        let n = ring.len();
        if turns_back(ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]) {
            ring.remove(k);
            k = k.saturating_sub(1)
        } else {
            k += 1
        }
    }
    ring
}
/// Whether a ring is more than a gap between two versions of the same edge.
fn thick(ring: &[[f64; 2]], width: f64) -> bool {
    let next = ring.iter().cycle().skip(1);
    let (mut sum, mut length) = (0., 0.);
    for (a, b) in ring.iter().zip(next) {
        sum += a[0] * b[1] - a[1] * b[0];
        length += (a[0] - b[0]).hypot(a[1] - b[1]);
    }
    sum.abs() > length * width * 0.5
}

/// A reach that connects shapes with these outlines, or fills the corners of a
/// single one.
pub(crate) fn suggest(shapes: &[Contours]) -> f64 {
    let boxes: Vec<_> = shapes
        .iter()
        .filter_map(|c| {
            let points = c
                .iter()
                .flatten()
                .map(|p| Rect::new(p[0], p[1], p[0], p[1]));
            points.reduce(|a, b| a.union(b))
        })
        .collect();
    let sizes = boxes.iter().map(|b| b.width().min(b.height()));
    let small = sizes.fold(f64::INFINITY, f64::min);
    if !small.is_finite() {
        return 0.;
    }
    // Grow a tree from the first shape. Its longest gap has to close.
    let sparse = |c: &Contours| -> Vec<Point> {
        let all: Vec<_> = c.iter().flatten().map(|p| Point::new(p[0], p[1])).collect();
        let step = (all.len() / 200).max(1);
        all.into_iter().step_by(step).collect()
    };
    let shapes: Vec<_> = shapes
        .iter()
        .filter(|c| !c.is_empty())
        .take(60)
        .map(sparse)
        .collect();
    let gap = |a: &[Point], b: &[Point]| {
        let pairs = a.iter().flat_map(|p| b.iter().map(|q| p.distance(*q)));
        pairs.fold(f64::INFINITY, f64::min)
    };
    let mut near: Vec<_> = shapes.iter().map(|s| gap(&shapes[0], s)).collect();
    let mut done = vec![false; shapes.len()];
    done[0] = true;
    let mut longest: f64 = 0.;
    for _ in 1..shapes.len() {
        let k = (0..shapes.len())
            .filter(|&k| !done[k])
            .min_by(|&a, &b| near[a].total_cmp(&near[b]))
            .unwrap();
        done[k] = true;
        longest = longest.max(near[k]);
        for j in 0..shapes.len() {
            if !done[j] {
                near[j] = near[j].min(gap(&shapes[k], &shapes[j]))
            }
        }
    }
    // Far apart, connecting everything would only make one large block.
    let extent = boxes.iter().map(|b| b.area().abs().sqrt());
    (longest * 0.75).min(extent.fold(f64::INFINITY, f64::min)) + small * 0.2
}

/// Replace the many short edges of an area with few curves.
pub(crate) fn trace(area: &BezPath) -> BezPath {
    let b = kurbo::Shape::bounding_box(area);
    let size = b.width().max(b.height());
    let tolerance = (size * 5e-5).clamp(1e-6, 0.02);
    let mut path = BezPath::new();
    for ring in contours(area, tolerance) {
        let ring: Vec<_> = ring.iter().map(|p| Point::new(p[0], p[1])).collect();
        let kept = thin_out(&ring, tolerance * 1.5);
        if kept.len() < 3 {
            continue;
        }
        path.move_to(kept[0]);
        kept[1..].iter().for_each(|&p| path.line_to(p));
        path.close_path()
    }
    let error = 4e-4;
    simplify::Ladder::new(vec![(0, path.clone(), vec![])])
        .and_then(|ladder| ladder.at(ladder.count_within(error))?.pop())
        .unwrap_or(path)
}
/// Drop points that lie on the way between others (Douglas and Peucker).
fn thin_out(ring: &[Point], tolerance: f64) -> Vec<Point> {
    let n = ring.len();
    // Begin at an extreme point, which always belongs to the outline.
    let first = (0..n)
        .min_by(|&a, &b| {
            let key = |k: usize| ring[k].x + ring[k].y * 1e-3;
            key(a).total_cmp(&key(b))
        })
        .unwrap_or(0);
    let at = |k: usize| ring[(first + k) % n];
    let far = (0..n)
        .max_by(|&a, &b| at(a).distance(at(0)).total_cmp(&at(b).distance(at(0))))
        .unwrap_or(0);
    let mut keep = vec![false; n + 1];
    keep[0] = true;
    keep[far] = true;
    let mut spans = vec![(0, far), (far, n)];
    while let Some((a, b)) = spans.pop() {
        let line = kurbo::Line::new(at(a), at(b));
        let worst = (a + 1..b)
            .map(|k| {
                use kurbo::ParamCurveNearest;
                (k, line.nearest(at(k), 1e-9).distance_sq.sqrt())
            })
            .max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((k, d)) = worst
            && d > tolerance
        {
            keep[k] = true;
            spans.extend([(a, k), (k, b)])
        }
    }
    (0..n).filter(|&k| keep[k]).map(at).collect()
}

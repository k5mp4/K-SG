use super::*;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::{simplify::SimplifyShape, single::SingleFloatOverlay},
};
use kurbo::{ParamCurve, ParamCurveDeriv, PathSeg, Shape};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum Channel {
    Fill,
    Stroke,
}
impl Channel {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fill => "Fill",
            Self::Stroke => "Stroke",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operation {
    Union,
    Subtract,
    Intersect,
    Xor,
}
impl Operation {
    pub fn name(self) -> &'static str {
        match self {
            Self::Union => "Union",
            Self::Subtract => "Subtract",
            Self::Intersect => "Intersect",
            Self::Xor => "Exclude",
        }
    }
}

/// Side of the outline that carries the line. Open paths always use the center.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    Inside,
    #[default]
    Center,
    Outside,
}
impl Align {
    fn is_center(&self) -> bool {
        *self == Self::Center
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Combination {
    pub channel: Channel,
    pub operation: Operation,
    /// Bottom to top at creation time. The first source owns the result.
    pub sources: Vec<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub fill_alpha: f64,
    pub stroke_alpha: f64,
    pub cap: Cap,
    pub join: Join,
    #[serde(skip_serializing_if = "Align::is_center")]
    pub align: Align,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            fill_alpha: 1.,
            stroke_alpha: 1.,
            cap: Cap::Butt,
            join: Join::Miter,
            align: Align::Center,
        }
    }
}
impl Appearance {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn opacity(self, channel: Channel) -> f64 {
        if channel == Channel::Fill {
            self.fill_alpha
        } else {
            self.stroke_alpha
        }
    }
}
impl Item {
    pub fn color(&self, channel: Channel) -> Option<u32> {
        if channel == Channel::Fill {
            self.fill
        } else {
            self.stroke
        }
    }
    /// Whether the renderer needs an area because its own lines cannot match the style.
    pub(crate) fn outlined(&self, path: &BezPath) -> bool {
        self.stroke.is_some()
            && (self.appearance.cap != Cap::Butt
                || self.appearance.join != Join::Miter
                || self.line_side(path) != Align::Center)
    }
    /// The side in effect for this geometry.
    pub(crate) fn line_side(&self, path: &BezPath) -> Align {
        if self.appearance.align == Align::Center || !all_closed(path) {
            Align::Center
        } else {
            self.appearance.align
        }
    }
    /// Farthest paint from the outline, before miter tips.
    pub(crate) fn line_reach(&self, path: &BezPath) -> f64 {
        match self.line_side(path) {
            _ if self.stroke.is_none() => 0.,
            Align::Center => self.width * 0.5,
            Align::Inside => 0.,
            Align::Outside => self.width,
        }
    }
}

impl Document {
    pub(crate) fn validate_combinations(&self) -> Result<(), String> {
        if self.combinations.is_empty() {
            return Ok(());
        }
        let entries: std::collections::HashMap<_, _> = self.items().map(|i| (i.id, i)).collect();
        let mut used = HashSet::new();
        for fx in &self.combinations {
            if fx.sources.len() < 2 {
                return Err("Pathfinder には図形が2つ必要です".into());
            }
            let mut parent = None;
            for id in &fx.sources {
                let Some(i) = entries.get(id) else {
                    return Err("Pathfinder の元の図形がありません".into());
                };
                if i.kind.frame()
                    || *parent.get_or_insert(i.parent) != i.parent
                    || !used.insert((fx.channel, *id))
                {
                    return Err("Pathfinder の設定が正しくありません".into());
                }
            }
        }
        Ok(())
    }
    pub(crate) fn unlink(&mut self, ids: &HashSet<Id>) {
        self.combinations
            .retain(|fx| !fx.sources.iter().any(|id| ids.contains(id)));
    }
}

/// An open contour has no inside for its line.
pub fn all_closed(path: &BezPath) -> bool {
    let mut open = false;
    for el in path.elements() {
        match el {
            PathEl::MoveTo(_) if open => return false,
            PathEl::MoveTo(_) | PathEl::ClosePath => open = false,
            _ => open = true,
        }
    }
    !open
}

pub(crate) type Contours = Vec<Vec<[f64; 2]>>;
pub(crate) fn overlay(a: &Contours, b: &Contours, rule: OverlayRule) -> Contours {
    a.overlay(b, rule, FillRule::EvenOdd)
        .into_iter()
        .flatten()
        .collect()
}
pub(crate) fn fill_tolerance(i: &Item) -> f64 {
    (i.rect.width().min(i.rect.height()) * 0.0005).clamp(0.00001, 0.04)
}
/// The inside of a mask, ready to be used for many shapes.
pub(crate) struct Clip(Contours);
impl Clip {
    pub fn new(i: &Item, path: &BezPath) -> Self {
        Self(contours(path, fill_tolerance(i)))
    }
}
/// The part of an item's area inside of all masks.
pub(crate) fn clip<'a>(i: &Item, area: &BezPath, masks: impl Iterator<Item = &'a Clip>) -> BezPath {
    let result = masks.fold(contours(area, fill_tolerance(i)), |a, mask| {
        if a.is_empty() || mask.0.is_empty() {
            return vec![];
        }
        a.overlay(&mask.0, OverlayRule::Intersect, FillRule::EvenOdd)
            .into_iter()
            .flatten()
            .collect()
    });
    polygons(result)
}
pub(crate) fn contours(path: &BezPath, tolerance: f64) -> Contours {
    let mut result = Vec::new();
    let mut contour = Vec::new();
    kurbo::flatten(path.iter(), tolerance, |el| {
        if matches!(el, PathEl::MoveTo(_) | PathEl::ClosePath) {
            if contour.len() >= 3 {
                result.push(std::mem::take(&mut contour))
            } else {
                contour.clear()
            }
        }
        if let Some(p) = el.end_point() {
            contour.push([p.x, p.y]);
        }
    });
    if contour.len() >= 3 {
        result.push(contour)
    }
    result
}
pub(crate) fn polygons(data: Contours) -> BezPath {
    let mut path = BezPath::new();
    for pts in data {
        if pts.len() < 3 {
            continue;
        }
        path.move_to((pts[0][0], pts[0][1]));
        for [x, y] in &pts[1..] {
            path.line_to((*x, *y))
        }
        path.close_path();
    }
    path
}
/// Areas that together cover the line on both sides of the outline. Each one
/// follows the nonzero rule on its own.
fn stroke_pieces(i: &Item, path: &BezPath, tol: f64) -> Vec<BezPath> {
    let side = i.line_side(path);
    let width = if side == Align::Center {
        i.width
    } else {
        i.width * 2.
    };
    let style = kurbo::Stroke::new(width)
        .with_caps(i.appearance.cap)
        .with_join(i.appearance.join)
        .with_miter_limit(4.);
    let expand = |path: &BezPath, style: &kurbo::Stroke| {
        kurbo::stroke(path.iter(), style, &Default::default(), tol)
    };
    let mut pieces = vec![expand(path, &style)];
    // Where a curve is tighter than the line, its inner side turns over and
    // cancels paint. Cover short parts of such curves separately.
    let plain = kurbo::Stroke::new(width).with_caps(Cap::Butt);
    for seg in path.segments() {
        if matches!(seg, PathSeg::Line(_)) || !tighter(&seg, width * 0.5) {
            continue;
        }
        for k in 0..4 {
            let part = seg.subsegment(k as f64 / 4.0..(k + 1) as f64 / 4.);
            pieces.push(expand(
                &BezPath::from_path_segments([part].into_iter()),
                &plain,
            ));
        }
    }
    pieces.retain(|p| !p.is_empty());
    pieces
}
fn tighter(seg: &PathSeg, radius: f64) -> bool {
    let c = seg.to_cubic();
    let (d, dd) = (c.deriv(), c.deriv().deriv());
    (0..=32).any(|k| {
        let t = k as f64 / 32.;
        let (v, a) = (d.eval(t).to_vec2(), dd.eval(t).to_vec2());
        v.cross(a).abs() * radius > v.hypot().powi(3)
    })
}
fn stroke_tolerance(i: &Item) -> f64 {
    (i.width * 0.01).clamp(0.0001, 0.04)
}
pub(crate) fn stroke_contours(i: &Item, path: &BezPath) -> Contours {
    stroke_area(i, path)
}
fn stroke_area(i: &Item, path: &BezPath) -> Contours {
    if i.width <= 0. {
        return vec![];
    }
    let tol = stroke_tolerance(i);
    let simple = |data: Contours, rule| -> Contours {
        if data.is_empty() {
            return data;
        }
        data.simplify_shape(rule).into_iter().flatten().collect()
    };
    let mut parts: Vec<_> = stroke_pieces(i, path, tol)
        .iter()
        .map(|p| simple(contours(p, tol), FillRule::NonZero))
        .collect();
    let area = if parts.len() == 1 {
        parts.remove(0)
    } else {
        simple(parts.concat(), FillRule::NonZero)
    };
    let rule = match i.line_side(path) {
        Align::Center => return area,
        Align::Inside => OverlayRule::Intersect,
        Align::Outside => OverlayRule::Difference,
    };
    if area.is_empty() {
        return area;
    }
    // The shared edge should follow the fill closely.
    area.overlay(&contours(path, tol * 0.25), rule, FillRule::EvenOdd)
        .into_iter()
        .flatten()
        .collect()
}
/// The painted line as an editable outline. Curves are kept where the exact
/// result can be traced, and checked against the polygons used for drawing.
pub(crate) fn stroke_shape(i: &Item, path: &BezPath) -> BezPath {
    let area = stroke_area(i, path);
    if area.is_empty() {
        return BezPath::new();
    }
    let limit = match i.line_side(path) {
        Align::Center => None,
        side => Some((path, side == Align::Inside)),
    };
    let tol = stroke_tolerance(i);
    let polygon = polygons(area.clone());
    // About one tolerance along the whole border.
    let slack = polygon.perimeter(tol) * tol;
    let matches = |shape: &BezPath, slack: f64| {
        let other = contours(shape, tol);
        !other.is_empty()
            && polygons(
                area.overlay(&other, OverlayRule::Xor, FillRule::EvenOdd)
                    .into_iter()
                    .flatten()
                    .collect(),
            )
            .area()
            .abs()
                <= slack
    };
    let pieces = stroke_pieces(i, path, tol);
    let traced = planar::union(&pieces, limit)
        .map(|shape| tidy(&shape, i.width * tol))
        .filter(|shape| matches(shape, slack));
    // An untangled line is exact already. Others carry many short parts.
    let shape = match traced {
        Some(shape) if pieces.len() == 1 => return shape,
        Some(shape) => shape,
        None => polygon,
    };
    let bounds = shape.bounding_box();
    let error = 3e-4;
    let loose = shape.perimeter(tol) * bounds.width().max(bounds.height()) * error;
    simplify::Ladder::new(vec![(i.id, shape.clone(), vec![])])
        .and_then(|ladder| ladder.at(ladder.count_within(error))?.pop())
        .filter(|fewer| matches(fewer, slack + loose))
        .unwrap_or(shape)
}
/// Drop closed contours below a size and anchors in the middle of straight edges,
/// where an edge of the source and a construction line overlapped.
fn tidy(path: &BezPath, size: f64) -> BezPath {
    let el = path.elements();
    let mut kept = BezPath::new();
    let mut start = 0;
    while start < el.len() {
        let end = (start + 1..el.len())
            .find(|&k| matches!(el[k], PathEl::MoveTo(_)))
            .unwrap_or(el.len());
        let part = BezPath::from_vec(el[start..end].to_vec());
        start = end;
        if part.area().abs() <= size {
            continue;
        }
        let mut segs: Vec<_> = part.segments().collect();
        let joined = |a: &PathSeg, b: &PathSeg| match (a, b) {
            (PathSeg::Line(a), PathSeg::Line(b)) => {
                let (u, v) = (a.p1 - a.p0, b.p1 - b.p0);
                (u.dot(v) > 0. && u.cross(v).abs() <= 1e-6 * u.hypot() * v.hypot())
                    .then(|| PathSeg::Line(kurbo::Line::new(a.p0, b.p1)))
            }
            _ => None,
        };
        let mut k = 0;
        while segs.len() > 3 && k < segs.len() {
            let next = (k + 1) % segs.len();
            if let Some(line) = joined(&segs[k], &segs[next]) {
                segs[k] = line;
                segs.remove(next);
                k = k.min(segs.len() - 1);
            } else {
                k += 1
            }
        }
        // Closing the path draws the last line.
        if matches!(segs.last(), Some(PathSeg::Line(_))) {
            segs.pop();
        }
        kept.extend(BezPath::from_path_segments(segs.into_iter()));
        kept.close_path();
    }
    kept
}
pub(crate) fn stroke_outline(i: &Item, path: &BezPath) -> BezPath {
    polygons(stroke_area(i, path))
}
pub(crate) fn combine<'a>(
    fx: &Combination,
    sources: impl Iterator<Item = (&'a Item, &'a BezPath)>,
) -> BezPath {
    let rule = match fx.operation {
        Operation::Union => OverlayRule::Union,
        Operation::Subtract => OverlayRule::Difference,
        Operation::Intersect => OverlayRule::Intersect,
        Operation::Xor => OverlayRule::Xor,
    };
    let result = sources
        .map(|(i, path)| {
            if i.color(fx.channel).is_none() {
                return vec![];
            }
            match fx.channel {
                Channel::Fill => contours(path, fill_tolerance(i)),
                Channel::Stroke => stroke_area(i, path),
            }
        })
        .reduce(|a, b| {
            if a.is_empty() || b.is_empty() {
                return match fx.operation {
                    Operation::Intersect => vec![],
                    Operation::Subtract => a,
                    _ => {
                        if a.is_empty() {
                            b
                        } else {
                            a
                        }
                    }
                };
            }
            a.overlay(&b, rule, FillRule::EvenOdd)
                .into_iter()
                .flatten()
                .collect()
        });
    polygons(result.unwrap_or_default())
}

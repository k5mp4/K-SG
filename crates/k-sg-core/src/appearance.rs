use super::*;
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::{simplify::SimplifyShape, single::SingleFloatOverlay},
};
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
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            fill_alpha: 1.,
            stroke_alpha: 1.,
            cap: Cap::Butt,
            join: Join::Miter,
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
    pub(crate) fn outlined(&self) -> bool {
        self.stroke.is_some()
            && (self.appearance.cap != Cap::Butt || self.appearance.join != Join::Miter)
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
                return Err("Pathfinder needs two shapes".into());
            }
            let mut parent = None;
            for id in &fx.sources {
                let Some(i) = entries.get(id) else {
                    return Err("Missing pathfinder source".into());
                };
                if i.kind.frame()
                    || *parent.get_or_insert(i.parent) != i.parent
                    || !used.insert((fx.channel, *id))
                {
                    return Err("Invalid pathfinder assignment".into());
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

type Contours = Vec<Vec<[f64; 2]>>;
fn contours(path: &BezPath, tolerance: f64) -> Contours {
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
fn polygons(data: Contours) -> BezPath {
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
fn stroke_area(i: &Item, path: &BezPath) -> Contours {
    if i.width <= 0. {
        return vec![];
    }
    let style = kurbo::Stroke::new(i.width)
        .with_caps(i.appearance.cap)
        .with_join(i.appearance.join)
        .with_miter_limit(4.);
    let tol = (i.width * 0.01).clamp(0.0001, 0.04);
    let outline = kurbo::stroke(path.iter(), &style, &Default::default(), tol);
    let data = contours(&outline, tol);
    if data.is_empty() {
        return data;
    }
    data.simplify_shape(FillRule::NonZero)
        .into_iter()
        .flatten()
        .collect()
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
                Channel::Fill => contours(
                    path,
                    (i.rect.width().min(i.rect.height()) * 0.0005).clamp(0.00001, 0.04),
                ),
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

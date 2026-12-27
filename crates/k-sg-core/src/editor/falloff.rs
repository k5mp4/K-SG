//! Proportional editing: anchors near the moved ones along the outline follow,
//! less and less with their distance.
use super::*;
use kurbo::{ParamCurve, ParamCurveArclen, PathSeg};

/// Distances from the moved anchors, measured once on the unchanged outline.
pub(super) struct Falloff {
    src: BezPath,
    /// By path element. Infinite for elements that do not follow.
    distance: Vec<f64>,
    spans: Vec<Span>,
    /// Range that includes the direct neighbors of all moved anchors.
    auto: f64,
}
/// A path element between two anchors.
struct Span {
    element: usize,
    from: usize,
    to: usize,
    length: f64,
}
/// What the canvas shows of the current range.
#[derive(Clone, Debug)]
pub struct Influence {
    pub range: f64,
    /// Anchors that follow, and by which part of the movement.
    pub anchors: Vec<(Point, f64)>,
    /// The part of the outline within the range.
    pub outline: BezPath,
}

fn spans(path: &BezPath) -> Vec<Span> {
    let el = path.elements();
    let mut result: Vec<Span> = Vec::new();
    let (mut first, mut last) = (0, 0);
    for (i, e) in el.iter().enumerate() {
        if let PathEl::MoveTo(_) = e {
            (first, last) = (i, i);
            continue;
        }
        let closing = *e == PathEl::ClosePath;
        // The end of a closed contour may repeat its first anchor.
        let joined = matches!(el.get(i + 1), Some(PathEl::ClosePath))
            && e.end_point() == el[first].end_point();
        if closing && last == first {
            continue;
        }
        let to = if closing || joined { first } else { i };
        let length = path.get_seg(i).map_or(0., |s| s.arclen(1e-3));
        result.push(Span {
            element: i,
            from: last,
            to,
            length,
        });
        last = to;
    }
    result
}
fn distances(spans: &[Span], n: usize, sources: &[usize]) -> Vec<f64> {
    let mut d = vec![f64::INFINITY; n];
    for &k in sources.iter().filter(|&&k| k < n) {
        d[k] = 0.
    }
    // Spans follow the outline, so twice around is enough for a closed one.
    for _ in 0..2 {
        for s in spans {
            d[s.to] = d[s.to].min(d[s.from] + s.length)
        }
        for s in spans.iter().rev() {
            d[s.from] = d[s.from].min(d[s.to] + s.length)
        }
    }
    d
}

impl Falloff {
    /// Twins are the anchors that move on the other side of a symmetric outline.
    /// What lies closer to them follows them instead.
    fn new(path: &BezPath, sources: &[usize], twins: &[usize]) -> Self {
        let spans = spans(path);
        let n = path.elements().len();
        let mut distance = distances(&spans, n, sources);
        let mut auto = 0_f64;
        for s in &spans {
            if sources.contains(&s.from) != sources.contains(&s.to) {
                auto = auto.max(2. * s.length)
            }
        }
        if twins != sources {
            let other = distances(&spans, n, twins);
            let total: f64 = spans.iter().map(|s| s.length).sum();
            for (d, other) in distance.iter_mut().zip(other) {
                if other + total * 1e-3 < *d {
                    *d = f64::INFINITY
                }
            }
        }
        Self {
            src: path.clone(),
            distance,
            spans,
            auto,
        }
    }
    fn range(&self, chosen: Option<f64>) -> f64 {
        chosen.unwrap_or(self.auto)
    }
    fn weight(&self, k: usize, range: f64) -> f64 {
        match self.distance[k] {
            0. => 1.,
            d if d < range => {
                let t = 1. - d / range;
                t * t * (3. - 2. * t)
            }
            _ => 0.,
        }
    }
    pub fn apply(&self, chosen: Option<f64>, delta: Vec2) -> BezPath {
        let range = self.range(chosen);
        path_tools::shift_points(&self.src, |k| delta * self.weight(k, range))
    }
    /// The current outline may have moved, but has the same elements.
    fn influence(&self, chosen: Option<f64>, now: &BezPath) -> Influence {
        let range = self.range(chosen);
        let anchors = (0..self.distance.len())
            .filter(|&k| self.distance[k] > 0.)
            .map(|k| (k, self.weight(k, range)))
            .filter(|v| v.1 > 0.)
            .filter_map(|(k, w)| Some((now.elements().get(k)?.end_point()?, w)))
            .collect();
        let mut outline = BezPath::new();
        let mut add = |seg: PathSeg, a: f64, b: f64| {
            let part = seg.subsegment(a..b);
            outline.move_to(part.start());
            outline.push(part.as_path_el());
        };
        for s in &self.spans {
            let (Some(old), Some(new)) = (self.src.get_seg(s.element), now.get_seg(s.element))
            else {
                continue;
            };
            let ahead = (range - self.distance[s.from]).max(0.);
            let back = (range - self.distance[s.to]).max(0.);
            if ahead + back >= s.length {
                add(new, 0., 1.);
                continue;
            }
            if ahead > 0. {
                add(new, 0., old.inv_arclen(ahead, 1e-3))
            }
            if back > 0. {
                add(new, old.inv_arclen(s.length - back, 1e-3), 1.)
            }
        }
        Influence {
            range,
            anchors,
            outline,
        }
    }
}

impl Editor {
    /// None while proportional editing is off. Needs current symmetry links.
    pub(super) fn falloff(&self, path: &BezPath, anchors: &[usize]) -> Option<Falloff> {
        if !self.proportional || anchors.is_empty() {
            return None;
        }
        let mut twins: Vec<_> = anchors
            .iter()
            .map(|&k| self.twin_anchor(k).unwrap_or(k))
            .collect();
        twins.sort_unstable();
        // Both sides were chosen by hand, so the symmetry does not take part.
        if twins
            .iter()
            .any(|k| anchors.contains(k) && self.twin_anchor(*k).is_some())
        {
            twins = anchors.to_vec()
        }
        Some(Falloff::new(path, anchors, &twins))
    }
    /// Whether the current drag takes neighboring anchors along.
    pub fn proportional_drag(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.falloff.is_some())
    }
    /// What follows the current drag, or would follow the hovered or else the
    /// selected anchors.
    pub fn influence(&self, hover: Option<usize>) -> Option<Influence> {
        let path = &self.eval(self.curve_id()?).path;
        if let Some(d) = &self.drag {
            return Some(d.falloff.as_ref()?.influence(self.range, path));
        }
        let single;
        let anchors = match hover {
            Some(k) if !self.points.contains(&k) => {
                single = [k];
                &single[..]
            }
            _ => &self.points,
        };
        Some(self.falloff(path, anchors)?.influence(self.range, path))
    }
    /// Widen or narrow the range. A running drag shows it with the next movement.
    pub fn scale_range(&mut self, factor: f64) {
        let Some(id) = self.curve_id() else { return };
        let r = self.drag.as_ref().map_or(self.eval(id).rect, |d| d.bounds);
        let side = r.width().max(r.height());
        let auto = match &self.drag {
            Some(d) => d.falloff.as_ref().map(|f| f.auto),
            None => self
                .falloff(&self.eval(id).path, &self.points)
                .map(|f| f.auto),
        };
        let old = self.range.or(auto).filter(|&v| v > 0.).unwrap_or(side / 2.);
        if factor.is_finite() && factor > 0. {
            self.range = Some((old * factor).clamp(side * 0.01, side * 10.))
        }
    }
}

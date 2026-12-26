//! World-space pen drafts and direct edits. Element indices live only for one edit.
use super::*;
use PathEl::*;
use kurbo::{Affine, ParamCurveNearest, Shape};

pub(crate) fn normalize_path(path: &BezPath) -> Option<(Kind, Rect)> {
    if !path.is_finite() || path.segments().next().is_none() {
        return None;
    }
    let mut r = path.bounding_box();
    // Retain editable horizontal and vertical lines without scaling by zero.
    r.x1 = r.x1.max(r.x0 + 0.001);
    r.y1 = r.y1.max(r.y0 + 0.001);
    if !valid_rect(r) {
        return None;
    }
    let local = Affine::scale_non_uniform(r.width().recip(), r.height().recip())
        * Affine::translate(-r.origin().to_vec2())
        * path;
    let kind = Kind::Path(local);
    kind.valid().then_some((kind, r))
}

#[derive(Clone, Copy, Debug)]
pub struct PenNode {
    pub point: Point,
    pub tangent: Vec2,
}
#[derive(Default)]
pub struct Pen {
    nodes: Vec<PenNode>,
    undone: Vec<PenNode>,
    pressing: bool,
}
impl Pen {
    pub fn nodes(&self) -> &[PenNode] {
        &self.nodes
    }
    pub fn active(&self) -> bool {
        !self.nodes.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
    pub fn pressing(&self) -> bool {
        self.pressing
    }
    /// A closed path has a fill and no stroke. Reject a single straight edge.
    pub fn can_close(&self) -> bool {
        match self.nodes.as_slice() {
            [] | [_] => false,
            [a, b] => {
                let chord = b.point - a.point;
                [a.tangent, b.tangent]
                    .iter()
                    .any(|t| chord.cross(*t).abs() > 1e-9)
            }
            _ => true,
        }
    }
    pub fn closes(&self, p: Point, zoom: f64) -> bool {
        self.nodes.len() >= 2 && p.distance(self.nodes[0].point) * zoom <= 8.
    }
    pub fn push(&mut self, point: Point) {
        if !point.is_finite()
            || self
                .nodes
                .last()
                .is_some_and(|n| n.point.distance(point) < 1e-6)
        {
            return;
        }
        self.undone.clear();
        self.nodes.push(PenNode {
            point,
            tangent: Vec2::ZERO,
        });
        self.pressing = true;
    }
    pub fn drag(&mut self, p: Point, zoom: f64, constrain: bool) {
        if self.pressing
            && p.is_finite()
            && let Some(last) = self.nodes.last_mut()
        {
            let mut v = p - last.point;
            if v.hypot() * zoom < 2. {
                v = Vec2::ZERO
            } else if constrain {
                let step = std::f64::consts::FRAC_PI_4;
                let a = (v.y.atan2(v.x) / step).round() * step;
                v = Vec2::new(a.cos(), a.sin()) * v.hypot();
            }
            last.tangent = v;
        }
    }
    pub fn release(&mut self) {
        self.pressing = false
    }
    pub fn undo(&mut self) -> bool {
        self.release();
        if let Some(n) = self.nodes.pop() {
            self.undone.push(n);
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self) -> bool {
        if let Some(n) = self.undone.pop() {
            self.nodes.push(n);
            true
        } else {
            false
        }
    }
    pub fn path(&self, closed: bool, preview: Option<Point>) -> BezPath {
        let mut path = BezPath::new();
        let Some(&first) = self.nodes.first() else {
            return path;
        };
        path.move_to(first.point);
        let mut last = first;
        let next = if closed {
            Some(first)
        } else {
            preview.map(|point| PenNode {
                point,
                tangent: Vec2::ZERO,
            })
        };
        for b in self.nodes.iter().copied().skip(1).chain(next) {
            if b.tangent == Vec2::ZERO && last.tangent == Vec2::ZERO {
                if !closed || b.point != first.point {
                    path.line_to(b.point)
                }
            } else {
                path.curve_to(last.point + last.tangent, b.point - b.tangent, b.point)
            }
            last = b;
        }
        if closed {
            path.close_path()
        }
        path
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CurveTarget {
    Anchor(usize),
    Control(usize, bool),
    Segment(usize, f64),
}
pub struct CurveHandle {
    pub target: CurveTarget,
    pub at: Point,
    pub origin: Option<Point>,
}

/// How a handle is turned to match another one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relation {
    Parallel,
    Perpendicular,
}
fn arm(path: &BezPath, target: CurveTarget) -> Option<(Point, Vec2)> {
    let h = curve_handles(path)
        .into_iter()
        .find(|h| h.target == target)?;
    let origin = h.origin?;
    Some((origin, h.at - origin))
}
/// Angle between the lines of two handles, from 0 to 90 degrees.
pub fn handle_angle(path: &BezPath, a: CurveTarget, b: CurveTarget) -> Option<f64> {
    let (u, v) = (arm(path, a)?.1, arm(path, b)?.1);
    Some(u.cross(v).abs().atan2(u.dot(v).abs()).to_degrees())
}
/// Whether the other handle of the same anchor points exactly the other way.
fn straight(path: &BezPath, turn: &TangentDrag, target: CurveTarget) -> bool {
    let other = turn.opposite().and_then(|o| arm(path, o));
    let (Some((p, v)), Some((q, w))) = (arm(path, target), other) else {
        return false;
    };
    p.distance(q) < 1e-6 && w.cross(v).atan2(-w.dot(v)).abs() < 2e-3
}
/// Direction in degrees and length of a handle. 0 points right, and positive
/// angles turn clockwise on the screen, up to 180.
pub fn handle_value(path: &BezPath, target: CurveTarget) -> Option<(f64, f64)> {
    let (_, v) = arm(path, target)?;
    // Hide rounding noise, so that a typed value comes back unchanged.
    let tidy = |x: f64| (x * 1e6).round() / 1e6 + 0.;
    let angle = tidy(v.atan2().to_degrees());
    Some((if angle <= -180. { 180. } else { angle }, tidy(v.hypot())))
}
/// The point that a handle belongs to.
pub(crate) fn handle_origin(path: &BezPath, target: CurveTarget) -> Option<Point> {
    arm(path, target).map(|a| a.0)
}
/// The index of the anchor that a handle belongs to.
pub(crate) fn handle_anchor(path: &BezPath, target: CurveTarget) -> Option<usize> {
    arm(path, target)?;
    TangentDrag::begin(path, target, false, 1.).map(|t| t.anchor)
}
/// All handles of the given anchors.
pub(crate) fn handles_of(path: &BezPath, anchors: &[usize]) -> Vec<CurveTarget> {
    curve_handles(path)
        .into_iter()
        .filter(|h| h.origin.is_some())
        .map(|h| h.target)
        .filter(|&t| handle_anchor(path, t).is_some_and(|k| anchors.contains(&k)))
        .collect()
}
/// Move handles by the same distance. A handle straight across an anchor turns
/// along unless it moves by itself. Then its anchor also leaves the locks.
pub(crate) fn move_handles(
    path: &BezPath,
    targets: &[CurveTarget],
    delta: Vec2,
    locks: &mut std::collections::BTreeSet<usize>,
) -> BezPath {
    let mut result = path.clone();
    for &target in targets {
        let Some(mut turn) = TangentDrag::begin(path, target, false, 1.) else {
            continue;
        };
        let both = turn.opposite().is_some_and(|o| targets.contains(&o));
        if both {
            locks.remove(&turn.anchor);
        }
        if both || !straight(path, &turn, target) {
            turn.mode = TangentMode::Independent
        }
        if let Some(new) = turn.apply(&result, delta, false) {
            result = new
        }
    }
    result
}
/// Change the length of handles and keep their direction. Both sides of a
/// locked anchor change together, which keeps the curvature on them equal. The
/// factor may depend on the length.
pub(crate) fn stretch_handles(
    path: &BezPath,
    targets: &[CurveTarget],
    factor: impl Fn(f64) -> f64,
    locks: &std::collections::BTreeSet<usize>,
) -> BezPath {
    let mut all = Vec::new();
    for &target in targets {
        let Some((_, v)) = arm(path, target) else {
            continue;
        };
        let factor = factor(v.hypot());
        all.push((target, factor));
        if let Some(turn) = TangentDrag::begin(path, target, false, 1.)
            && locks.contains(&turn.anchor)
            && let Some(other) = turn.opposite()
            && arm(path, other).is_some()
            && !targets.contains(&other)
        {
            all.push((other, factor))
        }
    }
    let mut result = path.clone();
    for (target, factor) in all {
        let Some((_, v)) = arm(path, target) else {
            continue;
        };
        if let Some(turn) = TangentDrag::begin(path, target, true, 1.)
            && let Some(new) = turn.apply(&result, v * (factor - 1.), false)
        {
            result = new
        }
    }
    result
}
/// Turn handles around their own anchors. A handle straight across an anchor
/// turns along with the first of the two, so a smooth anchor stays smooth. The
/// angle in radians may depend on the direction.
pub(crate) fn turn_handles(
    path: &BezPath,
    targets: &[CurveTarget],
    angle: impl Fn(Vec2) -> f64,
) -> BezPath {
    let mut all: Vec<(CurveTarget, f64)> = Vec::new();
    for &target in targets {
        let Some((_, v)) = arm(path, target).filter(|_| all.iter().all(|a| a.0 != target)) else {
            continue;
        };
        let angle = angle(v);
        all.push((target, angle));
        if let Some(turn) = TangentDrag::begin(path, target, false, 1.)
            && let Some(other) = turn.opposite()
            && all.iter().all(|a| a.0 != other)
            && straight(path, &turn, target)
        {
            all.push((other, angle))
        }
    }
    let mut result = path.clone();
    for (target, angle) in all {
        let Some((_, v)) = arm(path, target) else {
            continue;
        };
        let delta = (kurbo::Affine::rotate(angle) * v.to_point()).to_vec2() - v;
        if let Some(drag) = TangentDrag::begin(&result, target, true, 1.)
            && let Some(new) = drag.apply(&result, delta, false)
        {
            result = new
        }
    }
    result
}
/// Pull all handles of these anchors into them. A curve without handles on
/// both ends becomes a line.
pub(crate) fn retract_handles(path: &BezPath, anchors: &[usize]) -> BezPath {
    let mut result = path.clone();
    for target in handles_of(path, anchors) {
        let CurveTarget::Control(i, second) = target else {
            continue;
        };
        let Some(start) = path.elements()[i - 1].end_point() else {
            continue;
        };
        let e = &mut result.elements_mut()[i];
        if let QuadTo(q, end) = *e {
            *e = CurveTo(start.lerp(q, 2. / 3.), end.lerp(q, 2. / 3.), end)
        }
        if let CurveTo(a, b, end) = *e {
            let (a, b) = if second { (a, end) } else { (start, b) };
            *e = if a.distance(start) < 1e-8 && b.distance(end) < 1e-8 {
                LineTo(end)
            } else {
                CurveTo(a, b, end)
            }
        }
    }
    result
}
/// Turn anchors around a common center together with their handles.
pub(crate) fn turn_anchors(
    path: &BezPath,
    anchors: &[usize],
    center: Point,
    angle: f64,
) -> BezPath {
    let turn = kurbo::Affine::rotate_about(angle, center);
    let handles = handles_of(path, anchors);
    let mut result = path.clone();
    // The two handles of a quadratic share a point. Make them independent.
    for &target in &handles {
        if let CurveTarget::Control(i, _) = target
            && let QuadTo(q, end) = path.elements()[i]
            && let Some(start) = path.elements()[i - 1].end_point()
        {
            result.elements_mut()[i] = CurveTo(start.lerp(q, 2. / 3.), end.lerp(q, 2. / 3.), end)
        }
    }
    for &k in anchors {
        if let Some(p) = path.elements()[k].end_point() {
            result = crate::path_tools::move_points(&result, &[k], turn * p - p)
        }
    }
    turn_handles(&result, &handles, |_| angle)
}
/// Turn a handle to the nearest direction that has the relation to the base.
/// Its length stays. A handle straight across the same anchor turns along.
/// Also returns the anchor.
pub(crate) fn align_handle(
    path: &BezPath,
    base: CurveTarget,
    target: CurveTarget,
    relation: Relation,
) -> Option<(BezPath, usize)> {
    let (_, u) = arm(path, base)?;
    let (origin, v) = arm(path, target)?;
    let mut u = u.normalize();
    if relation == Relation::Perpendicular {
        u = Vec2::new(-u.y, u.x)
    }
    // Between two equally near directions, take the one toward the far end.
    let mut side = u.dot(v) / v.hypot();
    if side.abs() < 1e-6
        && let CurveTarget::Control(i, second) = target
    {
        let far = path.elements()[if second { i - 1 } else { i }].end_point()?;
        side = u.dot(far - origin)
    }
    if side < 0. {
        u = -u
    }
    let mut turn = TangentDrag::begin(path, target, false, 1.)?;
    if turn.opposite() == Some(base) || !straight(path, &turn, target) {
        turn.mode = TangentMode::Independent
    }
    let new = turn.apply(path, u * v.hypot() - v, false)?;
    Some((new, turn.anchor))
}

fn contour(el: &[PathEl], i: usize) -> (usize, usize, bool) {
    let start = el[..=i]
        .iter()
        .rposition(|e| matches!(e, MoveTo(_)))
        .unwrap_or(0);
    let end = el
        .iter()
        .enumerate()
        .skip(start + 1)
        .find(|(_, e)| matches!(e, MoveTo(_) | ClosePath))
        .map_or(el.len(), |(j, _)| j);
    let joined =
        matches!(el.get(end), Some(ClosePath)) && el[start].end_point() == el[end - 1].end_point();
    (start, end - 1, joined)
}
pub fn curve_handles(path: &BezPath) -> Vec<CurveHandle> {
    let mut handles = Vec::new();
    let mut start = Point::ZERO;
    let mut previous = Point::ZERO;
    let mut segments = 0;
    for (i, e) in path.iter().enumerate() {
        if let MoveTo(v) = e {
            start = v;
            segments = 0
        }
        let Some(v) = e.end_point() else { continue };
        let mut control = |at: Point, origin: Point, second: bool| {
            if at.distance(origin) > 1e-8 {
                handles.push(CurveHandle {
                    target: CurveTarget::Control(i, second),
                    at,
                    origin: Some(origin),
                });
            }
        };
        match e {
            CurveTo(a, b, _) => {
                control(a, previous, false);
                control(b, v, true)
            }
            QuadTo(q, _) => {
                // Show the exact cubic equivalents so each end has its own grip.
                control(previous.lerp(q, 2. / 3.), previous, false);
                control(v.lerp(q, 2. / 3.), v, true);
            }
            _ => (),
        }
        let duplicate =
            segments > 0 && v == start && matches!(path.elements().get(i + 1), Some(ClosePath));
        if !duplicate {
            handles.push(CurveHandle {
                target: CurveTarget::Anchor(i),
                at: v,
                origin: None,
            })
        }
        previous = v;
        segments += 1;
    }
    handles
}

pub fn curve_hit(path: &BezPath, p: Point, zoom: f64) -> Option<CurveTarget> {
    let handles = curve_handles(path);
    if let Some(h) = handles
        .iter()
        .filter(|h| h.at.distance(p) * zoom <= 7.)
        .min_by(|a, b| a.at.distance(p).total_cmp(&b.at.distance(p)))
    {
        return Some(h.target);
    }
    (1..path.elements().len())
        .filter_map(|i| {
            let h = path.get_seg(i)?.nearest(p, 0.01 / zoom);
            (h.distance_sq * zoom * zoom <= 36.)
                .then_some((h.distance_sq, CurveTarget::Segment(i, h.t)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, h)| h)
}

pub(crate) fn move_anchor(el: &mut [PathEl], i: usize, delta: Vec2) {
    match &mut el[i] {
        MoveTo(v) | LineTo(v) | QuadTo(_, v) => *v += delta,
        CurveTo(_, b, v) => {
            *v += delta;
            *b += delta
        }
        ClosePath => return,
    }
    if let Some(CurveTo(a, _, _)) = el.get_mut(i + 1) {
        *a += delta
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TangentMode {
    Pull,
    Linked,
    Independent,
}

/// One anchor and its incident spans, fixed at pointer-down. Incoming is
/// control 2 of the preceding span, outgoing is control 1 of the next.
pub(crate) struct TangentDrag {
    pub mode: TangentMode,
    pub anchor: usize,
    center: Point,
    sides: [Option<usize>; 2], // outgoing, incoming
    active: usize,
    threshold: f64,
}

impl TangentDrag {
    pub fn begin(src: &BezPath, target: CurveTarget, alt: bool, zoom: f64) -> Option<Self> {
        let (index, mode, second) = match target {
            CurveTarget::Anchor(i) if alt => (i, TangentMode::Pull, false),
            CurveTarget::Control(i, second) => (
                if second { i } else { i - 1 },
                if alt {
                    TangentMode::Independent
                } else {
                    TangentMode::Linked
                },
                second,
            ),
            _ => return None,
        };
        let el = src.elements();
        let (first, last, joined) = contour(el, index);
        if first == last {
            return None;
        }
        let closed = matches!(el.get(last + 1), Some(ClosePath));
        let anchor = if joined && index == last {
            first
        } else {
            index
        };
        let incoming = if anchor > first {
            Some(anchor)
        } else if joined {
            Some(last)
        } else {
            closed.then_some(last + 1)
        };
        let outgoing = (anchor < last || closed).then_some(anchor + 1);
        Some(Self {
            mode,
            anchor,
            center: el[anchor].end_point()?,
            sides: [outgoing, incoming],
            active: usize::from(second || outgoing.is_none()),
            threshold: 2. / zoom,
        })
    }

    /// Whether this movement is still a click.
    pub fn still(&self, delta: Vec2) -> bool {
        delta.hypot() < self.threshold
    }

    pub fn handle(&self) -> CurveTarget {
        CurveTarget::Control(self.sides[self.active].unwrap(), self.active == 1)
    }

    fn opposite(&self) -> Option<CurveTarget> {
        let side = 1 - self.active;
        Some(CurveTarget::Control(self.sides[side]?, side == 1))
    }

    fn control<'a>(&self, el: &'a mut [PathEl], side: usize) -> Option<&'a mut Point> {
        let CurveTo(a, b, _) = &mut el[self.sides[side]?] else {
            return None;
        };
        Some(if side == 0 { a } else { b })
    }

    pub fn apply(&self, src: &BezPath, delta: Vec2, shift: bool) -> Option<BezPath> {
        if delta == Vec2::ZERO || (self.mode == TangentMode::Pull && delta.hypot() < self.threshold)
        {
            return None;
        }
        let mut el = src.elements().to_vec();
        // Insert the missing return span only if this gesture uses it. The
        // ClosePath itself must remain, including on multi-contour shapes.
        for (side, span) in self.sides.iter().enumerate() {
            let Some(i) = *span else { continue };
            if side != self.active && self.mode == TangentMode::Independent {
                continue;
            }
            let start = el[i - 1].end_point()?;
            match el[i] {
                ClosePath => {
                    let end = if side == 1 {
                        self.center
                    } else {
                        let (first, _, _) = contour(src.elements(), self.anchor);
                        el[first].end_point()?
                    };
                    el.insert(i, CurveTo(start, end, end));
                }
                LineTo(end) => el[i] = CurveTo(start, end, end),
                QuadTo(q, end) => {
                    el[i] = CurveTo(start.lerp(q, 2. / 3.), end.lerp(q, 2. / 3.), end)
                }
                CurveTo(..) => (),
                MoveTo(_) => return None,
            }
        }
        let mut v = delta;
        if self.mode != TangentMode::Pull {
            v += *self.control(&mut el, self.active)? - self.center;
        }
        if shift {
            let step = std::f64::consts::FRAC_PI_4;
            v = Vec2::from_angle((v.atan2() / step).round() * step) * v.hypot();
        }
        *self.control(&mut el, self.active)? = self.center + v;
        let opposite = 1 - self.active;
        if self.mode != TangentMode::Independent
            && v.hypot() > 1e-8
            && let Some(old) = self.control(&mut el, opposite)
        {
            let length = old.distance(self.center);
            let opposing = if self.mode == TangentMode::Pull || length < 1e-8 {
                v
            } else {
                v.normalize() * length
            };
            *old = self.center - opposing;
        }
        Some(BezPath::from_vec(el))
    }
}

pub(crate) fn bend_segment(src: &BezPath, i: usize, t: f64, delta: Vec2) -> BezPath {
    let mut path = src.clone();
    let el = path.elements_mut();
    let Some(seg) = src.get_seg(i) else {
        return path;
    };
    use kurbo::ParamCurve;
    let (a, b) = (seg.start(), seg.end());
    // Elevate lines/quadratics exactly, then move both cubic controls.
    let (u, v) = match el[i] {
        CurveTo(u, v, _) => (u, v),
        QuadTo(q, _) => (a.lerp(q, 2. / 3.), b.lerp(q, 2. / 3.)),
        _ => (a.lerp(b, 1. / 3.), a.lerp(b, 2. / 3.)),
    };
    let t = t.clamp(0.05, 0.95);
    let shift = delta / (3. * t * (1. - t));
    let replacement = CurveTo(u + shift, v + shift, b);
    if el[i] == ClosePath {
        let mut all = el.to_vec();
        all.insert(i, replacement);
        return BezPath::from_vec(all);
    }
    el[i] = replacement;
    path
}

pub(crate) fn split_segment(path: &BezPath, i: usize, t: f64) -> Option<BezPath> {
    use kurbo::ParamCurve;
    if !(0.0001..0.9999).contains(&t) {
        return None;
    }
    let a = path.get_seg(i)?.start();
    let mut el = path.elements().to_vec();
    let (left, right) = match el[i] {
        LineTo(b) => (LineTo(a.lerp(b, t)), LineTo(b)),
        ClosePath => (LineTo(a.lerp(path.get_seg(i)?.end(), t)), ClosePath),
        QuadTo(q, b) => {
            let (l, r) = (a.lerp(q, t), q.lerp(b, t));
            (QuadTo(l, l.lerp(r, t)), QuadTo(r, b))
        }
        CurveTo(u, v, b) => {
            let (l, m, r) = (a.lerp(u, t), u.lerp(v, t), v.lerp(b, t));
            let (x, y) = (l.lerp(m, t), m.lerp(r, t));
            (CurveTo(l, x, x.lerp(y, t)), CurveTo(y, r, b))
        }
        MoveTo(_) => return None,
    };
    el[i] = right;
    el.insert(i, left);
    Some(BezPath::from_vec(el))
}

pub(crate) fn remove_anchor(path: &BezPath, i: usize) -> Option<BezPath> {
    let mut el = path.elements().to_vec();
    el.get(i)?.end_point()?;
    let (first, last, joined) = contour(&el, i);
    let closed = matches!(el.get(last + 1), Some(ClosePath));
    if last - first + 1 - usize::from(joined) <= if closed { 3 } else { 2 } {
        return None;
    }
    if i == first {
        let start = el[first + 1].end_point()?;
        el[first + 1] = MoveTo(start);
        if joined {
            el[last] = LineTo(start)
        }
    }
    el.remove(i);
    Some(BezPath::from_vec(el))
}

/// A corner between straight segments, in document units.
pub(crate) struct LineCorner {
    index: usize,
    point: Point,
    incoming: Vec2,
    outgoing: Vec2,
    turn: f64,
    closing_line: Option<usize>,
    pub max_radius: f64,
}
impl LineCorner {
    pub fn at(path: &BezPath, index: usize) -> Option<Self> {
        let el = path.elements();
        let point = el.get(index)?.end_point()?;
        let (first, last, joined) = contour(el, index);
        let closed = matches!(el.get(last + 1), Some(ClosePath));
        if last <= first || (index == last && joined) {
            return None;
        }
        let mut closing_line = None;
        let prev = match el[index] {
            LineTo(_) => el[index - 1].end_point()?,
            MoveTo(_) if closed && !joined => el[last].end_point()?,
            MoveTo(_) if closed && matches!(el[last], LineTo(_)) => {
                closing_line = Some(last);
                el[last - 1].end_point()?
            }
            _ => return None,
        };
        let next = match el.get(index + 1)? {
            LineTo(p) => *p,
            ClosePath => el[first].end_point()?,
            _ => return None,
        };
        let (a, b) = (point - prev, next - point);
        let available = a.hypot().min(b.hypot()) * 0.5;
        if available < 1e-8 {
            return None;
        }
        let (incoming, outgoing) = (a.normalize(), b.normalize());
        let turn = incoming.dot(outgoing).clamp(-1., 1.).acos();
        if !(1e-5..std::f64::consts::PI - 1e-5).contains(&turn) {
            return None;
        }
        Some(Self {
            index,
            point,
            incoming,
            outgoing,
            turn,
            closing_line,
            max_radius: available / (turn * 0.5).tan(),
        })
    }
    pub fn apply(&self, path: &BezPath, radius: f64) -> BezPath {
        let mut el = path.elements().to_vec();
        let radius = radius.min(self.max_radius);
        let trim = radius * (self.turn * 0.5).tan();
        let length = radius * (4. / 3.) * (self.turn * 0.25).tan();
        let a = self.point - self.incoming * trim;
        let b = self.point + self.outgoing * trim;
        if let Some(i) = self.closing_line {
            el.remove(i);
        }
        el[self.index] = if matches!(el[self.index], MoveTo(_)) {
            MoveTo(a)
        } else {
            LineTo(a)
        };
        el.insert(
            self.index + 1,
            CurveTo(a + self.incoming * length, b - self.outgoing * length, b),
        );
        BezPath::from_vec(el)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RoundGrip {
    pub index: usize,
    pub origin: Point,
    pub axis: Vec2,
    pub radius: f64,
    pub limit: f64,
}
impl RoundGrip {
    pub fn position(self, zoom: f64) -> Point {
        self.origin + self.axis * (19. / zoom + self.radius)
    }
    pub(crate) fn find(path: &BezPath, index: usize) -> Option<Self> {
        let (corner, _, radius) = LineCorner::source(path, index)?;
        Some(Self {
            index,
            origin: corner.point,
            axis: (corner.outgoing - corner.incoming).normalize(),
            radius,
            limit: corner.max_radius,
        })
    }
}
impl LineCorner {
    /// Recover a previous circular fillet only if its tangents intersect at
    /// equal distances and regenerating the arc reproduces both controls.
    pub(crate) fn source(
        path: &BezPath,
        index: usize,
    ) -> Option<(Self, std::borrow::Cow<'_, BezPath>, f64)> {
        use std::borrow::Cow;
        if let Some(corner) = Self::at(path, index) {
            return Some((corner, Cow::Borrowed(path), 0.));
        }
        let el = path.elements();
        let a = el.get(index)?.end_point()?;
        let CurveTo(c, d, b) = *el.get(index + 1)? else {
            return None;
        };
        let u = c - a;
        let v = b - d;
        if u.hypot() < 1e-8 || v.hypot() < 1e-8 {
            return None;
        }
        let (u, v) = (u.normalize(), v.normalize());
        let det = u.cross(v);
        if det.abs() < 1e-6 {
            return None;
        }
        let dist = (b - a).cross(v) / det;
        let other = u.cross(b - a) / det;
        let tolerance = (dist * 1e-6).max(1e-7);
        if dist <= 0. || (dist - other).abs() > tolerance {
            return None;
        }
        let tip = a + u * dist;
        let mut raw = el.to_vec();
        raw[index] = match raw[index] {
            MoveTo(_) => MoveTo(tip),
            LineTo(_) => LineTo(tip),
            _ => return None,
        };
        raw.remove(index + 1);
        let sharp = BezPath::from_vec(raw);
        let mut corner = Self::at(&sharp, index)?;
        let radius = dist / (corner.turn * 0.5).tan();
        if !radius.is_finite() {
            return None;
        }
        // Rounding a neighbor can shorten the shared edge after this arc was
        // made. Allow the existing radius to shrink without a jump on re-grab.
        corner.max_radius = corner.max_radius.max(radius);
        let verify = corner.apply(&sharp, radius);
        let CurveTo(x, y, end) = verify.elements()[index + 1] else {
            return None;
        };
        if c.distance(x) > tolerance || d.distance(y) > tolerance || b.distance(end) > tolerance {
            return None;
        }
        Some((corner, Cow::Owned(sharp), radius))
    }
}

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
            QuadTo(a, _) => control(a, previous, false),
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

pub(crate) fn deform(
    src: &BezPath,
    target: CurveTarget,
    delta: Vec2,
    independent: bool,
) -> BezPath {
    let mut path = src.clone();
    let el = path.elements_mut();
    match target {
        CurveTarget::Anchor(i) => {
            let (first, last, joined) = contour(el, i);
            move_anchor(el, i, delta);
            if joined && i == first && last != first {
                move_anchor(el, last, delta)
            }
        }
        CurveTarget::Control(i, second) => {
            let (first, last, joined) = contour(el, i);
            let anchor = if second { i } else { i - 1 };
            let Some(center) = el[anchor].end_point() else {
                return path;
            };
            let handle = match &mut el[i] {
                QuadTo(a, _) => {
                    *a += delta;
                    return path;
                }
                CurveTo(a, b, _) => {
                    if second {
                        b
                    } else {
                        a
                    }
                }
                _ => return path,
            };
            let old = *handle - center;
            *handle += delta;
            let new = *handle - center;
            // Keep an already smooth junction tangent. Alt breaks the link.
            if !independent && new.hypot() > 1e-8 {
                let other = if second {
                    let j = if i == last && joined {
                        first + 1
                    } else {
                        i + 1
                    };
                    if let Some(CurveTo(a, _, _)) = el.get_mut(j) {
                        Some(a)
                    } else {
                        None
                    }
                } else {
                    let j = if anchor == first && joined {
                        last
                    } else {
                        anchor
                    };
                    if let CurveTo(_, b, _) = &mut el[j] {
                        Some(b)
                    } else {
                        None
                    }
                };
                if let Some(v) = other {
                    let opposite = *v - center;
                    if old.dot(opposite) < 0.
                        && old.cross(opposite).abs() <= 1e-5 * old.hypot() * opposite.hypot()
                    {
                        *v = center - new.normalize() * opposite.hypot()
                    }
                }
            }
        }
        CurveTarget::Segment(i, t) => {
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
            el[i] = replacement
        }
    }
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

#[derive(Clone,Copy,Debug)]
pub struct RoundGrip{
    pub index:usize,
    pub origin:Point,
    pub axis:Vec2,
    pub radius:f64,
    pub limit:f64,
}
impl RoundGrip {
    pub fn position(self,zoom:f64)->Point{
        self.origin+self.axis*(19./zoom+self.radius)
    }
    pub(crate) fn find(path:&BezPath,index:usize)->Option<Self>{
        let (corner,_,radius)=LineCorner::source(path,index)?;
        Some(Self{index,origin:corner.point,axis:(corner.outgoing-corner.incoming).normalize(),
            radius,limit:corner.max_radius})
    }
}
impl LineCorner {
    /// Recover a previous circular fillet only if its tangents intersect at
    /// equal distances and regenerating the arc reproduces both controls.
    pub(crate) fn source(path:&BezPath,index:usize)->Option<(Self,std::borrow::Cow<'_,BezPath>,f64)>{
        use std::borrow::Cow;
        if let Some(corner)=Self::at(path,index){return Some((corner,Cow::Borrowed(path),0.))}
        let el=path.elements();
        let a=el.get(index)?.end_point()?;
        let CurveTo(c,d,b)=*el.get(index+1)? else {return None};
        let u=c-a;
        let v=b-d;
        if u.hypot()<1e-8 || v.hypot()<1e-8 {return None}
        let (u,v)=(u.normalize(),v.normalize());
        let det=u.cross(v);
        if det.abs()<1e-6 {return None}
        let dist=(b-a).cross(v)/det;
        let other=u.cross(b-a)/det;
        let tolerance=(dist*1e-6).max(1e-7);
        if dist<=0. || (dist-other).abs()>tolerance {return None}
        let tip=a+u*dist;
        let mut raw=el.to_vec();
        raw[index]=match raw[index]{MoveTo(_)=>MoveTo(tip),LineTo(_)=>LineTo(tip),_=>return None};
        raw.remove(index+1);
        let sharp=BezPath::from_vec(raw);
        let corner=Self::at(&sharp,index)?;
        let radius=dist/(corner.turn*0.5).tan();
        if !radius.is_finite() || radius>corner.max_radius+tolerance {return None}
        let verify=corner.apply(&sharp,radius);
        let CurveTo(x,y,end)=verify.elements()[index+1] else{return None};
        if c.distance(x)>tolerance || d.distance(y)>tolerance || b.distance(end)>tolerance {return None}
        Some((corner,Cow::Owned(sharp),radius))
    }
}

//! Endpoint geometry and local G2 projections in document coordinates.
use super::*;
use kurbo::PathSeg;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Continuity {
    Corner,
    Tangent,
    Smooth,
    Singular,
}
impl Continuity {
    pub fn name(self) -> &'static str {
        match self {
            Self::Corner => "G0",
            Self::Tangent => "G1",
            Self::Smooth => "G2",
            Self::Singular => "?",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Junction {
    pub index: usize,
    pub at: Point,
    pub continuity: Continuity,
    pub curvature: Option<(f64, f64)>,
    pub angle: Option<f64>,
    pub lockable: bool,
    left: usize,
    right: usize,
}

// Degree elevation gives the exact same curve, so one endpoint formula covers all degrees.
#[derive(Clone, Copy)]
struct Span {
    start: Point,
    a: Point,
    b: Point,
    end: Point,
    line: bool,
}
impl Span {
    fn read(path: &BezPath, i: usize) -> Option<Self> {
        let segment = path.get_seg(i)?;
        let (start, a, b, end) = match segment {
            PathSeg::Line(l) => (
                l.p0,
                l.p0.lerp(l.p1, 1. / 3.),
                l.p1.lerp(l.p0, 1. / 3.),
                l.p1,
            ),
            PathSeg::Quad(q) => (
                q.p0,
                q.p0.lerp(q.p1, 2. / 3.),
                q.p2.lerp(q.p1, 2. / 3.),
                q.p2,
            ),
            PathSeg::Cubic(c) => (c.p0, c.p1, c.p2, c.p3),
        };
        Some(Self {
            start,
            a,
            b,
            end,
            line: matches!(segment, PathSeg::Line(_)),
        })
    }
    fn endpoint(self, end: bool) -> Option<(Vec2, f64)> {
        let (v, a) = if end {
            (
                (self.end - self.b) * 3.,
                ((self.end - self.b) - (self.b - self.a)) * 6.,
            )
        } else {
            (
                (self.a - self.start) * 3.,
                ((self.b - self.a) - (self.a - self.start)) * 6.,
            )
        };
        let speed = v.hypot();
        if speed < 1e-9 {
            return None;
        }
        let k = if self.line {
            0.
        } else {
            v.cross(a) / speed.powi(3)
        };
        k.is_finite().then_some((v / speed, k))
    }
}

impl Junction {
    fn read(path: &BezPath, index: usize, left: usize, right: usize) -> Option<Self> {
        let l = Span::read(path, left)?;
        let r = Span::read(path, right)?;
        let mut j = Self {
            index,
            left,
            right,
            at: l.end,
            continuity: Continuity::Singular,
            angle: None,
            curvature: None,
            lockable: left != right && !(l.line && r.line),
        };
        if let (Some((u, k)), Some((v, h))) = (l.endpoint(true), r.endpoint(false)) {
            let angle = u.cross(v).atan2(u.dot(v)).abs().to_degrees();
            let scale = l
                .start
                .distance(l.end)
                .min(r.start.distance(r.end))
                .max(1e-6);
            j.angle = Some(angle);
            j.curvature = Some((k, h));
            j.continuity = if angle > 0.1 {
                Continuity::Corner
            } else if (k - h).abs() > 0.001 * k.abs().max(h.abs()) + 1e-6 / scale {
                Continuity::Tangent
            } else {
                Continuity::Smooth
            };
        }
        Some(j)
    }
    fn project(self, path: &mut BezPath) {
        let Some(l) = Span::read(path, self.left) else {
            return;
        };
        let Some(r) = Span::read(path, self.right) else {
            return;
        };
        let p = l.end;
        let el = path.elements_mut();
        // A straight neighbor fixes both the direction and zero signed curvature.
        if l.line || r.line {
            let line = if l.line { l } else { r };
            let axis = line.end - line.start;
            if axis.hypot() < 1e-9 {
                return;
            }
            let u = axis.normalize();
            if l.line {
                let d = (r.a - p).hypot().max(p.distance(r.end) / 12.);
                let far = (r.b - p).dot(u).max(1.1 * d);
                el[self.right] = PathEl::CurveTo(p + u * d, p + u * far, r.end);
            } else {
                let d = (p - l.b).hypot().max(p.distance(l.start) / 12.);
                let far = (p - l.a).dot(u).max(1.1 * d);
                el[self.left] = PathEl::CurveTo(p - u * far, p - u * d, p);
            }
            return;
        }
        // At a cubic endpoint k = 2/3 cross(unit_tangent, far_control - p) / length².
        // Rotate the two attached handles as a pair, leaving the other ends fixed.
        let incoming = p - l.b;
        let outgoing = r.a - p;
        let length = |v: Vec2, chord: f64| {
            if v.hypot() > 1e-8 {
                v.hypot()
            } else {
                chord / 3.
            }
        };
        let a = length(incoming, p.distance(l.start));
        let b = length(outgoing, p.distance(r.end));
        if a.min(b) < 1e-9 {
            return;
        }
        let mut preferred = incoming / a + outgoing / b;
        if preferred.hypot() < 1e-7 {
            preferred = r.end - l.start
        }
        let direction = (r.b - p) / (b * b) - (l.a - p) / (a * a);
        let mut u = if direction.hypot() > 1e-12 {
            direction
        } else {
            preferred
        };
        if u.hypot() < 1e-12 {
            return;
        }
        if u.dot(preferred) < 0. {
            u = -u
        }
        u = u.normalize();
        el[self.left] = PathEl::CurveTo(l.a, p - u * a, p);
        el[self.right] = PathEl::CurveTo(p + u * b, r.b, r.end);
    }
}

/// Open endpoints have no neighbor. A closed seam can be explicit or a ClosePath edge.
pub fn junctions(path: &BezPath) -> Vec<Junction> {
    let mut result = Vec::new();
    let mut start = 0;
    let el = path.elements();
    for (i, e) in el.iter().enumerate() {
        match e {
            PathEl::MoveTo(_) => start = i,
            PathEl::ClosePath if i > start + 1 => {
                let last = i - 1;
                let explicit = el[last].end_point() == el[start].end_point();
                if !explicit && let Some(j) = Junction::read(path, last, last, i) {
                    result.push(j)
                }
                if let Some(j) =
                    Junction::read(path, start, if explicit { last } else { i }, start + 1)
                {
                    result.push(j)
                }
            }
            PathEl::ClosePath => (),
            _ if i > start + 1 => {
                if let Some(j) = Junction::read(path, i - 1, i - 1, i) {
                    result.push(j)
                }
            }
            _ => (),
        }
    }
    result
}

pub(crate) fn constrain(path: &mut BezPath, locked: &BTreeSet<usize>) {
    if locked.is_empty() {
        return;
    }
    let joints: Vec<_> = junctions(path)
        .into_iter()
        .filter(|j| locked.contains(&j.index) && j.lockable)
        .collect();
    // Adjacent locks share a control polygon. Bound the local iteration count,
    // and let the UI expose residual conflicts rather than declaring success.
    let original = path.clone();
    for _ in 0..24 {
        let mut changed = false;
        for j in &joints {
            if let Some(now) = Junction::read(path, j.index, j.left, j.right)
                && now.continuity != Continuity::Smooth
            {
                now.project(path);
                changed = true;
            }
        }
        if !changed {
            return;
        }
    }
    // A cubic between two parallel, offset lines cannot have zero curvature
    // and match both lines at its endpoints. Roll back only the affected
    // chain of shared controls. User-edited anchors and independent fits stay.
    let mut pending = Vec::new();
    let mut neighbors = vec![Vec::new(); path.elements().len()];
    for j in &joints {
        if let Some(now) = Junction::read(path, j.index, j.left, j.right)
            && now.continuity != Continuity::Smooth
        {
            pending.extend([j.left, j.right]);
        }
        if !matches!(
            original.elements()[j.left],
            PathEl::LineTo(_) | PathEl::ClosePath
        ) && !matches!(
            original.elements()[j.right],
            PathEl::LineTo(_) | PathEl::ClosePath
        ) {
            neighbors[j.left].push(j.right);
            neighbors[j.right].push(j.left);
        }
    }
    while let Some(i) = pending.pop() {
        path.elements_mut()[i] = original.elements()[i];
        pending.append(&mut neighbors[i]);
    }
}

/// Structural edits retain locks only on surviving junctions. Match positions
/// in the same coordinate system, before normalizing the replacement path.
pub(crate) fn transfer(anchors: impl Iterator<Item = Point>, path: &BezPath) -> BTreeSet<usize> {
    let mut joints = junctions(path);
    joints.retain(|j| j.lockable);
    joints.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    let mut result = BTreeSet::new();
    for p in anchors {
        let i = joints.partition_point(|j| j.at.x < p.x - 1e-7);
        if let Some(j) = joints[i..]
            .iter()
            .take_while(|j| j.at.x <= p.x + 1e-7)
            .find(|j| j.at.distance(p) < 1e-7 && !result.contains(&j.index))
        {
            result.insert(j.index);
        }
    }
    result
}

//! What an anchor keeps while its handles, or the points beside it, are edited.
use super::*;
use PathEl::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnchorKind {
    /// Each handle moves alone.
    Corner,
    /// Both handles lie on one line. Their lengths differ.
    Smooth,
    /// Both handles lie on one line and have the same length.
    Symmetric,
    /// Both handles follow the anchors beside this one.
    Auto,
}
impl AnchorKind {
    pub const ALL: [Self; 4] = [Self::Corner, Self::Smooth, Self::Symmetric, Self::Auto];
    pub fn name(self) -> &'static str {
        match self {
            Self::Corner => "Corner",
            Self::Smooth => "Smooth",
            Self::Symmetric => "Symmetric",
            Self::Auto => "Auto",
        }
    }
}
/// By the element of the anchor, like the G2 locks.
pub(crate) type Kinds = BTreeMap<usize, AnchorKind>;

/// Angles and relative lengths closer than this are equal.
const SAME: f64 = 1e-7;

/// An anchor between two spans, given by their elements.
struct Joint {
    at: Point,
    left: usize,
    right: usize,
}
impl Joint {
    fn find(path: &BezPath, k: usize) -> Option<Self> {
        let turn = TangentDrag::begin(path, CurveTarget::Anchor(k), true, 1.)?;
        let [right, left] = turn.spans();
        Some(Self {
            at: path.elements()[k].end_point()?,
            left: left?,
            right: right?,
        })
    }
    /// Incoming and outgoing handle, measured from the anchor. None next to a
    /// line.
    fn arms(&self, path: &BezPath) -> [Option<Vec2>; 2] {
        let el = path.elements();
        let arm = |i: usize, second: bool| {
            let end = el[i].end_point();
            let p = match (el[i], second) {
                (CurveTo(a, _, _), false) => a,
                (CurveTo(_, b, _), true) => b,
                (QuadTo(q, _), false) => el[i - 1].end_point()?.lerp(q, 2. / 3.),
                (QuadTo(q, _), true) => end?.lerp(q, 2. / 3.),
                _ => return None,
            };
            Some(p - self.at).filter(|v| v.hypot() > 1e-8)
        };
        [arm(self.left, true), arm(self.right, false)]
    }
    /// The anchors on both sides, seen from this one.
    fn beside(&self, path: &BezPath) -> Option<[Vec2; 2]> {
        let el = path.elements();
        let start = el[self.left - 1].end_point()?;
        let end = match el[self.right] {
            ClosePath => path.get_seg(self.right)?.to_cubic().p3,
            e => e.end_point()?,
        };
        Some([start - self.at, end - self.at])
    }
    /// Place both handles. A line without its own element stays as it is.
    fn set(&self, path: &mut BezPath, arms: [Vec2; 2]) {
        for (i, second, v) in [(self.left, true, arms[0]), (self.right, false, arms[1])] {
            let Some(start) = path.elements()[i - 1].end_point() else {
                continue;
            };
            let e = &mut path.elements_mut()[i];
            match *e {
                LineTo(end) => *e = CurveTo(start, end, end),
                QuadTo(q, end) => *e = CurveTo(start.lerp(q, 2. / 3.), end.lerp(q, 2. / 3.), end),
                _ => (),
            }
            if let CurveTo(a, b, _) = e {
                *(if second { b } else { a }) = self.at + v
            }
        }
    }
    /// Along the line between the neighbors, a third of the way to each.
    fn auto(&self, path: &BezPath) -> Option<[Vec2; 2]> {
        let [a, b] = self.beside(path)?;
        let along = b - a;
        let along = if along.hypot() > 1e-9 {
            along.normalize()
        } else {
            // Both neighbors lie on the same side.
            Vec2::new(-a.y, a.x) / a.hypot().max(1e-9)
        };
        Some([along * (-a.hypot() / 3.), along * (b.hypot() / 3.)])
    }
}
/// How far two handles are from pointing exactly away from each other.
fn bend(a: Vec2, b: Vec2) -> f64 {
    a.cross(b).atan2(-a.dot(b)).abs()
}
/// Even out both handles. The one that was edited leads the other. Without an
/// edit they meet halfway.
fn line_up(old: [Option<Vec2>; 2], new: [Vec2; 2], equal: bool) -> [Vec2; 2] {
    let lengths = new.map(|v| v.hypot());
    let score = |s: usize| match old[s] {
        Some(v) => {
            let turned = v.cross(new[s]).atan2(v.dot(new[s])).abs();
            let grown = (lengths[s] - v.hypot()).abs() / lengths[s].max(v.hypot());
            turned + if equal { grown } else { 0. }
        }
        None => 0.,
    };
    let (a, b) = (score(0), score(1));
    let mut unit = (new[1] / lengths[1] - new[0] / lengths[0]) * 0.5;
    if unit.hypot() < 1e-6 {
        // Both point the same way, so stand across.
        unit = Vec2::new(-new[1].y, new[1].x)
    }
    let mut unit = unit.normalize();
    let mut size = lengths;
    if (a - b).abs() > SAME {
        let lead = usize::from(b > a);
        unit = new[lead] / lengths[lead] * if lead == 1 { 1. } else { -1. };
        if equal {
            size = [lengths[lead]; 2]
        }
    } else if equal {
        size = [(lengths[0] + lengths[1]) * 0.5; 2]
    }
    [unit * -size[0], unit * size[1]]
}

/// Give the anchors what their kinds promise. Handles that already fit are not
/// touched. G2 locks come first, because they decide about the same handles.
pub(crate) fn settle(old: &BezPath, path: &mut BezPath, kinds: &Kinds, locks: &BTreeSet<usize>) {
    for (&k, &kind) in kinds.iter().filter(|(k, _)| !locks.contains(k)) {
        if kind == AnchorKind::Corner {
            continue;
        }
        let Some(joint) = Joint::find(path, k) else {
            continue;
        };
        if kind == AnchorKind::Auto {
            if let Some(arms) = joint.auto(path) {
                joint.set(path, arms)
            }
            continue;
        }
        let [Some(a), Some(b)] = joint.arms(path) else {
            continue;
        };
        let equal = kind == AnchorKind::Symmetric;
        let uneven = (a.hypot() - b.hypot()).abs() > SAME * a.hypot().max(b.hypot());
        if bend(a, b) <= SAME && !(equal && uneven) {
            continue;
        }
        let before = if old.elements().len() == path.elements().len() {
            Joint::find(old, k).map_or([None; 2], |j| j.arms(old))
        } else {
            [None; 2]
        };
        joint.set(path, line_up(before, [a, b], equal));
    }
}
/// Handles for an anchor that becomes smooth but has none, or only one.
pub(crate) fn grow(path: &mut BezPath, k: usize) {
    let Some(joint) = Joint::find(path, k) else {
        return;
    };
    let Some(auto) = joint.auto(path) else { return };
    let arms = match joint.arms(path) {
        [None, None] => auto,
        [Some(a), None] => [a, a * (-auto[1].hypot() / a.hypot())],
        [None, Some(b)] => [b * (-auto[0].hypot() / b.hypot()), b],
        [Some(_), Some(_)] => return,
    };
    joint.set(path, arms)
}
/// Whether both handles point exactly away from each other.
pub(crate) fn straight(path: &BezPath, k: usize) -> bool {
    let arms = Joint::find(path, k).map(|j| j.arms(path));
    matches!(arms, Some([Some(a), Some(b)]) if bend(a, b) < 2e-3)
}
/// Give every closing line an element of its own, so that it can bend without
/// moving the elements behind it. Also returns the new place of each element.
pub(crate) fn close_explicitly(path: &BezPath) -> (BezPath, Vec<usize>) {
    let mut result = BezPath::new();
    let mut places = Vec::new();
    let (mut first, mut last) = (None, None);
    for e in path.iter() {
        match e {
            MoveTo(p) => first = Some(p),
            ClosePath if first != last => {
                if let Some(p) = first {
                    result.line_to(p)
                }
            }
            _ => (),
        }
        last = e.end_point().or(first);
        places.push(result.elements().len());
        result.push(e);
    }
    (result, places)
}
/// Make a crossing smooth again after a part of the outline was turned around
/// it. Both handles take one half of the angle.
pub(crate) fn soften(path: &BezPath, at: Point, angle: f64) -> BezPath {
    let (mut path, _) = close_explicitly(path);
    let wrap = angle.sin().atan2(angle.cos()).abs();
    let joints: Vec<_> = junctions(&path)
        .into_iter()
        .filter(|j| j.at == at)
        .collect();
    for k in joints.into_iter().map(|j| j.index) {
        let Some(joint) = Joint::find(&path, k) else {
            continue;
        };
        let Some(sides) = joint.beside(&path) else {
            continue;
        };
        let arms = joint.arms(&path);
        let [a, b] = [0, 1].map(|s| arms[s].unwrap_or(sides[s] / 3.));
        let turn = (-a).cross(b).atan2((-a).dot(b));
        // A corner that was here before is not the work of the rotation.
        if (turn.abs() - wrap).abs() > 0.02 {
            continue;
        }
        let half = |v: Vec2, s: f64| (kurbo::Affine::rotate(turn * s) * v.to_point()).to_vec2();
        joint.set(&mut path, [half(a, 0.5), half(b, -0.5)]);
    }
    path
}
/// Find anchors by their place in an outline that was put together anew.
pub(crate) fn place(kinds: &[(Point, AnchorKind)], path: &BezPath) -> Kinds {
    let mut result = Kinds::new();
    if kinds.is_empty() {
        return result;
    }
    let joints = junctions(path);
    for &(p, kind) in kinds {
        let here = |j: &&Junction| j.at.distance(p) < 1e-7 && !result.contains_key(&j.index);
        if let Some(j) = joints.iter().find(here) {
            result.insert(j.index, kind);
        }
    }
    result
}

/// Move an anchor along the line between the tips of its handles, until the
/// curvature is the same on both sides. The tips stay, so neighbors do not
/// matter. None at corners, beside lines, and where the curve changes sides.
pub(crate) fn harmonize(path: &mut BezPath, k: usize) -> Option<()> {
    let joint = Joint::find(path, k)?;
    let [Some(a), Some(b)] = joint.arms(path) else {
        return None;
    };
    if joint.left == joint.right || bend(a, b) > 2e-3 {
        return None;
    }
    let far = |i: usize, start: bool| {
        let c = path.get_seg(i)?.to_cubic();
        Some(if start { c.p1 } else { c.p2 })
    };
    let along = b - a;
    let length = along.hypot();
    let side = |p: Point| along.cross(p - joint.at) / length;
    // A curvature is the distance of the far handle over the squared length of
    // the near one.
    let (u, v) = (side(far(joint.left, true)?), side(far(joint.right, false)?));
    if u * v <= 0. || u.abs().min(v.abs()) < 1e-9 * length {
        return None;
    }
    let (u, v) = (u.abs().sqrt(), v.abs().sqrt());
    let tip = joint.at + a;
    let at = tip + along * (u / (u + v));
    if at.distance(joint.at) < 1e-7 * length {
        return None;
    }
    let ends = [tip - at, joint.at + b - at];
    // The anchor alone moves. A closed seam has its position in two elements.
    let old = joint.at;
    let el = path.elements_mut();
    for i in [joint.left, joint.right - 1] {
        match &mut el[i] {
            MoveTo(p) | LineTo(p) | QuadTo(_, p) | CurveTo(_, _, p) if *p == old => *p = at,
            _ => (),
        }
    }
    Joint { at, ..joint }.set(path, ends);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closing_line_gets_its_own_element() {
        let path = BezPath::from_svg("M0 0 L10 0 L10 10 Z M20 0 L30 0 L20 10 L20 0 Z").unwrap();
        let (new, places) = close_explicitly(&path);
        assert_eq!(new.elements().len(), path.elements().len() + 1);
        assert_eq!(new.elements()[3], LineTo(Point::ZERO));
        assert_eq!(places[..5], [0, 1, 2, 4, 5]);
        assert_eq!(close_explicitly(&new).0, new);
    }
    #[test]
    fn the_edited_handle_leads() {
        let old = [Some(Vec2::new(-10., 0.)), Some(Vec2::new(20., 0.))];
        let new = [Vec2::new(-10., 0.), Vec2::new(0., 30.)];
        let [a, b] = line_up(old, new, false);
        assert!((a - Vec2::new(0., -10.)).hypot() < 1e-9 && b == Vec2::new(0., 30.));
        let [a, _] = line_up(old, new, true);
        assert!((a - Vec2::new(0., -30.)).hypot() < 1e-9);
    }
}

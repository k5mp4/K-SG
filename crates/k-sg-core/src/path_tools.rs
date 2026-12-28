use super::*;
use PathEl::*;
use kurbo::{ParamCurve, PathSeg};

pub(crate) fn move_points(src: &BezPath, indices: &[usize], delta: Vec2) -> BezPath {
    shift_points(src, |k| {
        if indices.binary_search(&k).is_ok() {
            delta
        } else {
            Vec2::ZERO
        }
    })
}
/// Move each anchor, with its handles, by its own distance.
pub(crate) fn shift_points(src: &BezPath, delta: impl Fn(usize) -> Vec2) -> BezPath {
    let mut path = src.clone();
    let el = path.elements_mut();
    let mut first = 0;
    let mut start = None;
    for (index, e) in src.iter().enumerate() {
        if let MoveTo(p) = e {
            first = index;
            start = Some(p)
        }
        if e == ClosePath {
            continue;
        }
        let joined = index != first
            && e.end_point() == start
            && matches!(src.elements().get(index + 1), Some(ClosePath));
        let v = delta(if joined { first } else { index });
        if v != Vec2::ZERO {
            crate::curve::move_anchor(el, index, v);
        }
    }
    path
}

pub(crate) fn endpoints(p: &BezPath) -> Option<[Point; 2]> {
    let el = p.elements();
    if el.len() < 2 || el[1..].iter().any(|e| matches!(e, MoveTo(_) | ClosePath)) {
        return None;
    }
    Some([el[0].end_point()?, el.last()?.end_point()?])
}
pub(crate) fn connect(a: &BezPath, b: &BezPath, reverse: Option<(bool, bool)>) -> Option<BezPath> {
    let ends = endpoints(a)?;
    let starts = endpoints(b)?;
    let mut pair = (1, 0);
    let mut distance = f64::INFINITY;
    for i in [1, 0] {
        for j in [0, 1] {
            let d = ends[i].distance(starts[j]);
            if d < distance {
                distance = d;
                pair = (i, j)
            }
        }
    }
    if let Some((ra, rb)) = reverse {
        pair = (usize::from(!ra), usize::from(rb));
        distance = ends[pair.0].distance(starts[pair.1]);
    }
    let mut result = if pair.0 == 0 {
        a.reverse_subpaths()
    } else {
        a.clone()
    };
    let next = if pair.1 == 1 {
        b.reverse_subpaths()
    } else {
        b.clone()
    };
    if distance > 1e-8 {
        result.line_to(starts[pair.1])
    }
    result.extend(next.iter().skip(1));
    Some(result)
}

/// Sample signed curvature. Separate paths for the teeth and envelope let the
/// renderer use different weights without inserting either into the artwork.
pub fn curvature_comb(src: &BezPath, zoom: f64, gain: f64) -> (BezPath, BezPath) {
    let mut teeth = BezPath::new();
    let mut envelope = BezPath::new();
    let mut budget = 4096usize;
    for seg in src.segments() {
        if budget < 2 {
            break;
        }
        let length = match seg {
            PathSeg::Line(_) => continue,
            PathSeg::Quad(q) => q.p0.distance(q.p1) + q.p1.distance(q.p2),
            PathSeg::Cubic(c) => c.p0.distance(c.p1) + c.p1.distance(c.p2) + c.p2.distance(c.p3),
        };
        let n = (((length * zoom / 9.).ceil() as usize).clamp(3, 80)).min(budget - 1);
        budget -= n + 1;
        let mut drawing = false;
        for j in 0..=n {
            let t = j as f64 / n as f64;
            let (v, a) = match seg {
                PathSeg::Line(_) => unreachable!(),
                PathSeg::Quad(q) => {
                    let (u, w) = (q.p1 - q.p0, q.p2 - q.p1);
                    ((u * (1. - t) + w * t) * 2., (w - u) * 2.)
                }
                PathSeg::Cubic(c) => {
                    let (u, v, w) = (c.p1 - c.p0, c.p2 - c.p1, c.p3 - c.p2);
                    let (l, r) = (u * (1. - t) + v * t, v * (1. - t) + w * t);
                    ((l * (1. - t) + r * t) * 3., (r - l) * 6.)
                }
            };
            let len = v.hypot();
            if len < 1e-9 {
                drawing = false;
                continue;
            }
            let k = v.cross(a) / len.powi(3);
            let point = seg.eval(t);
            let tip = point
                + Vec2::new(v.y, -v.x) / len
                    * ((k * 1100. * gain).clamp(-72., 72.) / zoom.max(0.01));
            if (tip - point).hypot() * zoom > 0.05 {
                teeth.move_to(point);
                teeth.line_to(tip);
            }
            if drawing {
                envelope.line_to(tip)
            } else {
                envelope.move_to(tip);
                drawing = true
            }
        }
    }
    (teeth, envelope)
}

/// Elements of every contour, without a final ClosePath, and whether it has one.
pub(crate) fn contours(path: &BezPath) -> Vec<(std::ops::Range<usize>, bool)> {
    let el = path.elements();
    let starts: Vec<_> = (0..el.len())
        .filter(|&i| matches!(el[i], MoveTo(_)))
        .chain([el.len()])
        .collect();
    starts
        .windows(2)
        .map(|w| {
            let closed = el[w[1] - 1] == ClosePath;
            (w[0]..w[1] - usize::from(closed), closed)
        })
        .collect()
}
/// Both ends of every open contour, as pairs of neighbors.
pub(crate) fn free_ends(path: &BezPath) -> Vec<(usize, Point)> {
    contours(path)
        .into_iter()
        .filter(|(r, closed)| !closed && r.len() > 1)
        .flat_map(|(r, _)| [r.start, r.end - 1])
        .filter_map(|k| Some((k, path.elements()[k].end_point()?)))
        .collect()
}
/// Ends of the open contours that a fill would connect.
pub fn open_gaps(path: &BezPath) -> Vec<(Point, Point)> {
    let ends = free_ends(path);
    let pairs = ends.as_chunks::<2>().0.iter().map(|[a, b]| (b.1, a.1));
    pairs.filter(|(a, b)| a.distance(*b) > 1e-6).collect()
}
/// Cut a closed contour at an anchor. The outline stays, with two ends at the
/// same place. Returns the new index of the first one.
pub(crate) fn open_at(path: &BezPath, k: usize) -> Option<(BezPath, usize)> {
    let el = path.elements();
    let (r, _) = contours(path)
        .into_iter()
        .find(|(r, closed)| *closed && r.contains(&k))?;
    let first = el[r.start].end_point()?;
    let at = el[k].end_point()?;
    let explicit = r.len() > 2 && el[r.end - 1].end_point() == Some(first);
    let mut ring = vec![MoveTo(at)];
    ring.extend_from_slice(&el[k + 1..r.end]);
    if !explicit {
        ring.push(LineTo(first))
    }
    ring.extend_from_slice(&el[r.start + 1..=k]);
    let mut all = el[..r.start].to_vec();
    all.extend(ring);
    all.extend_from_slice(&el[r.end + 1..]);
    Some((BezPath::from_vec(all), r.start))
}
/// Connect two free ends. Both ends of one contour close it, and other contours
/// stay as they are.
pub(crate) fn join_ends(path: &BezPath, a: usize, b: usize) -> Option<BezPath> {
    let all = contours(path);
    let find = |k: usize| {
        all.iter()
            .position(|(r, closed)| !closed && r.len() > 1 && (k == r.start || k + 1 == r.end))
    };
    let (i, j) = (find(a)?, find(b)?);
    if a == b || (i == j && all[i].0.len() < 3) {
        return None;
    }
    let part = |n: usize| BezPath::from_vec(path.elements()[all[n].0.clone()].to_vec());
    let mut result = BezPath::new();
    for (n, (r, closed)) in all.iter().enumerate() {
        if n == i {
            if i == j {
                result.extend(part(i));
                result.close_path();
            } else {
                let from_start = a == all[i].0.start;
                let to_end = b != all[j].0.start;
                result.extend(connect(&part(i), &part(j), Some((from_start, to_end)))?)
            }
        } else if n != j {
            let end = r.end + usize::from(*closed);
            result.extend(path.elements()[r.start..end].iter().copied())
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contours_open_and_join_by_themselves() {
        let path = BezPath::from_svg("M0 0 L10 0 L10 10 Z M20 0 L30 0 L30 10 L20 0 Z").unwrap();
        let (open, k) = open_at(&path, 2).unwrap();
        assert_eq!(k, 0);
        assert_eq!(open.elements()[0], MoveTo((10., 10.).into()));
        assert_eq!(open.elements()[1], LineTo(Point::ZERO));
        assert_eq!(free_ends(&open).len(), 2);
        assert_eq!(contours(&open).len(), 2);
        let (both, k) = open_at(&open, 4).unwrap();
        assert_eq!((k, free_ends(&both).len()), (4, 4));
        // The end of the first with the start of the second.
        let one = join_ends(&both, 3, 4).unwrap();
        assert_eq!(contours(&one).len(), 1);
        let ends = free_ends(&one);
        let closed = join_ends(&one, ends[0].0, ends[1].0).unwrap();
        assert!(free_ends(&closed).is_empty());
        assert!(join_ends(&closed, 0, 1).is_none());
    }
}

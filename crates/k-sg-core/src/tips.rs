//! Find the sharpest points of smooth spans, where a type designer adds an anchor.
use super::*;
use PathEl::*;
use kurbo::{CubicBez, ParamCurve, ParamCurveCurvature, ParamCurveDeriv, PathSeg};

const SAMPLES: usize = 128;

/// Refine a maximum bracketed by two neighboring samples.
fn refine(i: usize, value: impl Fn(f64) -> f64) -> f64 {
    let step = 1. / SAMPLES as f64;
    let (mut a, mut b) = ((i as f64 - 1.) * step, (i as f64 + 1.) * step);
    for _ in 0..60 {
        let (u, v) = (a + (b - a) / 3., b - (b - a) / 3.);
        if value(u) < value(v) { a = u } else { b = v }
    }
    (a + b) * 0.5
}

fn size(c: CubicBez) -> f64 {
    c.p0.distance(c.p1) + c.p1.distance(c.p2) + c.p2.distance(c.p3)
}

/// A tip must stand out from the flatter parts on both sides. Otherwise the
/// tiny ripples of a circular arc would count as tips.
fn peaks(c: CubicBez, min_turn: f64) -> Vec<f64> {
    let curvature = |t: f64| {
        let k = c.curvature(t);
        if k.is_finite() { k } else { 0. }
    };
    let signed: Vec<_> = (0..=SAMPLES)
        .map(|i| curvature(i as f64 / SAMPLES as f64))
        .collect();
    let k: Vec<_> = signed.iter().map(|v| v.abs()).collect();
    let lowest = |range: std::ops::RangeInclusive<usize>| {
        k[range].iter().copied().fold(f64::INFINITY, f64::min)
    };
    // A blunt end has two shoulders. Treat them as one tip unless the part
    // between them is clearly flatter.
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for i in 1..SAMPLES {
        if k[i] <= k[i - 1] || k[i] < k[i + 1] {
            continue;
        }
        if let Some(last) = groups.last_mut()
            && signed[last.1] * signed[i] > 0.
            && lowest(last.1..=i) > 0.5 * k[last.1].min(k[i])
        {
            last.1 = i
        } else {
            groups.push((i, i))
        }
    }
    groups
        .iter()
        .enumerate()
        .filter_map(|(g, &(a, b))| {
            let top = k[a].max(k[b]);
            let start = if g == 0 { 0 } else { groups[g - 1].1 };
            let end = groups.get(g + 1).map_or(SAMPLES, |n| n.0);
            let sides = lowest(start..=a).max(lowest(b..=end));
            if top <= 1.25 * sides || top * size(c) < min_turn {
                return None;
            }
            let t = if a == b {
                refine(a, |t| curvature(t).abs())
            } else {
                halfway(c, a as f64 / SAMPLES as f64, b as f64 / SAMPLES as f64)
            };
            (0.02..0.98).contains(&t).then_some(t)
        })
        .collect()
}

/// Where the tangent has turned halfway between two parameters.
fn halfway(c: CubicBez, a: f64, b: f64) -> f64 {
    let direction = |t: f64| c.deriv().eval(t).to_vec2();
    let start = direction(a);
    let turned = |t: f64| {
        let v = direction(t);
        start.cross(v).atan2(start.dot(v)).abs()
    };
    let half = turned(b) * 0.5;
    let (mut low, mut high) = (a, b);
    for _ in 0..60 {
        let t = (low + high) * 0.5;
        if turned(t) < half { low = t } else { high = t }
    }
    (low + high) * 0.5
}

/// The point farthest from the chord, for an even bulge without a clear tip.
fn bulge(c: CubicBez) -> Option<f64> {
    let chord = c.p3 - c.p0;
    let height = |t: f64| {
        let v = c.eval(t) - c.p0;
        if chord.hypot() > size(c) * 1e-6 {
            v.cross(chord).abs() / chord.hypot()
        } else {
            v.hypot()
        }
    };
    let i = (1..SAMPLES).max_by(|&a, &b| {
        height(a as f64 / SAMPLES as f64).total_cmp(&height(b as f64 / SAMPLES as f64))
    })?;
    let t = refine(i, height);
    (height(t) > size(c) * 1e-4).then_some(t)
}

/// Element index of each span, with its start and end anchors as shown by curve_handles.
fn spans(path: &BezPath) -> Vec<(usize, usize, usize)> {
    let el = path.elements();
    let mut result = Vec::new();
    let mut first = 0;
    let mut previous = 0;
    for (i, e) in el.iter().enumerate() {
        match e {
            MoveTo(_) => {
                first = i;
                previous = i
            }
            ClosePath => (),
            _ => {
                let joined = matches!(el.get(i + 1), Some(ClosePath))
                    && e.end_point() == el[first].end_point();
                let end = if joined { first } else { i };
                result.push((i, previous, end));
                previous = end;
            }
        }
    }
    result
}

/// Add anchors without changing the outline. Two or more anchors choose the
/// spans between them. Next comes the span under the pointer, then the spans
/// beside a single anchor, then the whole path. Twins of these spans get anchors
/// as well. Returns the new anchor indices without those of the twins.
pub(crate) fn add_tips(
    path: &BezPath,
    anchors: &[usize],
    hover: Option<usize>,
    twin: impl Fn(usize) -> Option<usize>,
) -> Option<(BezPath, Vec<usize>)> {
    let selected = |k: &usize| anchors.contains(k);
    let explicit = anchors.len() >= 2 || hover.is_some();
    let chosen: Vec<usize> = spans(path)
        .into_iter()
        .filter(|(i, a, b)| {
            if anchors.len() >= 2 {
                selected(a) && selected(b)
            } else if hover.is_some() {
                hover == Some(*i)
            } else {
                anchors.is_empty() || selected(a) || selected(b)
            }
        })
        .map(|s| s.0)
        .collect();
    let twins = chosen.iter().filter_map(|&i| twin(i));
    let all: std::collections::BTreeSet<_> = chosen.iter().copied().chain(twins).collect();
    let mut result = path.clone();
    let mut added: Vec<(usize, bool)> = Vec::new();
    // Work backwards so earlier element indices stay valid.
    for i in all.into_iter().rev() {
        let Some(seg) = path.get_seg(i).filter(|s| !matches!(s, PathSeg::Line(_))) else {
            continue;
        };
        let cubic = seg.to_cubic();
        let mut tips = peaks(cubic, if explicit { 0.05 } else { 2. });
        if tips.is_empty() && explicit {
            tips.extend(bulge(cubic));
        }
        let mut end = 1.;
        for t in tips.into_iter().rev() {
            if let Some(next) = split_segment(&result, i, t / end) {
                result = next;
                end = t;
                for (k, _) in &mut added {
                    *k += 1
                }
                added.push((i, chosen.contains(&i)));
            }
        }
    }
    let mut added: Vec<_> = added.into_iter().filter(|a| a.1).map(|a| a.0).collect();
    added.sort_unstable();
    (!added.is_empty()).then_some((result, added))
}

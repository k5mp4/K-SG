//! Find straight sides and stems among chosen anchors of a path.
use super::*;
use kurbo::Shape;

/// Straight sides between chosen anchors, as elements.
pub(crate) fn sides(path: &BezPath, chosen: &[usize]) -> Vec<[usize; 2]> {
    let el = path.elements();
    let mut all = Vec::new();
    for (range, closed) in path_tools::contours(path) {
        let first = range.start;
        let start = el[first].end_point();
        let seam = closed && range.len() > 2 && el[range.end - 1].end_point() == start;
        let count = range.len() - usize::from(seam);
        for k in 0..count {
            let (a, b) = (first + k, first + (k + 1) % count);
            let next = first + k + 1;
            let line = if next < range.end {
                matches!(el[next], PathEl::LineTo(_))
            } else {
                closed
            };
            let apart = el[a].end_point() != el[b].end_point();
            if a != b && line && apart && chosen.contains(&a) && chosen.contains(&b) {
                all.push([a, b])
            }
        }
    }
    all
}
/// Sides that lie on one line.
struct Line {
    place: f64,
    anchors: Vec<usize>,
    reach: Vec<[f64; 2]>,
}
/// Stems among chosen anchors: sides in the same direction that face each other
/// with ink between them. Only the direction with the most stems counts.
pub(crate) fn stems(path: &BezPath, chosen: &[usize]) -> Vec<[Vec<usize>; 2]> {
    let at = |k: usize| path.elements()[k].end_point().unwrap_or_default().to_vec2();
    let all = sides(path, chosen);
    let bounds = path.bounding_box();
    let size = bounds.width().hypot(bounds.height());
    let mut best: Vec<([Vec<usize>; 2], f64)> = Vec::new();
    let mut seen: Vec<Vec2> = Vec::new();
    for s in &all {
        let v = (at(s[1]) - at(s[0])).normalize();
        if seen.iter().any(|u| u.cross(v).abs() < 0.01) {
            continue;
        }
        seen.push(v);
        // From left to right, or from top to bottom.
        let n = Vec2::new(-v.y, v.x);
        let back = n.x < -1e-6 || n.x < 1e-6 && n.y < 0.;
        let n = if back { -n } else { n };
        let mut lines: Vec<Line> = Vec::new();
        for s in &all {
            let d = at(s[1]) - at(s[0]);
            if d.cross(v).abs() > 0.01 * d.hypot() {
                continue;
            }
            let place = n.dot(at(s[0]));
            let ends = s.map(|k| v.dot(at(k)));
            let near = |l: &Line| (l.place - place).abs() < 1e-5 * size;
            let k = lines.iter().position(near).unwrap_or_else(|| {
                lines.push(Line {
                    place,
                    anchors: vec![],
                    reach: vec![],
                });
                lines.len() - 1
            });
            lines[k]
                .reach
                .push([ends[0].min(ends[1]), ends[0].max(ends[1])]);
            for a in s {
                if !lines[k].anchors.contains(a) {
                    lines[k].anchors.push(*a)
                }
            }
        }
        lines.sort_by(|a, b| a.place.total_cmp(&b.place));
        let mut found = Vec::new();
        let mut k = 0;
        while k + 1 < lines.len() {
            let (a, b) = (&lines[k], &lines[k + 1]);
            let middle = (a.place + b.place) * 0.5;
            // How far both run beside each other with ink in the middle.
            let mut shared = 0.;
            for (u, w) in a
                .reach
                .iter()
                .flat_map(|u| b.reach.iter().map(move |w| (u, w)))
            {
                let (low, high) = (u[0].max(w[0]), u[1].min(w[1]));
                let p = n * middle + v * ((low + high) * 0.5);
                if high > low && path.winding(p.to_point()) % 2 != 0 {
                    shared += high - low
                }
            }
            let stem = shared > b.place - a.place;
            if stem {
                found.push(([a.anchors.clone(), b.anchors.clone()], shared));
            }
            k += 1 + usize::from(stem)
        }
        let weight = |v: &[([Vec<usize>; 2], f64)]| (v.len(), v.iter().map(|s| s.1).sum::<f64>());
        if weight(&found) > weight(&best) {
            best = found
        }
    }
    best.into_iter().map(|s| s.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_shows_its_stems() {
        let h = "M0 0 L50 0 L50 150 L200 150 L200 0 L260 0 L260 350 L200 350 L200 190 \
                 L50 190 L50 350 L0 350 Z";
        let h = BezPath::from_svg(h).unwrap();
        let all: Vec<_> = (0..12).collect();
        assert_eq!(sides(&h, &all).len(), 12);
        let mut widths: Vec<_> = stems(&h, &all)
            .iter()
            .map(|s| (s[0].len(), s[1].len()))
            .collect();
        widths.sort_unstable();
        assert_eq!(widths, [(2, 4), (4, 2)]);
        // One stem alone, and its two ends are no stem.
        assert_eq!(stems(&h, &[0, 1, 2, 9, 10, 11]).len(), 1);
        assert_eq!(stems(&h, &[0, 1]).len(), 0);
    }
}

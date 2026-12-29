//! Estimates the centerlines of letters: paint them on a grid, thin the ink and
//! follow what is left. Only the lines come from here, never the outline.
use super::*;
use crate::appearance::contours;
use kurbo::CubicBez;

const N: usize = 228;
const SIDE: usize = N - 4;
// Clockwise, starting at north. The blank border lets us inspect all eight.
const W: isize = N as isize;
const STEP: [isize; 8] = [-W, 1 - W, 1, W + 1, W, W - 1, -1, -W - 1];

fn at(i: usize) -> Point {
    Point::new((i % N) as f64, (i / N) as f64)
}

fn mask(path: &BezPath, origin: Point, scale: f64) -> Vec<u8> {
    let mut rows = vec![Vec::new(); N];
    for ring in contours(path, scale * 0.25) {
        let mut a = ring[ring.len() - 1];
        for b in ring {
            let [x, y] = a;
            a = b;
            let at = |v: f64| ((v - origin.y) / scale).ceil() as usize;
            let first = at(y.min(b[1]));
            for (row, crossings) in rows
                .iter_mut()
                .enumerate()
                .take(at(y.max(b[1])))
                .skip(first)
            {
                let t = (origin.y + row as f64 * scale - y) / (b[1] - y);
                crossings.push(((x + t * (b[0] - x) - origin.x) / scale).ceil() as usize);
            }
        }
    }
    let mut ink = vec![0; N * N];
    for (y, mut row) in rows.into_iter().enumerate() {
        row.sort_unstable();
        for pair in row.as_chunks::<2>().0 {
            ink[y * N + pair[0]..y * N + pair[1]].fill(1);
        }
    }
    ink
}

// Exact 1D squared Euclidean distance transform (Felzenszwalb & Huttenlocher).
fn edt_1d(f: &[f64], out: &mut [f64], v: &mut [usize], z: &mut [f64]) {
    let n = f.len();
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        let mut s;
        loop {
            let r = v[k];
            s = ((f[q] + (q * q) as f64) - (f[r] + (r * r) as f64)) / (2. * (q as f64 - r as f64));
            if s > z[k] {
                break;
            }
            if k == 0 {
                break;
            }
            k -= 1;
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, dst) in out.iter_mut().enumerate() {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let d = q as f64 - v[k] as f64;
        *dst = d * d + f[v[k]];
    }
}

/// Distance from each ink pixel to the nearest background pixel (in grid cells).
fn distance_transform(ink: &[u8]) -> Vec<f64> {
    const INF: f64 = 1e12;
    let mut tmp = vec![0.; N * N];
    let mut dist = vec![0.; N * N];
    let mut f = vec![0.; N];
    let mut out = vec![0.; N];
    let mut v = vec![0usize; N];
    let mut z = vec![0.; N + 1];

    for y in 0..N {
        for x in 0..N {
            f[x] = if ink[y * N + x] == 0 { 0. } else { INF };
        }
        edt_1d(&f, &mut out, &mut v, &mut z);
        tmp[y * N..(y + 1) * N].copy_from_slice(&out);
    }
    for x in 0..N {
        for y in 0..N {
            f[y] = tmp[y * N + x];
        }
        edt_1d(&f, &mut out, &mut v, &mut z);
        for y in 0..N {
            dist[y * N + x] = out[y].sqrt();
        }
    }
    dist
}

// Zhang-Suen thinning. In each pass erase a whole boundary layer together,
// keeping endpoints and pixels whose removal would split a stroke.
fn thin(ink: &mut [u8]) {
    let mut live: Vec<_> = (0..ink.len()).filter(|&i| ink[i] != 0).collect();
    let mut remove = Vec::new();
    loop {
        let count = live.len();
        for second in [false, true] {
            for &i in &live {
                let [n, e, s, w] = [ink[i - N], ink[i + 1], ink[i + N], ink[i - 1]];
                let blocked = if second {
                    w * n * (s | e)
                } else {
                    e * s * (n | w)
                };
                if blocked != 0 {
                    continue;
                }
                let mut bits = 0u8;
                for (d, offset) in STEP.iter().enumerate() {
                    bits |= ink[i.wrapping_add_signed(*offset)] << d;
                }
                if (2..=6).contains(&bits.count_ones())
                    && (bits & !bits.rotate_left(1)).count_ones() == 1
                {
                    remove.push(i);
                }
            }
            for i in remove.drain(..) {
                ink[i] = 0;
            }
            live.retain(|&i| ink[i] != 0);
        }
        if count == live.len() {
            break;
        }
    }
}

/// How far a line may stay away from the middle of the pixels.
const NEAR: f64 = 1.2;

/// The place in a cubic that lies closest, starting from a guess.
fn settle(c: &CubicBez, p: Point, t: f64) -> f64 {
    let (d1, d2) = (c.deriv(), c.deriv().deriv());
    let v = c.eval(t) - p;
    let (a, b) = (d1.eval(t).to_vec2(), d2.eval(t).to_vec2());
    let slope = a.hypot2() + v.dot(b);
    if slope.abs() < 1e-12 {
        t
    } else {
        (t - v.dot(a) / slope).clamp(0., 1.)
    }
}
/// The best cubic with these directions at the ends, and its largest error.
fn cubic(p: &[Point], u: Vec2, v: Vec2) -> (CubicBez, f64, usize) {
    let (first, last) = (p[0], p[p.len() - 1]);
    let mut along = vec![0.; p.len()];
    for k in 1..p.len() {
        along[k] = along[k - 1] + p[k].distance(p[k - 1])
    }
    let total = along[p.len() - 1];
    let mut ts: Vec<f64> = along.iter().map(|a| a / total).collect();
    let mut best = (
        CubicBez::new(first, first, last, last),
        f64::MAX,
        p.len() / 2,
    );
    for _ in 0..5 {
        let (mut uu, mut uv, mut vv, mut pu, mut pv) = (0., 0., 0., 0., 0.);
        for (&t, &q) in ts.iter().zip(p) {
            let s = 1. - t;
            let (b1, b2) = (3. * s * s * t, 3. * s * t * t);
            let rest = q.to_vec2()
                - first.to_vec2() * (s * s * s + b1)
                - last.to_vec2() * (t * t * t + b2);
            uu += b1 * b1;
            uv -= b1 * b2 * u.dot(v);
            vv += b2 * b2;
            pu += b1 * rest.dot(u);
            pv -= b2 * rest.dot(v)
        }
        let det = uu * vv - uv * uv;
        let mut arms = [(pu * vv - pv * uv) / det, (pv * uu - pu * uv) / det];
        let chord = first.distance(last).max(total * 0.3);
        if det.abs() < 1e-9 || arms.iter().any(|a| !(chord * 0.05..=total).contains(a)) {
            arms = [chord / 3.; 2]
        }
        let c = CubicBez::new(first, first + u * arms[0], last - v * arms[1], last);
        for (t, &q) in ts.iter_mut().zip(p) {
            *t = settle(&c, q, *t)
        }
        let far = ts.iter().zip(p).map(|(&t, q)| c.eval(t).distance(*q));
        let (worst, error) = far
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((p.len() / 2, 0.));
        if error < best.1 {
            best = (c, error, worst)
        }
    }
    best
}
/// Curves through a part without corners. Directions at the ends are given where
/// another part goes on smoothly.
fn curve(p: &[Point], ways: [Option<Vec2>; 2], out: &mut Vec<Option<CubicBez>>) {
    let last = p.len() - 1;
    let chord = p[last] - p[0];
    let off = |q: &Point| (*q - p[0]).cross(chord).abs() <= NEAR * chord.hypot();
    let look = 9.min(last);
    let ends = [p[look] - p[0], p[last] - p[last - look]].map(|v| v.normalize());
    let follows = |k: usize| ways[k].is_none_or(|w| w.dot(chord.normalize()) > 0.995);
    if last < 3 || (chord.hypot() > 1. && p.iter().all(off) && follows(0) && follows(1)) {
        let third = chord / 3.;
        let c = CubicBez::new(p[0], p[0] + third, p[last] - third, p[last]);
        out.push(ways.iter().any(Option::is_some).then_some(c));
        if ways.iter().all(Option::is_none) {
            return;
        }
        let ways = [0, 1].map(|k| ways[k].unwrap_or(chord.normalize()) * (chord.hypot() / 3.));
        *out.last_mut().unwrap() = Some(CubicBez::new(
            p[0],
            p[0] + ways[0],
            p[last] - ways[1],
            p[last],
        ));
        return;
    }
    let [u, v] = [0, 1].map(|k| ways[k].unwrap_or(ends[k]));
    let (c, error, worst) = cubic(p, u, v);
    if error <= NEAR || last < 12 {
        out.push(Some(c));
        return;
    }
    let at = worst.clamp(4, last - 4);
    let around = (p[(at + 7).min(last)] - p[at.saturating_sub(7)]).normalize();
    curve(&p[..=at], [ways[0], Some(around)], out);
    curve(&p[at..], [Some(around), ways[1]], out)
}
/// Draw the middle of a stroke with few curves. Corners stay sharp.
fn draw(pixels: &[Point], closed: bool, ring: bool, place: impl Fn(Point) -> Point) -> BezPath {
    const LOOK: usize = 9;
    let mut p = pixels.to_vec();
    let n = p.len() - 1;
    // The turn at each pixel, seen from a little further away.
    let turn = |p: &[Point], k: usize| -> f64 {
        let (a, b) = if ring {
            (p[(k + n - LOOK % n) % n], p[(k + LOOK) % n])
        } else if k < LOOK / 2 || k + LOOK / 2 > n {
            return 0.;
        } else {
            (p[k.saturating_sub(LOOK)], p[(k + LOOK).min(n)])
        };
        let (a, b) = (p[k] - a, b - p[k]);
        a.cross(b).atan2(a.dot(b)).abs()
    };
    let turns: Vec<f64> = (0..n).map(|k| turn(&p, k)).collect();
    let mut corners: Vec<usize> = Vec::new();
    for k in 0..n {
        let near = |d: usize| {
            let after = if ring {
                (k + d) % n
            } else {
                (k + d).min(n - 1)
            };
            let before = if ring {
                (k + n - d % n) % n
            } else {
                k.saturating_sub(d)
            };
            turns[k] >= turns[after] && turns[k] >= turns[before]
        };
        if turns[k] > 0.8 && (1..LOOK).all(near) && corners.last().is_none_or(|&c| k - c > LOOK / 2)
        {
            corners.push(k)
        }
    }
    if ring && let Some(&first) = corners.first() {
        p.pop();
        p.rotate_left(first);
        p.push(p[0]);
        for c in &mut corners {
            *c -= first
        }
    }
    let smooth = ring && corners.is_empty();
    let mut stops: Vec<usize> = corners.into_iter().filter(|&c| c > 0).collect();
    stops.insert(0, 0);
    stops.push(n);
    let seam = smooth.then(|| (p[7.min(n)] - p[n - 7.min(n)]).normalize());
    let mut out = Vec::new();
    for w in stops.windows(2) {
        let raw = &p[w[0]..=w[1]];
        let last = raw.len() - 1;
        // Take away the steps between the pixels.
        let part: Vec<Point> = (0..=last)
            .map(|k| {
                let r = 4.min(k).min(last - k);
                let sum = raw[k - r..=k + r].iter().map(|p| p.to_vec2());
                (sum.fold(Vec2::ZERO, |a, b| a + b) / (2 * r + 1) as f64).to_point()
            })
            .collect();
        let from = out.len();
        curve(&part, [seam, seam], &mut out);
        // Remember the ends of straight lines.
        if out.len() == from + 1 && out[from].is_none() {
            let line = PathSeg::Line(kurbo::Line::new(part[0], part[last]));
            out[from] = Some(line.to_cubic())
        }
    }
    let mut path = BezPath::new();
    path.move_to(place(p[0]));
    let count = out.len();
    for (k, c) in out.into_iter().flatten().enumerate() {
        let straight = {
            let chord = c.p3 - c.p0;
            [c.p1, c.p2]
                .iter()
                .all(|q| (*q - c.p0).cross(chord).abs() <= 1e-6 * chord.hypot2())
        };
        if !straight {
            path.curve_to(place(c.p1), place(c.p2), place(c.p3))
        } else if !closed || k + 1 < count {
            path.line_to(place(c.p3))
        }
    }
    if closed {
        path.close_path()
    }
    path
}

/// Widths of the strokes by their direction, in the units of the layout.
#[derive(Default)]
struct Metrics {
    vertical: Vec<f64>,
    horizontal: Vec<f64>,
    all: Vec<f64>,
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    Some(if values.len() % 2 == 1 {
        values[mid]
    } else {
        0.5 * (values[mid - 1] + values[mid])
    })
}

fn build_edges(ink: &[u8]) -> Vec<u8> {
    let mut edges = vec![0u8; ink.len()];
    for (i, &pixel) in ink.iter().enumerate() {
        if pixel == 0 {
            continue;
        }
        let neighbors = STEP.map(|d| ink[i.wrapping_add_signed(d)]);
        for d in 0..8 {
            // No diagonal shortcut across a right angle.
            if d % 2 == 0 || (neighbors[d - 1] == 0 && neighbors[(d + 1) % 8] == 0) {
                edges[i] |= neighbors[d] << d;
            }
        }
    }
    edges
}

/// Remove very short spurs at junctions, such as the peak of an uroko.
fn prune_spurs(ink: &mut [u8], dist: &[f64]) {
    let edges = build_edges(ink);
    let degree: Vec<u32> = edges.iter().map(|e| e.count_ones()).collect();
    let mut erase = Vec::new();
    for start in 0..ink.len() {
        if degree[start] != 1 {
            continue;
        }
        let mut chain = vec![start];
        let mut prev = usize::MAX;
        let mut cur = start;
        let mut len = 0.;
        let hit_junction = loop {
            let mut next = None;
            for (d, &step) in STEP.iter().enumerate() {
                if (edges[cur] & (1 << d)) != 0 {
                    let nb = cur.wrapping_add_signed(step);
                    if nb != prev {
                        next = Some(nb);
                        break;
                    }
                }
            }
            let Some(nb) = next else {
                break None;
            };
            len += at(cur).distance(at(nb));
            prev = cur;
            cur = nb;
            if degree[cur] >= 3 {
                break Some(cur);
            }
            if degree[cur] != 2 || len > 28. {
                break None;
            }
            chain.push(cur);
        };
        let Some(joint) = hit_junction else {
            continue;
        };
        let radius = dist[joint].max(2.);
        if len <= radius * 1.65 {
            erase.extend(chain);
        }
    }
    for i in erase {
        ink[i] = 0;
    }
}

fn measure_branch(pixels: &[usize], closed: bool, dist: &[f64], scale: f64, metrics: &mut Metrics) {
    let m = pixels.len();
    if m < 3 {
        return;
    }
    // Stay away from junctions and endpoints.
    let margin = (m / 5).max(2).min(m / 2);
    let range = if closed { 1..m - 1 } else { margin..m - margin };
    for k in range {
        let v = at(pixels[k + 1]) - at(pixels[k - 1]);
        // The nearest blank pixel lies half a pixel beyond the border.
        let width = (2. * dist[pixels[k]] - 1.) * scale;
        let length = v.hypot();
        if length < 1e-6 || width <= 0. {
            continue;
        }
        metrics.all.push(width);
        if v.y.abs() >= 0.72 * length {
            metrics.vertical.push(width)
        } else if v.x.abs() >= 0.72 * length {
            metrics.horizontal.push(width)
        }
    }
}

struct Grid<'a> {
    dist: &'a [f64],
    origin: Point,
    scale: f64,
}

fn trace(ink: &[u8], grid: &Grid<'_>, out: &mut BezPath, metrics: &mut Metrics) {
    let place = |p: Point| grid.origin + p.to_vec2() * grid.scale;
    let mut edges = build_edges(ink);
    let degree: Vec<u32> = edges.iter().map(|e| e.count_ones()).collect();
    for (i, &pixel) in ink.iter().enumerate() {
        if pixel != 0 && edges[i] == 0 {
            let p = place(at(i));
            out.move_to(p);
            out.line_to(p + Vec2::new(grid.scale * 0.1, 0.));
        }
    }
    let joint: Vec<_> = degree.iter().map(|&d| d != 2).collect();
    // Visit branches first, then any rings with no junctions.
    for branch in [true, false] {
        for start in 0..edges.len() {
            if joint[start] != branch {
                continue;
            }
            while edges[start] != 0 {
                let mut pixels = vec![start];
                let mut i = start;
                loop {
                    let d = edges[i].trailing_zeros() as usize;
                    edges[i] &= !(1 << d);
                    i = i.wrapping_add_signed(STEP[d]);
                    edges[i] &= !(1 << ((d + 4) % 8));
                    pixels.push(i);
                    if joint[i] || i == start {
                        break;
                    }
                }
                let closed = i == start;
                let free = [degree[start] == 1, degree[i] == 1];
                measure_branch(&pixels, closed, grid.dist, grid.scale, metrics);
                let mut points: Vec<Point> = pixels.iter().map(|&idx| at(idx)).collect();
                if closed && points.len() < 12 {
                    continue;
                }
                // Thinning bends free ends toward a corner of the stroke.
                for (end, _) in free.iter().enumerate().filter(|f| *f.1 && !closed) {
                    let inside = pixels.len().min(24);
                    let half = if end == 0 {
                        &pixels[..inside]
                    } else {
                        &pixels[pixels.len() - inside..]
                    };
                    let half = half.iter().map(|&i| grid.dist[i]).fold(0., f64::max);
                    let cut = ((half * 0.6) as usize).min(points.len() / 4);
                    if end == 0 {
                        points.drain(..cut);
                    } else {
                        points.truncate(points.len() - cut)
                    }
                }
                if points.len() < 2 {
                    continue;
                }
                out.extend(draw(&points, closed, closed && !branch, place));
            }
        }
    }
}

/// The centerlines of every glyph, and the usual width of the vertical and the
/// horizontal strokes. All of it is in the units of the layout, where one em is 1.
pub(super) fn analyze(glyphs: &[&BezPath]) -> (Vec<BezPath>, [f64; 2]) {
    let mut metrics = Metrics::default();
    let lines = glyphs.iter().map(|&glyph| {
        let mut lines = BezPath::new();
        let bounds = glyph.bounding_box();
        let scale = bounds.width().max(bounds.height()) / SIDE as f64;
        if glyph.is_empty() || scale <= 0. || !scale.is_finite() {
            return lines;
        }
        let origin = bounds.origin() - Vec2::new(1.5, 1.5) * scale;
        let mut ink = mask(glyph, origin, scale);
        let dist = distance_transform(&ink);
        thin(&mut ink);
        prune_spurs(&mut ink, &dist);
        let grid = Grid {
            dist: &dist,
            origin,
            scale,
        };
        trace(&ink, &grid, &mut lines, &mut metrics);
        lines
    });
    let lines = lines.collect();
    let all = median(&mut metrics.all).unwrap_or(0.08);
    let widths = [&mut metrics.vertical, &mut metrics.horizontal];
    (lines, widths.map(|w| median(w).unwrap_or(all)))
}

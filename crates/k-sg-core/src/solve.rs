//! Satisfy equations in order of importance. A later level only uses the freedom
//! that the levels before it have left.

/// A number that depends on all variables.
pub(crate) type Function<'a> = Box<dyn Fn(&[f64]) -> f64 + 'a>;
/// One equation f(x) = 0, or f(x) ≥ 0 for a limit.
pub(crate) struct Equation<'a> {
    /// The variables that it depends on.
    pub vars: Vec<usize>,
    pub limit: bool,
    /// Whose equation it is.
    pub owner: Option<u64>,
    pub f: Function<'a>,
}
impl Equation<'_> {
    pub fn error(&self, x: &[f64]) -> f64 {
        let v = (self.f)(x);
        if self.limit { v.min(0.) } else { v }
    }
}
/// A row of a linear system, and what is missing.
type Row = (Vec<f64>, f64);

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
fn add(to: &mut [f64], v: &[f64], factor: f64) {
    for (a, b) in to.iter_mut().zip(v) {
        *a += b * factor
    }
}
/// Take the best step for these rows that leaves the used directions alone, and
/// mark the directions as used.
fn descend(mut rows: Vec<Row>, used: &mut Vec<Vec<f64>>, step: &mut [f64]) {
    for (row, missing) in &mut rows {
        *missing -= dot(row, step);
        // Twice, because once loses digits.
        for _ in 0..2 {
            for u in used.iter() {
                let along = dot(row, u);
                add(row, u, -along)
            }
        }
    }
    // Turn pairs of rows until all are square to each other. What is left of
    // dependent rows is zero.
    for _ in 0..40 {
        let mut done = true;
        for p in 0..rows.len() {
            for q in p + 1..rows.len() {
                let (head, tail) = rows.split_at_mut(q);
                let (a, b) = (&mut head[p], &mut tail[0]);
                let (u, v, w) = (dot(&a.0, &a.0), dot(&b.0, &b.0), dot(&a.0, &b.0));
                if w.abs() <= 1e-13 * (u * v).sqrt() || w == 0. {
                    continue;
                }
                done = false;
                let zeta = (v - u) / (2. * w);
                let t = zeta.signum() / (zeta.abs() + zeta.hypot(1.));
                let t = if zeta == 0. { 1. } else { t };
                let c = 1. / t.hypot(1.);
                let s = c * t;
                for (x, y) in a.0.iter_mut().zip(&mut b.0) {
                    (*x, *y) = (c * *x - s * *y, s * *x + c * *y)
                }
                (a.1, b.1) = (c * a.1 - s * b.1, s * a.1 + c * b.1)
            }
        }
        if done {
            break;
        }
    }
    let sizes: Vec<_> = rows.iter().map(|r| dot(&r.0, &r.0).sqrt()).collect();
    let least = 1e-6 * sizes.iter().copied().fold(1e-3, f64::max);
    for ((mut row, missing), size) in rows.into_iter().zip(sizes) {
        if size > least {
            row.iter_mut().for_each(|v| *v /= size);
            add(step, &row, missing / size);
            used.push(row)
        }
    }
}

pub(crate) struct Solution {
    pub x: Vec<f64>,
    /// Whether the first level is satisfied.
    pub ok: bool,
}
/// Start at x. Everything that no level decides stays there.
pub(crate) fn solve(levels: &[Vec<Equation>], start: &[f64], size: f64) -> Solution {
    let n = start.len();
    let mut x = start.to_vec();
    let h = 1e-5 * size.max(1e-3);
    // Limits that were in the way once take part from then on.
    let mut active: Vec<Vec<bool>> = levels
        .iter()
        .map(|l| l.iter().map(|e| !e.limit).collect())
        .collect();
    let tolerance = tolerance(size);
    let mut last = f64::INFINITY;
    let mut damping = 1.;
    let run = |x: &mut Vec<f64>,
               active: &mut Vec<Vec<bool>>,
               levels: &[Vec<Equation>],
               goal: &[f64],
               part: f64| {
        let mut step = vec![0.; n];
        let mut used = Vec::new();
        for (level, on) in levels.iter().zip(active.iter_mut()) {
            let mut rows = Vec::new();
            for (e, on) in level.iter().zip(on) {
                let v = (e.f)(x);
                *on |= v < -tolerance;
                if !*on || !v.is_finite() {
                    continue;
                }
                let mut row = vec![0.; n];
                for &k in &e.vars {
                    let was = x[k];
                    x[k] = was + h;
                    let up = (e.f)(x);
                    x[k] = was - h;
                    let down = (e.f)(x);
                    x[k] = was;
                    row[k] = (up - down) / (2. * h)
                }
                if row.iter().all(|v| v.is_finite()) {
                    rows.push((row, -v))
                }
            }
            descend(rows, &mut used, &mut step)
        }
        let mut home: Vec<_> = (0..n).map(|k| goal[k] - x[k] - step[k]).collect();
        for u in &used {
            let along = dot(&home, u);
            add(&mut home, u, -along)
        }
        add(&mut step, &home, 1.);
        let most = step.iter().fold(0., |m: f64, v| m.max(v.abs()));
        let part = part * (size / most.max(1e-300)).min(1.);
        add(x, &step, part);
        most
    };
    for _ in 0..60 {
        let most = run(&mut x, &mut active, levels, start, damping);
        if most < tolerance * 1e-3 {
            break;
        }
        // Steps that do not get smaller swing around the best place.
        if most > 0.7 * last {
            damping = (damping * 0.7_f64).max(0.1)
        }
        last = most
    }
    // The first level has to hold exactly, whatever the others got.
    for _ in 0..30 {
        let goal = x.clone();
        let most = run(&mut x, &mut active, &levels[..1], &goal, 1.);
        if most < tolerance * 1e-4 {
            break;
        }
    }
    let ok =
        x.iter().all(|v| v.is_finite()) && levels[0].iter().all(|e| e.error(&x).abs() <= tolerance);
    Solution { x, ok }
}
/// Errors that nobody sees.
pub(crate) fn tolerance(size: f64) -> f64 {
    size.max(1.) * 1e-7
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq<'a>(vars: &[usize], f: impl Fn(&[f64]) -> f64 + 'a) -> Equation<'a> {
        Equation {
            vars: vars.to_vec(),
            limit: false,
            owner: None,
            f: Box::new(f),
        }
    }
    #[test]
    fn later_levels_only_use_what_is_left() {
        let levels = [
            vec![eq(&[0, 1], |x| x[0] + x[1] - 10.)],
            vec![eq(&[0], |x| x[0] - 3.), eq(&[1], |x| x[1] - 3.)],
        ];
        let s = solve(&levels, &[0., 0., 7.], 10.);
        assert!(s.ok);
        assert!((s.x[0] - 5.).abs() < 1e-9 && (s.x[1] - 5.).abs() < 1e-9);
        assert_eq!(s.x[2], 7.);
    }
    #[test]
    fn dependent_and_contradicting_equations_are_told_apart() {
        let twice = [vec![
            eq(&[0, 1], |x| x[0] - x[1]),
            eq(&[0, 1], |x| 2. * x[0] - 2. * x[1]),
        ]];
        let s = solve(&twice, &[4., 0.], 10.);
        assert!(s.ok && (s.x[0] - 2.).abs() < 1e-9);
        let both = [vec![eq(&[0], |x| x[0] - 1.), eq(&[0], |x| x[0] - 2.)]];
        assert!(!solve(&both, &[0.], 10.).ok);
    }
    #[test]
    fn limits_and_curved_conditions_hold() {
        let mut cap = eq(&[0], |x| 72. - x[0]);
        cap.limit = true;
        let levels = [vec![cap], vec![eq(&[0], |x| x[0] - 104.)]];
        assert!((solve(&levels, &[50.], 100.).x[0] - 72.).abs() < 1e-6);
        // The nearest place on a circle, from far away.
        let levels = [
            vec![eq(&[0, 1], |x| x[0].hypot(x[1]) - 100.)],
            vec![eq(&[0], |x| x[0] - 300.), eq(&[1], |x| x[1] - 400.)],
        ];
        let s = solve(&levels, &[300., 400.], 600.);
        assert!(s.ok);
        assert!(
            (s.x[0] - 60.).abs() < 0.01 && (s.x[1] - 80.).abs() < 0.01,
            "{:?}",
            s.x
        );
    }
}

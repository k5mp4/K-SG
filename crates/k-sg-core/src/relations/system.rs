//! Turn related shapes into numbers, and let the solver find new ones.
use super::*;
use crate::solve::{Equation, Function, solve, tolerance};
use std::collections::{BTreeMap, BTreeSet};

/// The variables of one item, from `at` on.
struct Body {
    at: usize,
    form: Form,
    /// The box as edited.
    rect: Rect,
    /// Of its line, beyond the outline.
    pad: f64,
    /// The center of mass within the box, from 0 to 1.
    heart: Vec2,
}
enum Form {
    /// Left, top, right, bottom.
    Box { round: bool },
    /// Two for a movement of the whole, the line width, and two for every
    /// anchor in use.
    Points { anchors: Vec<u32>, line: bool },
}
impl Body {
    fn size(&self) -> usize {
        match &self.form {
            Form::Box { .. } => 4,
            Form::Points { anchors, .. } => 3 + 2 * anchors.len(),
        }
    }
    /// The first variable of an anchor.
    fn anchor(&self, id: u32) -> usize {
        let Form::Points { anchors, .. } = &self.form else {
            unreachable!("only a path has anchors")
        };
        self.at + 3 + 2 * anchors.iter().position(|&a| a == id).unwrap()
    }
    fn anchors(&self) -> Vec<usize> {
        match &self.form {
            Form::Box { .. } => vec![],
            Form::Points { anchors, .. } => {
                (0..anchors.len()).map(|n| self.at + 3 + 2 * n).collect()
            }
        }
    }
}
/// The items that relations connect, as numbers.
struct System<'a> {
    relations: Vec<&'a Tie>,
    bodies: BTreeMap<Id, Body>,
    /// As edited, and before.
    goal: Vec<f64>,
    start: Vec<f64>,
    /// Where stems get their direction from: from the goal if they are still
    /// straight there.
    base: Vec<f64>,
    size: f64,
    /// Boxes before the edit, moved along with their frames.
    homes: HashMap<Id, (Rect, Vec2)>,
    /// A relation whose measure is to become this.
    aim: Option<(Id, f64)>,
}
/// How an item has to change.
#[derive(Debug, PartialEq)]
pub(crate) enum Change {
    /// The box in the coordinates of the document.
    Rect(Rect),
    Points {
        shift: Vec2,
        width: Option<f64>,
        anchors: Vec<(u32, Vec2)>,
    },
}
pub(crate) struct Plan {
    pub changes: Vec<(Id, Change)>,
    /// False if the hard relations contradict each other.
    pub ok: bool,
    /// The relations that keep the edit from reaching its goal, or that
    /// contradict each other.
    pub clash: Vec<Id>,
}

/// Everything that can be measured on a member of a relation.
#[derive(Clone, Copy)]
struct Gauge<'a> {
    body: &'a Body,
    target: &'a Target,
}
impl Gauge<'_> {
    fn boxed(&self) -> bool {
        matches!(self.body.form, Form::Box { .. })
    }
    fn vars(&self) -> Vec<usize> {
        let at = self.body.at;
        if self.boxed() {
            return (at..at + 4).collect();
        }
        let own = self.target.spot.anchors();
        let own = own.into_iter().map(|id| self.body.anchor(id));
        (at..at + 3).chain(own.flat_map(|k| [k, k + 1])).collect()
    }
    fn point(&self, x: &[f64], id: u32) -> Point {
        let (t, k) = (self.body.at, self.body.anchor(id));
        Point::new(x[t] + x[k], x[t + 1] + x[k + 1])
    }
    fn ends(&self, x: &[f64]) -> Option<[Point; 2]> {
        match self.target.spot {
            Spot::Edge(a, b) => Some([self.point(x, a), self.point(x, b)]),
            _ => None,
        }
    }
    fn middle(&self, x: &[f64], ids: &[u32]) -> Point {
        let sum: Vec2 = ids.iter().map(|&id| self.point(x, id).to_vec2()).sum();
        (sum / ids.len() as f64).to_point()
    }
    fn size(&self, x: &[f64]) -> Vec2 {
        if !self.boxed() {
            return self.body.rect.size().to_vec2();
        }
        let k = self.body.at;
        Vec2::new(x[k + 2] - x[k], x[k + 3] - x[k + 1])
    }
    fn center(&self, x: &[f64]) -> Point {
        let k = self.body.at;
        match &self.target.spot {
            Spot::Edge(a, b) => self.point(x, *a).midpoint(self.point(x, *b)),
            Spot::Stem([a, b]) => self.middle(x, a).midpoint(self.middle(x, b)),
            _ if self.boxed() => Point::new((x[k] + x[k + 2]) * 0.5, (x[k + 1] + x[k + 3]) * 0.5),
            _ => self.body.rect.center() + Vec2::new(x[k], x[k + 1]),
        }
    }
    fn place(&self, x: &[f64]) -> Point {
        match (self.ends(x), self.target.place) {
            (Some([a, _]), Place::Start) => a,
            (Some([_, b]), Place::End) => b,
            _ => self.center(x),
        }
    }
    /// Direction of a side. Stems do not turn, so theirs comes from the goal.
    fn along(&self, x: &[f64], goal: &[f64]) -> Option<Vec2> {
        let v = match &self.target.spot {
            Spot::Edge(a, b) => self.point(x, *b) - self.point(x, *a),
            Spot::Stem([a, b]) => {
                let side = if a.len() > 1 { a } else { b };
                let first = self.point(goal, side[0]);
                let far = side.iter().map(|&id| self.point(goal, id) - first);
                far.max_by(|a, b| a.hypot2().total_cmp(&b.hypot2()))?
            }
            _ => return None,
        };
        (v.hypot() > 1e-9).then(|| v.normalize())
    }
    fn normal(&self, x: &[f64], goal: &[f64]) -> Option<Vec2> {
        let v = self.along(x, goal)?;
        let n = Vec2::new(-v.y, v.x);
        // A stem looks from its first side to the second.
        if let Spot::Stem([a, b]) = &self.target.spot {
            let across = self.middle(goal, b) - self.middle(goal, a);
            return Some(if n.dot(across) < 0. { -n } else { n });
        }
        Some(n)
    }
    fn thickness(&self, x: &[f64], goal: &[f64]) -> f64 {
        match &self.target.spot {
            Spot::Shape { upright: false } => self.size(x).y,
            Spot::Shape { .. } | Spot::Round => self.size(x).x,
            Spot::Edge(..) => x[self.body.at + 2],
            Spot::Stem([a, b]) => {
                let n = self.normal(x, goal).unwrap_or_default();
                n.dot(self.middle(x, b) - self.middle(x, a))
            }
        }
    }
    fn length(&self, x: &[f64]) -> f64 {
        match (&self.target.spot, self.ends(x)) {
            (_, Some([a, b])) => a.distance(b),
            (Spot::Shape { upright: true }, _) => self.size(x).y,
            _ => self.size(x).x,
        }
    }
    fn mass(&self, x: &[f64]) -> Point {
        let (k, part) = (self.body.at, self.body.heart);
        if self.boxed() {
            let size = self.size(x);
            return Point::new(x[k] + part.x * size.x, x[k + 1] + part.y * size.y);
        }
        let r = self.body.rect;
        r.origin() + Vec2::new(part.x * r.width() + x[k], part.y * r.height() + x[k + 1])
    }
    /// Whether this is a line as a whole.
    fn line(&self) -> bool {
        edge(self.target) && matches!(self.body.form, Form::Points { line: true, .. })
    }
    /// From the center to the painted edge.
    fn support(&self, x: &[f64], goal: &[f64], n: Vec2) -> f64 {
        let size = self.size(x);
        match &self.target.spot {
            Spot::Round => size.x * 0.5 + self.body.pad,
            Spot::Shape { .. } => (n.x.abs() * size.x + n.y.abs() * size.y) * 0.5 + self.body.pad,
            Spot::Edge(..) if self.line() => x[self.body.at + 2] * 0.5,
            Spot::Edge(..) => 0.,
            Spot::Stem(_) => self.thickness(x, goal) * 0.5,
        }
    }
}

fn plain<'b>(vars: Vec<usize>, f: impl Fn(&[f64]) -> f64 + 'b) -> Equation<'b> {
    Equation {
        vars,
        limit: false,
        owner: None,
        f: Box::new(f),
    }
}
/// Keep the value that something has there.
fn keep<'b>(vars: Vec<usize>, at: &[f64], f: impl Fn(&[f64]) -> f64 + 'b) -> Equation<'b> {
    let home = f(at);
    plain(vars, move |x| f(x) - home)
}
fn edge(t: &Target) -> bool {
    matches!(t.spot, Spot::Edge(..))
}
fn origin(doc: &Document, slots: &HashMap<Id, usize>, i: &Item) -> Vec2 {
    let parent = i.parent.and_then(|p| slots.get(&p));
    parent.map_or(Vec2::ZERO, |&k| doc.items[k].rect.origin().to_vec2())
}
fn painted_width(i: &Item) -> f64 {
    if i.stroke.is_some() { i.width } else { 0. }
}

impl<'a> System<'a> {
    fn new(
        before: &Document,
        now: &Document,
        relations: Vec<&'a Tie>,
        items: &BTreeSet<Id>,
    ) -> Option<Self> {
        let (old_slots, new_slots) = (slots(before), slots(now));
        let targets = || relations.iter().flat_map(|r| &r.targets);
        // Which anchors matter, for items with sides.
        let mut anchors: BTreeMap<Id, Vec<u32>> = BTreeMap::new();
        for t in targets().filter(|t| !t.spot.whole()) {
            let known = anchors.entry(t.item).or_default();
            for id in t.spot.anchors() {
                if !known.contains(&id) {
                    known.push(id)
                }
            }
        }
        let rounds: HashSet<Id> = targets()
            .filter(|t| t.spot == Spot::Round)
            .map(|t| t.item)
            .collect();
        let heavy: HashSet<Id> = targets().filter(|t| t.heavy).map(|t| t.item).collect();
        let mut bodies = BTreeMap::new();
        let mut homes = HashMap::new();
        let (mut goal, mut start) = (Vec::new(), Vec::new());
        let mut all: Option<Rect> = None;
        for &id in items {
            let new = &*now.items[*new_slots.get(&id)?];
            let shift = origin(now, &new_slots, new);
            let (old, was) = match old_slots.get(&id) {
                Some(&k) => (
                    &*before.items[k],
                    origin(before, &old_slots, &before.items[k]),
                ),
                None => (new, shift),
            };
            let read = |i: &Item, offset: Vec2| -> Option<Vec<f64>> {
                let r = i.rect + offset;
                let Some(ids) = anchors.get(&id) else {
                    return Some(vec![r.x0, r.y0, r.x1, r.y1]);
                };
                let path = i.kind.path(r);
                let mut v = vec![0., 0., painted_width(i)];
                for &a in ids {
                    let p = path.elements()[i.point_at(a)?].end_point()?;
                    v.extend([p.x, p.y])
                }
                Some(v)
            };
            let numbers = read(new, shift)?;
            // Anchors that are new since the start have always been there.
            start.extend(read(old, was).unwrap_or_else(|| numbers.clone()));
            let at = goal.len();
            goal.extend(numbers);
            homes.insert(id, (old.rect + shift, shift - was));
            let rect = new.rect + shift;
            all = Some(all.map_or(rect, |a| a.union(rect)));
            let line = painted_width(new);
            let body = Body {
                at,
                rect,
                pad: match new.appearance.align {
                    Align::Inside => 0.,
                    Align::Center => line * 0.5,
                    Align::Outside => line,
                },
                heart: if heavy.contains(&id) {
                    heart(new)
                } else {
                    Vec2::new(0.5, 0.5)
                },
                form: match anchors.get(&id) {
                    Some(ids) => Form::Points {
                        anchors: ids.clone(),
                        line: plain_line(new),
                    },
                    None => Form::Box {
                        round: rounds.contains(&id),
                    },
                },
            };
            bodies.insert(id, body);
        }
        let mut system = Self {
            relations,
            bodies,
            base: goal.clone(),
            goal,
            start,
            homes,
            aim: None,
            size: all.map_or(1., |r| r.width().hypot(r.height())),
        };
        system.straighten();
        Some(system)
    }
    /// Pulling at one end of a stem moves the side as a whole.
    fn straighten(&mut self) {
        let mut bent = BTreeSet::new();
        for t in self.relations.iter().flat_map(|r| &r.targets) {
            let Spot::Stem(sides) = &t.spot else { continue };
            let g = self.gauge(t);
            let straight = |x: &[f64]| {
                let Some(n) = g.normal(x, x) else {
                    return false;
                };
                let place = |&id: &u32| n.dot(g.point(x, id).to_vec2());
                let level = |s: &Vec<u32>| s.iter().all(|id| self.small(place(id) - place(&s[0])));
                sides.iter().all(level)
            };
            if !straight(&self.goal) && straight(&self.start) {
                bent.extend(t.spot.anchors().into_iter().map(|id| g.body.anchor(id)))
            }
        }
        for k in bent {
            self.base[k] = self.start[k];
            self.base[k + 1] = self.start[k + 1]
        }
    }
    fn gauge<'b>(&'b self, t: &'b Target) -> Gauge<'b> {
        Gauge {
            body: &self.bodies[&t.item],
            target: t,
        }
    }
    /// The direction in which distances of a relation are measured. A row of
    /// several shapes stays level or upright when one of them turns.
    fn axis(&self, r: &Tie, x: &[f64]) -> Vec2 {
        let level = r.kind == RelationKind::EqualSpacing && !r.single();
        let mut sides = r.targets.iter().filter(|_| !level);
        let straight = sides.find_map(|t| self.gauge(t).normal(x, &self.base));
        if let Some(n) = straight {
            return n * r.sign();
        }
        if let [a, b] = &r.targets[..]
            && a.spot == Spot::Round
            && b.spot == Spot::Round
        {
            let v = self.gauge(b).center(x) - self.gauge(a).center(x);
            if v.hypot() > 1e-9 {
                return v.normalize();
            }
        }
        let v = if r.across { (1., 0.) } else { (0., 1.) };
        Vec2::from(v) * r.sign()
    }
    /// Whether shapes have more space beside each other than above. Lines lie on
    /// top of each other although their centers are far to the side.
    fn roomy(&self, r: &Tie) -> bool {
        let boxes = || r.items().map(|id| self.bodies[&id].rect);
        let all = boxes().reduce(|a, b| a.union(b)).unwrap_or_default();
        let used: Vec2 = boxes().map(|b| b.size().to_vec2()).sum();
        all.width() - used.x >= all.height() - used.y
    }
    /// Where a member is measured from, and how far it reaches from there. In a
    /// row, lines and uneven shapes count by their center of mass alone.
    fn body(&self, r: &Tie, k: usize, x: &[f64], n: Vec2) -> (Point, f64) {
        let g = self.gauge(&r.targets[k]);
        if r.kind == RelationKind::EqualSpacing && !r.single() {
            if g.line() {
                return (g.center(x), 0.);
            }
            if g.target.heavy {
                return (g.mass(x), 0.);
            }
        }
        (g.center(x), g.support(x, &self.base, n))
    }
    /// Between two neighbors.
    fn gap(&self, r: &Tie, k: usize, x: &[f64]) -> f64 {
        let n = self.axis(r, x);
        let [(a, from), (b, to)] = [k, k + 1].map(|k| self.body(r, k, x, n));
        n.dot(b - a) - from - to
    }
    /// The number that all members of a relation have in common.
    fn measure(&self, r: &Tie, x: &[f64]) -> f64 {
        use RelationKind::*;
        let first = self.gauge(&r.targets[0]);
        match r.kind {
            EqualSpacing | Distance | MinDistance | Tangent => self.gap(r, 0, x),
            EqualLength => first.length(x),
            EqualRadius => first.length(x) * 0.5,
            _ => first.thickness(x, &self.base),
        }
    }
    fn equations<'s>(&'s self, r: &'s Tie) -> Vec<Equation<'s>> {
        use RelationKind::*;
        let goal = &self.base[..];
        let gauge = move |k: usize| self.gauge(&r.targets[k]);
        let on = move |members: &[usize], f: Function<'s>| {
            let vars = members.iter().flat_map(|&k| gauge(k).vars());
            Equation {
                vars: vars.collect::<BTreeSet<_>>().into_iter().collect(),
                limit: matches!(r.kind, MinDistance | MaxWidth | MinWidth),
                owner: Some(r.id),
                f,
            }
        };
        let n = r.targets.len();
        // The first member against each of the others.
        let pairs = move |f: fn(&Gauge, &[f64], &[f64]) -> f64| -> Vec<Equation<'s>> {
            let pair = move |k: usize| {
                let (a, b) = (gauge(0), gauge(k));
                on(&[0, k], Box::new(move |x| f(&a, x, goal) - f(&b, x, goal)))
            };
            (1..n).map(pair).collect()
        };
        let beside = move |f: Function<'s>| vec![on(&[0, 1], f)];
        let mut all = match r.kind {
            EqualWidth => pairs(|g, x, goal| g.thickness(x, goal)),
            EqualLength | EqualRadius => pairs(|g, x, _| g.length(x)),
            EqualSpacing => {
                let all: Vec<_> = (0..n).collect();
                let row = |k| {
                    on(
                        &all,
                        Box::new(move |x| self.gap(r, k, x) - self.gap(r, k + 1, x)),
                    )
                };
                (0..n.saturating_sub(2)).map(row).collect()
            }
            Horizontal | Vertical => {
                let part = move |v: Vec2| if r.kind == Horizontal { v.y } else { v.x };
                let shape = r.targets.iter().position(|t| !edge(t));
                let row = |k: usize| {
                    let a = gauge(k);
                    let Some(first) = shape else {
                        let f = move |x: &[f64]| a.ends(x).map_or(0., |[p, q]| part(q - p));
                        return on(&[k], Box::new(f));
                    };
                    // Shapes are aligned by their centers.
                    let b = gauge(first);
                    on(
                        &[k, first],
                        Box::new(move |x| part(a.center(x) - b.center(x))),
                    )
                };
                (0..n).filter(|&k| shape != Some(k)).map(row).collect()
            }
            Parallel | Perpendicular => {
                let row = |k: usize| {
                    let (a, b) = (gauge(0), gauge(k));
                    let scale = b.length(goal);
                    let f = move |x: &[f64]| {
                        let Some((u, v)) = a.along(x, goal).zip(b.along(x, goal)) else {
                            return 0.;
                        };
                        let v = if r.kind == Parallel {
                            u.cross(v)
                        } else {
                            u.dot(v)
                        };
                        scale * v
                    };
                    on(&[0, k], Box::new(f))
                };
                (1..n).map(row).collect()
            }
            _ if r.kind.most() == 2 && n != 2 => vec![],
            Tangent => beside(Box::new(move |x| self.gap(r, 0, x))),
            Distance | MinDistance => beside(Box::new(move |x| self.gap(r, 0, x) - r.value)),
            Coincident => {
                let row = |part: (f64, f64)| {
                    let (a, b, part) = (gauge(0), gauge(1), Vec2::from(part));
                    let f = move |x: &[f64]| part.dot(a.place(x) - b.place(x));
                    on(&[0, 1], Box::new(f))
                };
                [(1., 0.), (0., 1.)].map(row).into()
            }
            MaxWidth | MinWidth => {
                let sign = if r.kind == MaxWidth { -1. } else { 1. };
                let row = |k: usize| {
                    let a = gauge(k);
                    let f = move |x: &[f64]| sign * (a.thickness(x, goal) - r.value);
                    on(&[k], Box::new(f))
                };
                (0..n).map(row).collect()
            }
            Fixed => r.targets.iter().flat_map(|t| self.fixed(r, t)).collect(),
        };
        if let Some((_, v)) = self.aim.filter(|a| a.0 == r.id) {
            let first = if r.kind == EqualSpacing { 2 } else { 1 };
            let first: Vec<_> = (0..first).collect();
            all.push(on(&first, Box::new(move |x| self.measure(r, x) - v)))
        }
        all
    }
    /// Everything about a member stays where it was, within its frame.
    fn fixed(&self, r: &Tie, t: &Target) -> Vec<Equation<'_>> {
        let gauge = self.gauge(t);
        let (home, carried) = self.homes[&t.item];
        let k = gauge.body.at;
        let mut all = if gauge.boxed() {
            let edges = [home.x0, home.y0, home.x1, home.y1];
            let row = |d: usize| {
                let home = edges[d];
                plain(vec![k + d], move |x| x[k + d] - home)
            };
            (0..4).map(row).collect()
        } else {
            let mut anchors: Vec<_> = t.spot.anchors();
            let mut rows = Vec::new();
            if t.spot.whole() {
                let by = gauge.body.rect.origin() - home.origin();
                rows.push(plain(vec![k], move |x| x[k] + by.x));
                rows.push(plain(vec![k + 1], move |x| x[k + 1] + by.y));
                if let Form::Points { anchors: all, .. } = &gauge.body.form {
                    anchors = all.clone()
                }
            }
            if edge(t) && matches!(gauge.body.form, Form::Points { line: true, .. }) {
                let width = self.start[k + 2];
                rows.push(plain(vec![k + 2], move |x| x[k + 2] - width))
            }
            for id in anchors {
                let j = gauge.body.anchor(id);
                for (d, by) in [(0, carried.x), (1, carried.y)] {
                    let home = self.start[j + d] + by;
                    let f = move |x: &[f64]| x[j + d] + x[k + d] - home;
                    rows.push(plain(vec![j + d, k + d], f))
                }
            }
            rows
        };
        for e in &mut all {
            e.owner = Some(r.id)
        }
        all
    }
    /// Whether a relation is about the line width of an item.
    fn weighed(&self, id: Id) -> bool {
        use RelationKind::*;
        let about = |r: &&&Tie| matches!(r.kind, EqualWidth | MaxWidth | MinWidth | Fixed);
        let targets = self.relations.iter().filter(about).flat_map(|r| &r.targets);
        targets.into_iter().any(|t| t.item == id && edge(t))
    }
    /// What always holds: circles stay round, sides of stems move as one, and
    /// lines do not get thicker to reach something.
    fn shapes(&self) -> Vec<Equation<'_>> {
        let mut all = Vec::new();
        for (&id, body) in &self.bodies {
            if matches!(body.form, Form::Points { .. }) && !self.weighed(id) {
                let k = body.at + 2;
                all.push(keep(vec![k], &self.goal, move |x| x[k]))
            }
            if let Form::Box { round: true } = body.form {
                let k = body.at;
                let f = move |x: &[f64]| x[k + 2] - x[k] - x[k + 3] + x[k + 1];
                all.push(plain((k..k + 4).collect(), f))
            }
        }
        for t in self.relations.iter().flat_map(|r| &r.targets) {
            let Spot::Stem(sides) = &t.spot else { continue };
            let gauge = self.gauge(t);
            let Some(n) = gauge.normal(&self.base, &self.base) else {
                continue;
            };
            for side in sides {
                let first = gauge.body.anchor(side[0]);
                for &id in &side[1..] {
                    let k = gauge.body.anchor(id);
                    let f =
                        move |x: &[f64]| n.dot(Vec2::new(x[k] - x[first], x[k + 1] - x[first + 1]));
                    all.push(keep(vec![k, k + 1, first, first + 1], &self.base, f))
                }
            }
        }
        all
    }
    fn small(&self, v: f64) -> bool {
        v.abs() <= tolerance(self.size)
    }
    /// How far the edit moved a variable, or a pair of them.
    fn by(&self, k: usize) -> f64 {
        self.goal[k] - self.start[k]
    }
    fn by2(&self, k: usize) -> Vec2 {
        Vec2::new(self.by(k), self.by(k + 1))
    }
    fn changed(&self, k: usize) -> bool {
        !self.small(self.by(k))
    }
    /// What the edit wants: parts that stay, and parts that move.
    fn wishes(&self, held: &[Target]) -> [Vec<Equation<'_>>; 2] {
        let (mut stay, mut go) = (Vec::new(), Vec::new());
        let goal = &self.goal[..];
        let at = |k: usize| keep(vec![k], goal, move |x| x[k]);
        let apart = |j: usize, k: usize| keep(vec![j, k], goal, move |x| x[k] - x[j]);
        for t in held.iter().filter(|t| self.bodies.contains_key(&t.item)) {
            stay.extend(self.gauge(t).vars().into_iter().map(at))
        }
        for (id, body) in &self.bodies {
            let k = body.at;
            if let Form::Box { round } = body.form {
                let [l, t, r, b] = [k, k + 1, k + 2, k + 3];
                if ![l, t, r, b].iter().any(|&k| self.changed(k)) {
                    continue;
                }
                let (wider, taller) = (self.by(r) - self.by(l), self.by(b) - self.by(t));
                if self.small(wider) && self.small(taller) {
                    stay.extend([apart(l, r), apart(t, b)]);
                    go.extend([at(l), at(t)]);
                } else if round {
                    // The side that changed more decides about both.
                    let wide = wider.abs() >= taller.abs();
                    go.push(if wide { apart(l, r) } else { apart(t, b) });
                    for (a, b) in [(l, r), (t, b)] {
                        let far = self.changed(a) && !self.changed(b);
                        stay.push(at(if far { b } else { a }))
                    }
                } else {
                    for k in [l, t, r, b] {
                        let list = if self.changed(k) { &mut go } else { &mut stay };
                        list.push(at(k))
                    }
                }
                continue;
            }
            let all = body.anchors();
            let moved = |k: usize| self.changed(k) || self.changed(k + 1);
            if self.changed(k + 2) {
                go.push(at(k + 2))
            }
            if !all.iter().any(|&k| moved(k)) {
                continue;
            }
            if !self.changed(k + 2) {
                stay.push(at(k + 2))
            }
            let first = self.by2(all[0]);
            if all
                .iter()
                .all(|&k| self.small((self.by2(k) - first).hypot()))
            {
                // The movement is already part of the anchors.
                stay.extend(all.iter().flat_map(|&k| [at(k), at(k + 1)]));
                go.extend([at(k), at(k + 1)]);
                continue;
            }
            stay.extend([at(k), at(k + 1)]);
            let mut kept = BTreeSet::new();
            let targets = self.relations.iter().flat_map(|r| &r.targets);
            for t in targets.filter(|t| t.item == *id) {
                let own = t.spot.anchors();
                let own: Vec<_> = own.into_iter().map(|id| body.anchor(id)).collect();
                if !own.iter().any(|&k| moved(k)) {
                    continue;
                }
                if let Spot::Stem(sides) = &t.spot {
                    // The rest of a side comes along.
                    let sides = sides.iter().map(|s| s.iter().map(|&id| body.anchor(id)));
                    let still = sides.filter(|s| !s.clone().any(moved));
                    kept.extend(still.flatten())
                } else {
                    kept.extend(own.iter().copied().filter(|&k| !moved(k)))
                }
                if let [a, b] = own[..]
                    && edge(t)
                {
                    let across = move |x: &[f64]| Vec2::new(x[b] - x[a], x[b + 1] - x[a + 1]);
                    let (u, v) = (across(goal), across(&self.start));
                    if self.small((u - v).hypot()) {
                        stay.extend([apart(a, b), apart(a + 1, b + 1)])
                    } else if self.small(u.hypot() - v.hypot()) {
                        let f = move |x: &[f64]| across(x).hypot();
                        stay.push(keep(vec![a, a + 1, b, b + 1], goal, f))
                    }
                }
            }
            stay.extend(kept.into_iter().flat_map(|k| [at(k), at(k + 1)]));
            let moving = all.iter().copied().filter(|&k| moved(k));
            go.extend(moving.flat_map(|k| [at(k), at(k + 1)]))
        }
        [stay, go]
    }
    /// What followers keep if they can: their size first, then their outline
    /// and the ends of a row.
    fn habits(&self) -> [Vec<Equation<'_>>; 2] {
        let (mut sizes, mut rest) = (Vec::new(), Vec::new());
        let goal = &self.goal[..];
        for body in self.bodies.values() {
            let k = body.at;
            if let Form::Box { .. } = body.form {
                for (a, b) in [(k, k + 2), (k + 1, k + 3)] {
                    sizes.push(keep(vec![a, b], goal, move |x| x[b] - x[a]))
                }
            } else {
                sizes.push(keep(vec![k + 2], goal, move |x| x[k + 2]));
                let own = body.anchors().into_iter().flat_map(|k| [k, k + 1]);
                rest.extend(own.map(|k| keep(vec![k], goal, move |x| x[k])))
            }
        }
        let mut seen: Vec<&Target> = Vec::new();
        for t in self.relations.iter().flat_map(|r| &r.targets) {
            if seen.iter().any(|s| s.item == t.item && s.spot == t.spot) {
                continue;
            }
            seen.push(t);
            let g = self.gauge(t);
            match &t.spot {
                Spot::Edge(..) => sizes.push(keep(g.vars(), goal, move |x| g.length(x))),
                Spot::Stem(_) => {
                    let base = &self.base[..];
                    sizes.push(keep(g.vars(), goal, move |x| g.thickness(x, base)));
                    // Its middle, without the movement of the whole.
                    let n = g.normal(base, base).unwrap_or_default();
                    let k = g.body.at;
                    let f =
                        move |x: &[f64]| n.dot(g.center(x).to_vec2() - Vec2::new(x[k], x[k + 1]));
                    sizes.push(keep(g.vars(), goal, f));
                }
                _ => (),
            }
        }
        for r in &self.relations {
            if r.kind != RelationKind::EqualSpacing {
                continue;
            }
            for t in r.targets.first().into_iter().chain(r.targets.last()) {
                let g = self.gauge(t);
                rest.push(keep(g.vars(), goal, move |x| g.center(x).x));
                rest.push(keep(g.vars(), goal, move |x| g.center(x).y))
            }
        }
        [sizes, rest]
    }
    fn hard(&self, only: impl Fn(Id) -> bool) -> Vec<Equation<'_>> {
        let mut all = self.shapes();
        for r in &self.relations {
            if r.strength == Strength::Hard && only(r.id) {
                all.extend(self.equations(r))
            }
        }
        all
    }
    fn soft(&self) -> Vec<Equation<'_>> {
        let soft = |r: &&&Tie| r.strength == Strength::Soft;
        let soft = self.relations.iter().filter(soft);
        soft.flat_map(|r| self.equations(r)).collect()
    }
    /// A small set of relations that cannot hold together, or not with what the
    /// edit wants.
    fn culprits(&self, held: &[Target], reach: bool) -> Vec<Id> {
        let hard = self
            .relations
            .iter()
            .filter(|r| r.strength == Strength::Hard);
        let ids: Vec<Id> = hard.map(|r| r.id).collect();
        if ids.len() > 24 {
            return vec![];
        }
        let fits = |left: &[Id]| {
            let mut first = self.hard(|id| left.contains(&id));
            if reach {
                first.extend(self.wishes(held).into_iter().flatten())
            }
            solve(&[first], &self.goal, self.size).ok
        };
        if fits(&ids) {
            return vec![];
        }
        let mut left = ids.clone();
        for id in ids {
            let without: Vec<_> = left.iter().copied().filter(|&k| k != id).collect();
            if !fits(&without) {
                left = without
            }
        }
        left
    }
    fn satisfied(&self) -> bool {
        let near = |e: &Equation| e.error(&self.goal).abs() <= tolerance(self.size) * 10.;
        self.hard(|_| true).iter().chain(&self.soft()).all(near)
    }
    /// The same numbers, with the movement of a whole added to its anchors.
    fn placed(&self, x: &[f64]) -> Vec<f64> {
        let mut x = x.to_vec();
        for body in self.bodies.values() {
            for k in body.anchors() {
                x[k] += x[body.at];
                x[k + 1] += x[body.at + 1]
            }
        }
        x
    }
    fn run(&self, held: &[Target]) -> Plan {
        let [stay, go] = self.wishes(held);
        let [sizes, rest] = self.habits();
        let levels = [self.hard(|_| true), stay, go, self.soft(), sizes, rest];
        let mut found = solve(&levels, &self.goal, self.size);
        if !found.ok {
            // From where it was, the way is shorter.
            found = solve(&levels, &self.start, self.size)
        }
        if !found.ok {
            // Better no change than a broken relation.
            let near = |e: &Equation| e.error(&self.start).abs() <= tolerance(self.size) * 10.;
            found.ok = levels[0].iter().all(near);
            found.x = self.start.clone()
        }
        if !found.ok {
            return Plan {
                changes: vec![],
                ok: false,
                clash: self.culprits(held, false),
            };
        }
        // Whether the edit got anywhere.
        let (mut wish, mut got, mut missing) = (0., 0., 0_f64);
        for (k, v) in self.placed(&found.x).into_iter().enumerate() {
            if self.changed(k) {
                wish += self.by(k).powi(2);
                got += self.by(k) * (v - self.start[k]);
                missing = missing.max((v - self.goal[k]).abs())
            }
        }
        let far = missing > 1e-4 * self.size.max(1.);
        let stuck = far && (self.resized() || got < 0.02 * wish);
        Plan {
            changes: self.changes(&found.x),
            ok: true,
            clash: if stuck {
                self.culprits(held, true)
            } else {
                vec![]
            },
        }
    }
    /// Whether the edit changed more than the place of a member.
    fn resized(&self) -> bool {
        self.bodies.values().any(|b| {
            let k = b.at;
            if let Form::Box { .. } = b.form {
                return !self.small((self.by2(k + 2) - self.by2(k)).hypot());
            }
            let all = b.anchors();
            let apart = |&j: &usize| !self.small((self.by2(j) - self.by2(all[0])).hypot());
            self.changed(k + 2) || all.iter().any(apart)
        })
    }
    fn changes(&self, x: &[f64]) -> Vec<(Id, Change)> {
        // Noise must not touch what is already right.
        let near = |k: usize| (x[k] - self.goal[k]).abs() <= tolerance(self.size) * 0.1;
        let v = |k: usize| if near(k) { self.goal[k] } else { x[k] };
        let mut all = Vec::new();
        for (&id, body) in &self.bodies {
            let k = body.at;
            if (k..k + body.size()).all(near) {
                continue;
            }
            let change = match &body.form {
                Form::Box { .. } => Change::Rect(Rect::new(v(k), v(k + 1), v(k + 2), v(k + 3))),
                Form::Points { anchors, .. } => {
                    let by = |&id: &u32| {
                        let k = body.anchor(id);
                        let by = Vec2::new(v(k) - self.goal[k], v(k + 1) - self.goal[k + 1]);
                        (by != Vec2::ZERO).then_some((id, by))
                    };
                    Change::Points {
                        shift: Vec2::new(v(k), v(k + 1)),
                        width: (!near(k + 2)).then_some(x[k + 2]),
                        anchors: anchors.iter().filter_map(by).collect(),
                    }
                }
            };
            all.push((id, change))
        }
        all
    }
}

/// Items of all relations that work and hang together with the seeds.
fn connected<'a>(doc: &'a Document, seeds: &BTreeSet<Id>) -> (Vec<&'a Tie>, BTreeSet<Id>) {
    let mut items = seeds.clone();
    let mut found: Vec<&Tie> = Vec::new();
    let working = doc.relations.iter().filter(|r| r.strength.works());
    let mut open: Vec<_> = working.collect();
    loop {
        let (near, far): (Vec<_>, Vec<_>) = open
            .into_iter()
            .partition(|r| r.items().any(|id| items.contains(&id)));
        if near.is_empty() {
            break;
        }
        items.extend(near.iter().flat_map(|r| r.items()));
        found.extend(near);
        open = far
    }
    let used = found.iter().flat_map(|r| r.items()).collect();
    (found, used)
}
/// What an edit asks of the shapes that are related to it. None if there is
/// nothing to do. The held members keep their place if possible.
pub(crate) fn follow(
    before: &Document,
    now: &Document,
    held: &[Target],
    seeds: &BTreeSet<Id>,
) -> Option<Plan> {
    follow_to(before, now, held, seeds, None)
}
/// The same, and one relation gets another measure.
pub(crate) fn follow_to(
    before: &Document,
    now: &Document,
    held: &[Target],
    seeds: &BTreeSet<Id>,
    aim: Option<(Id, f64)>,
) -> Option<Plan> {
    if !now.relations.iter().any(|r| r.strength.works()) {
        return None;
    }
    let (old, new) = (slots(before), slots(now));
    let mut changed = seeds.clone();
    for id in now.relations.iter().flat_map(Tie::items) {
        let (Some(&a), Some(&b)) = (old.get(&id), new.get(&id)) else {
            continue;
        };
        let (a, b) = (&before.items[a], &now.items[b]);
        let moved = origin(before, &old, a) != origin(now, &new, b);
        let edited = !Arc::ptr_eq(a, b)
            && (a.rect != b.rect
                || a.kind != b.kind
                || a.width != b.width
                || a.appearance.align != b.appearance.align
                || a.stroke.is_some() != b.stroke.is_some());
        if moved || edited {
            changed.insert(id);
        }
    }
    if changed.is_empty() {
        return None;
    }
    let (relations, items) = connected(now, &changed);
    if relations.is_empty() {
        return None;
    }
    let mut system = System::new(before, now, relations, &items)?;
    system.aim = aim;
    if system.satisfied() {
        return None;
    }
    Some(system.run(held))
}

/// What the members of a relation have in common as the document is now.
pub(crate) fn measure(doc: &Document, r: &Tie) -> Option<f64> {
    let s = System::new(doc, doc, vec![r], &r.items().collect())?;
    Some(s.measure(r, &s.goal))
}

/// How a relation is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub relation: Id,
    pub kind: RelationKind,
    pub strength: Strength,
    /// Where its sign goes, for every member or gap.
    pub signs: Vec<Point>,
    /// Measured lengths.
    pub spans: Vec<[Point; 2]>,
    /// The measured or chosen number.
    pub value: Option<f64>,
    /// It does not hold at the moment.
    pub broken: bool,
}
impl Mark {
    /// Short enough for the canvas, where the lines beside it show the rest.
    pub fn text(&self) -> String {
        use RelationKind::*;
        let value = self.value.map_or(String::new(), |v| {
            let text = format!("{v:.1}");
            text.strip_suffix(".0").map_or(text.clone(), Into::into)
        });
        let text = match self.kind {
            EqualWidth | EqualSpacing | EqualLength => format!("= {value}"),
            EqualRadius => format!("= R {value}"),
            Distance => value,
            MinDistance | MinWidth => format!("≥ {value}"),
            MaxWidth => format!("≤ {value}"),
            kind => kind.symbol().into(),
        };
        match self.strength {
            Strength::Soft => format!("{text} ~"),
            Strength::Off => format!("{text} Off"),
            _ => text,
        }
    }
}
/// Marks for the given relations as the document is now.
pub(crate) fn marks(doc: &Document, chosen: &[Id]) -> Vec<Mark> {
    let chosen = doc.relations.iter().filter(|r| chosen.contains(&r.id));
    chosen.filter_map(|r| mark(doc, r)).collect()
}
fn mark(doc: &Document, r: &Tie) -> Option<Mark> {
    use RelationKind::*;
    let s = System::new(doc, doc, vec![r], &r.items().collect())?;
    let x = &s.goal[..];
    let gauges: Vec<_> = r.targets.iter().map(|t| s.gauge(t)).collect();
    let first = gauges.first()?;
    let near = |e: &Equation| e.error(x).abs() <= tolerance(s.size) * 100.;
    let broken = r.strength == Strength::Hard && !s.equations(r).iter().all(near);
    // Across the middle of a member, from edge to edge.
    let thickness = |g: &Gauge| {
        let n = match &g.target.spot {
            Spot::Shape { upright: false } => Vec2::new(0., 1.),
            _ => g.normal(x, x).unwrap_or(Vec2::new(1., 0.)),
        };
        let half = n * (g.thickness(x, x) * 0.5);
        [g.center(x) - half, g.center(x) + half]
    };
    let length = |g: &Gauge| {
        g.ends(x).unwrap_or_else(|| {
            let half = g.length(x) * 0.5;
            let upright = matches!(g.target.spot, Spot::Shape { upright: true });
            let half = Vec2::from(if upright { (0., half) } else { (half, 0.) });
            [g.center(x) - half, g.center(x) + half]
        })
    };
    let between = |k: usize| {
        let n = s.axis(r, x);
        let [(a, near), (b, far)] = [k, k + 1].map(|k| s.body(r, k, x, n));
        let (from, to) = (a + n * near, b - n * far);
        // A straight line in the direction of the measure, at the shape that
        // is touched in one place only.
        let one = |k: usize| match gauges[k].target.spot {
            Spot::Round => 1,
            // The center of a line lies on it.
            _ if r.kind == EqualSpacing && !r.single() && gauges[k].line() => 2,
            _ => 0,
        };
        let side = if one(k) > one(k + 1) { from } else { to };
        let slide = |p: Point| p + (side - p) - n * n.dot(side - p);
        [slide(from), slide(to)]
    };
    let middle =
        |s: &[[Point; 2]]| -> Vec<Point> { s.iter().map(|s| s[0].midpoint(s[1])).collect() };
    let centers = || gauges.iter().map(|g| g.center(x)).collect::<Vec<_>>();
    let mut value = r.kind.numeric().then_some(r.value);
    if r.kind.measured() {
        value = Some(s.measure(r, x))
    }
    let (signs, spans) = match r.kind {
        EqualWidth | MaxWidth | MinWidth => {
            let spans: Vec<_> = gauges.iter().map(thickness).collect();
            (middle(&spans), spans)
        }
        EqualSpacing | Distance | MinDistance | Tangent => {
            let spans: Vec<_> = (0..gauges.len() - 1).map(between).collect();
            // What does not have to hold shows how it is.
            if r.kind.numeric() && r.strength != Strength::Hard {
                value = Some(s.gap(r, 0, x))
            }
            let signs = middle(&spans);
            (signs, if r.kind == Tangent { vec![] } else { spans })
        }
        EqualRadius => {
            let half = first.length(x) * 0.5;
            let radius = |c: &Point| [*c, *c + Vec2::new(half, 0.)];
            let centers = centers();
            let spans: Vec<_> = centers.iter().map(radius).collect();
            (middle(&spans), spans)
        }
        EqualLength => (centers(), gauges.iter().map(length).collect()),
        Horizontal | Vertical if r.targets.iter().any(|t| !edge(t)) => {
            let c = centers();
            let spans = c.windows(2).map(|w| [w[0], w[1]]).collect();
            (c, spans)
        }
        Coincident => (vec![first.place(x)], vec![]),
        _ => (centers(), vec![]),
    };
    Some(Mark {
        relation: r.id,
        kind: r.kind,
        strength: r.strength,
        signs,
        spans,
        value,
        broken,
    })
}
/// Rows were once measured square to their first line, and turned with it. Now
/// their direction only depends on the shapes, and the order says which way.
pub(crate) fn straighten_rows(doc: &mut Document) {
    let mut rows = Vec::new();
    for (k, r) in doc.relations.iter().enumerate() {
        if r.kind != RelationKind::EqualSpacing || r.single() {
            continue;
        }
        let mut new = r.clone();
        let items = r.items().collect();
        let Some(s) = System::new(doc, doc, vec![r], &items) else {
            continue;
        };
        let x = &s.goal[..];
        let ends = [r.targets.first(), r.targets.last()];
        let [a, b] = ends.map(|t| s.gauge(t.unwrap()).center(x));
        new.flipped = if r.across { b.x < a.x } else { b.y < a.y };
        let gaps = |r: &Tie| -> Vec<f64> { (1..r.members()).map(|k| s.gap(r, k - 1, x)).collect() };
        let even = |g: &[f64]| g.iter().all(|v| (v - g[0]).abs() < 1e-3 * s.size);
        if r.targets.iter().any(|t| s.gauge(t).line()) && !even(&gaps(&new)) {
            new.across = s.roomy(r);
            if arrange(doc, &mut new).is_none() {
                continue;
            }
        }
        rows.push((k, new))
    }
    for (k, r) in rows {
        doc.relations[k] = r
    }
}
/// Put the members of a row in order, and find the side of the second one.
pub(crate) fn arrange(doc: &Document, r: &mut Tie) -> Option<()> {
    let items: BTreeSet<_> = r.items().collect();
    let copy = r.clone();
    let s = System::new(doc, doc, vec![&copy], &items)?;
    let x = &s.goal[..];
    let n = s.axis(&copy, x);
    let place = |t: &Target| n.dot(s.gauge(t).center(x).to_vec2());
    if r.kind == RelationKind::EqualSpacing {
        r.targets.sort_by(|a, b| place(a).total_cmp(&place(b)));
        // The direction comes from the first straight member.
        r.flipped = false;
        let sorted = r.clone();
        let s = System::new(doc, doc, vec![&sorted], &items)?;
        r.flipped = s.axis(&sorted, &s.goal).dot(n) < 0.
    } else {
        r.flipped = place(&copy.targets[1]) < place(&copy.targets[0])
    }
    Some(())
}
/// Read the members at their present places: for the first number of a relation
/// and the side on which they lie.
pub(crate) fn prepare(doc: &Document, r: &mut Tie) -> Option<()> {
    use RelationKind::*;
    let items: BTreeSet<_> = r.items().collect();
    if matches!(r.kind, EqualSpacing | Tangent | Distance | MinDistance) {
        let copy = r.clone();
        let s = System::new(doc, doc, vec![&copy], &items)?;
        let x = &s.goal[..];
        let gauges: Vec<_> = copy.targets.iter().map(|t| s.gauge(t)).collect();
        // Two shapes count by the free space between them.
        let free = |n: (f64, f64)| {
            let (n, a, b) = (Vec2::from(n), &gauges[0], &gauges[1]);
            n.dot(b.center(x) - a.center(x)).abs() - a.support(x, x, n) - b.support(x, x, n)
        };
        r.across = if gauges.len() == 2 {
            free((1., 0.)) > free((0., 1.))
        } else {
            s.roomy(r)
        };
        arrange(doc, r)?
    }
    let copy = r.clone();
    let s = System::new(doc, doc, vec![&copy], &items)?;
    let x = &s.goal[..];
    r.value = match r.kind {
        Distance | MinDistance => s.gap(&copy, 0, x).max(0.),
        MaxWidth | MinWidth => s.gauge(&copy.targets[0]).thickness(x, x),
        _ => 0.,
    };
    Some(())
}

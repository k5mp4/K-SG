//! Which anchor of a changed outline is which one of the outline before. Places
//! decide, and where several anchors share one place, their neighbors do.
use super::*;
use std::collections::{BTreeSet, HashMap};

/// Anchors count as unmoved within this distance.
const SAME: f64 = 1e-7;
/// How many neighbors in each direction tell coinciding anchors apart.
const REACH: usize = 4;

struct Node {
    element: usize,
    at: Point,
    before: Option<usize>,
    after: Option<usize>,
    /// Ends of the handles, seen from the anchor.
    arms: [Vec2; 2],
}
fn nodes(path: &BezPath) -> Vec<Node> {
    let el = path.elements();
    let mut nodes: Vec<Node> = Vec::new();
    for (range, closed) in path_tools::contours(path) {
        let first = nodes.len();
        let start = el[range.start].end_point();
        // A closed outline can repeat its first anchor at the end.
        let seam = closed && range.len() > 2 && el[range.end - 1].end_point() == start;
        let count = range.len() - usize::from(seam);
        for (n, k) in range.clone().take(count).enumerate() {
            let at = el[k].end_point().unwrap_or_default();
            let incoming = if n == 0 && seam { range.end - 1 } else { k };
            let arm = |e: Option<&PathEl>, last: bool| match e {
                Some(PathEl::CurveTo(a, b, _)) => (if last { *b } else { *a }) - at,
                Some(PathEl::QuadTo(q, _)) => (*q - at) * (2. / 3.),
                _ => Vec2::ZERO,
            };
            let into = arm(el.get(incoming).filter(|_| n > 0 || seam), true);
            let out = arm(el.get(k + 1).filter(|_| k + 1 < range.end), false);
            let ring = |step: usize| closed.then(|| first + (n + step) % count);
            nodes.push(Node {
                element: k,
                at,
                before: if n > 0 {
                    Some(first + n - 1)
                } else {
                    ring(count - 1)
                },
                after: if n + 1 < count {
                    Some(first + n + 1)
                } else {
                    ring(1)
                },
                arms: [into, out],
            })
        }
    }
    nodes
}
fn walk(nodes: &[Node], from: usize, forward: bool) -> Vec<Point> {
    let next = |&k: &usize| {
        if forward {
            nodes[k].after
        } else {
            nodes[k].before
        }
    };
    std::iter::successors(next(&from), next)
        .take(REACH)
        .map(|k| nodes[k].at)
        .collect()
}
/// How well two lists of neighbors agree, where either may have gained some.
fn agreement(a: &[Point], b: &[Point]) -> usize {
    let mut row = vec![0; b.len() + 1];
    for p in a {
        let mut diagonal = 0;
        for (j, q) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if p.distance(*q) < SAME {
                diagonal + 1
            } else {
                above.max(row[j])
            };
            diagonal = above
        }
    }
    row[b.len()]
}
fn likeness(old: &[Node], i: usize, new: &[Node], j: usize) -> usize {
    let [a, b] = [true, false].map(|f| walk(old, i, f));
    let [c, d] = [true, false].map(|f| walk(new, j, f));
    let arms = |flip: bool| {
        let theirs = new[j].arms;
        let theirs = if flip { [theirs[1], theirs[0]] } else { theirs };
        let same = (0..2).filter(|&k| (old[i].arms[k] - theirs[k]).hypot() < SAME);
        same.count()
    };
    let along = 2 * (agreement(&a, &c) + agreement(&b, &d)) + arms(false);
    let against = 2 * (agreement(&a, &d) + agreement(&b, &c)) + arms(true);
    along.max(against)
}

/// New elements by the elements of the anchors before.
pub(crate) struct Track(HashMap<usize, usize>);
impl Track {
    pub fn new(old: &BezPath, new: &BezPath) -> Self {
        let (a, b) = (nodes(old), nodes(new));
        let cell = |p: Point| ((p.x * 1e3).floor() as i64, (p.y * 1e3).floor() as i64);
        let mut places: HashMap<_, Vec<usize>> = HashMap::new();
        for (j, n) in b.iter().enumerate() {
            places.entry(cell(n.at)).or_default().push(j)
        }
        let here = |p: Point| {
            let (x, y) = cell(p);
            let mut found = Vec::new();
            for key in (x - 1..=x + 1).flat_map(|x| (y - 1..=y + 1).map(move |y| (x, y))) {
                let all = places.get(&key).into_iter().flatten().copied();
                found.extend(all.filter(|&j| b[j].at.distance(p) < SAME))
            }
            found
        };
        let mut to = vec![None; a.len()];
        let mut used = vec![false; b.len()];
        let mut unsure = Vec::new();
        for (i, n) in a.iter().enumerate() {
            for j in here(n.at) {
                // The usual place has one anchor before and after.
                unsure.push((
                    likeness(&a, i, &b, j),
                    n.element.abs_diff(b[j].element),
                    i,
                    j,
                ))
            }
        }
        unsure.sort_by_key(|&(score, shift, i, j)| (std::cmp::Reverse(score), shift, i, j));
        for (_, _, i, j) in unsure {
            if to[i].is_none() && !used[j] {
                to[i] = Some(j);
                used[j] = true
            }
        }
        // One that moved between two others that did not.
        for i in 0..a.len() {
            if to[i].is_some() {
                continue;
            }
            let around = [a[i].before, a[i].after].map(|k| k.and_then(|k| to[k]));
            let [Some(p), Some(q)] = around else { continue };
            let between = |j: &usize| {
                let sides = [b[*j].before, b[*j].after];
                !used[*j] && (sides == [Some(p), Some(q)] || sides == [Some(q), Some(p)])
            };
            if let Some(j) = (0..b.len()).find(between) {
                to[i] = Some(j);
                used[j] = true
            }
        }
        Self(
            to.iter()
                .enumerate()
                .filter_map(|(i, j)| Some((a[i].element, b[(*j)?].element)))
                .collect(),
        )
    }
    pub fn get(&self, element: usize) -> Option<usize> {
        self.0.get(&element).copied()
    }
    /// G2 locks on the anchors that are still there and can keep one.
    pub fn locks(&self, locks: &BTreeSet<usize>, new: &BezPath) -> BTreeSet<usize> {
        if locks.is_empty() {
            return BTreeSet::new();
        }
        let joints: BTreeSet<_> = junctions(new)
            .into_iter()
            .filter(|j| j.lockable)
            .map(|j| j.index)
            .collect();
        let found = locks.iter().filter_map(|&k| self.get(k));
        found.filter(|k| joints.contains(k)).collect()
    }
    pub fn kinds(&self, kinds: &anchors::Kinds, new: &BezPath) -> anchors::Kinds {
        if kinds.is_empty() {
            return Default::default();
        }
        let joints: BTreeSet<_> = junctions(new).into_iter().map(|j| j.index).collect();
        let found = kinds.iter().filter_map(|(&k, v)| Some((self.get(k)?, *v)));
        found.filter(|(k, _)| joints.contains(k)).collect()
    }
}

/// Whether both outlines have the same anchors in the same order, so that every
/// element stands for the same anchor as before.
pub(crate) fn same_order(old: &BezPath, new: &BezPath) -> bool {
    let kind = |e: &PathEl| match e {
        PathEl::MoveTo(_) => 0,
        PathEl::ClosePath => 1,
        _ => 2,
    };
    let (a, b) = (old.elements(), new.elements());
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| kind(a) == kind(b))
}

impl Item {
    /// The lasting number of an anchor, which is given by its element.
    pub(crate) fn point_id(&self, element: usize) -> Option<u32> {
        let Kind::Path(path) = &self.kind else {
            return None;
        };
        path.elements().get(element)?.end_point()?;
        match self.point_ids.get(element) {
            Some(&id) => (id > 0).then_some(id),
            None => Some(element as u32 + 1),
        }
    }
    /// The element that an anchor with this number has now.
    pub(crate) fn point_at(&self, id: u32) -> Option<usize> {
        let Kind::Path(path) = &self.kind else {
            return None;
        };
        let k = if self.point_ids.is_empty() {
            (id as usize).checked_sub(1)?
        } else {
            self.point_ids.iter().position(|&v| v == id)?
        };
        path.elements().get(k)?.end_point().map(|_| k)
    }
    /// Keep the numbers of the anchors after the outline of this item changed.
    /// New anchors get numbers that were not used before.
    pub(crate) fn renumber(&mut self, before: &Item) {
        let (Kind::Path(old), Kind::Path(new)) = (&before.kind, &self.kind) else {
            self.point_ids.clear();
            return;
        };
        if same_order(old, new) {
            self.point_ids = before.point_ids.clone();
            return;
        }
        // In the coordinates of the item, where unmoved anchors stay in place.
        let track = Track::new(&before.kind.path(before.rect), &self.kind.path(self.rect));
        let known = (0..old.elements().len()).filter_map(|k| Some((k, before.point_id(k)?)));
        let known: Vec<_> = known.collect();
        let mut next = known.iter().map(|k| k.1).max().unwrap_or(0) + 1;
        let mut ids = vec![0; new.elements().len()];
        for (k, id) in known {
            if let Some(k) = track.get(k) {
                ids[k] = id
            }
        }
        for (k, e) in new.elements().iter().enumerate() {
            if ids[k] == 0 && e.end_point().is_some() {
                ids[k] = next;
                next += 1
            }
        }
        self.point_ids = ids
    }
    pub(crate) fn valid_point_ids(&self) -> bool {
        if self.point_ids.is_empty() {
            return true;
        }
        let Kind::Path(path) = &self.kind else {
            return false;
        };
        let mut seen = std::collections::HashSet::new();
        self.point_ids.len() == path.elements().len()
            && self
                .point_ids
                .iter()
                .all(|&id| id == 0 || id < 1 << 30 && seen.insert(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two loops that share the place of elements 0 and 3.
    const EIGHT: &str = "M50 50 C80 20 100 20 100 50 C100 80 80 80 50 50 \
                         C20 20 0 20 0 50 C0 80 20 80 50 50 Z";
    fn eight() -> BezPath {
        BezPath::from_svg(EIGHT).unwrap()
    }
    #[test]
    fn coinciding_anchors_stay_apart() {
        let old = eight();
        // Elements 0 and 2 lie at the same place.
        let new = split_segment(&old, 1, 0.5).unwrap();
        let t = Track::new(&old, &new);
        assert_eq!([0, 1, 2, 3].map(|k| t.get(k)), [0, 2, 3, 4].map(Some));
        let t = Track::new(&new, &old);
        assert_eq!(
            [0, 1, 2, 3, 4].map(|k| t.get(k)),
            [Some(0), None, Some(1), Some(2), Some(3)]
        );
        // The first of both is gone.
        let less = remove_anchor(&old, 2).unwrap();
        let t = Track::new(&old, &less);
        assert_eq!(t.get(2), None);
        assert_eq!(
            less.elements()[t.get(3).unwrap()].end_point(),
            old.elements()[3].end_point()
        );
    }
    #[test]
    fn a_reversed_or_opened_outline_is_followed() {
        let old = eight();
        let back = old.reverse_subpaths();
        let t = Track::new(&old, &back);
        for k in 0..4 {
            let j = t.get(k).unwrap();
            assert_eq!(
                old.elements()[k].end_point(),
                back.elements()[j].end_point()
            );
        }
        // The neighbors tell that the seam is still the seam.
        let around = |p: &BezPath, k: usize| {
            let all = nodes(p);
            let n = all.iter().position(|n| n.element == k).unwrap();
            let mut v = [walk(&all, n, true)[0], walk(&all, n, false)[0]].map(|p| p.x as i64);
            v.sort_unstable();
            (v, all[n].arms.map(|a| a.x > 0.))
        };
        let (a, b) = (around(&old, 0), around(&back, t.get(0).unwrap()));
        assert_eq!((a.0, a.1[0]), (b.0, b.1[1]));
        let (open, _) = path_tools::open_at(&old, 1).unwrap();
        let t = Track::new(&old, &open);
        let mut found: Vec<_> = (0..4).filter_map(|k| t.get(k)).collect();
        found.sort_unstable();
        found.dedup();
        assert_eq!(found.len(), 4);
    }
    #[test]
    fn numbers_survive_edits_and_are_not_reused() {
        let make = |p: &BezPath| {
            let (kind, rect) = normalize_path(p).unwrap();
            Item::new(kind, rect, 0)
        };
        let old = make(&eight());
        let mut new = make(&split_segment(&eight(), 1, 0.5).unwrap());
        new.renumber(&old);
        assert!(new.valid_point_ids());
        assert_eq!(new.point_at(3), Some(3));
        assert_eq!(new.point_id(1), Some(6));
        let mut last = make(&eight());
        last.renumber(&new);
        assert_eq!(last.point_at(3), Some(2));
        assert_eq!(last.point_at(6), None);
    }
}

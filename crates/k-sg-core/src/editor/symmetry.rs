//! Keep symmetric artwork symmetric while its points and handles are edited.
use super::*;
use crate::deform::serif;
use crate::symmetry::{Matching, Net, Symmetry, between, own, repeat, settle};

/// What currently follows the edited outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Mirroring {
    /// Other shapes, each with its relation. Empty if the outline itself is
    /// symmetric and its other side follows.
    pub partners: Vec<(Id, Symmetry)>,
    pub own: Option<Symmetry>,
    /// Place of this choice among all that were found.
    pub index: usize,
    pub count: usize,
}
enum Link {
    Shapes(Vec<(Id, Symmetry)>),
    Own(Symmetry, Matching),
}
/// Remembers a choice for other shapes and later revisions.
#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Shapes,
    /// Kind and direction, as in `Symmetry::rank`.
    Own((u8, f64)),
}
impl Link {
    fn matches(&self, choice: Choice) -> bool {
        match (self, choice) {
            (Self::Shapes(_), Choice::Shapes) => true,
            (Self::Own(s, _), Choice::Own((kind, angle))) => {
                let (k, a) = s.rank();
                k == kind && (a - angle).abs() < 0.01
            }
            _ => false,
        }
    }
}
/// Derived from one revision and shape, before an edit changes it.
#[derive(Default)]
pub(super) struct Links {
    key: Option<(u64, Option<Id>, bool)>,
    net: Net,
    found: Vec<Link>,
    choice: Option<Choice>,
}
impl Links {
    fn index(&self) -> usize {
        self.choice
            .and_then(|c| self.found.iter().position(|l| l.matches(c)))
            .unwrap_or(0)
    }
    fn active(&self) -> Option<&Link> {
        self.found.get(self.index())
    }
    fn own(&self) -> Option<&Matching> {
        match self.active()? {
            Link::Own(_, m) => Some(m),
            _ => None,
        }
    }
}

impl Editor {
    /// Find what is symmetric to the edited shape. Call before reading
    /// `mirroring`. Cheap while nothing changes.
    pub fn refresh_symmetry(&mut self) {
        if self.dragging() {
            return;
        }
        let id = self.curve_id();
        let key = Some((self.state.rev, id, self.mirror));
        if self.links.key == key {
            return;
        }
        self.links.key = key;
        self.links.found.clear();
        let Some(id) = id.filter(|_| self.mirror) else {
            return;
        };
        let Some(net) = Net::new(&self.eval(id).path) else {
            return;
        };
        let partners = self.partners(id, &net);
        if !partners.is_empty() {
            self.links.found.push(Link::Shapes(partners))
        }
        let own = own(&net).into_iter().map(|(s, m)| Link::Own(s, m));
        self.links.found.extend(own);
        self.links.net = net;
    }
    /// Shapes beside this one that are its mirror images.
    fn partners(&self, id: Id, net: &Net) -> Vec<(Id, Symmetry)> {
        let parent = self.item(id).parent;
        let center = self.eval(id).rect.center();
        // One element more or less, because a closing line may be implied.
        let path = &self.eval(id).path;
        let size = path.elements().len();
        let slack = net.contours.len();
        let mut found = Vec::new();
        let mut copies = Vec::new();
        for i in self.doc().items() {
            if i.id == id || i.parent != parent || i.kind.frame() || self.hidden(i.id) {
                continue;
            }
            let other = self.eval(i.id);
            if other.path.elements().len().abs_diff(size) > slack {
                continue;
            }
            let Some(other_net) = Net::new(&other.path) else {
                continue;
            };
            let (ways, copy) = between(net, &other_net);
            let distance = other.rect.center().distance(center);
            let list = if copy { &mut copies } else { &mut found };
            if !ways.is_empty() {
                list.extend(ways.into_iter().map(|s| (s, distance, i.id)));
            }
        }
        // Rows and grids of equal shapes are repetition, not symmetry.
        let first = copies.first().map(|c| c.2);
        if copies.iter().all(|c| Some(c.2) == first) {
            found.append(&mut copies)
        }
        found.sort_by(|a, b| {
            let key = |v: &(Symmetry, f64, Id)| (v.0.rank(), v.1);
            key(a).partial_cmp(&key(b)).unwrap()
        });
        let tolerance = 4. * net.tolerance();
        let mut result: Vec<(Id, Symmetry)> = Vec::new();
        for (s, _, other) in found {
            if result
                .iter()
                .all(|&(k, t)| k != other && s.fits(t, tolerance))
            {
                result.push((other, s))
            }
        }
        result
    }
    pub fn mirroring(&self) -> Option<Mirroring> {
        let links = &self.links;
        if !self.mirror || links.key?.1 != self.curve_id() {
            return None;
        }
        let (partners, own) = match links.active()? {
            Link::Shapes(p) => (p.clone(), None),
            Link::Own(s, _) => (vec![], Some(*s)),
        };
        Some(Mirroring {
            partners,
            own,
            index: links.index(),
            count: links.found.len(),
        })
    }
    /// Use the next symmetry that was found. The choice stays for similar shapes.
    pub fn next_symmetry(&mut self) {
        self.cancel();
        self.refresh_symmetry();
        let links = &mut self.links;
        if links.found.is_empty() {
            return;
        }
        let next = (links.index() + 1) % links.found.len();
        links.choice = Some(match &links.found[next] {
            Link::Shapes(_) => Choice::Shapes,
            Link::Own(s, _) => Choice::Own(s.rank()),
        })
    }

    /// Element of the anchor on the other side of the same outline.
    pub(super) fn twin_anchor(&self, index: usize) -> Option<usize> {
        let net = &self.links.net;
        let slot = net.anchor(index)?;
        let twin = net.anchor_element(self.links.own()?.image(slot))?;
        (net.anchor(twin) != Some(slot)).then_some(twin)
    }
    /// Element of the span on the other side, and whether it runs backwards. A
    /// span across the axis is its own twin.
    pub(super) fn twin_span(&self, index: usize) -> Option<(usize, bool)> {
        let net = &self.links.net;
        let (slot, reversed) = self.links.own()?.span(net.span(index)?);
        Some((net.span_element(slot)?, reversed))
    }
    /// The corner on the other side, where a rounded one is named by the start
    /// of its arc.
    pub(super) fn twin_corner(&self, item: &Item, index: usize) -> Option<usize> {
        let path = item
            .kind
            .path_with_corners(item.rect, &item.corner_overrides);
        let (_, _, radius) = LineCorner::source(&path, index)?;
        if radius > 0. {
            let net = &self.links.net;
            let (arc, _) = self.twin_span(index + 1)?;
            let twin = net.anchor_element(net.span(arc)?)?;
            (twin != index).then_some(twin)
        } else {
            self.twin_anchor(index)
        }
    }
    pub(super) fn round_linked(
        &self,
        item: &mut Item,
        index: usize,
        radius: f64,
    ) -> Option<(usize, f64)> {
        let radius = match self.twin_corner(item, index) {
            Some(twin) => item.round_twins(index, twin, radius)?.0,
            None => item.round_path(index, radius)?,
        };
        Some((index, radius))
    }
    /// Split a span and its twin. Also returns the index of the first new anchor.
    pub(super) fn split_twins(
        &self,
        path: &BezPath,
        index: usize,
        t: f64,
    ) -> Option<(BezPath, usize)> {
        let Some((twin, reversed)) = self.twin_span(index) else {
            return Some((split_segment(path, index, t)?, index));
        };
        let other = if reversed { 1. - t } else { t };
        if twin != index {
            // Later elements first, so that the earlier index stays valid.
            let mut cuts = [(index, t), (twin, other)];
            cuts.sort_by_key(|c| std::cmp::Reverse(c.0));
            let mut result = path.clone();
            for (i, t) in cuts {
                result = split_segment(&result, i, t)?
            }
            return Some((result, index + usize::from(twin < index)));
        }
        let (low, high) = (t.min(other), t.max(other));
        if high - low < 0.04 {
            // Next to the axis, one anchor on it is enough.
            let t = if reversed { 0.5 } else { t };
            return Some((split_segment(path, index, t)?, index));
        }
        let result = split_segment(path, index, high)?;
        let result = split_segment(&result, index, low / high)?;
        Some((result, index + usize::from(t > other)))
    }

    /// Carry an edit of this shape over to whatever is symmetric to it. Needs
    /// the document before the edit. Without a lead, the edit itself has
    /// already treated both sides of the outline.
    pub(super) fn link(&mut self, id: Id, before: &Document, lead: Option<Lead>) {
        if !self.mirror || self.links.key.and_then(|k| k.1) != Some(id) {
            return;
        }
        let links = std::mem::take(&mut self.links);
        let original = &before.items[self.index.slots[&id]];
        let changed = {
            let now = self.item(id);
            now.kind != original.kind
                || now.rect != original.rect
                || now.g2_locks != original.g2_locks
        };
        match links.active() {
            Some(Link::Shapes(partners)) => {
                for &(other, symmetry) in partners {
                    if changed {
                        let path = symmetry.affine() * self.eval(id).path.clone();
                        let locks = self.item(id).g2_locks.clone();
                        let serifs = self.partner_serifs(id, other, before, symmetry);
                        self.edit(other).serifs.clear();
                        self.store_curve(other, &path, locks);
                        if !serifs.is_empty() {
                            self.edit(other).serifs = serifs;
                            self.index.update(&self.state.doc, other)
                        }
                    } else {
                        let slot = self.index.slots[&other];
                        self.state.doc.items[slot] = before.items[slot].clone();
                        self.index.update(&self.state.doc, other);
                    }
                    if self.derived(other) {
                        self.index.refresh_effects(&self.state.doc)
                    }
                }
            }
            Some(Link::Own(symmetry, matching)) if changed => {
                if let Some(lead) = lead {
                    let released = original.g2_locks.clone();
                    self.mirror_side(id, &links.net, &released, &lead, *symmetry, matching)
                }
            }
            _ => (),
        }
        self.links = links;
    }
    /// The endings of a partner on its new outline, which has the anchors of the
    /// edited shape instead of its own.
    fn partner_serifs(
        &self,
        id: Id,
        other: Id,
        before: &Document,
        symmetry: Symmetry,
    ) -> Vec<Serif> {
        let [lead, partner] = [id, other].map(|k| &before.items[self.index.slots[&k]]);
        if partner.serifs.is_empty() {
            return vec![];
        }
        let outline = |i: &Item| {
            let rect = i.rect + self.index.offset(self.doc(), i.parent);
            i.kind.path_with_corners(rect, &i.corner_overrides)
        };
        let source = outline(lead);
        let image = symmetry.affine() * source.clone();
        let serifs = serif::transfer(&partner.serifs, &outline(partner), &image, 1e-3);
        let now = &self.eval(id).path;
        if now.elements().len() == source.elements().len() {
            return serifs;
        }
        let new = symmetry.affine() * now.clone();
        serif::transfer(&serifs, &image, &new, 1e-6)
    }
    fn mirror_side(
        &mut self,
        id: Id,
        old: &Net,
        locked: &std::collections::BTreeSet<usize>,
        lead: &Lead,
        symmetry: Symmetry,
        matching: &Matching,
    ) {
        let edited = self.eval(id).path.clone();
        let Some(mut path) = repeat(old, &edited, lead, symmetry, matching) else {
            return;
        };
        let mut locks = self.item(id).g2_locks.clone();
        // A joint released on this side is released on the other side too.
        for &k in locked.difference(&locks.clone()) {
            let twin = old.anchor(k).map(|slot| matching.image(slot));
            if let Some(twin) = twin.and_then(|slot| old.anchor_element(slot)) {
                locks.remove(&twin);
            }
        }
        if path.elements().len() != edited.elements().len() {
            let (Some(a), Some(b)) = (Net::new(&edited), Net::new(&path)) else {
                return;
            };
            locks = locks
                .iter()
                .filter_map(|&k| b.anchor_element(a.anchor(k)?))
                .collect();
        }
        let conflicts = |path: &BezPath, locks: &std::collections::BTreeSet<usize>| {
            junctions(path)
                .iter()
                .filter(|j| locks.contains(&j.index) && j.continuity != Continuity::Smooth)
                .count()
        };
        if !locks.is_empty()
            && conflicts(&path, &locks) > conflicts(&edited, &self.item(id).g2_locks)
        {
            let mut solved = path.clone();
            smooth::constrain(&mut solved, &locks);
            if let Some(even) = settle(old, &solved, symmetry, matching) {
                path = even
            }
        }
        self.store_curve(id, &path, locks);
    }
}

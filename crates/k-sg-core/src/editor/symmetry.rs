//! Keep symmetric artwork symmetric while its points and handles are edited.
use super::*;
use crate::deform::serif;
use crate::symmetry::{Image, Net, Symmetry, between, images, moved, own, repeat, settle};

/// What currently follows the edited outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Mirroring {
    /// Other shapes, each with its relation. Empty if the outline itself is
    /// symmetric and its other side follows.
    pub partners: Vec<(Id, Symmetry)>,
    pub own: Option<Symmetry>,
    /// The outline keeps it, whether or not the general switch is on.
    pub kept: bool,
    /// Place of this choice among all that were found.
    pub index: usize,
    pub count: usize,
}
enum Link {
    Shapes(Vec<(Id, Symmetry)>),
    Own(Symmetry, Vec<Image>),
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
    kept: bool,
    net: Net,
    found: Vec<Link>,
    choice: Option<Choice>,
    /// Translation of the whole shape during an in-progress drag.
    shift: Vec2,
}
fn translate_symmetry(s: Symmetry, by: Vec2) -> Symmetry {
    if by == Vec2::ZERO {
        return s;
    }
    match s {
        Symmetry::Line { at, angle } => Symmetry::Line { at: at + by, angle },
        Symmetry::Point(at) => Symmetry::Point(at + by),
        Symmetry::Turn { at, count } => Symmetry::Turn { at: at + by, count },
    }
}
impl Links {
    pub(super) fn clear_shift(&mut self) {
        self.shift = Vec2::ZERO;
    }
    fn index(&self) -> usize {
        self.choice
            .and_then(|c| self.found.iter().position(|l| l.matches(c)))
            .unwrap_or(0)
    }
    fn active(&self) -> Option<&Link> {
        self.found.get(self.index())
    }
    fn own(&self) -> Option<&Vec<Image>> {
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
        self.links.shift = Vec2::ZERO;
        let axis = id.and_then(|id| self.axis_of(id));
        self.links.kept = axis.is_some();
        let Some(id) = id.filter(|_| self.mirror || axis.is_some()) else {
            return;
        };
        let Some(net) = Net::new(&self.eval(id).path) else {
            return;
        };
        if let Some(axis) = axis {
            let s = axis.symmetry();
            self.links.found = images(&net, s)
                .map(|m| Link::Own(s, m))
                .into_iter()
                .collect();
            self.links.net = net;
            return;
        }
        let partners = self.partners(id, &net);
        if !partners.is_empty() {
            self.links.found.push(Link::Shapes(partners))
        }
        let own = own(&net)
            .into_iter()
            .map(|(s, m)| Link::Own(s, vec![(s.affine(), m)]));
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
        // Copies of the same part follow by themselves, and a part that was made
        // unique has to stay apart from the shapes it came from.
        let own = self.doc().copy_of(self.item(id));
        for i in self.doc().items() {
            if i.id == id || i.parent != parent || i.kind.frame() || self.hidden(i.id) {
                continue;
            }
            if self.doc().copy_of(i) != own {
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
        if !(self.mirror || links.kept) || links.key?.1 != self.curve_id() {
            return None;
        }
        let (partners, own) = match links.active()? {
            Link::Shapes(p) => (p.clone(), None),
            Link::Own(s, _) => (vec![], Some(translate_symmetry(*s, links.shift))),
        };
        Some(Mirroring {
            partners,
            own,
            kept: links.kept,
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

    /// Elements of the anchors in the other parts of the same outline.
    pub(super) fn twin_anchors(&self, index: usize) -> Vec<usize> {
        let net = &self.links.net;
        let (Some(images), Some(slot)) = (self.links.own(), net.anchor(index)) else {
            return vec![];
        };
        let twins = images.iter().map(|i| i.1.image(slot));
        let twins = twins.filter(|&s| s != slot);
        twins.filter_map(|s| net.anchor_element(s)).collect()
    }
    /// Elements of the spans in the other parts, and whether they run backwards.
    /// A span across the axis is its own twin.
    pub(super) fn twin_spans(&self, index: usize) -> Vec<(usize, bool)> {
        let net = &self.links.net;
        let (Some(images), Some(slot)) = (self.links.own(), net.span(index)) else {
            return vec![];
        };
        let twins = images.iter().map(|i| i.1.span(slot));
        twins
            .filter_map(|(s, reversed)| Some((net.span_element(s)?, reversed)))
            .collect()
    }
    /// The corners in the other parts, where a rounded one is named by the start
    /// of its arc.
    pub(super) fn twin_corners(&self, item: &Item, index: usize) -> Vec<usize> {
        let path = item
            .kind
            .path_with_corners(item.rect, &item.corner_overrides);
        let Some((_, _, radius)) = LineCorner::source(&path, index) else {
            return vec![];
        };
        if radius > 0. {
            let net = &self.links.net;
            let arcs = self.twin_spans(index + 1).into_iter();
            arcs.filter_map(|(arc, _)| net.anchor_element(net.span(arc)?))
                .filter(|&twin| twin != index)
                .collect()
        } else {
            self.twin_anchors(index)
        }
    }
    pub(super) fn round_linked(
        &self,
        item: &mut Item,
        index: usize,
        radius: f64,
    ) -> Option<(usize, f64)> {
        let twins = self.twin_corners(item, index);
        let radius = if twins.is_empty() {
            item.round_path(index, radius)?
        } else {
            item.round_twins(index, &twins, radius)?.0
        };
        Some((index, radius))
    }
    /// Split a span and its twins. Also returns the index of the first new anchor.
    pub(super) fn split_twins(
        &self,
        path: &BezPath,
        index: usize,
        t: f64,
    ) -> Option<(BezPath, usize)> {
        let twins = self.twin_spans(index);
        if !twins.contains(&(index, true)) {
            // Later elements first, so that the earlier index stays valid.
            let mut cuts = vec![(index, t)];
            for (twin, reversed) in twins {
                if cuts.iter().all(|c| c.0 != twin) {
                    cuts.push((twin, if reversed { 1. - t } else { t }))
                }
            }
            cuts.sort_by_key(|c| std::cmp::Reverse(c.0));
            let mut result = path.clone();
            for &(i, t) in &cuts {
                result = split_segment(&result, i, t)?
            }
            let before = cuts.iter().filter(|c| c.0 < index).count();
            return Some((result, index + before));
        }
        let other = 1. - t;
        let (low, high) = (t.min(other), t.max(other));
        if high - low < 0.04 {
            // Next to the axis, one anchor on it is enough.
            return Some((split_segment(path, index, 0.5)?, index));
        }
        let result = split_segment(path, index, high)?;
        let result = split_segment(&result, index, low / high)?;
        Some((result, index + usize::from(t > other)))
    }

    /// Carry an edit of this shape over to whatever is symmetric to it. Needs
    /// the document before the edit. Without a lead, the edit itself has
    /// already treated both sides of the outline.
    pub(super) fn link(&mut self, id: Id, before: &Document, lead: Option<Lead>) {
        if !(self.mirror || self.links.kept) || self.links.key.and_then(|k| k.1) != Some(id) {
            return;
        }
        let mut links = std::mem::take(&mut self.links);
        links.shift = Vec2::ZERO;
        let original = &before.items[self.index.slots[&id]];
        let changed = {
            let now = self.item(id);
            now.kind != original.kind
                || now.rect != original.rect
                || now.g2_locks != original.g2_locks
                || now.anchor_kinds != original.anchor_kinds
        };
        match links.active() {
            Some(Link::Shapes(partners)) => {
                for &(other, symmetry) in partners {
                    if changed {
                        let path = symmetry.affine() * self.eval(id).path.clone();
                        let locks = self.item(id).g2_locks.clone();
                        let serifs = self.partner_serifs(id, other, before, symmetry);
                        let kinds = self.item(id).anchor_kinds.clone();
                        let image = self.edit(other);
                        image.serifs.clear();
                        image.anchor_kinds.clear();
                        self.store_curve(other, &path, locks);
                        // Its anchors now follow the order of the edited shape.
                        let image = self.edit(other);
                        image.anchor_kinds = kinds;
                        image.recipe = None;
                        self.number_link(id, other, before, symmetry);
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
            Some(Link::Own(_, images)) if changed => {
                if let Some(net) = Net::new(&self.eval(id).path)
                    && let Some(by) = moved(&links.net, &net)
                {
                    // The whole shape translated: move the symmetry axis along with it.
                    links.shift = by;
                    if links.kept
                        && let Some(axis) = original.symmetry
                    {
                        let offset = self.index.offset(self.doc(), original.parent);
                        let mut axis = axis.placed(original.rect + offset);
                        axis.at += by;
                        let r = self.eval(id).rect;
                        self.edit(id).symmetry = Some(axis.stored(r));
                    }
                    self.links = links;
                    return;
                }
                if let Some(lead) = lead {
                    let released = original.g2_locks.clone();
                    let kinds = original.anchor_kinds.clone();
                    self.mirror_kinds(id, &links.net, &kinds, images);
                    self.mirror_side(id, &links.net, &released, &lead, images, links.kept)
                }
            }
            _ => (),
        }
        self.links = links;
    }
    fn number_link(&mut self, id: Id, other: Id, before: &Document, symmetry: Symmetry) {
        if before.relations.is_empty() {
            return;
        }
        let [lead, partner] = [id, other].map(|k| before.items[self.index.slots[&k]].clone());
        let [a, b] = [&lead, &partner].map(|i| self.index.offset(self.doc(), i.parent));
        let source = lead
            .kind
            .path_with_corners(lead.rect + a, &lead.corner_overrides);
        let image = Affine::translate(-b) * (symmetry.affine() * source);
        self.number_partner(other, &partner, &image)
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
    /// An anchor that got another kind here gets it on the other side too.
    fn mirror_kinds(
        &mut self,
        id: Id,
        old: &Net,
        before: &crate::anchors::Kinds,
        images: &[Image],
    ) {
        let now = &self.item(id).anchor_kinds;
        if now == before {
            return;
        }
        let Some(net) = Net::new(&self.eval(id).path).filter(|n| n.same_shape(old)) else {
            return;
        };
        let mut kinds = now.clone();
        for (&k, &kind) in now {
            let Some(slot) = net.anchor(k) else { continue };
            let was = old.anchor_element(slot).and_then(|k| before.get(&k));
            if was == Some(&kind) {
                continue;
            }
            for (_, m) in images {
                if let Some(twin) = net.anchor_element(m.image(slot)) {
                    kinds.insert(twin, kind);
                }
            }
        }
        self.edit(id).anchor_kinds = kinds
    }
    fn mirror_side(
        &mut self,
        id: Id,
        old: &Net,
        locked: &std::collections::BTreeSet<usize>,
        lead: &Lead,
        images: &[Image],
        always: bool,
    ) {
        let edited = self.eval(id).path.clone();
        let Some(mut path) = repeat(old, &edited, lead, images, always) else {
            return;
        };
        let mut locks = self.item(id).g2_locks.clone();
        // A joint released on this side is released on the other side too.
        for &k in locked.difference(&locks.clone()) {
            let Some(slot) = old.anchor(k) else { continue };
            for (_, m) in images {
                if let Some(twin) = old.anchor_element(m.image(slot)) {
                    locks.remove(&twin);
                }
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
            if let Some(even) = settle(old, &solved, images) {
                path = even
            }
        }
        self.store_curve(id, &path, locks);
    }
}

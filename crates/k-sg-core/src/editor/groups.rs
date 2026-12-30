//! Selecting, building and taking apart groups and masks.
use super::*;

/// Artwork in transit, with the groups that were copied as a whole.
/// What a new group does with its members.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Wrap {
    Plain,
    Mask,
    Metaball(Metaball),
    Morph(Morph),
    /// The first copy of a part, which may hold a single shape.
    Part,
}
#[derive(Clone, Default)]
pub(super) struct Copied {
    pub items: Vec<Item>,
    pub effects: Vec<Combination>,
    pub groups: Groups,
    pub relations: Vec<Tie>,
    pub brushes: Brushes,
}

impl Editor {
    pub(super) fn chain(&self, id: Id) -> Vec<Id> {
        self.doc().chain(self.item(id)).collect()
    }
    /// The group that a click on this item takes as a whole. Inside an entered
    /// group these are its subgroups.
    pub fn unit_group(&self, id: Id) -> Option<Id> {
        self.child_group(id, self.scope)
    }
    /// The group around an item directly inside a container.
    fn child_group(&self, id: Id, container: Option<Id>) -> Option<Id> {
        let chain = self.chain(id);
        match container.and_then(|c| chain.iter().position(|&g| g == c)) {
            Some(k) => k.checked_sub(1).map(|k| chain[k]),
            None => chain.last().copied(),
        }
    }
    /// Shown items of a group, and its mask even while that is hidden, because
    /// it has to stay with them.
    pub(super) fn members(&self, group: Id) -> Vec<Id> {
        self.doc()
            .items()
            .filter(|i| {
                (!self.hidden(i.id) || self.is_mask(i.id))
                    && self.doc().chain(i).any(|g| g == group)
            })
            .map(|i| i.id)
            .collect()
    }
    /// Everything that a click on this item selects.
    pub fn unit(&self, id: Id) -> Vec<Id> {
        if !self.index.slots.contains_key(&id) {
            return vec![];
        }
        self.unit_group(id)
            .map_or_else(|| vec![id], |g| self.members(g))
    }
    /// The group whose content is being selected one by one.
    pub fn scope(&self) -> Option<Id> {
        self.scope.filter(|g| self.doc().groups.contains_key(g))
    }
    /// Leave the entered group if this item is not part of it.
    pub(super) fn widen_scope(&mut self, id: Id) {
        if let Some(g) = self.scope
            && !self.chain(id).contains(&g)
        {
            self.scope = None
        }
    }
    /// Select inside the group under the pointer. False if there is none.
    pub fn enter_group(&mut self, p: Point, z: f64) -> bool {
        self.cancel();
        let Some(id) = self.hit(p, z) else {
            return false;
        };
        self.widen_scope(id);
        let Some(g) = self.unit_group(id) else {
            return false;
        };
        self.select(None, false);
        self.scope = Some(g);
        self.passing = false;
        self.select(Some(id), false);
        true
    }
    /// Go back to the group around the current selection.
    pub fn leave_group(&mut self) -> bool {
        let Some(g) = self.scope() else { return false };
        self.select_group(g, false);
        true
    }
    pub fn select_group(&mut self, group: Id, extend: bool) {
        let Some(&id) = self.members(group).first() else {
            return;
        };
        if !extend {
            self.select(None, false)
        }
        self.scope = self.doc().groups[&group].parent;
        self.select(Some(id), extend)
    }
    /// Select one item, no matter which groups it is in.
    pub fn select_item(&mut self, id: Id, extend: bool) {
        if !extend {
            self.select(None, false)
        }
        if self.index.slots.contains_key(&id) {
            self.scope = self.item(id).group;
            self.passing = false
        }
        self.select(Some(id), extend)
    }
    /// Whether all of a group is selected. What is chosen inside of a copy never
    /// means the copy itself.
    pub(super) fn group_filled(&self, g: Id) -> bool {
        self.entered_copy() != Some(g)
            && self
                .members(g)
                .iter()
                .all(|id| self.selected().contains(id))
    }
    /// The innermost group that holds the selection without being all of it.
    fn container(&self) -> Option<Id> {
        let mut container = None;
        loop {
            let mut units = self
                .selected()
                .iter()
                .map(|&id| self.child_group(id, container));
            let Some(Some(g)) = units.next() else {
                return container;
            };
            if !units.all(|u| u == Some(g)) || self.group_filled(g) {
                return container;
            }
            container = Some(g)
        }
    }
    /// The group that is selected as a whole and alone.
    pub fn selected_group(&self) -> Option<Id> {
        let &first = self.selected().first()?;
        let container = self.container();
        let g = self.child_group(first, container)?;
        self.selected()
            .iter()
            .all(|&id| self.child_group(id, container) == Some(g))
            .then_some(g)
    }
    /// The line that stands for the last selected item: its outermost group that
    /// is selected as a whole, or the item.
    pub fn selected_layer(&self) -> Option<Layer> {
        let id = self.primary()?;
        let chain = self.chain(id);
        let group = chain.into_iter().rev().find(|&g| self.group_filled(g));
        Some(group.map_or(Layer::Item(id), Layer::Group))
    }
    pub fn is_mask(&self, id: Id) -> bool {
        self.item(id)
            .group
            .and_then(|g| self.doc().groups.get(&g)?.mask)
            == Some(id)
    }
    /// The nearest mask that clips an item, if it is active.
    pub fn masked_by(&self, id: Id) -> Option<Id> {
        self.doc()
            .chain(self.item(id))
            .filter_map(|g| self.doc().active_mask(g, |m| !self.item(m).hidden))
            .find(|&m| m != id)
    }
    /// Whether what this item shows depends on other artwork, or the reverse.
    pub(super) fn derived(&self, id: Id) -> bool {
        self.in_combination(id)
            || self
                .doc()
                .chain(self.item(id))
                .any(|g| self.doc().groups.get(&g).is_some_and(Group::changes))
    }

    pub(super) fn wrap(&mut self, kind: Wrap) -> Result<(), &'static str> {
        let (before, _) = self.bundle(kind)?;
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    /// Put a group around the selection, without the history entry. Returns the
    /// state before and the group.
    pub(super) fn bundle(&mut self, kind: Wrap) -> Result<(State, Id), &'static str> {
        self.cancel();
        let mask = kind == Wrap::Mask;
        let metaball = match kind {
            Wrap::Metaball(m) => Some(m),
            _ => None,
        };
        let morph = match kind {
            Wrap::Morph(m) => Some(m),
            _ => None,
        };
        let Some(&top) = self
            .selected()
            .iter()
            .max_by_key(|&&id| self.index.slots[&id])
        else {
            return Err("先に図形を2つ以上選択してください");
        };
        let parent = self.item(top).parent;
        if self.selected().iter().any(|&id| self.item(id).kind.frame()) {
            return Err("フレームはまとめられません");
        }
        if self
            .selected()
            .iter()
            .any(|&id| self.item(id).parent != parent)
        {
            return Err("同じフレーム内の図形を選択してください");
        }
        let container = self.container();
        let unit = |id: Id| {
            self.child_group(id, container)
                .map_or(Layer::Item(id), Layer::Group)
        };
        let units: HashSet<_> = self.selected().iter().map(|&id| unit(id)).collect();
        if morph.is_some() && units.len() != 2 {
            return Err("Blend には図形を2つ選択してください");
        }
        if units.len() < 2 && metaball.is_none() && kind != Wrap::Part {
            return Err(if mask {
                "切り抜く図形と、その手前に置いたマスク用の図形を選択してください"
            } else {
                "図形を2つ以上選択してください"
            });
        }
        if mask && unit(top) != Layer::Item(top) {
            return Err("一番手前にはグループではなく、マスク用の図形を1つ置いてください");
        }
        if mask && self.in_combination(top) {
            return Err("先に、マスク用の図形の Pathfinder を Release してください");
        }
        if container
            .and_then(|c| self.doc().groups[&c].mask)
            .is_some_and(|m| units.contains(&Layer::Item(m)))
        {
            return Err("マスク用の図形は、先に Release mask で外してください");
        }
        // Hidden members of a selected group come along.
        let inside: HashSet<_> = self
            .doc()
            .items()
            .filter(|i| i.parent == parent)
            .map(|i| i.id)
            .filter(|&id| units.contains(&unit(id)))
            .collect();
        let before = self.state.clone();
        let g = self.state.doc.alloc();
        self.state.doc.groups.insert(
            g,
            Group {
                name: match kind {
                    Wrap::Plain => format!("Group {g:02}"),
                    Wrap::Mask => format!("Mask {g:02}"),
                    Wrap::Metaball(_) => format!("Metaball {g:02}"),
                    Wrap::Morph(_) => format!("Blend {g:02}"),
                    Wrap::Part => String::new(),
                },
                parent: container,
                mask: mask.then_some(top),
                metaball,
                morph,
                part: None,
            },
        );
        for u in units {
            match u {
                Layer::Item(id) => self.edit(id).group = Some(g),
                Layer::Group(k) => self.state.doc.groups.get_mut(&k).unwrap().parent = Some(g),
            }
        }
        // Everything moves up to the front member.
        let items = &mut self.state.doc.items;
        let (moved, mut rest): (Vec<_>, Vec<_>) = std::mem::take(items)
            .into_iter()
            .enumerate()
            .partition(|(_, i)| inside.contains(&i.id));
        let last = moved.last().unwrap().0;
        let at = rest.partition_point(|(k, _)| *k < last);
        rest.splice(at..at, moved);
        *items = rest.into_iter().map(|(_, i)| i).collect();
        self.scope = container;
        Ok((before, g))
    }
    pub fn group(&mut self) -> Result<(), &'static str> {
        self.wrap(Wrap::Plain)
    }
    /// Clip the selection with its front shape.
    pub fn mask(&mut self) -> Result<(), &'static str> {
        self.wrap(Wrap::Mask)
    }
    /// Take the selected groups apart by one level.
    pub fn ungroup(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let container = self.container();
        let groups = self
            .selected()
            .iter()
            .filter_map(|&id| self.child_group(id, container))
            .collect();
        self.dissolve(groups, "先にグループを選択してください")
    }
    /// Show masked artwork whole again. Works from any item inside.
    pub fn release_mask(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let groups = self
            .selected()
            .iter()
            .filter_map(|&id| {
                self.chain(id)
                    .into_iter()
                    .find(|g| self.doc().groups[g].mask.is_some())
            })
            .collect();
        self.dissolve(groups, "先にマスクした図形を選択してください")
    }
    pub(super) fn dissolve(
        &mut self,
        groups: HashSet<Id>,
        none: &'static str,
    ) -> Result<(), &'static str> {
        if groups.is_empty() {
            return Err(none);
        }
        let before = self.state.clone();
        for g in groups {
            let Some(old) = self.state.doc.groups.remove(&g) else {
                continue;
            };
            for inner in self.state.doc.groups.values_mut() {
                if inner.parent == Some(g) {
                    inner.parent = old.parent
                }
            }
            for i in &mut self.state.doc.items {
                if i.group == Some(g) {
                    Arc::make_mut(i).group = old.parent
                }
            }
            if self.scope == Some(g) {
                self.scope = old.parent
            }
        }
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    pub fn toggle_group_visible(&mut self, group: Id) {
        self.cancel();
        self.clear_anchors();
        let ids: Vec<_> = self
            .doc()
            .items()
            .filter(|i| self.doc().chain(i).any(|g| g == group))
            .map(|i| i.id)
            .collect();
        let before = self.state.clone();
        let hide = ids.iter().any(|&id| !self.item(id).hidden);
        self.hide(&ids, hide);
        if self.selected().iter().any(|&id| self.hidden(id)) {
            self.state.selection.clear()
        }
        self.commit(before);
        self.index.refresh_effects(&self.state.doc);
    }
    pub fn group_hidden(&self, group: Id) -> bool {
        self.doc()
            .items()
            .filter(|i| self.doc().chain(i).any(|g| g == group))
            .all(|i| i.hidden)
    }
    /// The content of a frame, or everything outside of frames, front first.
    pub fn layers(&self, frame: Option<Id>, folded: &HashSet<Id>) -> Vec<(Layer, usize)> {
        let ids = frame.map_or(self.roots(), |f| self.children(f));
        let ids = ids.iter().rev().copied();
        crate::groups::layers(self.doc(), ids, |id| self.item(id).group, folded)
    }

    /// Move the selection one step among its siblings. Groups move as a whole.
    pub(super) fn restack(&mut self, up: bool) {
        let Some(id) = self.primary() else { return };
        let (parent, container) = (self.item(id).parent, self.container());
        let slots: Vec<_> = self
            .doc()
            .items()
            .enumerate()
            .filter(|(_, i)| {
                i.parent == parent && container.is_none_or(|c| self.doc().chain(i).any(|g| g == c))
            })
            .map(|(k, _)| k)
            .collect();
        let mut units: Vec<(Option<Id>, bool, Vec<Arc<Item>>)> = Vec::new();
        for &k in &slots {
            let item = &self.doc().items[k];
            let g = self.child_group(item.id, container);
            let chosen = self.selected().contains(&item.id);
            match units.iter_mut().find(|u| g.is_some() && u.0 == g) {
                Some(u) => {
                    u.1 |= chosen;
                    u.2.push(item.clone())
                }
                None => units.push((g, chosen, vec![item.clone()])),
            }
        }
        if !up {
            units.reverse()
        }
        for k in (1..units.len()).rev() {
            if units[k - 1].1 && !units[k].1 {
                units.swap(k - 1, k)
            }
        }
        if !up {
            units.reverse()
        }
        for (k, item) in slots.into_iter().zip(units.into_iter().flat_map(|u| u.2)) {
            self.state.doc.items[k] = item
        }
    }

    pub(super) fn copied(&self) -> Copied {
        let ids = self.expanded();
        // A group is copied if nothing shown stays behind.
        let entered = self.entered_copy();
        let whole = |g: Id| entered != Some(g) && self.members(g).iter().all(|id| ids.contains(id));
        let mut groups = Groups::new();
        let mut partial = HashSet::new();
        for &id in &ids {
            for g in self.chain(id) {
                if !groups.contains_key(&g) && !partial.contains(&g) {
                    if whole(g) {
                        groups.insert(g, self.doc().groups[&g].clone());
                    } else {
                        partial.insert(g);
                    }
                }
            }
        }
        let effects = self
            .effects()
            .iter()
            .filter(|fx| fx.sources.iter().all(|id| ids.contains(id)))
            .cloned()
            .collect();
        let relations = self.doc().relations.iter();
        let relations = relations.filter(|t| t.items().all(|id| ids.contains(&id)));
        let relations = relations.cloned().collect();
        let mut shifts = HashMap::new();
        let items = self
            .doc()
            .items()
            .filter(|i| ids.contains(&i.id))
            .cloned()
            .map(|mut i| {
                if i.parent.is_some_and(|p| !ids.contains(&p)) {
                    let r = self.eval(i.id).rect;
                    shifts.insert(i.id, r.origin() - i.rect.origin());
                    i.rect = r;
                    i.parent = None
                }
                i
            })
            .collect();
        for copy in groups.values_mut().filter_map(|g| g.part.as_mut()) {
            if let Some(&shift) = copy.ids.values().find_map(|id| shifts.get(id)) {
                copy.at = Affine::translate(shift) * copy.at
            }
        }
        Copied {
            items,
            effects,
            groups,
            relations,
            brushes: self.doc().brushes.clone(),
        }
    }
    /// The point that decides which frame a group belongs to.
    fn group_center(items: &[(Id, Rect)], mask: Option<Id>) -> Option<Point> {
        let masked = items.iter().find(|i| Some(i.0) == mask);
        masked.map(|i| i.1.center()).or_else(|| {
            items
                .iter()
                .map(|i| i.1)
                .reduce(|a, b| a.union(b))
                .map(|r| r.center())
        })
    }
    /// Where moved items belong. A group stays together, and what moved inside
    /// of a group stays in its frame.
    pub(super) fn landing(&self) -> Vec<(Id, Option<Id>)> {
        let mut result = Vec::new();
        let mut done = HashSet::new();
        for &id in self.selected() {
            let Some(top) = self.child_group(id, None) else {
                result.push((id, self.frame_at(self.eval(id).rect.center())));
                continue;
            };
            if !done.insert(top) {
                continue;
            }
            let members = self.members(top);
            if members.iter().any(|m| !self.selected().contains(m)) {
                continue;
            }
            let rects: Vec<_> = members.iter().map(|&m| (m, self.eval(m).rect)).collect();
            if let Some(c) = Self::group_center(&rects, self.doc().groups[&top].mask) {
                let frame = self.frame_at(c);
                let all = self.doc().items();
                let all = all.filter(|i| self.doc().chain(i).any(|g| g == top));
                result.extend(all.map(|i| (i.id, frame)))
            }
        }
        result
    }
    /// Add and select copies without touching the history. Inside a group they
    /// can stay in it, in front of its other content.
    pub(super) fn place_copy(&mut self, copied: Copied, delta: Vec2, stay: bool) -> bool {
        let Copied {
            items,
            effects,
            mut groups,
            relations,
            brushes,
        } = copied;
        if items.is_empty() || items.iter().any(|i| !i.valid()) {
            return false;
        }
        self.clear_anchors();
        let doc = &mut self.state.doc;
        // The brushes may be gone here by now.
        let mut used = Default::default();
        for d in items.iter().filter_map(|i| i.decor.as_ref()) {
            d.brushes(&mut used)
        }
        let brushes = brushes.into_iter().filter(|(id, _)| used.contains(id));
        let known = doc.adopt_brushes(&brushes.collect());
        // Items from elsewhere may name a group that nobody has described.
        for g in items.iter().filter_map(|i| i.group) {
            if !groups.contains_key(&g) && !doc.groups.contains_key(&g) {
                groups.insert(
                    g,
                    Group {
                        name: "Group".into(),
                        ..Default::default()
                    },
                );
            }
        }
        let mut ids = HashMap::new();
        for id in items.iter().map(|i| i.id).chain(groups.keys().copied()) {
            ids.insert(id, doc.alloc());
        }
        // Whole groups around the copies, and the existing group they stay in.
        let around = |id: Option<Id>| {
            let mut top = None;
            let mut next = id;
            while let Some(g) = next {
                let Some(group) = groups.get(&g) else {
                    return (top, stay.then_some(g));
                };
                top = Some(g);
                next = group.parent
            }
            (top, None)
        };
        let mut rects: HashMap<Id, Vec<(Id, Rect)>> = HashMap::new();
        for i in items.iter().filter(|i| i.parent.is_none()) {
            if let (Some(top), _) = around(i.group) {
                rects.entry(top).or_default().push((i.id, i.rect + delta))
            }
        }
        let homes: HashMap<_, _> = rects
            .iter()
            .filter_map(|(&g, rects)| Some((g, Self::group_center(rects, groups[&g].mask)?)))
            .collect();
        for (g, group) in &groups {
            let mut new = group.clone();
            new.parent = match group.parent {
                Some(p) if groups.contains_key(&p) => ids.get(&p).copied(),
                p => p.filter(|p| stay && self.state.doc.groups.contains_key(p)),
            };
            new.mask = group.mask.and_then(|m| ids.get(&m).copied());
            if let Some(copy) = &mut new.part {
                let known = copy.ids.iter();
                copy.ids = known
                    .filter_map(|(&d, id)| Some((d, *ids.get(id)?)))
                    .collect()
            }
            self.state.doc.groups.insert(ids[g], new);
        }
        self.state.selection.clear();
        let mut joined: Vec<(Id, Id)> = Vec::new();
        let mut shifts = HashMap::new();
        for mut i in items {
            let (top, host) = around(i.group);
            let start = i.rect.origin();
            i.id = ids[&i.id];
            if let Some(d) = &mut i.decor {
                d.rename(&known)
            }
            if i.kind.frame() && i.name.len() < 230 {
                i.name = format!("{} · {}", i.name, i.id)
            }
            i.group = match i.group {
                Some(g) if groups.contains_key(&g) => ids.get(&g).copied(),
                _ => host,
            };
            if let Some(p) = i.parent {
                i.parent = ids.get(&p).copied()
            } else {
                i.rect = i.rect + delta;
                if !i.kind.frame() {
                    let sibling = host.and_then(|h| {
                        let mut all = self.state.doc.items();
                        all.find(|k| self.state.doc.chain(k).any(|g| g == h))
                    });
                    let center = top.and_then(|t| homes.get(&t).copied());
                    i.parent = match sibling {
                        Some(k) => k.parent,
                        None => self.frame_at(center.unwrap_or(i.rect.center())),
                    };
                    i.rect = i.rect - self.index.offset(self.doc(), i.parent)
                }
                self.state.selection.push(i.id);
            }
            if let Some(h) = host {
                joined.push((h, i.id))
            }
            shifts.insert(i.id, i.rect.origin() - start);
            self.state.doc.items.push(Arc::new(i));
        }
        // Keep each group in one piece in the stacking order.
        let hosts: HashSet<_> = joined.iter().map(|j| j.0).collect();
        for h in hosts {
            let new: HashSet<_> = joined.iter().filter(|j| j.0 == h).map(|j| j.1).collect();
            let doc = &mut self.state.doc;
            let (moved, mut rest): (Vec<_>, Vec<_>) = std::mem::take(&mut doc.items)
                .into_iter()
                .partition(|i| new.contains(&i.id));
            let mask = doc.groups[&h].mask;
            let last = rest
                .iter()
                .rposition(|i| Some(i.id) != mask && doc.chain(i).any(|g| g == h));
            let at = last.map_or(rest.len(), |k| k + 1);
            rest.splice(at..at, moved);
            doc.items = rest
        }
        for mut fx in effects {
            for id in &mut fx.sources {
                *id = ids[id]
            }
            let mut parents = self
                .state
                .doc
                .items()
                .filter(|i| fx.sources.contains(&i.id))
                .map(|i| i.parent);
            let first = parents.next();
            let same = parents.all(|p| Some(p) == first);
            drop(parents);
            if same {
                self.state.doc.combinations.push(fx)
            }
        }
        for mut tie in relations {
            tie.id = self.state.doc.alloc();
            for t in &mut tie.targets {
                t.item = ids[&t.item]
            }
            self.state.doc.relations.push(tie)
        }
        let new: Vec<_> = groups.keys().map(|g| ids[g]).collect();
        self.settle_new(&new, &shifts);
        self.rebuild();
        true
    }
}

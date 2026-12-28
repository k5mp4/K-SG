//! Linked copies of a part. The document stores the part once. The members of
//! a copy are ordinary items, so everything else works on them as usual, and
//! this module keeps both sides equal after each edit.
use super::*;
use crate::parts::{Shot, moved, same};
use std::collections::BTreeMap;

/// Copies as the last synchronization left them.
#[derive(Default)]
pub(super) struct Settled(HashMap<Id, (Shot, bool)>);

/// A copy that the user has chosen, for the inspector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkedCopy {
    pub group: Id,
    pub part: Id,
    /// All copies of the part, with this one.
    pub uses: usize,
    /// Whether its content is being edited, which changes all copies.
    pub entered: bool,
    pub recolored: bool,
}

const SEALED: &str = "コピーの形はここでは変えられません   ·   ダブルクリックで中に入ると全部のコピーが変わり、Detach で連動を外せます";

/// How the whole copy moved, if nothing else happened to it.
fn motion(old: &Shot, new: &Shot, resize: bool) -> Option<Affine> {
    if !old.alike(new) {
        return None;
    }
    let pairs = || old.pairs(new);
    if !pairs().all(|(a, b)| same(a, b) || a.same_shape(b) && a.same_paint(b)) {
        return None;
    }
    // Hidden shapes are not selected, so they stay behind at first.
    let all = !pairs().any(|(a, _)| !a.hidden);
    let shown: Vec<_> = pairs()
        .filter(|(a, _)| all || !a.hidden)
        .map(|(a, b)| (a.rect, b.rect))
        .collect();
    let fits = |m: &Affine| shown.iter().all(|&(a, b)| moved(a, b, *m));
    let (a, b) = shown.first()?;
    let shift = Affine::translate(b.origin() - a.origin());
    let scale = || {
        let (a, b) = shown
            .iter()
            .copied()
            .reduce(|(a, b), (c, d)| (a.union(c), b.union(d)))?;
        Some(points::between(a, b))
    };
    Some(shift)
        .filter(fits)
        .or_else(|| scale().filter(|m| resize && fits(m)))
}

impl Editor {
    /// The copy whose content is being edited.
    pub fn entered_copy(&self) -> Option<Id> {
        self.doc().copy_around(self.scope())
    }
    /// Copies that are selected as a whole, or the one that is being edited.
    fn chosen_copies(&self) -> Vec<Id> {
        if let Some(g) = self.entered_copy() {
            return vec![g];
        }
        let mut result: Vec<Id> = Vec::new();
        for &id in self.selected() {
            if let Some(g) = self.doc().copy_of(self.item(id))
                && !result.contains(&g)
                && self
                    .members(g)
                    .iter()
                    .all(|id| self.selected().contains(id))
            {
                result.push(g)
            }
        }
        result
    }
    /// The copy that the selection stands for, or is a piece of.
    pub fn selected_copy(&self) -> Option<LinkedCopy> {
        let entered = self.entered_copy();
        let home = |id: Id| self.doc().copy_of(self.item(id));
        let group = entered.or_else(|| home(self.primary()?))?;
        if !self.selected().iter().all(|&id| home(id) == Some(group)) {
            return None;
        }
        let placed = self.doc().groups[&group].part.as_ref()?;
        Some(LinkedCopy {
            group,
            part: placed.part,
            uses: self.doc().copies(placed.part).count(),
            entered: entered.is_some() || !self.chosen_copies().contains(&group),
            recolored: placed.recolored(),
        })
    }
    /// Shown shapes of all other copies of the same part.
    pub fn twins(&self, copy: Id) -> Vec<Id> {
        let part = |g: Id| self.doc().groups.get(&g)?.part.as_ref().map(|p| p.part);
        let Some(own) = part(copy) else {
            return vec![];
        };
        self.doc()
            .items()
            .filter(|i| {
                self.doc()
                    .copy_of(i)
                    .is_some_and(|g| g != copy && part(g) == Some(own))
            })
            .map(|i| i.id)
            .filter(|&id| !self.hidden(id))
            .collect()
    }
    /// An error if one of these shapes belongs to a copy that was not entered.
    pub(super) fn unsealed(&self, ids: &[Id]) -> Result<(), &'static str> {
        let entered = self.entered_copy();
        let free = |&id: &Id| {
            let copy = self.doc().copy_of(self.item(id));
            copy.is_none() || copy == entered
        };
        ids.iter().all(free).then_some(()).ok_or(SEALED)
    }

    /// Whether the selection contains whole copies, whose shapes only change
    /// from the inside.
    pub fn sealed(&self) -> bool {
        self.unsealed(self.selected()).is_err()
    }
    /// Turn the selection into a part, in place. It becomes the first copy.
    pub fn make_part(&mut self) -> Result<(), &'static str> {
        self.cancel();
        if self.selected().is_empty() {
            return Err("先に図形を選択してください");
        }
        if self.selected().iter().any(|&id| self.item(id).kind.frame()) {
            return Err("フレームは Part にできません");
        }
        if self
            .selected()
            .iter()
            .any(|&id| self.doc().copy_of(self.item(id)).is_some())
        {
            return Err(
                "Part の中に Part は作れません   ·   Detach で連動を外すか、Make unique で別の Part に分けてください",
            );
        }
        self.clear_anchors();
        // An ordinary group becomes the copy itself.
        let ready = self
            .selected_group()
            .filter(|g| !self.doc().groups[g].changes());
        let (before, g) = match ready {
            Some(g) => (self.state.clone(), g),
            None => self.bundle(Wrap::Part)?,
        };
        let name = self.free_name();
        let doc = &mut self.state.doc;
        let part = doc.alloc();
        let new = Part {
            name: name.clone(),
            ..Default::default()
        };
        doc.parts.insert(part, Arc::new(new));
        let home = doc
            .items()
            .filter(|i| doc.chain(i).any(|k| k == g))
            .map(|i| i.rect)
            .reduce(|a, b| a.union(b))
            .unwrap();
        let group = doc.groups.get_mut(&g).unwrap();
        group.name = name;
        group.part = Some(Placed::new(
            part,
            Affine::translate(home.origin().to_vec2()),
        ));
        let shot = doc.shots().remove(&g).unwrap();
        self.pull(g, &Shot::default(), &shot);
        self.commit(before);
        self.rebuild();
        if self.doc().parts.contains_key(&part) {
            Ok(())
        } else {
            Err("この図形は Part にできません")
        }
    }
    fn free_name(&self) -> String {
        let used = |n: &String| self.doc().parts.values().any(|p| p.name == *n);
        (1..)
            .map(|k| format!("Part {k:02}"))
            .find(|n| !used(n))
            .unwrap()
    }
    /// Give the chosen copies a part of their own.
    pub fn make_unique(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let chosen = self.chosen_copies();
        let mut parts: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        for g in chosen {
            let part = self.doc().groups[&g].part.as_ref().unwrap().part;
            parts.entry(part).or_default().push(g)
        }
        if parts.is_empty() {
            return Err("先に Part のコピーを選択してください");
        }
        parts.retain(|&part, copies| self.doc().copies(part).count() > copies.len());
        if parts.is_empty() {
            return Err("ほかに連動しているコピーがありません");
        }
        let before = self.state.clone();
        for (part, copies) in parts {
            let name = self.free_name();
            let doc = &mut self.state.doc;
            let new = doc.alloc();
            let mut content = (*doc.parts[&part]).clone();
            content.name = name.clone();
            doc.parts.insert(new, Arc::new(content));
            for g in copies {
                let group = doc.groups.get_mut(&g).unwrap();
                group.name = name.clone();
                group.part.as_mut().unwrap().part = new
            }
        }
        self.commit(before);
        Ok(())
    }
    /// Turn the chosen copies into ordinary shapes, which stay as they are.
    pub fn detach(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let chosen = self.chosen_copies();
        if chosen.is_empty() {
            return Err("先に Part のコピーを選択してください");
        }
        let before = self.state.clone();
        for g in chosen {
            let doc = &mut self.state.doc;
            let single = doc.items().filter(|i| i.group == Some(g)).count() < 2
                && !doc.groups.values().any(|k| k.parent == Some(g));
            let group = doc.groups.get_mut(&g).unwrap();
            group.part = None;
            if !single {
                continue;
            }
            // One shape needs no group around it.
            let parent = group.parent;
            doc.groups.remove(&g);
            for i in &mut doc.items {
                if i.group == Some(g) {
                    Arc::make_mut(i).group = parent
                }
            }
            if self.scope == Some(g) {
                self.scope = parent
            }
        }
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    /// Show the chosen copies in the colors of their part again.
    pub fn reset_look(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let mut chosen = self.chosen_copies();
        chosen.retain(|g| {
            let placed = &self.doc().groups[g].part;
            placed.as_ref().is_some_and(Placed::recolored)
        });
        if chosen.is_empty() {
            return Err("このコピーだけの色や線はありません");
        }
        let before = self.state.clone();
        for g in chosen {
            self.placed(g).looks.clear();
            self.put_copy(g, None);
        }
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    /// Forget a part that no copy shows any more.
    pub fn remove_part(&mut self, part: Id) -> Result<(), &'static str> {
        self.cancel();
        if self.doc().copies(part).next().is_some() {
            return Err("使われている Part は消せません");
        }
        let before = self.state.clone();
        self.state.doc.parts.remove(&part);
        self.commit(before);
        Ok(())
    }
    /// The name of a part also names its copies.
    pub(super) fn rename_part(&mut self, part: Id, name: String) {
        let doc = &mut self.state.doc;
        for g in doc.groups.values_mut() {
            if g.part.as_ref().is_some_and(|p| p.part == part) {
                g.name = name.clone()
            }
        }
        if let Some(p) = doc.parts.get_mut(&part) {
            Arc::make_mut(p).name = name
        }
    }
    /// Select one more copy with its center at a point.
    fn add_copy(&mut self, part: Id, center: Point) -> bool {
        let Some(content) = self.doc().parts.get(&part).cloned() else {
            return false;
        };
        let Some(r) = content.bounds() else {
            return false;
        };
        let parent = self.frame_at(center);
        let at = center - self.index.offset(self.doc(), parent) - r.center();
        self.clear_anchors();
        let doc = &mut self.state.doc;
        let g = doc.alloc();
        let new = Group {
            name: content.name.clone(),
            part: Some(Placed::new(part, Affine::translate(at))),
            ..Default::default()
        };
        doc.groups.insert(g, new);
        self.put_copy(g, parent);
        self.rebuild();
        self.scope = None;
        self.state.selection = self.members(g);
        true
    }
    /// Place a copy and keep moving it with the pointer. Escape takes it back.
    pub fn press_part(&mut self, part: Id, p: Point, z: f64) -> bool {
        self.cancel();
        let before = self.state.clone();
        if !self.add_copy(part, p) {
            return false;
        }
        self.begin(p, Gesture::Move, self.state.clone());
        let magnets = snap::Magnets::collect(self, z, false);
        if let Some(d) = &mut self.drag {
            d.origin = Some(before);
            d.fresh = true;
            d.magnets = magnets
        }
        true
    }
    /// Add a copy near a point, but not exactly on top of another one.
    pub fn insert_part(&mut self, part: Id, mut center: Point) -> bool {
        self.cancel();
        let shots = self.doc().shots();
        let taken: Vec<_> = self
            .doc()
            .copies(part)
            .filter_map(|g| {
                let shown = shots.get(&g)?.items.iter().filter(|i| !i.hidden);
                let rects = shown.map(|i| self.eval(i.id).rect);
                Some(rects.reduce(|a, b| a.union(b))?.center())
            })
            .collect();
        while taken.iter().any(|p| p.distance(center) < 1.) {
            center += Vec2::new(24., 24.)
        }
        let before = self.state.clone();
        if !self.add_copy(part, center) {
            return false;
        }
        self.commit(before);
        true
    }

    /// Editing points works on the content, wherever the selection came from.
    pub(super) fn enter_copy(&mut self) {
        if let Some(id) = self.primary()
            && let Some(g) = self.doc().copy_of(self.item(id))
            && self.entered_copy() != Some(g)
        {
            self.scope = self.item(id).group;
            self.passing = true
        }
    }
    /// The copy that new shapes become a part of.
    pub(super) fn host(&self) -> Option<Id> {
        self.entered_copy().filter(|_| !self.passing)
    }
    /// Select nothing, but stay inside of an entered copy to draw in it.
    pub fn clear_selection(&mut self) {
        let scope = self.host().and(self.scope);
        self.select(None, false);
        self.scope = scope
    }
    pub(super) fn frame_of(&self, g: Id) -> Option<Id> {
        self.doc()
            .items()
            .find(|i| self.doc().chain(i).any(|k| k == g))
            .and_then(|i| i.parent)
    }
    /// Put a new item in front of the content of the entered group, or leave the
    /// copy that it does not join.
    pub(super) fn join_scope(&mut self, join: bool, id: Id) {
        if !join {
            if self.entered_copy().is_some() {
                self.scope = None
            }
            return;
        }
        let Some(g) = self.scope() else { return };
        let doc = &mut self.state.doc;
        let from = doc.items.iter().position(|i| i.id == id).unwrap();
        let mut item = doc.items.remove(from);
        Arc::make_mut(&mut item).group = Some(g);
        let mask = doc.groups[&g].mask;
        let last = doc
            .items
            .iter()
            .rposition(|i| Some(i.id) != mask && doc.chain(i).any(|k| k == g));
        let at = last.map_or(doc.items.len(), |k| k + 1);
        doc.items.insert(at, item)
    }
    /// Hidden shapes of a copy go with it, although they are not selected.
    pub(super) fn with_hidden_parts(&self, mut ids: HashSet<Id>) -> HashSet<Id> {
        if self.entered_copy().is_none() {
            let chosen = self.chosen_copies();
            let all = self
                .doc()
                .items()
                .filter(|i| self.doc().copy_of(i).is_some_and(|g| chosen.contains(&g)));
            ids.extend(all.map(|i| i.id))
        }
        ids
    }
    /// Show or hide shapes. For all of a copy together this does not concern
    /// the other copies.
    pub(super) fn hide(&mut self, ids: &[Id], hide: bool) {
        let mut rest: HashSet<_> = ids.iter().copied().collect();
        for (g, shot) in self.doc().shots() {
            let members = || shot.items.iter().map(|i| i.id);
            let copy = self.placed(g);
            if copy.hidden != hide
                && (members().all(|id| rest.contains(&id))
                    || copy.hidden && members().any(|id| rest.contains(&id)))
            {
                copy.hidden = hide;
                members().for_each(|id| {
                    rest.remove(&id);
                });
                self.put_shot(g, shot, None)
            }
        }
        for id in rest {
            self.edit(id).hidden = hide
        }
    }
    /// Copies that cannot change their frame, because a combined result ties
    /// them to artwork that goes elsewhere.
    pub(super) fn tied_copies(&self, landing: &[(Id, Option<Id>)]) -> HashSet<Id> {
        let mut tied = HashSet::new();
        for fx in self.effects() {
            let goal = |id: &Id| landing.iter().find(|l| l.0 == *id).map(|l| l.1);
            let copy = |id: &Id| self.doc().copy_of(self.item(*id));
            let first = goal(&fx.sources[0]);
            let together = first.is_some()
                && fx
                    .sources
                    .iter()
                    .all(|id| copy(id).is_some() && goal(id) == first);
            if !together {
                tied.extend(fx.sources.iter().filter_map(copy))
            }
        }
        tied
    }

    fn placed(&mut self, g: Id) -> &mut Placed {
        let group = self.state.doc.groups.get_mut(&g).unwrap();
        group.part.as_mut().unwrap()
    }
    /// Whether an edit works on this copy as a whole, from the outside.
    fn whole(&self, g: Id, shot: &Shot) -> bool {
        self.entered_copy() != Some(g)
            && shot
                .items
                .iter()
                .all(|i| i.hidden || self.selected().contains(&i.id))
    }
    /// Find out what an edit did to copies, and repeat it where it belongs. A
    /// new place or color stays with the copy. All else goes to the part, and
    /// from there to its other copies. Returns whether anything followed.
    pub(super) fn sync_copies(&mut self, before: &Document) -> bool {
        if self.doc().parts.is_empty() {
            return false;
        }
        self.flatten_copies();
        let old = before.shots();
        let now = self.state.doc.shots();
        let mut sources: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        let mut placed = Vec::new();
        let mut bases = HashMap::new();
        for (&g, shot) in &now {
            let known = self.settled.0.get(&g).map(|s| &s.0).or(old.get(&g));
            let Some(base) = known.filter(|b| !b.same(shot)) else {
                continue;
            };
            let base = base.clone();
            let whole = self.whole(g, shot);
            if let Some(m) = motion(&base, shot, whole) {
                let at = &mut self.placed(g).at;
                *at = m * *at;
                placed.push(g)
            } else if whole
                && base.alike(shot)
                && base
                    .pairs(shot)
                    .all(|(a, b)| a.rect == b.rect && a.same_shape(b))
            {
                let copy = self.placed(g);
                let back: HashMap<_, _> = copy.ids.iter().map(|(&d, &id)| (id, d)).collect();
                for (a, b) in base.pairs(shot) {
                    let mut look = copy.looks.remove(&back[&a.id]).unwrap_or_default();
                    look.note(a, b);
                    if !look.is_empty() {
                        copy.looks.insert(back[&a.id], look);
                    }
                }
                placed.push(g)
            } else {
                let part = self.placed(g).part;
                sources.entry(part).or_default().push(g);
                bases.insert(g, base);
            }
        }
        for (part, from) in &sources {
            for (k, g) in from.iter().enumerate() {
                // Only one edit can decide what the part consists of.
                let first = from[..k].iter().all(|g| bases[g].alike(&now[g]));
                if first || bases[g].alike(&now[g]) {
                    self.pull(*g, &bases[g], &now[g])
                }
            }
            if let [g] = from[..] {
                self.settled.0.insert(g, (now[&g].clone(), true));
                placed.retain(|&k| k != g)
            }
            let copies: Vec<_> = self.doc().copies(*part).collect();
            for g in copies {
                if from[..] != [g] && !placed.contains(&g) {
                    placed.push(g)
                }
            }
        }
        for &g in &placed {
            self.put_shot(g, now.get(&g).cloned().unwrap_or_default(), None)
        }
        let (doc, selection) = (&self.state.doc, &mut self.state.selection);
        if !placed.is_empty() {
            let ids: HashSet<_> = doc.items().map(|i| i.id).collect();
            selection.retain(|id| ids.contains(id))
        }
        !placed.is_empty()
    }
    /// A part cannot contain a copy, so what was put into one loses its link.
    fn flatten_copies(&mut self) {
        let doc = &mut self.state.doc;
        let inner: Vec<_> = doc
            .groups
            .iter()
            .filter(|(id, g)| g.part.is_some() && doc.copy_around(Some(**id)) != Some(**id))
            .map(|(&id, _)| id)
            .collect();
        for id in inner {
            doc.groups.get_mut(&id).unwrap().part = None
        }
    }
    /// Carry the edit of one copy back to its part.
    fn pull(&mut self, g: Id, base: &Shot, now: &Shot) {
        let doc = &mut self.state.doc;
        let mut copy = doc.groups[&g].part.clone().unwrap();
        let mut part = (*doc.parts[&copy.part]).clone();
        let mut back: HashMap<Id, Id> = copy.ids.iter().map(|(&d, &id)| (id, d)).collect();
        let changed = !base.alike(now);
        if changed {
            for id in now
                .items
                .iter()
                .map(|i| i.id)
                .chain(now.groups.keys().copied())
            {
                back.entry(id).or_insert_with(|| doc.alloc());
            }
        }
        let known: HashMap<_, _> = part.items.iter().map(|i| (i.id, i.clone())).collect();
        let olds: HashMap<_, _> = base.items.iter().map(|i| (i.id, i)).collect();
        let home = |outer: Option<Id>| outer.filter(|&k| k != g).map(|k| back[&k]);
        let mut items = Vec::new();
        for new in &now.items {
            let Some(&d) = back.get(&new.id) else {
                continue;
            };
            let item = match (known.get(&d), olds.get(&new.id)) {
                (Some(item), Some(old)) if same(old, new) => item.clone(),
                (Some(item), Some(old)) => {
                    if let Some(look) = copy.looks.get_mut(&d) {
                        look.forget(old, new)
                    }
                    item.follow(old, new, copy.at)
                        .map_or_else(|| item.clone(), Arc::new)
                }
                _ => {
                    let item = new.mapped(copy.at.inverse());
                    Arc::new(item.unwrap_or_else(|| (**new).clone()))
                }
            };
            let group = if changed { home(new.group) } else { item.group };
            if item.id == d && item.group == group && item.parent.is_none() {
                items.push(item);
                continue;
            }
            let mut item = (*item).clone();
            (item.id, item.group, item.parent) = (d, group, None);
            items.push(Arc::new(item))
        }
        if changed {
            part.items = items;
            part.groups = now
                .groups
                .iter()
                .map(|(id, group)| {
                    let mut group = group.clone();
                    group.parent = home(group.parent);
                    group.mask = group.mask.and_then(|m| back.get(&m).copied());
                    (back[id], group)
                })
                .collect();
            part.combinations = now.combinations.clone();
            for id in part.combinations.iter_mut().flat_map(|fx| &mut fx.sources) {
                *id = back[id]
            }
            let kept = now.items.iter().map(|i| i.id);
            let kept = kept.chain(now.groups.keys().copied());
            copy.ids = kept.map(|id| (back[&id], id)).collect();
        } else {
            for item in items {
                if let Some(old) = part.items.iter_mut().find(|i| i.id == item.id) {
                    *old = item
                }
            }
        }
        copy.looks
            .retain(|d, look| copy.ids.contains_key(d) && !look.is_empty());
        doc.parts.insert(copy.part, Arc::new(part));
        doc.groups.get_mut(&g).unwrap().part = Some(copy);
    }
    /// Show a copy as its part, place and colors say. A new copy needs a frame.
    pub(super) fn put_copy(&mut self, g: Id, frame: Option<Id>) {
        let shot = self.state.doc.shots().remove(&g).unwrap_or_default();
        self.put_shot(g, shot, frame)
    }
    fn put_shot(&mut self, g: Id, old: Shot, frame: Option<Id>) {
        let doc = &mut self.state.doc;
        let mut copy = doc.groups[&g].part.clone().unwrap();
        let part = doc.parts[&copy.part].clone();
        let guide = old.items.iter().find(|i| !i.hidden);
        let parent = guide.or(old.items.first()).map_or(frame, |i| i.parent);
        // Members keep their numbers, and with them the selection and effects.
        let present: HashSet<_> = old
            .items
            .iter()
            .map(|i| i.id)
            .chain(old.groups.keys().copied())
            .collect();
        let content = part.items.iter().map(|i| i.id);
        copy.ids = content
            .chain(part.groups.keys().copied())
            .map(|d| {
                let id = copy.ids.get(&d).copied().filter(|id| present.contains(id));
                (d, id.unwrap_or_else(|| doc.alloc()))
            })
            .collect();
        copy.looks.retain(|d, _| copy.ids.contains_key(d));
        let ids = &copy.ids;
        let known: HashMap<_, _> = old.items.iter().map(|i| (i.id, i)).collect();
        let mut new = Shot::default();
        for d in &part.items {
            let mut i = d.mapped(copy.at).unwrap_or_else(|| (**d).clone());
            if let Some(look) = copy.looks.get(&d.id) {
                look.apply(&mut i)
            }
            i.id = ids[&d.id];
            i.group = Some(d.group.map_or(g, |k| ids[&k]));
            i.parent = parent;
            i.hidden |= copy.hidden;
            let same = known.get(&i.id).filter(|k| ****k == i);
            new.items
                .push(same.map_or_else(|| Arc::new(i), |k| (*k).clone()))
        }
        for (d, group) in &part.groups {
            let mut group = group.clone();
            group.parent = Some(group.parent.map_or(g, |k| ids[&k]));
            group.mask = group.mask.map(|m| ids[&m]);
            new.groups.insert(ids[d], group);
        }
        for fx in &part.combinations {
            let mut fx = fx.clone();
            for id in &mut fx.sources {
                *id = ids[id]
            }
            new.combinations.push(fx)
        }
        if new.groups != old.groups {
            doc.groups.retain(|id, _| !old.groups.contains_key(id));
            doc.groups.extend(new.groups.clone())
        }
        doc.groups.get_mut(&g).unwrap().part = Some(copy);
        if new.combinations != old.combinations {
            doc.combinations.retain(|fx| !old.combinations.contains(fx))
        }
        let order = |s: &Shot| s.items.iter().map(|i| i.id).collect::<Vec<_>>();
        if order(&new) == order(&old) {
            for (a, b) in old.pairs(&new).filter(|(a, b)| !Arc::ptr_eq(a, b)) {
                // The index may be older than the document.
                let known = self.index.slots.get(&a.id).copied();
                let slot = known
                    .filter(|&k| doc.items.get(k).is_some_and(|i| i.id == a.id))
                    .or_else(|| doc.items.iter().position(|i| i.id == a.id));
                if let Some(slot) = slot {
                    doc.items[slot] = b.clone()
                }
            }
        } else {
            let gone: HashSet<_> = order(&old)
                .into_iter()
                .filter(|id| !order(&new).contains(id))
                .collect();
            doc.unlink(&gone);
            let all: HashSet<_> = order(&old).into_iter().collect();
            let last = doc.items.iter().rposition(|i| all.contains(&i.id));
            let at = last.map_or(doc.items.len(), |k| k + 1 - all.len());
            doc.items.retain(|i| !all.contains(&i.id));
            doc.items.splice(at..at, new.items.iter().cloned());
        }
        if new.combinations != old.combinations {
            // One shape shows one result for its fill and one for its line.
            doc.combinations.retain(|fx| {
                !new.combinations.iter().any(|k| {
                    k.channel == fx.channel && k.sources.iter().any(|id| fx.sources.contains(id))
                })
            });
            doc.combinations.extend(new.combinations.clone())
        }
        self.settled.0.insert(g, (new, false));
    }

    pub(super) fn forget_settled(&mut self) {
        self.settled.0.clear()
    }
    /// Before a movement is computed from the start of the drag, take back what
    /// only followed the previous one. Returns the shapes concerned.
    fn rewind_copies(&mut self) -> Vec<Id> {
        let mut stale = Vec::new();
        let Some(d) = &self.drag else { return stale };
        let before = &d.before.doc;
        let doc = &mut self.state.doc;
        for (g, (shot, source)) in self.settled.0.drain() {
            let ids = shot.items.iter().map(|i| i.id);
            for id in ids.filter(|_| !source) {
                let slot = self.index.slots[&id];
                if let Some(old) = before.items.get(slot).filter(|i| i.id == id) {
                    doc.items[slot] = old.clone();
                    stale.push(id)
                }
            }
            for id in shot.groups.keys().filter(|_| !source).chain([&g]) {
                if let Some(old) = before.groups.get(id) {
                    doc.groups.insert(*id, old.clone());
                }
            }
        }
        doc.parts = before.parts.clone();
        stale
    }
    /// Let the copies follow the current drag.
    pub(super) fn follow_copies(&mut self, mut stale: Vec<Id>) {
        let Some(d) = self.drag.take() else { return };
        if !matches!(
            d.mode,
            Gesture::Create(..) | Gesture::Build(_) | Gesture::Marquee(_)
        ) {
            if let Gesture::Pivot(pivot) = &d.mode
                && let Some((turn, ids)) = pivot.motion()
            {
                self.move_copies(&d.before.doc, ids, turn)
            }
            self.sync_copies(&d.before.doc);
        }
        self.drag = Some(d);
        for (shot, source) in self.settled.0.values() {
            if !source {
                stale.extend(shot.items.iter().map(|i| i.id))
            }
        }
        stale.sort_unstable();
        stale.dedup();
        for &id in &stale {
            self.index.update(&self.state.doc, id)
        }
        if stale.iter().any(|&id| self.derived(id)) {
            self.index.refresh_effects(&self.state.doc)
        }
    }
    /// Turn or mirror the copies among some shapes. The motion is in world
    /// coordinates, and the copies are where they were before it.
    pub(super) fn move_copies(&mut self, before: &Document, ids: &[Id], motion: Affine) {
        let mut now = self.doc().shots();
        for (g, shot) in before.shots() {
            if self.entered_copy() == Some(g)
                || shot.items.iter().any(|i| !i.hidden && !ids.contains(&i.id))
            {
                continue;
            }
            let parent = shot.items.first().and_then(|i| i.parent);
            let offset = self.index.offset(self.doc(), parent);
            let at = &mut self.placed(g).at;
            *at = Affine::translate(-offset) * motion * Affine::translate(offset) * *at;
            self.put_shot(g, now.remove(&g).unwrap_or(shot), None)
        }
    }
    pub(super) fn following(&mut self) -> Option<Vec<Id>> {
        (!self.doc().parts.is_empty()).then(|| self.rewind_copies())
    }
    /// Take copied artwork over: its copies show their parts at a new place.
    pub(super) fn settle_new(&mut self, groups: &[Id], shifts: &HashMap<Id, Vec2>) {
        for &g in groups {
            let Some(copy) = &self.doc().groups[&g].part else {
                continue;
            };
            if !self.doc().parts.contains_key(&copy.part) {
                self.state.doc.groups.get_mut(&g).unwrap().part = None;
                continue;
            }
            let shift = copy.ids.values().find_map(|id| shifts.get(id));
            if let Some(&shift) = shift {
                let at = &mut self.placed(g).at;
                *at = Affine::translate(shift) * *at
            }
        }
        self.flatten_copies();
        for &g in groups {
            if self.doc().groups[&g].part.is_some() {
                self.put_copy(g, None)
            }
        }
        self.forget_settled()
    }
    /// Parts that no longer exist must not come back from the clipboard.
    pub(super) fn check_clipboard(&mut self) {
        for g in self.clipboard.groups.values_mut() {
            let gone = |p: &Placed| !self.state.doc.parts.contains_key(&p.part);
            if g.part.as_ref().is_some_and(gone) {
                g.part = None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &Item, b: &Item) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-5 * (1. + a.abs());
        let path = |i: &Item| i.kind.path_with_corners(i.rect, &i.corner_overrides);
        let (p, q) = (path(a), path(b));
        let ends = |p: &BezPath| {
            let el = p.elements().iter();
            el.filter_map(|e| e.end_point()).collect::<Vec<_>>()
        };
        // The outline of an ellipse has other elements than that of a circle.
        let (p, q) = match (&a.kind, &b.kind) {
            (Kind::Ellipse, Kind::Ellipse) => (vec![], vec![]),
            _ => (ends(&p), ends(&q)),
        };
        a.same_paint(b)
            && a.hidden == b.hidden
            && a.group == b.group
            && a.parent == b.parent
            && near(a.rect.x0, b.rect.x0)
            && near(a.rect.y0, b.rect.y0)
            && near(a.rect.x1, b.rect.x1)
            && near(a.rect.y1, b.rect.y1)
            && p.len() == q.len()
            && p.iter()
                .zip(&q)
                .all(|(a, b)| near(a.x, b.x) && near(a.y, b.y))
    }
    /// Every copy shows exactly what its part, place and colors say.
    fn check(e: &Editor, step: &str) {
        e.doc().validate().unwrap_or_else(|m| panic!("{step}: {m}"));
        let mut again = Editor::new(e.doc().clone());
        let old = again.doc().shots();
        for &g in old.keys() {
            again.put_copy(g, None)
        }
        let new = again.doc().shots();
        for (g, a) in &old {
            let b = &new[g];
            assert!(a.alike(b), "{step}: content of {g}");
            for (a, b) in a.pairs(b) {
                assert!(close(a, b), "{step}: {a:#?} {b:#?}")
            }
        }
    }
    struct Dice(u64);
    impl Dice {
        fn roll(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n as u64) as usize
        }
        fn span(&mut self) -> Vec2 {
            let mut v = || self.roll(81) as f64 - 40.;
            Vec2::new(v(), v())
        }
    }

    #[test]
    fn random_edits_keep_copies_and_parts_equal() {
        for seed in 1..16 {
            let mut e = Editor::default();
            let mut dice = Dice(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
            let frame = Kind::Frame { clip: true };
            let frame = Item::new(frame, Rect::new(300., 0., 700., 400.), 0xffffff);
            let bar = Kind::Rectangle { radius: 8. };
            let bar = Item::new(bar, Rect::new(0., 40., 60., 120.), INK);
            let dot = Item::new(Kind::Ellipse, Rect::new(20., 0., 40., 20.), INK);
            let star = Kind::Radial(Radial::default());
            let star = Item::new(star, Rect::new(70., 0., 130., 60.), INK);
            e.insert(vec![frame], Vec2::ZERO);
            let mut all = vec![bar, dot, star];
            (0..3).for_each(|k| all[k].id = k as Id + 1);
            e.insert(all, Vec2::ZERO);
            e.make_part().unwrap();
            let mut log = format!("seed {seed}");
            for _ in 0..60 {
                let ids: Vec<_> = e.doc().items().map(|i| i.id).collect();
                let id = ids[dice.roll(ids.len())];
                let delta = dice.span();
                let before = (e.doc().clone(), e.revision());
                let op = dice.roll(24);
                log += &format!(" {op}");
                match op {
                    0 | 1 => e.select(Some(id), dice.roll(3) == 0),
                    2 | 3 => e.select_item(id, dice.roll(3) == 0),
                    4 | 5 => {
                        e.nudge(delta, false);
                    }
                    6 => {
                        if let Some(r) = e.bounds(true) {
                            let from = Point::new(r.x1, r.y1);
                            e.press(from, 1., false);
                            e.drag_to(from + delta * 2., false, 0.);
                            e.drag_to(from + delta, false, 0.);
                            e.finish()
                        }
                    }
                    7 | 8 => {
                        if let Some(r) = e.bounds(true) {
                            let from = Point::new(r.x1 + 5., r.y1 + 5.);
                            if e.press_turn(from, 1.) {
                                e.drag_to(from + delta * 2., false, 0.);
                                e.drag_to(from + delta, dice.roll(2) == 0, 0.);
                                e.finish()
                            }
                        }
                    }
                    9 => {
                        let _ = e.flip(dice.roll(2) == 0);
                    }
                    10 => {
                        if ids.len() < 40 {
                            e.command(Command::Duplicate)
                        }
                    }
                    11 => {
                        if ids.len() > 6 {
                            e.command(Command::Delete)
                        }
                    }
                    12 => e.command(Command::Fill(Some(dice.roll(0xffffff) as u32))),
                    13 => e.command(Command::Set(Field::Width, dice.roll(9) as f64)),
                    14 | 15 => {
                        let r = e.eval(id).rect;
                        e.press_points(Point::new(r.x0, r.center().y), 1., false, false, false);
                        e.finish();
                        e.select_all_anchors();
                        if e.anchors().len() > 1 {
                            e.points.truncate(1);
                            e.nudge_points(delta, false);
                        }
                    }
                    16 => {
                        let _ = e.group();
                    }
                    17 => {
                        let _ = e.ungroup();
                    }
                    18 => {
                        let _ = e.pathfinder(Channel::Fill, Some(Operation::Union));
                    }
                    19 => e.toggle_visible(id),
                    20 => {
                        e.copy();
                        if ids.len() < 40 {
                            e.paste()
                        }
                    }
                    21 => {
                        let _ = match dice.roll(6) {
                            0 => e.detach(),
                            1 | 2 => e.make_unique(),
                            3 => e.reset_look(),
                            4 => e.metaball(),
                            _ => e.make_part(),
                        };
                    }
                    22 => e.command(Command::Set(Field::Radius, dice.roll(20) as f64)),
                    _ => {
                        if let Some((&part, _)) = e.doc().parts().iter().next()
                            && ids.len() < 40
                        {
                            e.insert_part(part, (delta * 5.).to_point());
                        }
                    }
                }
                check(&e, &log);
                if e.revision() != before.1 {
                    let after = e.doc().clone();
                    e.undo();
                    assert_eq!(e.doc(), &before.0, "{log}");
                    e.redo();
                    assert_eq!(e.doc(), &after, "{log}")
                } else {
                    assert_eq!(e.doc(), &before.0, "{log}")
                }
            }
        }
    }
}

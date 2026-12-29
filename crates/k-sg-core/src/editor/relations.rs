//! Make relations between shapes, and let shapes follow each other.
use super::*;
use crate::relations::{
    Change, Place, Plan, Spot, Target, arrange, follow, follow_to, marks, measure, plain_line,
    prepare, round, sides, stems, uneven,
};
use std::collections::BTreeSet;

/// What relations did during the current edit.
#[derive(Default)]
pub(super) struct Ties {
    /// Shapes that the last movement of a drag changed.
    pulled: Vec<Id>,
    /// Relations that stopped the last edit.
    clash: Vec<Id>,
    /// Shapes whose anchors changed places, and already have their numbers.
    numbered: Vec<Id>,
}
/// What the selection can do to a relation that is there already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joining {
    /// So many of the selected ones are not members yet, and come in.
    Add(usize),
    /// All of them are members, and so many leave.
    TakeOut(usize),
}
/// More marks than this would only cover the artwork.
const SHOWN: usize = 48;

/// Whether whole shapes and sides like these can be in one relation.
fn fits(kind: RelationKind, all: &[Target]) -> bool {
    use RelationKind::*;
    let edges = all.iter().filter(|t| matches!(t.spot, Spot::Edge(..)));
    let edges = edges.count();
    let rounds = all.iter().filter(|t| t.spot == Spot::Round).count();
    match kind {
        Horizontal | Vertical => edges == all.len() || edges == 0 && all.len() > 1,
        Parallel | Perpendicular => edges == all.len(),
        EqualLength => rounds == 0,
        EqualRadius => rounds == all.len(),
        Tangent => rounds > 0,
        _ => true,
    }
}
fn counts(kind: RelationKind, all: &[Target]) -> bool {
    (kind.least()..=kind.most()).contains(&all.len())
}
/// The members that stay, if they still make a relation.
fn without(tie: &Tie, leaves: impl Fn(usize, &Target) -> bool) -> Option<Vec<Target>> {
    let all = tie.targets.iter().enumerate();
    let left: Vec<_> = all
        .filter(|(k, t)| !leaves(*k, t))
        .map(|(_, t)| t.clone())
        .collect();
    // The others are square to the first one, and not to each other.
    let square = tie.kind != RelationKind::Perpendicular || left.first() == tie.targets.first();
    (square && counts(tie.kind, &left) && fits(tie.kind, &left)).then_some(left)
}
fn seeds(ids: impl Iterator<Item = Id>) -> BTreeSet<Id> {
    ids.collect()
}
impl Editor {
    /// Relations with a member in the selection.
    pub fn selected_relations(&self) -> impl Iterator<Item = &Tie> {
        let here = |t: &&Tie| t.items().any(|id| self.selected().contains(&id));
        self.doc().relations().iter().filter(here)
    }
    /// The relations of every shape that has any.
    pub fn relations_by_shape(&self) -> HashMap<Id, Vec<&Tie>> {
        let mut all: HashMap<Id, Vec<&Tie>> = HashMap::new();
        for tie in self.doc().relations() {
            for id in seeds(tie.items()) {
                all.entry(id).or_default().push(tie)
            }
        }
        all
    }
    pub fn relation(&self, id: Id) -> Option<&Tie> {
        self.doc().relations().iter().find(|t| t.id == id)
    }
    /// Relations that kept the last edit from getting where it should.
    pub fn clashing(&self) -> &[Id] {
        &self.ties.clash
    }
    pub fn relation_marks(&self) -> Vec<Mark> {
        let shown = self.selected_relations().take(SHOWN).map(|t| t.id);
        let mut shown: Vec<_> = shown.collect();
        shown.extend(&self.ties.clash);
        marks(self.doc(), &shown)
    }
    /// Press a sign on the canvas. One member of several leaves the relation. A
    /// relation that would end is switched off instead, or on again.
    pub fn press_mark(&mut self, id: Id, sign: usize) -> Result<(), &'static str> {
        self.cancel();
        let tie = self.relation(id).ok_or("この関係はもうありません")?;
        if tie.strength == Strength::Off {
            return self.set_strength(id, Strength::Hard);
        }
        let n = tie.targets.len();
        let member = match tie.kind {
            // Signs lie in the gaps. One at an end belongs to the last shape.
            RelationKind::EqualSpacing if sign == 0 => Some(0),
            RelationKind::EqualSpacing if sign + 2 == n => Some(n - 1),
            kind => kind.separate().then_some(sign),
        };
        match member.and_then(|gone| without(tie, |k, _| k == gone)) {
            Some(left) => self.set_members(id, left, &[]),
            None => self.set_strength(id, Strength::Off),
        }
    }
    fn next_members(&self, id: Id) -> Option<(Vec<Target>, Joining)> {
        let tie = self.relation(id)?;
        let chosen = self.chosen(tie.kind)?;
        let has = |all: &[Target], one: &Target| all.iter().any(|t| t.meets(one));
        // Several sides of a shape belong to it when the shape itself is chosen.
        let whole = self.points.is_empty();
        let inside = |t: &Target| {
            has(&tie.targets, t) || whole && tie.targets.iter().any(|m| m.item == t.item)
        };
        let new = chosen.iter().filter(|t| !inside(t)).cloned();
        let new: Vec<_> = new.map(|t| self.turned(tie, t)).collect();
        if new.is_empty() {
            let leaves =
                |t: &Target| has(&chosen, t) || whole && chosen.iter().any(|c| c.item == t.item);
            let left = without(tie, |_, t| leaves(t))?;
            let n = tie.targets.len() - left.len();
            return (n > 0).then_some((left, Joining::TakeOut(n)));
        }
        let n = new.len();
        let all: Vec<_> = tie.targets.iter().cloned().chain(new).collect();
        (counts(tie.kind, &all) && fits(tie.kind, &all)).then_some((all, Joining::Add(n)))
    }
    /// Whether the selection could join this relation, or leave it.
    pub fn joining(&self, id: Id) -> Option<Joining> {
        self.next_members(id).map(|(_, how)| how)
    }
    /// Let the selection join a relation, or leave it when all of it is inside.
    /// Members stay where they are, and new ones come to them.
    pub fn join_or_leave(&mut self, id: Id) -> Result<Joining, &'static str> {
        self.cancel();
        let (targets, how) = self
            .next_members(id)
            .ok_or("この選択では、関係の図形を増減できません")?;
        self.change_members(id, targets)?;
        Ok(how)
    }
    fn change_members(&mut self, id: Id, targets: Vec<Target>) -> Result<(), &'static str> {
        let tie = self.relation(id).ok_or("この関係はもうありません")?;
        let grows = targets.len() > tie.targets.len();
        // A row keeps both of its ends instead.
        let held = if grows && tie.kind != RelationKind::EqualSpacing {
            tie.targets.clone()
        } else {
            vec![]
        };
        self.set_members(id, targets, &held)
    }
    /// The members with these shapes, whatever is selected.
    fn with_shapes(&self, id: Id, shapes: &[Id]) -> Result<Vec<Target>, &'static str> {
        let tie = self.relation(id).ok_or("この関係はもうありません")?;
        let new = |id: &&Id| tie.items().all(|k| k != **id);
        let new: Vec<_> = shapes.iter().filter(new).collect();
        if new.is_empty() {
            return Err("もうこの関係に入っています");
        }
        let mut all = tie.targets.clone();
        for &id in new {
            let target = self
                .member(id)
                .ok_or("フレームと Part のコピーは関係に入れられません")?;
            all.push(self.turned(tie, target))
        }
        if all.len() > tie.kind.most() {
            return Err(if tie.kind.most() == 2 {
                "この関係でつなげる図形は2つまでです"
            } else {
                "1つの関係でつなげる図形は64個までです"
            });
        }
        if !fits(tie.kind, &all) {
            return Err("この図形には合わない関係です");
        }
        Ok(all)
    }
    fn without_shapes(&self, id: Id, shapes: &[Id]) -> Result<Vec<Target>, &'static str> {
        let tie = self.relation(id).ok_or("この関係はもうありません")?;
        without(tie, |_, t| shapes.contains(&t.item))
            .filter(|left| left.len() < tie.targets.len())
            .ok_or("外すと成り立たなくなります。関係ごとなくすには Remove を押してください")
    }
    pub fn can_join(&self, id: Id, shapes: &[Id]) -> Result<(), &'static str> {
        self.with_shapes(id, shapes).map(|_| ())
    }
    pub fn can_leave(&self, id: Id, shapes: &[Id]) -> bool {
        self.without_shapes(id, shapes).is_ok()
    }
    /// Let these shapes join a relation. The selection stays as it is.
    pub fn join(&mut self, id: Id, shapes: &[Id]) -> Result<(), &'static str> {
        self.cancel();
        let targets = self.with_shapes(id, shapes)?;
        self.change_members(id, targets)
    }
    pub fn leave(&mut self, id: Id, shapes: &[Id]) -> Result<(), &'static str> {
        self.cancel();
        let targets = self.without_shapes(id, shapes)?;
        self.change_members(id, targets)
    }
    fn set_members(
        &mut self,
        id: Id,
        targets: Vec<Target>,
        held: &[Target],
    ) -> Result<(), &'static str> {
        let before = self.state.clone();
        let mut tie = self.relation(id).ok_or("この関係はもうありません")?.clone();
        tie.targets = targets;
        if tie.kind == RelationKind::EqualSpacing {
            arrange(self.doc(), &mut tie).ok_or("この形には関係を付けられません")?
        }
        let items = seeds(tie.items());
        let mut ties = self.state.doc.relations.iter_mut();
        *ties.find(|t| t.id == id).unwrap() = tie;
        self.settle_or_restore(before, held, &items)
    }
    /// Select the shapes of a relation.
    pub fn select_related(&mut self, id: Id) {
        self.cancel();
        let Some(tie) = self.relation(id) else { return };
        let mut items: Vec<Id> = Vec::new();
        for i in tie.items() {
            if !items.contains(&i) {
                items.push(i)
            }
        }
        if self.state.selection != items {
            self.clear_anchors();
            self.state.selection = items
        }
    }
    fn member(&self, id: Id) -> Option<Target> {
        let i = self.item(id);
        if i.kind.frame() || self.doc().copy_of(i).is_some() {
            return None;
        }
        let spot = if plain_line(i) {
            Spot::Edge(i.point_id(0)?, i.point_id(1)?)
        } else if round(i) {
            Spot::Round
        } else {
            let upright = i.rect.height() >= i.rect.width();
            Spot::Shape { upright }
        };
        Some(Target {
            item: id,
            spot,
            place: Place::Center,
            heavy: uneven(i),
        })
    }
    /// A new member is measured in the direction of the others, unless it is
    /// clearly long itself. So a shape that leaves and returns stays the same.
    fn turned(&self, tie: &Tie, mut new: Target) -> Target {
        let size = self.item(new.item).rect.size();
        if let Spot::Shape { upright } = &mut new.spot
            && size.max_side() < 2. * size.min_side()
        {
            let mut others = tie.targets.iter().filter_map(|t| match t.spot {
                Spot::Shape { upright } => Some(upright),
                _ => None,
            });
            if let Some(first) = others.next()
                && others.all(|o| o == first)
            {
                *upright = first
            }
        }
        new
    }
    /// The members that a new relation of this kind would get.
    fn members_for(&self, kind: RelationKind) -> Option<Vec<Target>> {
        use RelationKind::*;
        let mut targets = self.chosen(kind)?;
        // More sides of one outline would hardly be square to the first.
        let sides = !self.points.is_empty() && matches!(kind, Parallel | Perpendicular);
        if !counts(kind, &targets) || !fits(kind, &targets) || sides && targets.len() != 2 {
            return None;
        }
        if kind == Coincident {
            self.meeting_places(&mut targets)
        }
        Some(targets)
    }
    /// The selected shapes, or the selected sides or stems of one path.
    fn chosen(&self, kind: RelationKind) -> Option<Vec<Target>> {
        use RelationKind::*;
        Some(if self.points.is_empty() {
            let chosen = self.selected().iter();
            chosen.map(|&id| self.member(id)).collect::<Option<_>>()?
        } else {
            let id = self.curve_id()?;
            let item = self.item(id);
            if !matches!(item.kind, Kind::Path(_)) || self.doc().copy_of(item).is_some() {
                return None;
            }
            let path = &self.eval(id).path;
            let target = |spot| Target {
                item: id,
                spot,
                place: Place::Center,
                heavy: false,
            };
            let ids = |side: &[usize]| -> Option<Vec<u32>> {
                side.iter().map(|&k| item.point_id(k)).collect()
            };
            match kind {
                EqualWidth | EqualSpacing | Distance | MinDistance | MaxWidth | MinWidth => {
                    stems(path, &self.points)
                        .iter()
                        .map(|[a, b]| Some(target(Spot::Stem([ids(a)?, ids(b)?]))))
                        .collect::<Option<Vec<_>>>()?
                }
                Horizontal | Vertical | Parallel | Perpendicular | EqualLength | Fixed => {
                    let all = sides(path, &self.points);
                    let at = |k: usize| path.elements()[k].end_point().unwrap_or_default();
                    // A side must not turn over just because it was selected.
                    let level = |s: &[usize; 2]| {
                        let v = at(s[1]) - at(s[0]);
                        (v.x.abs() >= v.y.abs()) == (kind == Horizontal)
                    };
                    let turned = matches!(kind, Horizontal | Vertical) && !all.iter().all(level);
                    if turned || matches!(kind, EqualLength | Fixed) && all.len() > 8 {
                        return None;
                    }
                    let spot = |s: &[usize; 2]| {
                        Some(Spot::Edge(item.point_id(s[0])?, item.point_id(s[1])?))
                    };
                    let all = all.iter().map(|s| Some(target(spot(s)?)));
                    all.collect::<Option<Vec<_>>>()?
                }
                _ => return None,
            }
        })
    }
    /// Choose the ends of lines that are closest to each other.
    fn meeting_places(&self, targets: &mut [Target]) {
        let [a, b] = targets else { return };
        let places = |t: &Target| -> Vec<(Place, Point)> {
            let e = self.eval(t.item);
            match (&t.spot, path_tools::endpoints(&e.path)) {
                (Spot::Edge(..), Some([p, q])) => vec![(Place::Start, p), (Place::End, q)],
                _ => vec![(Place::Center, e.rect.center())],
            }
        };
        let mut best = f64::INFINITY;
        for (u, p) in places(a) {
            for (v, q) in places(b) {
                if p.distance(q) < best {
                    best = p.distance(q);
                    (a.place, b.place) = (u, v)
                }
            }
        }
    }
    /// Whether the selection allows this relation.
    pub fn can_relate(&self, kind: RelationKind) -> bool {
        self.members_for(kind).is_some()
    }
    /// The relation of this kind between exactly these members.
    pub fn related(&self, kind: RelationKind) -> Option<Id> {
        let targets = self.members_for(kind)?;
        self.known(kind, &targets)
    }
    fn known(&self, kind: RelationKind, targets: &[Target]) -> Option<Id> {
        let same = |t: &&Tie| {
            t.kind == kind
                && t.targets.len() == targets.len()
                && targets.iter().all(|a| {
                    t.targets
                        .iter()
                        .any(|b| a.item == b.item && a.spot == b.spot)
                })
        };
        self.doc().relations().iter().find(same).map(|t| t.id)
    }
    /// Relate the selected shapes, or the selected sides of one path. The first
    /// one stays, and the others come to it. Again takes the relation away.
    pub fn relate(&mut self, kind: RelationKind) -> Result<(), &'static str> {
        self.cancel();
        let targets = self
            .members_for(kind)
            .ok_or("この選択には付けられない関係です")?;
        if let Some(id) = self.known(kind, &targets) {
            self.remove_relation(id);
            return Ok(());
        }
        let before = self.state.clone();
        // A row keeps both of its ends instead.
        let held = if kind == RelationKind::EqualSpacing {
            vec![]
        } else {
            targets[..1].to_vec()
        };
        let mut tie = Tie {
            id: self.state.doc.alloc(),
            kind,
            targets,
            strength: Strength::Hard,
            value: 0.,
            across: false,
            flipped: false,
        };
        let items = seeds(tie.items());
        let ready = prepare(self.doc(), &mut tie);
        self.state.doc.relations.push(tie);
        if ready.is_none() {
            self.state = before;
            return Err("この形には関係を付けられません");
        }
        self.settle_or_restore(before, &held, &items)
    }
    /// Solve after a change of the relations themselves.
    fn settle_or_restore(
        &mut self,
        before: State,
        held: &[Target],
        items: &BTreeSet<Id>,
    ) -> Result<(), &'static str> {
        let doc = self.state.doc.clone();
        if let Some(plan) = follow(&doc, &doc, held, items) {
            if !plan.ok {
                self.state = before;
                let known = |id: &Id| self.relation(*id).is_some();
                self.ties.clash = plan.clash.into_iter().filter(known).collect();
                return Err("ほかの関係と両立しません。赤い関係を外すか、Soft にしてください");
            }
            self.apply_plan(&before.doc, plan);
        }
        self.commit(before);
        self.rebuild();
        self.ties.pulled.clear();
        Ok(())
    }
    pub fn set_strength(&mut self, id: Id, strength: Strength) -> Result<(), &'static str> {
        self.cancel();
        let before = self.state.clone();
        let Some(tie) = self.state.doc.relations.iter_mut().find(|t| t.id == id) else {
            return Err("この関係はもうありません");
        };
        tie.strength = strength;
        let items = seeds(tie.items());
        self.settle_or_restore(before, &[], &items)
    }
    pub fn remove_relation(&mut self, id: Id) {
        self.cancel();
        let before = self.state.clone();
        self.state.doc.relations.retain(|t| t.id != id);
        self.commit(before)
    }

    /// A symmetric shape took over the anchors of the edited one, in its order.
    /// Its own anchors keep their numbers, which are found by their places.
    pub(super) fn number_partner(&mut self, id: Id, before: &Item, image: &BezPath) {
        let sided = |t: &&Target| t.item == id && !t.spot.whole();
        let mut targets = self.doc().relations.iter().flat_map(|t| &t.targets);
        if !targets.any(|t| sided(&t)) {
            return;
        }
        let Some((kind, rect)) = normalize_path(image) else {
            return;
        };
        let old = before.kind.path(before.rect);
        let place = |e: &PathEl| e.end_point();
        let mut left: Vec<_> = (0..old.elements().len())
            .filter_map(|k| Some((place(&old.elements()[k])?, before.point_id(k)?)))
            .collect();
        let ids = image.iter().map(|e| {
            let at = place(&e)?;
            let near =
                |a: &(Point, u32), b: &(Point, u32)| a.0.distance(at).total_cmp(&b.0.distance(at));
            let k = (0..left.len()).min_by(|&a, &b| near(&left[a], &left[b]))?;
            Some(left.remove(k).1)
        });
        let mut turned = before.clone();
        turned.point_ids = ids.map(Option::unwrap_or_default).collect();
        (turned.kind, turned.rect) = (kind, rect);
        self.edit(id).renumber(&turned);
        self.ties.numbered.push(id)
    }
    fn apply_plan(&mut self, before: &Document, plan: Plan) {
        let mut combined = false;
        for (id, change) in plan.changes {
            let offset = self.index.offset(self.doc(), self.item(id).parent);
            match change {
                Change::Rect(r) => {
                    self.edit(id).rect = r - offset;
                    self.index.update(&self.state.doc, id)
                }
                Change::Points {
                    shift,
                    width,
                    anchors,
                } => {
                    if let Some(width) = width {
                        self.edit(id).width = width.clamp(0., 1024.)
                    }
                    if anchors.is_empty() {
                        let i = self.edit(id);
                        i.rect = i.rect + shift;
                        self.index.update(&self.state.doc, id)
                    } else {
                        let item = self.item(id);
                        let moved: HashMap<usize, Vec2> = anchors
                            .iter()
                            .filter_map(|(a, by)| Some((item.point_at(*a)?, *by)))
                            .collect();
                        let by = |k| shift + moved.get(&k).copied().unwrap_or_default();
                        let path = path_tools::shift_points(&self.eval(id).path, by);
                        self.replace_curve(id, &path);
                    }
                }
            }
            // A shape held in place returns to the very same numbers, so that a
            // blocked drag leaves nothing to undo.
            let slot = self.index.slots[&id];
            if let Some(old) = before.items.get(slot).filter(|i| i.id == id)
                && self.item(id).rect != old.rect
                && same_rect(self.item(id).rect, old.rect)
            {
                self.edit(id).rect = old.rect;
                self.index.update(&self.state.doc, id)
            }
            combined |= self.derived(id);
            self.ties.pulled.push(id)
        }
        self.ties.clash = plan.clash;
        if combined {
            self.index.refresh_effects(&self.state.doc)
        }
    }
    /// Let everything follow an edit that was made since the given state. Needs
    /// an index that fits the document.
    fn follow_edit(&mut self, before: &Document) {
        let Some(plan) = follow(before, self.doc(), &[], &BTreeSet::new()) else {
            return;
        };
        if plan.ok {
            self.apply_plan(before, plan)
        } else {
            self.ties.clash = plan.clash
        }
    }
    /// Before a commit. Returns whether the index has to be made anew.
    pub(super) fn settle_relations(&mut self, before: &Document) -> bool {
        let numbered = std::mem::take(&mut self.ties.numbered);
        self.state.doc.prune_relations(before, &numbered);
        let Some(plan) = follow(before, self.doc(), &[], &BTreeSet::new()) else {
            return false;
        };
        if plan.ok {
            self.rebuild();
            self.apply_plan(before, plan)
        } else {
            self.ties.clash = plan.clash
        }
        self.ties.pulled.clear();
        plan_changed(before, self.doc())
    }
    pub(super) fn forget_ties(&mut self) {
        self.ties = Ties::default()
    }
    /// Before a movement is computed from the start of the drag, take back what
    /// relations changed after the previous one.
    pub(super) fn rewind_ties(&mut self) {
        let pulled = std::mem::take(&mut self.ties.pulled);
        self.ties.clash.clear();
        self.ties.numbered.clear();
        let Some(d) = self.drag.take() else { return };
        if self.state.doc.relations != d.before.doc.relations {
            self.state.doc.relations = d.before.doc.relations.clone()
        }
        let mut combined = false;
        for id in pulled {
            let slot = self.index.slots[&id];
            if let Some(old) = d.before.doc.items.get(slot).filter(|i| i.id == id) {
                self.state.doc.items[slot] = old.clone();
                self.index.update(&self.state.doc, id);
                combined |= self.derived(id)
            }
        }
        if combined {
            self.index.refresh_effects(&self.state.doc)
        }
        self.drag = Some(d)
    }
    pub(super) fn follow_drag(&mut self) {
        if self.doc().relations.is_empty() {
            return;
        }
        let Some(d) = self.drag.take() else { return };
        if !matches!(
            d.mode,
            Gesture::Create(..)
                | Gesture::Build(_)
                | Gesture::Marquee(_)
                | Gesture::BoxSelect(..)
                | Gesture::SerifMarquee(_)
                | Gesture::WidthSelect(_)
                | Gesture::Scrub(Field::Relation(_), _)
        ) {
            // A closing line can become an element while it bends.
            let numbered = std::mem::take(&mut self.ties.numbered);
            self.state.doc.prune_relations(&d.before.doc, &numbered);
            self.ties.numbered = numbered;
            self.follow_edit(&d.before.doc)
        }
        self.drag = Some(d)
    }
    /// The number of a relation: its own, or what its members have in common.
    pub fn relation_value(&self, id: Id) -> Option<f64> {
        let tie = self.relation(id)?;
        if tie.kind.measured() {
            return measure(self.doc(), tie);
        }
        tie.kind.numeric().then_some(tie.value)
    }
    /// Change the number of a relation. Stops at the last one that fits.
    pub(super) fn change_relation(&mut self, before: &State, id: Id, new: impl Fn(f64) -> f64) {
        let Some(slot) = before.doc.relations.iter().position(|t| t.id == id) else {
            return;
        };
        let tie = &before.doc.relations[slot];
        // A common measure is not stored. The members change once, also if the
        // relation itself does not hold them.
        let shared = tie.kind.measured();
        let old = if shared {
            let Some(v) = measure(&before.doc, tie) else {
                return;
            };
            v
        } else {
            tie.value
        };
        let least = match tie.kind {
            RelationKind::EqualSpacing => -1e7,
            _ if shared => 1.,
            _ => 0.,
        };
        let goal = new(old).clamp(least, 1e7);
        if !goal.is_finite() {
            return;
        }
        let held = if shared {
            vec![]
        } else {
            vec![tie.targets[0].clone()]
        };
        let items = seeds(tie.items());
        let mut doc = before.doc.clone();
        if shared {
            doc.relations[slot].strength = Strength::Hard
        }
        let mut attempt = |value: f64| {
            if !shared {
                doc.relations[slot].value = value
            }
            let aim = shared.then_some((id, value));
            (value, follow_to(&doc, &doc, &held, &items, aim))
        };
        let fits = |p: &Option<Plan>| p.as_ref().is_none_or(|p| p.ok);
        let mut found = attempt(goal);
        let mut clash = vec![];
        if !fits(&found.1) {
            clash = found.1.map_or(vec![], |p| p.clash);
            let (mut low, mut high) = (0., 1.);
            found = (old, None);
            for _ in 0..12 {
                let t = (low + high) * 0.5;
                let next = attempt(old + (goal - old) * t);
                if fits(&next.1) {
                    (low, found) = (t, next)
                } else {
                    high = t
                }
            }
        }
        if !shared {
            self.state.doc.relations[slot].value = found.0
        }
        if let Some(plan) = found.1 {
            self.apply_plan(&before.doc, plan)
        }
        self.ties.clash = clash
    }
}
fn same_rect(a: Rect, b: Rect) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-10 * (1. + b.abs());
    near(a.x0, b.x0) && near(a.y0, b.y0) && near(a.x1, b.x1) && near(a.y1, b.y1)
}
fn plan_changed(before: &Document, now: &Document) -> bool {
    before != now
}

//! Put layers anywhere in the stack: before others, into groups and frames, and
//! out of them.
use super::*;

/// Where a layer goes: right behind another one, or in front of everything in
/// its group, its frame, or the document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Landing {
    pub frame: Option<Id>,
    pub group: Option<Id>,
    pub under: Option<Layer>,
}
impl Landing {
    /// The line that holds it.
    pub fn container(&self) -> Option<Layer> {
        self.group.map(Layer::Group).or(self.frame.map(Layer::Item))
    }
}

impl Editor {
    fn frame_layer(&self, layer: Layer) -> bool {
        matches!(layer, Layer::Item(id) if self.item(id).kind.frame())
    }
    /// The frame and the group around a layer.
    fn home(&self, layer: Layer) -> (Option<Id>, Option<Id>) {
        match layer {
            Layer::Item(id) => (self.item(id).parent, self.item(id).group),
            Layer::Group(g) => (self.frame_of(g), self.doc().groups[&g].parent),
        }
    }
    fn has_layer(&self, layer: Layer) -> bool {
        match layer {
            Layer::Item(id) => self.index.slots.contains_key(&id),
            Layer::Group(g) => self.doc().groups.contains_key(&g),
        }
    }
    /// Shapes of a layer, also hidden ones. Those of a frame stay inside of it.
    pub fn layer_items(&self, layer: Layer) -> Vec<Id> {
        match layer {
            Layer::Item(id) => vec![id],
            Layer::Group(g) => {
                let inside = |i: &&Item| self.doc().chain(i).any(|k| k == g);
                self.doc().items().filter(inside).map(|i| i.id).collect()
            }
        }
    }
    /// What moves when this line of the layers is dragged: all that is selected
    /// if it belongs to that, front first.
    pub fn lifted(&self, layer: Layer) -> Vec<Layer> {
        let chosen: HashSet<_> = self.selected().iter().copied().collect();
        let mut all = Vec::new();
        let mut visit = |frame: Option<Id>| {
            let mut inside = usize::MAX;
            for (l, depth) in self.layers(frame, &HashSet::new()) {
                if depth > inside {
                    continue;
                }
                inside = usize::MAX;
                let taken = match l {
                    Layer::Item(id) => chosen.contains(&id),
                    Layer::Group(g) => self.group_filled(g),
                };
                if taken {
                    all.push(l);
                    inside = depth
                }
            }
        };
        visit(None);
        for &id in self.roots().iter().rev() {
            if self.item(id).kind.frame() && !chosen.contains(&id) {
                visit(Some(id))
            }
        }
        if all.contains(&layer) {
            all
        } else {
            vec![layer]
        }
    }
    /// Where dragged layers go when they are let go in a gap between the lines
    /// that are shown without them. Several containers can end at the same gap,
    /// and the depth chooses between them. Returns the gap and the depth that are
    /// possible, too.
    pub fn land_at(
        &self,
        moved: &[Layer],
        rows: &[(Layer, usize)],
        gap: usize,
        depth: usize,
    ) -> (usize, usize, Landing) {
        let frames = moved.iter().any(|&l| self.frame_layer(l));
        let mut gap = gap.min(rows.len());
        let root = |k: &usize| rows.get(*k).is_none_or(|r| r.1 == 0);
        if frames {
            // Frames do not go into each other.
            let up = (0..=gap).rev().find(root).unwrap_or(0);
            let down = (gap..=rows.len()).find(root).unwrap_or(rows.len());
            gap = if gap - up <= down - gap { up } else { down }
        }
        let Some(&(above, level)) = gap.checked_sub(1).map(|k| &rows[k]) else {
            return (0, 0, Landing::default());
        };
        let low = rows.get(gap).map_or(0, |r| r.1);
        let opens = !frames && (self.frame_layer(above) || matches!(above, Layer::Group(_)));
        let high = if opens { level + 1 } else { level.max(low) };
        let depth = if frames { 0 } else { depth.clamp(low, high) };
        if depth > level {
            let (frame, group) = match above {
                Layer::Item(id) => (Some(id), None),
                Layer::Group(g) => (self.frame_of(g), Some(g)),
            };
            let under = None;
            return (
                gap,
                depth,
                Landing {
                    frame,
                    group,
                    under,
                },
            );
        }
        let mut under = above;
        for _ in depth..level {
            let (frame, group) = self.home(under);
            match group.map(Layer::Group).or(frame.map(Layer::Item)) {
                Some(outer) => under = outer,
                None => break,
            }
        }
        let (frame, group) = self.home(under);
        let under = Some(under);
        (
            gap,
            depth,
            Landing {
                frame,
                group,
                under,
            },
        )
    }
    /// Whether these layers may go there, or why not.
    pub fn can_land(&self, moved: &[Layer], to: Landing) -> Result<(), &'static str> {
        const GONE: &str = "移動先がもうありません";
        let there = [to.under, to.container()];
        if moved.is_empty()
            || !moved
                .iter()
                .chain(there.iter().flatten())
                .all(|&l| self.has_layer(l))
        {
            return Err(GONE);
        }
        let around = std::iter::successors(to.group, |g| self.doc().groups.get(g)?.parent);
        let around: Vec<_> = around.map(Layer::Group).collect();
        if moved
            .iter()
            .any(|l| around.contains(l) || to.under == Some(*l))
        {
            return Err("グループを自分の中へは移せません");
        }
        if to.container().is_some() && moved.iter().any(|&l| self.frame_layer(l)) {
            return Err("フレームは、ほかのフレームやグループの中へ移せません");
        }
        let leaving = |l: &&Layer| self.home(**l) != (to.frame, to.group);
        let blend = |g: Option<Id>| g.is_some_and(|g| self.doc().groups[&g].morph.is_some());
        for &l in moved.iter().filter(leaving) {
            let home = self.home(l).1;
            if self.doc().copy_around(home).is_some() || self.doc().copy_around(to.group).is_some()
            {
                return Err("Part のコピーには出し入れできません。先に Detach を押してください");
            }
            if home != to.group && (blend(home) || blend(to.group)) {
                return Err("Blend の図形は出し入れできません。先に Release を押してください");
            }
        }
        let ids: HashSet<_> = moved.iter().flat_map(|&l| self.layer_items(l)).collect();
        let torn = self.effects().iter().any(|fx| {
            let here = |id: &&Id| ids.contains(id) && self.item(**id).parent != to.frame;
            let n = fx.sources.iter().filter(here).count();
            n > 0 && n < fx.sources.len()
        });
        if torn {
            return Err("Pathfinder でまとめた図形は、一緒に選んで移してください");
        }
        Ok(())
    }
    /// Shapes from front to back, in the order of the layers.
    fn flat(&self, ids: impl Iterator<Item = Id>) -> Vec<Id> {
        let group = |id: Id| self.item(id).group;
        crate::groups::layers(self.doc(), ids, group, &HashSet::new())
            .into_iter()
            .filter_map(|(l, _)| match l {
                Layer::Item(id) => Some(id),
                Layer::Group(_) => None,
            })
            .collect()
    }
    /// Move layers there, together and in the order in which they lie. Shapes
    /// stay where they are on the canvas, also in another frame.
    pub fn move_layers(&mut self, moved: &[Layer], to: Landing) -> Result<(), &'static str> {
        self.cancel();
        self.can_land(moved, to)?;
        let of = |ids: &[Id]| self.flat(ids.iter().rev().copied());
        let there = of(to.frame.map_or(self.roots(), |f| self.children(f)));
        let mut taken: Vec<Id> = Vec::new();
        for &l in moved {
            let mut ids = self.layer_items(l);
            ids.retain(|id| !taken.contains(id));
            taken.extend(of(&ids))
        }
        let picked: HashSet<_> = taken.iter().copied().collect();
        let inside = |id: &Id, l: Layer| match l {
            Layer::Item(k) => *id == k,
            Layer::Group(g) => self.doc().chain(self.item(*id)).any(|k| k == g),
        };
        let rest = |ids: &[Id]| ids.iter().filter(|id| !picked.contains(id)).count();
        let at = match (to.under, to.group) {
            (Some(l), _) => {
                let last = there.iter().rposition(|id| inside(id, l));
                rest(&there[..last.map_or(0, |k| k + 1)])
            }
            (None, Some(g)) => {
                let all = there.iter().enumerate();
                let mut all = all.filter(|(_, id)| inside(id, Layer::Group(g)));
                let first = all.clone().find(|(_, id)| !picked.contains(id));
                rest(&there[..first.or_else(|| all.next()).map_or(0, |v| v.0)])
            }
            (None, None) => 0,
        };
        let mut goal: Vec<Id> = there
            .iter()
            .copied()
            .filter(|id| !picked.contains(id))
            .collect();
        goal.splice(at..at, taken.iter().copied());
        let home = (to.frame, to.group);
        if goal == there && moved.iter().all(|&l| self.home(l) == home) {
            return Ok(());
        }
        let before = self.state.clone();
        let new = self.index.offset(self.doc(), to.frame);
        for &id in &taken {
            let item = self.item(id);
            if item.parent != to.frame {
                let shift = self.index.offset(self.doc(), item.parent) - new;
                let item = self.edit(id);
                item.rect = item.rect + shift;
                item.parent = to.frame
            }
        }
        for &l in moved {
            match l {
                Layer::Item(id) => self.edit(id).group = to.group,
                Layer::Group(g) => {
                    self.state.doc.groups.get_mut(&g).unwrap().parent = to.group;
                }
            }
        }
        // Everything else keeps its place among the stored items.
        let sorted: HashSet<_> = goal.iter().copied().collect();
        let old = std::mem::take(&mut self.state.doc.items);
        let mut known: HashMap<Id, Arc<Item>> = HashMap::new();
        let mut slots = Vec::with_capacity(old.len());
        for item in old {
            let id = item.id;
            if sorted.contains(&id) {
                if !picked.contains(&id) {
                    slots.push(None)
                }
                known.insert(id, item);
            } else {
                slots.push(Some(item))
            }
        }
        let mut back = goal.into_iter().rev().peekable();
        let mut items = Vec::with_capacity(slots.len() + picked.len());
        let mut take = |id: Id| known.remove(&id).unwrap();
        for slot in slots {
            match slot {
                Some(item) => items.push(item),
                None => {
                    while let Some(id) = back.next_if(|id| picked.contains(id)) {
                        items.push(take(id))
                    }
                    items.extend(back.next().map(&mut take));
                    // Those in front of it follow at once.
                    while let Some(id) = back.next_if(|id| picked.contains(id)) {
                        items.push(take(id))
                    }
                }
            }
        }
        items.extend(back.map(take));
        self.state.doc.items = items;
        self.scope = to.group;
        self.commit(before);
        self.rebuild();
        Ok(())
    }
}

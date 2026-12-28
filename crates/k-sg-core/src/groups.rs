//! Nested groups. A group may clip its content with one of its own shapes.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    /// The group around this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Id>,
    /// A direct member whose outline limits what the others show. It is not
    /// painted itself. While it is hidden, nothing is clipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<Id>,
    /// Shows all members as one outline that flows around them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metaball: Option<Metaball>,
    /// Interpolates between two member shapes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morph: Option<Morph>,
    /// Shows a part, and follows every edit of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Placed>,
}
impl Group {
    /// Whether members look different from what they are on their own.
    pub(crate) fn changes(&self) -> bool {
        self.mask.is_some() || self.metaball.is_some() || self.morph.is_some()
    }
}
pub type Groups = BTreeMap<Id, Group>;

/// A line of the layer list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    Item(Id),
    Group(Id),
}

impl Document {
    /// Groups around an item, from the inside out.
    pub fn chain(&self, item: &Item) -> impl Iterator<Item = Id> {
        std::iter::successors(item.group, |g| self.groups.get(g)?.parent)
    }
    pub fn groups(&self) -> &Groups {
        &self.groups
    }
    /// Files from before nesting only store a number with each item.
    pub(crate) fn name_groups(&mut self) {
        let used: HashSet<_> = self.items().filter_map(|i| i.group).collect();
        for g in used {
            self.groups.entry(g).or_insert_with(|| Group {
                name: "Group".into(),
                ..Default::default()
            });
        }
    }
    /// Forget groups without items, and masks that left their group.
    pub(crate) fn prune_groups(&mut self) {
        if self.groups.is_empty() {
            return;
        }
        let used: HashSet<_> = self.items().flat_map(|i| self.chain(i)).collect();
        let homes: HashMap<_, _> = self
            .items()
            .filter_map(|i| Some((i.id, i.group?)))
            .collect();
        self.groups.retain(|g, _| used.contains(g));
        for (g, group) in &mut self.groups {
            group.mask = group.mask.filter(|m| homes.get(m) == Some(g));
        }
    }
    pub(crate) fn validate_groups(&self) -> Result<(), String> {
        let homes: HashMap<_, _> = self.items().map(|i| (i.id, i.group)).collect();
        let fits = |(&id, g): (&Id, &Group)| {
            let mut outer = g.parent;
            // Longer than all groups together means a loop.
            for _ in 0..=self.groups.len() {
                match outer {
                    None => break,
                    Some(p) => match self.groups.get(&p) {
                        Some(next) => outer = next.parent,
                        None => return false,
                    },
                }
            }
            id != 0
                && id < self.next
                && outer.is_none()
                && !homes.contains_key(&id)
                && g.name.len() <= 256
                && g.metaball
                    .is_none_or(|m| m.valid() && g.mask.is_none() && g.morph.is_none())
                && g.morph
                    .is_none_or(|m| m.valid() && g.mask.is_none() && g.metaball.is_none())
                && g.mask.is_none_or(|m| homes.get(&m) == Some(&Some(id)))
        };
        if self.groups.iter().all(fits)
            && homes
                .values()
                .flatten()
                .all(|g| self.groups.contains_key(g))
        {
            Ok(())
        } else {
            Err("グループのデータが正しくありません".into())
        }
    }
    /// The shape that currently clips the content of a group.
    pub(crate) fn active_mask(&self, group: Id, shown: impl Fn(Id) -> bool) -> Option<Id> {
        self.groups.get(&group)?.mask.filter(|&m| shown(m))
    }
}

/// Top layers first, as they appear in the layer list, with their depth.
pub(crate) fn layers(
    doc: &Document,
    items: impl Iterator<Item = Id>,
    item: impl Fn(Id) -> Option<Id>,
    folded: &HashSet<Id>,
) -> Vec<(Layer, usize)> {
    let mut content: HashMap<Option<Id>, Vec<Layer>> = HashMap::new();
    let mut seen = HashSet::new();
    for id in items {
        let mut layer = Layer::Item(id);
        let mut outer = item(id);
        loop {
            content.entry(outer).or_default().push(layer);
            let Some(g) = outer.filter(|&g| seen.insert(g)) else {
                break;
            };
            layer = Layer::Group(g);
            outer = doc.groups.get(&g).and_then(|g| g.parent);
        }
    }
    let mut result = Vec::new();
    let mut stack: Vec<_> = content.remove(&None).unwrap_or_default();
    stack.reverse();
    let mut stack: Vec<_> = stack.into_iter().map(|l| (l, 0)).collect();
    while let Some((layer, depth)) = stack.pop() {
        result.push((layer, depth));
        if let Layer::Group(g) = layer
            && !folded.contains(&g)
        {
            let inside = content.remove(&Some(g)).unwrap_or_default();
            stack.extend(inside.into_iter().rev().map(|l| (l, depth + 1)))
        }
    }
    result
}

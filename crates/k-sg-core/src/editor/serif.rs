//! Endings of strokes: choose sides, give them a style, and pull their points.
use super::*;
use crate::deform::serif::{self, Grip};

/// Sides of paths with more elements are not offered under the pointer.
const MANY: usize = 4000;

/// A side of an item, by the anchors at its ends.
pub(super) type Pick = (Id, usize, usize);
/// A side on the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct SerifEdge {
    pub id: Id,
    pub from: usize,
    pub to: usize,
    pub line: BezPath,
    /// Whether it has an ending already.
    pub shaped: bool,
}
/// A point to pull on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SerifHandle {
    pub id: Id,
    /// 0 for the first end of the side and 1 for the second.
    pub end: usize,
    pub part: SerifPart,
    pub at: Point,
    /// The corner of a tip or a root, and the root of a knee.
    pub origin: Point,
    slot: usize,
    grip: Grip,
}
pub(super) struct Pull {
    handle: SerifHandle,
    both: bool,
}
impl SerifHandle {
    /// Whether both shape the same end of the same side.
    pub fn beside(&self, other: &Self) -> bool {
        (self.id, self.slot, self.end) == (other.id, other.slot, other.end)
    }
}
impl Item {
    pub fn serifs(&self) -> &[Serif] {
        &self.serifs
    }
    pub(super) fn serif_corner(&self, path: &BezPath, p: Point) -> bool {
        let r = self.rect;
        let limit = r.width().max(r.height()) * 1e-7;
        serif::corners(path, &self.serifs).any(|c| c.distance(p) <= limit)
    }
}

impl Editor {
    /// The chosen sides. The numbers show the last one.
    pub fn serif_edges(&self) -> Vec<SerifEdge> {
        self.picks
            .iter()
            .filter_map(|&(id, from, to)| {
                if !self.index.slots.contains_key(&id) || !self.selected().contains(&id) {
                    return None;
                }
                let e = serif::edge(&self.eval(id).path, from, to)?;
                Some(self.edge_of(id, e))
            })
            .collect()
    }
    fn edge_of(&self, id: Id, e: serif::Edge) -> SerifEdge {
        SerifEdge {
            id,
            from: e.from,
            to: e.to,
            line: e.line,
            shaped: self.serif_slot((id, e.from, e.to)).is_some(),
        }
    }
    fn serif_slot(&self, (id, from, to): Pick) -> Option<usize> {
        self.item(id)
            .serifs
            .iter()
            .position(|s| (s.from, s.to) == (from, to))
    }
    /// The endings of the selection that are not chosen, with their tips.
    pub fn serif_tips(&self) -> Vec<(SerifEdge, Vec<Point>)> {
        let mut out = Vec::new();
        for &id in self.selected() {
            let list = &self.item(id).serifs;
            for (k, s) in list.iter().enumerate() {
                if self.picks.contains(&(id, s.from, s.to)) {
                    continue;
                }
                let path = &self.eval(id).path;
                if let Some(e) = serif::edge(path, s.from, s.to) {
                    let grips =
                        serif::grips(path, list, k, self.item(id).least_width()).into_iter();
                    let tips = grips.filter(|g| g.part == SerifPart::Tip);
                    out.push((self.edge_of(id, e), tips.map(|g| g.at).collect()))
                }
            }
        }
        out
    }
    /// The chosen ending that the numbers show.
    pub fn picked_serif(&self) -> Option<&Serif> {
        let e = self.serif_edges().into_iter().rev().find(|e| e.shaped)?;
        let k = self.serif_slot((e.id, e.from, e.to))?;
        Some(&self.item(e.id).serifs[k])
    }
    pub fn clear_serif_edges(&mut self) -> bool {
        !std::mem::take(&mut self.picks).is_empty()
    }
    pub fn serif_style(&self) -> SerifStyle {
        self.style
    }
    /// The side under the pointer. Selected artwork goes first.
    pub fn serif_edge_at(&self, p: Point, z: f64) -> Option<SerifEdge> {
        let limit = 8. / z;
        let usable = |id: Id| {
            !self.item(id).kind.frame()
                && !self.hidden(id)
                && self.eval(id).path.elements().len() <= MANY
        };
        let find = |id: Id| {
            let e = serif::edge_at(&self.eval(id).path, &self.item(id).serifs, p, limit)?;
            Some((e.distance, id, e))
        };
        // A tip may lie far from its side.
        let tips = self.serif_tips();
        let tip = tips
            .into_iter()
            .find(|(_, tips)| tips.iter().any(|t| t.distance(p) <= limit));
        if let Some((edge, _)) = tip {
            return Some(edge);
        }
        let chosen = self.selected().iter().copied().filter(|&id| usable(id));
        let near = |a: &(f64, Id, serif::Edge), b: &(f64, Id, serif::Edge)| a.0.total_cmp(&b.0);
        let (_, id, edge) = chosen.filter_map(find).min_by(near).or_else(|| {
            let area = Rect::from_center_size(p, (2. * limit, 2. * limit));
            let mut ids = self.visible(area).into_iter().rev();
            // Only what shows here, not what lies behind something else.
            let id = self
                .hit(p, z)
                .filter(|&id| usable(id))
                .or_else(|| ids.find(|&id| usable(id)))?;
            find(id)
        })?;
        Some(self.edge_of(id, edge))
    }
    /// The points of all chosen endings.
    pub fn serif_handles(&self) -> Vec<SerifHandle> {
        self.serif_edges()
            .iter()
            .filter_map(|e| Some((e.id, self.serif_slot((e.id, e.from, e.to))?)))
            .flat_map(|(id, slot)| {
                serif::grips(
                    &self.eval(id).path,
                    &self.item(id).serifs,
                    slot,
                    self.item(id).least_width(),
                )
                .into_iter()
                .map(move |grip| SerifHandle {
                    id,
                    end: grip.end,
                    part: grip.part,
                    at: grip.at,
                    origin: grip.origin,
                    slot,
                    grip,
                })
            })
            .collect()
    }
    pub fn serif_handle_at(&self, p: Point, z: f64) -> Option<SerifHandle> {
        self.serif_handles()
            .into_iter()
            .filter(|h| h.at.distance(p) * z <= 8.)
            .min_by(|a, b| a.at.distance(p).total_cmp(&b.at.distance(p)))
    }
    /// The point that is being pulled, where it is now.
    pub fn pulling_serif(&self) -> Option<SerifHandle> {
        let Gesture::Serif(pull) = &self.drag.as_ref()?.mode else {
            return None;
        };
        let h = pull.handle;
        self.serif_handles()
            .into_iter()
            .find(|k| k.beside(&h) && k.part == h.part)
    }
    /// Pull a point, or choose a side, which gets the current style if it is
    /// plain. The flag for both treats the other end alike. Ok(false) if there
    /// is nothing here.
    pub fn press_serif(
        &mut self,
        p: Point,
        z: f64,
        extend: bool,
        both: bool,
    ) -> Result<bool, &'static str> {
        self.cancel();
        if !extend && let Some(handle) = self.serif_handle_at(p, z) {
            self.begin(p, Gesture::Serif(Pull { handle, both }), self.state.clone());
            let magnets = snap::Magnets::collect(self, z, false);
            if let Some(d) = &mut self.drag {
                d.magnets = magnets
            }
            return Ok(true);
        }
        let Some(edge) = self.serif_edge_at(p, z) else {
            return Ok(false);
        };
        let pick = (edge.id, edge.from, edge.to);
        if !self.selected().contains(&edge.id) {
            self.select(Some(edge.id), extend)
        }
        self.clear_anchors();
        if !extend {
            self.picks.clear()
        }
        if let Some(k) = self.picks.iter().position(|&k| k == pick) {
            self.picks.remove(k);
            return Ok(true);
        }
        if !edge.shaped {
            let before = self.state.clone();
            self.shape_edge(pick, self.style)?;
            self.finish_serifs(before)
        }
        self.picks.push(pick);
        Ok(true)
    }
    fn shape_edge(&mut self, pick: Pick, style: SerifStyle) -> Result<(), &'static str> {
        const FAILED: &str = "この辺には Serif を付けられません";
        let (id, from, to) = pick;
        let slot = self.serif_slot(pick);
        if slot.is_none() && self.item(id).serifs.len() >= Serif::MANY {
            return Err("Serif は1つの図形に256個までです");
        }
        let path = self.eval(id).path.clone();
        let new = serif::styled(&path, &self.item(id).serifs, from, to, style).ok_or(FAILED)?;
        // Sides are known by their anchors, which only a path keeps.
        if !matches!(self.item(id).kind, Kind::Path(_))
            && !self.store_curve(id, &path, Default::default())
        {
            return Err(FAILED);
        }
        let list = &mut self.edit(id).serifs;
        match slot {
            Some(k) => list[k] = new,
            None => list.push(new),
        }
        Ok(())
    }
    fn finish_serifs(&mut self, before: State) {
        self.commit(before);
        self.rebuild()
    }
    /// Give the chosen sides another style. It is also used for the next ones.
    pub fn set_serif_style(&mut self, style: SerifStyle) -> Result<(), &'static str> {
        self.cancel();
        self.style = style;
        let before = self.state.clone();
        for e in self.serif_edges() {
            if let Err(why) = self.shape_edge((e.id, e.from, e.to), style) {
                self.state = before;
                self.rebuild();
                return Err(why);
            }
        }
        self.finish_serifs(before);
        Ok(())
    }
    /// Exchange both ends of the chosen endings.
    pub fn swap_serifs(&mut self) -> Result<(), &'static str> {
        self.change_picked(|list, k| list[k].swap())
    }
    /// Take the chosen endings away. The sides stay chosen.
    pub fn remove_serifs(&mut self) -> Result<(), &'static str> {
        self.change_picked(|list, k| {
            list.remove(k);
        })
    }
    fn change_picked(
        &mut self,
        change: impl Fn(&mut Vec<Serif>, usize),
    ) -> Result<(), &'static str> {
        self.cancel();
        let before = self.state.clone();
        let mut any = false;
        for e in self.serif_edges() {
            if let Some(k) = self.serif_slot((e.id, e.from, e.to)) {
                change(&mut self.edit(e.id).serifs, k);
                any = true
            }
        }
        if !any {
            return Err("先に、Serif の付いた辺をクリックしてください");
        }
        self.finish_serifs(before);
        Ok(())
    }
    /// Set a number of all chosen endings, computed from its value at the start.
    pub(super) fn change_serifs(
        &mut self,
        before: &State,
        end: usize,
        param: SerifParam,
        new: impl Fn(f64) -> f64,
    ) {
        let mut ids = Vec::new();
        for e in self.serif_edges() {
            let Some(k) = self.serif_slot((e.id, e.from, e.to)) else {
                continue;
            };
            let old = &before.doc.items[self.index.slots[&e.id]].serifs;
            let Some(mut s) = old.get(k).copied() else {
                continue;
            };
            let (value, next) = (s.get(end, param), new(s.get(end, param)));
            // A clamped value must not change until the field does.
            if next != value {
                s.set(end, param, next)
            }
            self.edit(e.id).serifs[k] = s;
            ids.push(e.id)
        }
        self.refresh_serifs(&ids)
    }
    fn refresh_serifs(&mut self, ids: &[Id]) {
        for &id in ids {
            self.index.update(&self.state.doc, id)
        }
        if ids.iter().any(|&id| self.derived(id)) {
            self.index.refresh_effects(&self.state.doc)
        }
    }
    pub(super) fn drag_serif(
        &mut self,
        d: &mut Drag,
        p: Point,
        shift: bool,
        grid: f64,
        bypass: bool,
    ) {
        let Gesture::Serif(pull) = &d.mode else {
            return;
        };
        let h = pull.handle;
        let mut delta = p - d.start;
        if h.part == SerifPart::Root {
            d.magnets.guides.clear()
        } else {
            let to = h.at + delta;
            let snapped = if self.snap && !bypass && grid > 0. {
                Point::new((to.x / grid).round() * grid, (to.y / grid).round() * grid)
            } else {
                to
            };
            delta = d
                .magnets
                .adjust(&[h.at], delta, snapped - h.at, shift, bypass)
        }
        let old = d.before.doc.items[self.index.slots[&h.id]].serifs[h.slot];
        self.edit(h.id).serifs[h.slot] = if delta == Vec2::ZERO {
            old
        } else {
            h.grip.moved(&old, delta, pull.both)
        };
        self.refresh_serifs(&[h.id])
    }
}

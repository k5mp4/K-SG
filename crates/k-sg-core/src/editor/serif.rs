//! Endings of strokes: choose sides, give them a style, and pull their points.
use super::modal::Modal;
use super::*;
use crate::deform::serif::{self, Grip};
use crate::slant::Slant;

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
/// A chosen point of an ending.
pub(super) type Chosen = (Pick, usize, SerifPart);
/// What S, G and R change.
pub(super) enum Work {
    Grips(Vec<SerifHandle>),
    /// The anchors of each side, with the outline at the start.
    Edges(Vec<(Id, BezPath, Vec<Vec<usize>>)>),
}
/// Choosing endings with a rectangle. Until it moves, the press is a click.
pub(super) struct Marquee {
    pub rect: Option<Rect>,
    pub clear: f64,
    /// What was chosen before.
    pub picks: Vec<Pick>,
    pub tips: Vec<Chosen>,
    selection: Vec<Id>,
    hit: Option<Id>,
    extend: bool,
}
pub(super) struct Side {
    pick: Pick,
    path: BezPath,
    points: Vec<usize>,
    clear: f64,
    moved: bool,
    click: Option<Serif>,
}

/// Intersect the translated side with each adjoining Serif line, keeping
/// the opposite corner fixed. For parallel lines slide along the ending.
pub(super) fn move_side(
    path: &BezPath,
    ends: &[Serif],
    points: &[usize],
    [from, to]: [usize; 2],
    delta: Vec2,
) -> BezPath {
    let at = |k: usize| path.elements()[k].end_point().unwrap();
    let axis = at(to) - at(from);
    path_tools::shift_points(path, |k| {
        if points.binary_search(&k).is_err() {
            return Vec2::ZERO;
        }
        for end in ends {
            let other = if k == end.from {
                end.to
            } else if k == end.to {
                end.from
            } else {
                continue;
            };
            if points.contains(&other) {
                continue;
            }
            let line = at(other) - at(k);
            let det = line.cross(axis);
            return if det.abs() > 1e-6 * axis.hypot() * line.hypot() {
                line * (delta.cross(axis) / det)
            } else if line.hypot2() > 0. {
                line * (delta.dot(line) / line.hypot2())
            } else {
                Vec2::ZERO
            };
        }
        delta
    })
}
pub(super) struct Pull {
    /// Unwrap pointer angles across the branch cut without feeding edited geometry back.
    turns: f64,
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
        self.tips.clear();
        !std::mem::take(&mut self.picks).is_empty()
    }
    /// The chosen points of the chosen endings.
    pub fn chosen_serif_handles(&self) -> Vec<SerifHandle> {
        if self.tips.is_empty() {
            return vec![];
        }
        let mut all = self.serif_handles();
        all.retain(|h| self.tips.contains(&self.name_of(h)));
        all
    }
    /// Choose no points, but keep the sides.
    pub fn clear_serif_handles(&mut self) -> bool {
        let any = !self.chosen_serif_handles().is_empty();
        self.tips.clear();
        any
    }
    fn name_of(&self, h: &SerifHandle) -> Chosen {
        let s = &self.item(h.id).serifs[h.slot];
        ((h.id, s.from, s.to), h.end, h.part)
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
        if let Some(handle) = self.serif_handle_at(p, z) {
            let name = self.name_of(&handle);
            if extend {
                if self.tips.contains(&name) {
                    self.tips.retain(|t| *t != name)
                } else {
                    self.tips.push(name)
                }
                return Ok(true);
            }
            self.tips = vec![name];
            self.begin(
                p,
                Gesture::Serif(Pull {
                    handle,
                    both,
                    turns: 0.,
                }),
                self.state.clone(),
            );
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
        if !extend {
            let before = self.state.clone();
            let path = self.eval(edge.id).path.clone();
            let click = if edge.shaped {
                None
            } else {
                let ends = self.item(edge.id).serifs();
                if ends.len() >= Serif::MANY {
                    return Err("Serif は1つの図形に256個までです");
                }
                Some(
                    serif::styled(&path, ends, edge.from, edge.to, self.style)
                        .ok_or("この辺には Serif を付けられません")?,
                )
            };
            let points = serif::anchors(&path, edge.from, edge.to);
            if !self.selected().contains(&edge.id) {
                self.state.selection = vec![edge.id];
            }
            self.begin(
                p,
                Gesture::SerifSide(Side {
                    pick,
                    path,
                    points,
                    clear: 3. / z,
                    moved: false,
                    click,
                }),
                before,
            );
            return Ok(true);
        }
        if !self.selected().contains(&edge.id) {
            self.select(Some(edge.id), extend)
        }
        self.clear_anchors();
        self.tips.clear();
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
    pub(super) fn drag_side(&mut self, side: &mut Side, before: &State, delta: Vec2) {
        if !side.moved && delta.hypot() < side.clear {
            return;
        }
        side.moved = true;
        let id = side.pick.0;
        let old = &before.doc.items[self.index.slots[&id]];
        *self.edit(id) = (**old).clone();
        let new = move_side(
            &side.path,
            old.serifs(),
            &side.points,
            [side.pick.1, side.pick.2],
            delta,
        );
        if new != side.path {
            self.replace_curve(id, &new);
        }
        self.refresh_serifs(&[id]);
    }
    pub(super) fn finish_side(&mut self, side: &Side) {
        let id = side.pick.0;
        self.clear_anchors();
        self.clear_serif_edges();
        if let Some(end) = &side.click {
            if side.moved {
                return;
            }
            if !matches!(self.item(id).kind, Kind::Path(_))
                && !self.store_curve(id, &side.path, Default::default())
            {
                return;
            }
            self.edit(id).serifs.push(*end);
            self.refresh_serifs(&[id]);
        }
        self.picks.push(side.pick);
    }
    /// A plain drag inside a shape moves it. Shift still starts a marquee.
    pub fn press_serif_marquee(&mut self, p: Point, z: f64, extend: bool, hit: Option<Id>) {
        self.cancel();
        if !extend
            && let Some(id) = hit
            && !self.item(id).kind.frame()
        {
            let before = self.state.clone();
            self.state.selection = vec![id];
            self.begin_face(p, z, before);
            if let Some(d) = &mut self.drag {
                d.serif_face = true;
            }
            return;
        }
        let marquee = Marquee {
            rect: None,
            clear: 3. / z,
            picks: self.picks.clone(),
            tips: self.tips.clone(),
            selection: self.state.selection.clone(),
            hit,
            extend,
        };
        self.begin(p, Gesture::SerifMarquee(marquee), self.state.clone())
    }
    pub(super) fn click_serifs(&mut self, m: Marquee) {
        if !m.extend {
            self.clear_serif_edges();
        }
        if m.hit.is_some() || !m.extend {
            self.select(m.hit, m.extend)
        }
    }
    /// Choose the endings in the rectangle: whole sides, or else single points.
    pub(super) fn touch_serifs(&mut self, m: &Marquee) {
        let Some(area) = m.rect else { return };
        let (mut sides, mut points): (Vec<Pick>, Vec<Chosen>) = Default::default();
        for id in self.visible(area) {
            let item = self.item(id);
            if item.serifs.is_empty() || self.hidden(id) {
                continue;
            }
            let path = &self.eval(id).path;
            let el = path.elements();
            let inside = |k: usize| {
                let at = el.get(k).and_then(|e| e.end_point());
                at.is_some_and(|p| area.contains(p))
            };
            for (k, s) in item.serifs.iter().enumerate() {
                let pick = (id, s.from, s.to);
                if inside(s.from) && inside(s.to) {
                    sides.push(pick)
                }
                // Other endings show only their tips.
                let shown = m.picks.contains(&pick) && m.selection.contains(&id);
                for g in serif::grips(path, &item.serifs, k, item.least_width()) {
                    if area.contains(g.at) && (shown || g.part == SerifPart::Tip) {
                        points.push((pick, g.end, g.part))
                    }
                }
            }
        }
        // More points join points that are chosen already.
        if !sides.is_empty() && !(m.extend && !m.tips.is_empty()) {
            points.clear()
        } else {
            sides = points.iter().map(|p| p.0).collect()
        }
        let found = !sides.is_empty();
        let base = if m.extend {
            (m.picks.clone(), m.tips.clone())
        } else {
            Default::default()
        };
        (self.picks, self.tips) = base;
        // Without anything new the shapes stay as they are.
        self.state.selection = if m.extend || !found {
            m.selection.clone()
        } else {
            vec![]
        };
        if found && m.selection.iter().any(|&id| self.item(id).kind.frame()) {
            self.state.selection.clear()
        }
        for pick in sides {
            if !self.picks.contains(&pick) {
                self.picks.push(pick)
            }
            if !self.state.selection.contains(&pick.0) {
                self.state.selection.push(pick.0)
            }
        }
        for p in points {
            if !self.tips.contains(&p) {
                self.tips.push(p)
            }
        }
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
    pub fn set_curl_mode(&mut self, mode: CurlMode) -> Result<(), &'static str> {
        self.change_picked(|list, k| {
            for e in &mut list[k].ends {
                if e.radius <= 0. || mode == e.mode {
                    continue;
                }
                if e.mode == CurlMode::Circle {
                    e.wrap += 1.
                } else if mode == CurlMode::Circle && e.wrap > 0.94 {
                    // Preserve the end direction when switching back to an arc.
                    let fraction = e.wrap.fract();
                    e.wrap = if fraction < 1e-9 {
                        0.94
                    } else {
                        fraction.min(0.94)
                    };
                }
                e.mode = mode;
            }
        })
    }
    /// Exchange both ends of the chosen endings.
    pub fn swap_serifs(&mut self) -> Result<(), &'static str> {
        self.change_picked(|list, k| list[k].swap())
    }
    /// Mirror the chosen ends across the direction of their strokes: the looks of
    /// both corners change places, and the side slants the other way. Ok(false) if
    /// they are symmetric.
    pub fn flip_serifs(&mut self) -> Result<bool, &'static str> {
        self.cancel();
        let edges = self.serif_edges();
        if edges.is_empty() {
            return Err("先に辺をクリックして選択してください");
        }
        let before = self.state.clone();
        for e in edges {
            if let Some(k) = self.serif_slot((e.id, e.from, e.to)) {
                self.edit(e.id).serifs[k].swap()
            }
            let path = self.eval(e.id).path.clone();
            let anchors = serif::anchors(&path, e.from, e.to);
            if let Some(s) = Slant::new(&path, &anchors)
                && s.mirrored().abs() > 1e-9
            {
                let new = s.apply(&path, s.mirrored());
                let mut locks = self.item(e.id).g2_locks.clone();
                super::modal::release_locks(&mut locks, &new, anchors.into_iter());
                self.store_curve(e.id, &new, locks);
            }
        }
        let changed = self.state.doc != before.doc;
        self.finish_serifs(before);
        Ok(changed)
    }
    /// The sides of other endings on an item, for turning one with these anchors.
    pub(super) fn other_ends(&self, id: Id, anchors: &[usize]) -> Vec<BezPath> {
        let path = &self.eval(id).path;
        self.item(id)
            .serifs
            .iter()
            .filter(|s| !(anchors.contains(&s.from) && anchors.contains(&s.to)))
            .filter_map(|s| Some(serif::edge(path, s.from, s.to)?.line))
            .collect()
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
    /// Start S, G or R in the Serif tool. It changes the chosen points, or else
    /// the one under the pointer. Without any, S stretches both tips of the
    /// chosen sides, and G and R change the sides themselves.
    pub fn begin_serif_transform(
        &mut self,
        kind: Transform,
        p: Point,
        z: f64,
    ) -> Result<(), &'static str> {
        self.cancel();
        let mut grips = self.chosen_serif_handles();
        if grips.is_empty()
            && let Some(h) = self.serif_handle_at(p, z)
        {
            self.tips = vec![self.name_of(&h)];
            grips.push(h)
        }
        let edges = self.serif_edges();
        if edges.is_empty() {
            return Err("先に辺をクリックして選択してください");
        }
        if grips.is_empty() && kind == Transform::Stretch {
            grips = self.serif_handles();
            grips.retain(|h| h.part == SerifPart::Tip);
            if grips.is_empty() {
                return Err("先に、Serif の付いた辺をクリックしてください");
            }
        }
        if grips.is_empty() {
            return self.begin_edges(kind, p, z, &edges);
        }
        if kind == Transform::Rotate {
            grips.retain(|h| h.part != SerifPart::Root);
            if grips.is_empty() {
                return Err("曲線が始まる位置は回せません   ·   S か G で動かせます");
            }
        }
        if kind != Transform::Grab {
            grips.retain(|h| h.at.distance(h.origin) * z > 1e-3);
            if grips.is_empty() {
                return Err("点が角と重なっています   ·   G かドラッグで動かせます");
            }
        }
        // The common tip of a sweep moves only once.
        let all = grips.clone();
        grips.retain(|h| {
            let pointed = self.item(h.id).serifs[h.slot].pointed();
            let same = |k: &SerifHandle| (k.id, k.slot, k.part, k.end) == (h.id, h.slot, h.part, 0);
            !(pointed && h.part == SerifPart::Tip && h.end == 1 && all.iter().any(same))
        });
        let origins: Vec<_> = grips.iter().map(|h| h.origin).collect();
        let mut modal = Modal::new(kind, p, z, BezPath::new(), &origins);
        modal.serif = Some(Work::Grips(grips));
        modal.follow(p, false, false);
        self.begin(p, Gesture::Modal(modal), self.state.clone());
        Ok(())
    }
    /// Slant the chosen sides and keep the directions of the sides next to them,
    /// even while points are chosen or lie under the pointer. During R, change
    /// over to it.
    pub fn begin_serif_tilt(&mut self, p: Point, z: f64) -> Result<(), &'static str> {
        match self.transforming().and_then(|t| t.sliding) {
            Some(true) => return Ok(()),
            Some(false) => {
                self.toggle_sliding();
                return Ok(());
            }
            None => self.cancel(),
        }
        let mut edges = self.serif_edges();
        if edges.is_empty() {
            return Err("先に辺をクリックして選択してください");
        }
        edges.retain(|e| {
            let path = &self.eval(e.id).path;
            Slant::new(path, &serif::anchors(path, e.from, e.to)).is_some()
        });
        if edges.is_empty() {
            return Err(
                "この辺は、両隣の辺の向きを保ったまま傾けられません   ·   R ならそのまま回せます",
            );
        }
        self.begin_edges(Transform::Rotate, p, z, &edges)
    }
    fn begin_edges(
        &mut self,
        kind: Transform,
        p: Point,
        z: f64,
        edges: &[SerifEdge],
    ) -> Result<(), &'static str> {
        let mut work: Vec<(Id, BezPath, Vec<Vec<usize>>)> = Vec::new();
        let mut origins = Vec::new();
        for e in edges {
            let path = &self.eval(e.id).path;
            let anchors = serif::anchors(path, e.from, e.to);
            origins.extend([e.from, e.to].map(|k| path.elements()[k].end_point().unwrap()));
            match work.iter_mut().find(|w| w.0 == e.id) {
                Some(w) => w.2.push(anchors),
                None => work.push((e.id, path.clone(), vec![anchors])),
            }
        }
        let mut modal = Modal::new(kind, p, z, BezPath::new(), &origins);
        if kind == Transform::Rotate {
            let slant = Slant::new(&work[0].1, &work[0].2[0]);
            modal.slide(slant, true);
            if self.smart {
                let turning: Vec<_> = work[0].2.concat();
                let [from, to] = [origins[0], origins[1]];
                modal.attract(to - from, self.other_ends(work[0].0, &turning))
            }
        }
        modal.serif = Some(Work::Edges(work));
        modal.follow(p, false, false);
        self.begin(p, Gesture::Modal(modal), self.state.clone());
        Ok(())
    }
    pub(super) fn transform_serifs(&mut self, work: &Work, t: Transforming, before: &State) {
        let mut ids: Vec<Id> = match work {
            Work::Grips(grips) => grips.iter().map(|h| h.id).collect(),
            Work::Edges(edges) => edges.iter().map(|e| e.0).collect(),
        };
        ids.sort_unstable();
        ids.dedup();
        for &id in &ids {
            let old = before.doc.items[self.index.slots[&id]].clone();
            *self.edit(id) = (*old).clone()
        }
        match work {
            Work::Grips(grips) => {
                for h in grips {
                    let arm = h.at - h.origin;
                    let delta = match t.kind {
                        Transform::Grab => t.delta,
                        Transform::Stretch => arm * (t.factor - 1.),
                        Transform::Rotate => {
                            (Affine::rotate(t.angle) * arm.to_point()).to_vec2() - arm
                        }
                    };
                    if delta != Vec2::ZERO {
                        let s = &mut self.edit(h.id).serifs[h.slot];
                        *s = h.grip.moved(s, delta, false)
                    }
                }
            }
            Work::Edges(edges) => {
                for (id, path, sides) in edges {
                    let mut new = path.clone();
                    for points in sides {
                        new = match t.kind {
                            Transform::Grab => path_tools::move_points(&new, points, t.delta),
                            _ => match Slant::new(&new, points) {
                                Some(s) if t.sliding != Some(false) => s.apply(&new, t.angle),
                                _ => {
                                    let at = |k: usize| new.elements()[k].end_point().unwrap();
                                    // The middle of all anchors but the repeated one.
                                    let mut all: Vec<Point> = Vec::new();
                                    for p in points.iter().map(|&k| at(k)) {
                                        if !all.contains(&p) {
                                            all.push(p)
                                        }
                                    }
                                    let sum: Vec2 = all.iter().map(|p| p.to_vec2()).sum();
                                    let middle = (sum / all.len() as f64).to_point();
                                    curve::turn_anchors(&new, points, middle, t.angle)
                                }
                            },
                        }
                    }
                    if new != *path {
                        let mut locks = self.item(*id).g2_locks.clone();
                        let changed = sides.iter().flatten().copied();
                        super::modal::release_locks(&mut locks, &new, changed);
                        self.store_curve(*id, &new, locks);
                    }
                }
            }
        }
        self.refresh_serifs(&ids)
    }
    pub(super) fn drag_serif(
        &mut self,
        d: &mut Drag,
        p: Point,
        shift: bool,
        grid: f64,
        bypass: bool,
    ) {
        let Gesture::Serif(pull) = &mut d.mode else {
            return;
        };
        let h = pull.handle;
        let mut delta = p - d.start;
        if matches!(
            h.part,
            SerifPart::Root | SerifPart::Radius | SerifPart::Wrap | SerifPart::Spacing
        ) {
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
        self.edit(h.id).serifs[h.slot] = if h.part == SerifPart::Wrap {
            let angle = h.grip.rotation(delta);
            pull.turns = angle + (pull.turns - angle).round();
            let mut s = old;
            s.set(h.end, SerifParam::Wrap, old.ends[h.end].wrap + pull.turns);
            if pull.both {
                s.ends[1 - h.end] = s.ends[h.end];
            }
            s
        } else if delta == Vec2::ZERO {
            old
        } else {
            h.grip.moved(&old, delta, pull.both)
        };
        self.refresh_serifs(&[h.id])
    }
}

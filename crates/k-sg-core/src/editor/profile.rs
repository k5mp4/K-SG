//! Interactive editing of shape width regions and their stops.
use super::*;
use crate::deform::profile::{self, WidthRegion, WidthStop, WorldSpine};

/// Which handle of a width stop is being interacted with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WidthPart {
    /// Left width handle (`+normal`).
    Left,
    /// Right width handle (`-normal`).
    Right,
    /// Center position marker along the spine.
    Center,
}

/// A draggable handle of a width stop in world coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidthHandle {
    pub id: Id,
    pub region: usize,
    pub stop: usize,
    pub part: WidthPart,
    pub at: Point,
    pub center: Point,
    pub normal: Vec2,
    pub half: f64,
}

/// Canvas overlay data for one width region.
#[derive(Clone, Debug)]
pub struct WidthOverlay {
    pub id: Id,
    pub region: usize,
    pub selected: bool,
    pub spine: BezPath,
    pub handles: Vec<WidthHandle>,
}

/// Live preview while the user drags across a shape to select a width region.
#[derive(Clone, Debug)]
pub struct WidthPreview {
    pub id: Id,
    pub spine: BezPath,
    pub from: Point,
    pub to: Point,
}

/// Drag state for selecting a new width region on a shape.
pub(super) struct Select {
    pub id: Id,
    pub start: Point,
    pub current: Point,
    pub tolerance: f64,
    pub preview: Option<WidthRegion>,
}

/// Drag state for moving a width handle or sliding a stop along its spine.
pub(super) struct Pull {
    pub id: Id,
    pub region: usize,
    pub stop: usize,
    pub part: WidthPart,
    pub asymmetric: bool,
    pub spine: WorldSpine,
    pub origin: WidthStop,
    pub start_scale: f64,
}

impl Item {
    pub fn widths(&self) -> &[WidthRegion] {
        &self.widths
    }
}

impl Editor {
    /// Selected width region `(item_id, region_index)`, validated against the document.
    pub fn selected_width_region(&self) -> Option<(Id, usize)> {
        let (id, k) = self.width_region?;
        if !self.index.slots.contains_key(&id) || self.hidden(id) {
            return None;
        }
        (k < self.item(id).widths.len()).then_some((id, k))
    }

    /// Selected width stop index within `selected_width_region`.
    pub fn selected_width_stop(&self) -> Option<usize> {
        let (id, k) = self.selected_width_region()?;
        let s = self.width_stop?;
        (s < self.item(id).widths[k].stops.len()).then_some(s)
    }

    pub fn clear_width_selection(&mut self) {
        self.width_region = None;
        self.width_stop = None;
    }

    /// Select a width region (and optionally a stop) on an item.
    pub fn select_width_region(&mut self, id: Id, region: usize, stop: Option<usize>) {
        if self.index.slots.contains_key(&id) && region < self.item(id).widths.len() {
            self.width_region = Some((id, region));
            let count = self.item(id).widths[region].stops.len();
            self.width_stop = stop
                .filter(|&s| s < count)
                .or_else(|| (count > 0).then_some(count / 2));
        } else {
            self.clear_width_selection();
        }
    }

    /// Total number of width regions on the currently selected items.
    pub fn width_count(&self) -> usize {
        self.selected()
            .iter()
            .filter(|&&id| !self.hidden(id))
            .map(|&id| self.item(id).widths.len())
            .sum()
    }

    /// All width regions across selected items (or the active width region's item),
    /// ready for canvas rendering and hit testing.
    pub fn width_overlays(&self) -> Vec<WidthOverlay> {
        let active = self.selected_width_region();
        let mut ids: Vec<Id> = self
            .selected()
            .iter()
            .copied()
            .filter(|&id| !self.hidden(id) && !self.item(id).kind.frame())
            .collect();
        if let Some((id, _)) = active
            && !ids.contains(&id)
        {
            ids.push(id);
        }
        let mut out = Vec::new();
        for id in ids {
            let item = self.item(id);
            if item.widths.is_empty() {
                continue;
            }
            let source = self.width_source_path(id);
            let world = crate::deform::unit(self.eval(id).rect);
            for (k, region) in item.widths.iter().enumerate() {
                let Some(spine) = WorldSpine::on_path(region, &source, world) else {
                    continue;
                };
                let mut handles = Vec::with_capacity(region.stops.len() * 3);
                for (si, stop) in region.stops.iter().enumerate() {
                    let (center, _, normal, half) = spine.eval(stop.t);
                    let (mut left, mut right) = (stop.left, stop.right);
                    let min_total = WidthStop::MIN_SCALE * 2.;
                    if left + right < min_total {
                        let bump = 0.5 * (min_total - (left + right));
                        left += bump;
                        right += bump;
                    }
                    handles.push(WidthHandle {
                        id,
                        region: k,
                        stop: si,
                        part: WidthPart::Left,
                        at: center + normal * (half * left),
                        center,
                        normal,
                        half,
                    });
                    handles.push(WidthHandle {
                        id,
                        region: k,
                        stop: si,
                        part: WidthPart::Right,
                        at: center - normal * (half * right),
                        center,
                        normal,
                        half,
                    });
                    handles.push(WidthHandle {
                        id,
                        region: k,
                        stop: si,
                        part: WidthPart::Center,
                        at: center,
                        center,
                        normal,
                        half,
                    });
                }
                out.push(WidthOverlay {
                    id,
                    region: k,
                    selected: active == Some((id, k)),
                    spine: spine.to_path(),
                    handles,
                });
            }
        }
        out
    }

    /// Preview shown while dragging across a shape to select a new width region.
    pub fn width_preview(&self) -> Option<WidthPreview> {
        let drag = self.drag.as_ref()?;
        let Gesture::WidthSelect(sel) = &drag.mode else {
            return None;
        };
        let region = sel.preview.as_ref()?;
        let source = self.width_source_path(sel.id);
        let world = crate::deform::unit(self.eval(sel.id).rect);
        let spine = WorldSpine::on_path(region, &source, world)?;
        Some(WidthPreview {
            id: sel.id,
            spine: spine.to_path(),
            from: sel.start,
            to: sel.current,
        })
    }

    /// Currently dragged width handle, if any.
    pub fn active_width_handle(&self) -> Option<(Id, usize, usize, WidthPart, bool)> {
        let drag = self.drag.as_ref()?;
        let Gesture::WidthDrag(pull) = &drag.mode else {
            return None;
        };
        Some((pull.id, pull.region, pull.stop, pull.part, pull.asymmetric))
    }

    /// Hit-test width handles within `radius` (world units). Prefers Left/Right over Center.
    pub fn width_handle_at(&self, p: Point, radius: f64) -> Option<WidthHandle> {
        let mut best: Option<(f64, WidthHandle)> = None;
        for ov in self.width_overlays() {
            for h in ov.handles {
                let d = h.at.distance(p);
                if d <= radius {
                    // Slight preference for selected region and outer width handles.
                    let score = d
                        - if ov.selected { 1e-3 } else { 0. }
                        - if h.part != WidthPart::Center {
                            5e-4
                        } else {
                            0.
                        };
                    if best.is_none_or(|b| score < b.0) {
                        best = Some((score, h));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Hit-test any existing width spine within `radius` to insert a new stop or select the region.
    pub fn width_spine_at(&self, p: Point, radius: f64) -> Option<(Id, usize, f64, Point)> {
        let mut best: Option<(f64, Id, usize, f64, Point)> = None;
        for ov in self.width_overlays() {
            let item = self.item(ov.id);
            let region = &item.widths[ov.region];
            let source = self.width_source_path(ov.id);
            let world = crate::deform::unit(self.eval(ov.id).rect);
            let Some(spine) = WorldSpine::on_path(region, &source, world) else {
                continue;
            };
            let (u, center, _, _, signed, past) = spine.project(p);
            if past > radius {
                continue;
            }
            let d = signed.abs().hypot(past);
            if d <= radius && best.is_none_or(|b| d < b.0) {
                best = Some((d, ov.id, ov.region, u, center));
            }
        }
        best.map(|(_, id, r, u, c)| (id, r, u, c))
    }

    /// Press in Width tool:
    /// 1. On an existing width handle -> drag it (Alt = asymmetric).
    /// 2. On an existing spine -> insert a new stop at `u` and drag its width immediately.
    /// 3. On a closed shape -> start selecting a new width region by dragging (or clicking).
    pub fn press_width(&mut self, p: Point, radius: f64, alt: bool) -> bool {
        self.cancel();
        // 1. Existing handle?
        if let Some(h) = self.width_handle_at(p, radius) {
            return self.start_width_handle(h, alt);
        }
        // 2. Existing spine -> insert a new stop and immediately drag it.
        if let Some((id, region_idx, u, _)) = self.width_spine_at(p, radius) {
            let before = self.state.clone();
            let world = crate::deform::unit(self.eval(id).rect);
            let region = &self.item(id).widths[region_idx];
            if region.stops.len() < WidthRegion::MAX_STOPS {
                let (left, right) = region.profile(u);
                let new_stop = WidthStop {
                    t: u.clamp(0.01, 0.99),
                    left,
                    right,
                };
                let source = self.width_source_path(id);
                let Some(spine) = WorldSpine::on_path(region, &source, world) else {
                    return false;
                };
                let item = self.edit(id);
                let reg = &mut item.widths[region_idx];
                reg.stops.push(new_stop);
                reg.sort_stops();
                let stop_idx = reg
                    .stops
                    .iter()
                    .position(|s| (s.t - new_stop.t).abs() < 1e-9)
                    .unwrap_or(0);
                self.width_region = Some((id, region_idx));
                self.width_stop = Some(stop_idx);
                self.refresh_widths(&[id]);
                let pull = Pull {
                    id,
                    region: region_idx,
                    stop: stop_idx,
                    part: WidthPart::Center,
                    asymmetric: alt,
                    spine,
                    origin: new_stop,
                    start_scale: new_stop.left,
                };
                self.begin(p, Gesture::WidthDrag(pull), before);
                return true;
            }
            self.select_width_region(id, region_idx, None);
            return true;
        }
        // 3. Find a closed shape under `p` (prefer already-selected items, then top-most hit).
        let target = self
            .selected()
            .iter()
            .rev()
            .copied()
            .find(|&id| {
                !self.hidden(id)
                    && !self.item(id).kind.frame()
                    && self.eval(id).hit(self.item(id), p, radius)
            })
            .or_else(|| {
                self.hit(p, radius)
                    .filter(|&id| !self.item(id).kind.frame())
            });
        let Some(id) = target else {
            self.clear_width_selection();
            return false;
        };
        if !self.selected().contains(&id) {
            self.state.selection = vec![id];
        }
        let source = self.width_source_path(id);
        let rect = self.eval(id).rect;
        let preview = profile::extract_region(&source, rect, p, p, radius * 1.5);
        let before = self.state.clone();
        let sel = Select {
            id,
            start: p,
            current: p,
            tolerance: radius * 1.5,
            preview,
        };
        self.begin(p, Gesture::WidthSelect(sel), before);
        true
    }

    fn start_width_handle(&mut self, h: WidthHandle, alt: bool) -> bool {
        let before = self.state.clone();
        let source = self.width_source_path(h.id);
        let world = crate::deform::unit(self.eval(h.id).rect);
        let region = &self.item(h.id).widths[h.region];
        let Some(spine) = WorldSpine::on_path(region, &source, world) else {
            return false;
        };
        let origin = region.stops[h.stop];
        let start_scale = match h.part {
            WidthPart::Left => origin.left,
            WidthPart::Right => origin.right,
            WidthPart::Center => origin.t,
        };
        self.width_region = Some((h.id, h.region));
        self.width_stop = Some(h.stop);
        let pull = Pull {
            id: h.id,
            region: h.region,
            stop: h.stop,
            part: h.part,
            asymmetric: alt,
            spine,
            origin,
            start_scale,
        };
        self.begin(h.at, Gesture::WidthDrag(pull), before);
        true
    }

    /// The outline before width regions are applied, used for centerline extraction.
    fn width_source_path(&self, id: Id) -> BezPath {
        let item = self.item(id);
        let e = self.eval(id);
        if item.serifs.is_empty() {
            e.path.clone()
        } else {
            crate::deform::serif::decorate(&e.path, &item.serifs, item.least_width())
                .unwrap_or_else(|| e.path.clone())
        }
    }

    pub(super) fn drag_width_select(&mut self, sel: &mut Select, p: Point) {
        sel.current = p;
        let source = self.width_source_path(sel.id);
        let rect = self.eval(sel.id).rect;
        sel.preview = profile::extract_region(&source, rect, sel.start, p, sel.tolerance);
    }

    pub(super) fn finish_width_select(&mut self, sel: Select, before: State) {
        let drag_dist = sel.start.distance(sel.current);
        let existing = self.item(sel.id).widths.len();
        // If this shape already has width regions and the user only clicked (did not drag
        // to define a new sub-region), select the nearest existing region instead of duplicating it.
        if existing > 0 && drag_dist < sel.tolerance * 0.5 {
            let source = self.width_source_path(sel.id);
            let world = crate::deform::unit(self.eval(sel.id).rect);
            let mut best: Option<(f64, usize)> = None;
            for (k, reg) in self.item(sel.id).widths.iter().enumerate() {
                if let Some(sp) = WorldSpine::on_path(reg, &source, world) {
                    let (_, c, _, _, _, _) = sp.project(sel.start);
                    let d = c.distance(sel.start);
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, k));
                    }
                }
            }
            if let Some((_, k)) = best {
                self.select_width_region(sel.id, k, None);
            }
            return;
        }
        let Some(region) = sel.preview else {
            return;
        };
        if existing >= WidthRegion::MANY {
            return;
        }
        let item = self.edit(sel.id);
        item.widths.push(region);
        let idx = item.widths.len() - 1;
        self.width_region = Some((sel.id, idx));
        self.width_stop = Some(1.min(self.item(sel.id).widths[idx].stops.len().saturating_sub(1)));
        self.commit(before);
        self.refresh_widths(&[sel.id]);
    }

    pub(super) fn drag_width_handle(&mut self, pull: &Pull, p: Point) {
        let mut stop = pull.origin;
        match pull.part {
            WidthPart::Left | WidthPart::Right => {
                let (center, _, normal, half) = pull.spine.eval(stop.t);
                let signed = (p - center).dot(normal);
                let raw = if pull.part == WidthPart::Left {
                    signed / half
                } else {
                    -signed / half
                };
                let clamped = raw.clamp(-WidthStop::MAX_SCALE, WidthStop::MAX_SCALE);
                if pull.asymmetric {
                    if pull.part == WidthPart::Left {
                        stop.left = clamped;
                    } else {
                        stop.right = clamped;
                    }
                } else {
                    let delta = clamped - pull.start_scale;
                    stop.left = (pull.origin.left + delta)
                        .clamp(-WidthStop::MAX_SCALE, WidthStop::MAX_SCALE);
                    stop.right = (pull.origin.right + delta)
                        .clamp(-WidthStop::MAX_SCALE, WidthStop::MAX_SCALE);
                }
                let min_total = WidthStop::MIN_SCALE * 2.;
                if stop.left + stop.right < min_total {
                    if pull.asymmetric {
                        if pull.part == WidthPart::Left {
                            stop.left = min_total - stop.right;
                        } else {
                            stop.right = min_total - stop.left;
                        }
                    } else {
                        let bump = 0.5 * (min_total - (stop.left + stop.right));
                        stop.left += bump;
                        stop.right += bump;
                    }
                }
            }
            WidthPart::Center => {
                let (u, _, _, _, _, _) = pull.spine.project(p);
                let stops = &self.item(pull.id).widths[pull.region].stops;
                let lo = if pull.stop == 0 {
                    0.
                } else {
                    stops[pull.stop - 1].t + 0.015
                };
                let hi = if pull.stop + 1 >= stops.len() {
                    1.
                } else {
                    stops[pull.stop + 1].t - 0.015
                };
                stop.t = u.clamp(lo, hi.max(lo));
            }
        }
        self.edit(pull.id).widths[pull.region].stops[pull.stop] = stop;
        self.refresh_widths(&[pull.id]);
    }

    /// Read a field value for the currently selected width stop.
    pub fn width_field_value(&self, f: Field) -> Option<f64> {
        let (id, r) = self.selected_width_region()?;
        let s = self.selected_width_stop()?;
        let stop = self.item(id).widths[r].stops[s];
        match f {
            Field::WidthLeft => Some(stop.left),
            Field::WidthRight => Some(stop.right),
            Field::WidthPos => Some(stop.t),
            _ => None,
        }
    }

    pub(super) fn change_width(&mut self, before: &State, f: Field, map: impl Fn(f64) -> f64) {
        let Some((id, r)) = self.selected_width_region() else {
            return;
        };
        let Some(s) = self.selected_width_stop() else {
            return;
        };
        let Some(&slot) = self.index.slots.get(&id) else {
            return;
        };
        let Some(old_reg) = before.doc.items[slot].widths.get(r) else {
            return;
        };
        let Some(&old_stop) = old_reg.stops.get(s) else {
            return;
        };
        let mut stop = old_stop;
        match f {
            Field::WidthLeft => {
                stop.left = map(old_stop.left).clamp(-WidthStop::MAX_SCALE, WidthStop::MAX_SCALE);
                let min_total = WidthStop::MIN_SCALE * 2.;
                if stop.left + stop.right < min_total {
                    stop.left = min_total - stop.right;
                }
            }
            Field::WidthRight => {
                stop.right = map(old_stop.right).clamp(-WidthStop::MAX_SCALE, WidthStop::MAX_SCALE);
                let min_total = WidthStop::MIN_SCALE * 2.;
                if stop.left + stop.right < min_total {
                    stop.right = min_total - stop.left;
                }
            }
            Field::WidthPos => {
                let lo = if s == 0 {
                    0.
                } else {
                    old_reg.stops[s - 1].t + 0.015
                };
                let hi = if s + 1 >= old_reg.stops.len() {
                    1.
                } else {
                    old_reg.stops[s + 1].t - 0.015
                };
                stop.t = map(old_stop.t).clamp(lo, hi.max(lo));
            }
            _ => return,
        }
        self.edit(id).widths[r].stops[s] = stop;
        self.refresh_widths(&[id]);
    }

    /// Insert a stop in the widest span of the selected width region.
    pub fn add_width_stop(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let (id, r) = self
            .selected_width_region()
            .ok_or("幅を調整する領域を選んでください")?;
        let region = &self.item(id).widths[r];
        if region.stops.len() >= WidthRegion::MAX_STOPS {
            return Err("幅ポイントはこれ以上追加できません");
        }
        let mut best_u = 0.5;
        let mut best_gap = -1.;
        for w in region.stops.windows(2) {
            let gap = w[1].t - w[0].t;
            if gap > best_gap {
                best_gap = gap;
                best_u = 0.5 * (w[0].t + w[1].t);
            }
        }
        let (left, right) = region.profile(best_u);
        let before = self.state.clone();
        let reg = &mut self.edit(id).widths[r];
        reg.stops.push(WidthStop {
            t: best_u,
            left,
            right,
        });
        reg.sort_stops();
        let idx = reg
            .stops
            .iter()
            .position(|s| (s.t - best_u).abs() < 1e-9)
            .unwrap_or(0);
        self.width_stop = Some(idx);
        self.commit(before);
        self.refresh_widths(&[id]);
        Ok(())
    }

    /// Remove the selected stop (or the whole region if only 2 stops remain).
    pub fn remove_width_stop(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let (id, r) = self
            .selected_width_region()
            .ok_or("削除する幅領域を選んでください")?;
        let count = self.item(id).widths[r].stops.len();
        let Some(s) = self.selected_width_stop() else {
            return self.remove_width_region();
        };
        if count <= 2 {
            return self.remove_width_region();
        }
        let before = self.state.clone();
        self.edit(id).widths[r].stops.remove(s);
        let next_count = self.item(id).widths[r].stops.len();
        self.width_stop = Some(s.min(next_count - 1));
        self.commit(before);
        self.refresh_widths(&[id]);
        Ok(())
    }

    /// Remove the selected width region from its item.
    pub fn remove_width_region(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let (id, r) = self
            .selected_width_region()
            .ok_or("削除する幅領域を選んでください")?;
        let before = self.state.clone();
        self.edit(id).widths.remove(r);
        let remain = self.item(id).widths.len();
        if remain == 0 {
            self.clear_width_selection();
        } else {
            let nr = r.min(remain - 1);
            self.select_width_region(id, nr, None);
        }
        self.commit(before);
        self.refresh_widths(&[id]);
        Ok(())
    }

    /// Reset all stops in the selected width region back to 100%.
    pub fn reset_width_region(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let (id, r) = self
            .selected_width_region()
            .ok_or("リセットする幅領域を選んでください")?;
        if self.item(id).widths[r].neutral() {
            return Ok(());
        }
        let before = self.state.clone();
        for s in &mut self.edit(id).widths[r].stops {
            s.left = 1.;
            s.right = 1.;
        }
        self.commit(before);
        self.refresh_widths(&[id]);
        Ok(())
    }

    fn refresh_widths(&mut self, ids: &[Id]) {
        for &id in ids {
            self.index.update(&self.state.doc, id);
        }
        if ids.iter().any(|&id| self.derived(id)) {
            self.index.refresh_effects(&self.state.doc);
        }
    }
}

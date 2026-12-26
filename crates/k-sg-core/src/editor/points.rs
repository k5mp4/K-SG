//! Adjust how many anchors the selected paths use.
use super::*;
use crate::simplify::{Ladder, anchor_count};

/// The outline before its anchors were reduced, and every later version of it
/// in this session. This lets the count grow again without Undo.
pub(super) struct Origin {
    basis: BezPath,
    /// Bounds are in the coordinates of the basis, wherever the shape is now.
    versions: Vec<(Kind, Rect)>,
}
fn between(a: Rect, b: Rect) -> kurbo::Affine {
    // Straight paths may have no width to compare.
    let ratio = |a: f64, b: f64| if a > 1e-9 { b / a } else { 1. };
    let scale = (ratio(a.width(), b.width()), ratio(a.height(), b.height()));
    kurbo::Affine::translate(b.origin().to_vec2())
        * kurbo::Affine::scale_non_uniform(scale.0, scale.1)
        * kurbo::Affine::translate(-a.origin().to_vec2())
}

impl Editor {
    fn reducible(&self) -> impl Iterator<Item = Id> {
        self.selected()
            .iter()
            .copied()
            .filter(|&id| matches!(self.item(id).kind, Kind::Path(_)) && !self.hidden(id))
    }
    /// Anchors of all selected paths. None without a path.
    pub fn point_count(&self) -> Option<usize> {
        self.reducible()
            .map(|id| anchor_count(&self.eval(id).path))
            .reduce(|a, b| a + b)
    }
    /// Whether a drag is changing the count right now.
    pub fn adjusting_points(&self) -> bool {
        self.detail.is_some()
    }
    fn ladder(&self) -> Option<Ladder> {
        let items: Vec<_> = self
            .reducible()
            .map(|id| {
                let (item, now) = (self.item(id), self.eval(id));
                let locked = item
                    .g2_locks
                    .iter()
                    .filter_map(|&k| now.path.elements()[k].end_point())
                    .collect();
                let origin = self.origins.get(&id).and_then(|o| {
                    let (_, rect) = o.versions.iter().find(|v| v.0 == item.kind)?;
                    Some(between(*rect, now.rect) * o.basis.clone())
                });
                (id, origin.unwrap_or_else(|| now.path.clone()), locked)
            })
            .collect();
        if items.is_empty() {
            return None;
        }
        Ladder::new(items)
    }
    pub(super) fn begin_points(&mut self) {
        self.detail = self.ladder()
    }
    pub(super) fn drag_points(&mut self, before: &State, current: f64, delta: f64) {
        let Some(ladder) = self.detail.take() else {
            return;
        };
        let target = (current + delta).round().max(0.) as usize;
        let paths = if target == current as usize {
            None
        } else {
            let sources = || ladder.items.iter().map(|i| i.1.clone()).collect();
            Some(ladder.at(target).unwrap_or_else(sources))
        };
        for (k, (id, _)) in ladder.items.iter().enumerate() {
            let original = &before.doc.items[self.index.slots[id]];
            *self.edit(*id) = (**original).clone();
            self.index.update(&self.state.doc, *id);
            if let Some(paths) = &paths
                && paths[k] != self.eval(*id).path
            {
                self.replace_curve(*id, &paths[k]);
            }
        }
        if ladder.items.iter().any(|(id, _)| self.in_combination(*id)) {
            self.index.refresh_effects(&self.state.doc)
        }
        self.detail = Some(ladder);
    }
    pub(super) fn finish_points(&mut self, before: &State) {
        let Some(ladder) = self.detail.take() else {
            return;
        };
        for (id, basis) in ladder.items {
            let old = &before.doc.items[self.index.slots[&id]];
            if old.kind == self.item(id).kind {
                continue;
            }
            let old = (
                old.kind.clone(),
                old.rect + (self.eval(id).rect.origin() - self.item(id).rect.origin()),
            );
            let new = (self.item(id).kind.clone(), self.eval(id).rect);
            let bounds = kurbo::Shape::bounding_box(&basis);
            let origin = self.origins.entry(id).or_insert_with(|| Origin {
                basis: basis.clone(),
                versions: vec![],
            });
            if !origin.versions.iter().any(|v| v.0 == old.0) {
                *origin = Origin {
                    basis,
                    versions: vec![old],
                }
            }
            if !origin.versions.iter().any(|v| v.0 == new.0) {
                let home = between(bounds, kurbo::Shape::bounding_box(&origin.basis));
                origin
                    .versions
                    .push((new.0, home.transform_rect_bbox(new.1)))
            }
        }
    }
    pub(super) fn set_points(&mut self, count: f64) {
        let Some(now) = self.point_count() else {
            return;
        };
        self.begin_scrub(Field::Points, now as f64);
        self.drag_to(Point::new(count - now as f64, 0.), false, 0.);
        self.finish();
    }
    /// Remove every anchor the outline does not need. Returns the old and new counts.
    pub fn simplify(&mut self) -> Result<(usize, usize), &'static str> {
        self.cancel();
        let before = self.point_count().ok_or("Select a path first")?;
        let ladder = self.ladder().ok_or("Too many points to simplify at once")?;
        // 0.05% of the longer side stays below a pixel at usual sizes.
        let target = ladder.count_within(5e-4);
        if target < before {
            self.set_points(target as f64)
        }
        let after = self.point_count().unwrap_or(before);
        if after < before {
            Ok((before, after))
        } else {
            Err("No points to spare   ·   Lower the count to simplify further")
        }
    }
}

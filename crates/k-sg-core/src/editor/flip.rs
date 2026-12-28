//! Mirror artwork in place.
use super::*;

impl Item {
    /// Mirror the shape inside its box, and keep its numeric settings.
    pub(crate) fn flip(&mut self, vertical: bool) {
        match &mut self.kind {
            Kind::Rectangle { .. } => {
                // Clockwise from the top left.
                let place = |k: u32| if vertical { 3 - k } else { k ^ 1 };
                let corners = std::mem::take(&mut self.corner_overrides);
                self.corner_overrides = corners.into_iter().map(|(k, v)| (place(k), v)).collect();
            }
            Kind::Radial(s) => {
                s.rotation = if vertical {
                    (180. - s.rotation) % 360.
                } else {
                    -s.rotation
                };
                s.twist = -s.twist;
                let count = 2 * s.count;
                let corners = std::mem::take(&mut self.corner_overrides);
                self.corner_overrides = corners
                    .into_iter()
                    .map(|(k, v)| ((count - k) % count, v))
                    .collect();
            }
            Kind::Path(path) => {
                let mirror = if vertical {
                    Affine::new([1., 0., 0., -1., 0., 1.])
                } else {
                    Affine::new([-1., 0., 0., 1., 1., 0.])
                };
                *path = mirror * &*path
            }
            Kind::Frame { .. } | Kind::Ellipse | Kind::Superellipse(_) => (),
        }
    }
}
impl Editor {
    /// Whether a pointer asks for upside down: above or below the selection,
    /// divided by the diagonals of its box, but not beside it.
    pub fn flips_vertically(&self, pointer: Point) -> bool {
        self.bounds(true).is_some_and(|r| {
            let d = pointer - r.center();
            d.y.abs() * r.width() > d.x.abs() * r.height()
        })
    }
    /// Mirror the selection around the center of its box, left to right or
    /// upside down. A frame stays, and its content is mirrored inside it.
    pub fn flip(&mut self, vertical: bool) -> Result<(), &'static str> {
        self.cancel();
        let Some(center) = self.bounds(true).map(|r| r.center()) else {
            return Err("先に図形を選択してください");
        };
        let mut ids = Vec::new();
        for &id in self.selected() {
            if self.item(id).kind.frame() {
                ids.extend(self.index.children(id))
            } else {
                ids.push(id)
            }
        }
        if ids.is_empty() {
            return Err("フレームの中に反転する図形がありません");
        }
        // Only paths keep the order of their anchors.
        if !self
            .curve_id()
            .is_some_and(|id| matches!(self.item(id).kind, Kind::Path(_)))
        {
            self.clear_anchors()
        }
        self.other_end = None;
        self.radial_corner = None;
        let before = self.state.clone();
        for &id in &ids {
            let c = center - self.index.offset(self.doc(), self.item(id).parent);
            let item = self.edit(id);
            item.flip(vertical);
            let r = item.rect;
            let mirror = if vertical {
                Affine::new([1., 0., 0., -1., 0., 2. * c.y])
            } else {
                Affine::new([-1., 0., 0., 1., 2. * c.x, 0.])
            };
            item.rect = if vertical {
                Rect::new(r.x0, 2. * c.y - r.y1, r.x1, 2. * c.y - r.y0)
            } else {
                Rect::new(2. * c.x - r.x1, r.y0, 2. * c.x - r.x0, r.y1)
            };
            item.carry(r, mirror);
        }
        let mirror = if vertical {
            Affine::new([1., 0., 0., -1., 0., 2. * center.y])
        } else {
            Affine::new([-1., 0., 0., 1., 2. * center.x, 0.])
        };
        self.move_copies(&before.doc, &ids, mirror);
        self.commit(before);
        self.rebuild();
        Ok(())
    }
}

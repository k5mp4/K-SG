use super::*;
#[derive(Clone, Copy, Debug)]
pub struct Guide {
    pub axis: usize,
    pub at: f64,
    pub target: Point,
}

/// Built once at pointer-down, independent of the mutable drag preview.
#[derive(Default)]
pub(crate) struct Magnets {
    axes: [Vec<Point>; 2],
    pub guides: Vec<Guide>,
    pub zoom: f64,
}
fn coord(p: Point, k: usize) -> f64 {
    if k == 0 { p.x } else { p.y }
}
impl Magnets {
    pub fn collect(ed: &Editor, zoom: f64, anchor: bool) -> Self {
        let mut pts = vec![];
        if ed.smart {
            let ids = if let Some(r) = ed.guide_view {
                ed.visible(r)
            } else {
                ed.doc()
                    .items()
                    .filter(|i| !ed.hidden(i.id))
                    .map(|i| i.id)
                    .collect()
            };
            for id in ids {
                let i = ed.item(id);
                let e = ed.eval(id);
                let own = ed.selected().contains(&id);
                if i.parent.is_some_and(|p| ed.selected().contains(&p)) || (own && !anchor) {
                    continue;
                }
                // Nothing aligns with what a mask hides.
                let mask = ed.masked_by(id).map(|m| ed.eval(m).outline());
                let shown = |p: &Point| mask.is_none_or(|m| kurbo::Shape::contains(m, *p));
                if !own {
                    let r = e.rect;
                    let marks = [r.origin(), r.center(), Point::new(r.x1, r.y1)];
                    pts.extend(marks.into_iter().filter(shown));
                }
                if anchor && !i.kind.frame() {
                    for h in curve_handles(if own { &e.path } else { e.outline() }) {
                        if let CurveTarget::Anchor(k) = h.target
                            && !(own && (ed.proportional || ed.anchors().contains(&k)))
                            && ed.clip(id).is_none_or(|r| r.contains(h.at))
                            && shown(&h.at)
                        {
                            pts.push(h.at)
                        }
                    }
                }
            }
        }
        let mut axes = [pts.clone(), pts];
        for (k, v) in axes.iter_mut().enumerate() {
            v.sort_unstable_by(|a, b| coord(*a, k).total_cmp(&coord(*b, k)));
        }
        Self {
            axes,
            zoom,
            guides: vec![],
        }
    }

    pub fn adjust(
        &mut self,
        points: &[Point],
        raw: Vec2,
        mut delta: Vec2,
        lock: bool,
        bypass: bool,
    ) -> Vec2 {
        self.guides.clear();
        if raw == Vec2::ZERO {
            return raw;
        }
        let locked = if lock {
            Some(usize::from(raw.x.abs() >= raw.y.abs()))
        } else {
            None
        };
        for k in 0..2 {
            let d = if k == 0 { &mut delta.x } else { &mut delta.y };
            if Some(k) == locked {
                *d = 0.;
                if let Some(&p) = points.first() {
                    self.guides.push(Guide {
                        axis: k,
                        at: coord(p, k),
                        target: p,
                    })
                }
                continue;
            }
            if bypass {
                continue;
            }
            let axis = &self.axes[k];
            let mut best = 5.5 / self.zoom.max(0.01);
            let mut target = None;
            for &p in points {
                let requested = coord(p + raw, k);
                let j = axis.partition_point(|q| coord(*q, k) < requested);
                for &q in &axis[j.saturating_sub(1)..(j + 1).min(axis.len())] {
                    let distance = (coord(q, k) - requested).abs();
                    if distance < best {
                        best = distance;
                        *d = coord(q, k) - coord(p, k);
                        target = Some(q);
                    }
                }
            }
            if let Some(q) = target {
                self.guides.push(Guide {
                    axis: k,
                    at: coord(q, k),
                    target: q,
                })
            }
        }
        delta
    }
}

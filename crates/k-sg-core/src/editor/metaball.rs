//! Metaballs on the canvas: apply, adjust, take back, or keep as a plain shape.
use super::*;
use crate::metaball::{source, suggest, trace};

impl Editor {
    /// The outermost metaball around an item, which decides how it looks.
    pub fn merged(&self, id: Id) -> Option<Id> {
        self.eval(id).merged
    }
    /// The outline to show for an item that flows together with others, once
    /// for each metaball. Inside of an entered one the shapes stand alone.
    pub fn flowing(&self, id: Id) -> Option<Option<&BezPath>> {
        let g = self.merged(id)?;
        let mut scope = self.scope();
        while let Some(k) = scope {
            if k == g {
                return None;
            }
            scope = self.doc().groups[&k].parent
        }
        Some(self.eval(id).merged_area())
    }
    /// The innermost metaball around the whole selection.
    pub fn selected_metaball(&self) -> Option<(Id, Metaball)> {
        let (&first, rest) = self.selected().split_first()?;
        let g = self.chain(first).into_iter().find(|g| {
            self.doc().groups[g].metaball.is_some()
                && rest.iter().all(|&id| self.chain(id).contains(g))
        })?;
        Some((g, self.doc().groups[&g].metaball?))
    }
    /// How far the outlines reach out while the distance is adjusted.
    pub fn halo(&self) -> Option<&BezPath> {
        let d = self.drag.as_ref()?;
        if !matches!(
            d.mode,
            Gesture::Scrub(Field::Reach, _) | Gesture::Handle(Handle::Reach, _)
        ) {
            return None;
        }
        let blob = self.index.blobs.get(&self.selected_metaball()?.0)?;
        Some(&blob.halo)
    }
    /// Let the selection flow together. A single shape works, too.
    pub fn metaball(&mut self) -> Result<(), &'static str> {
        self.cancel();
        if let Some(g) = self.selected_group()
            && self.doc().groups[&g].metaball.is_some()
        {
            return Err("すでに Metaball です。右の Reach で調整できます");
        }
        let shapes: Vec<_> = self
            .selected()
            .iter()
            .filter(|&&id| !self.hidden(id))
            .map(|&id| {
                let (i, e) = (self.item(id), self.eval(id));
                let fill = e.fill_area.as_ref().unwrap_or(e.outline());
                source(i, fill, e.stroke_area.as_ref())
            })
            .filter(|s| !s.is_empty())
            .collect();
        if shapes.is_empty() {
            return Err("先に、塗りか線のある図形を選択してください");
        }
        let round = |v: f64| {
            let unit = 10f64.powf(v.max(1e-6).log10().floor() - 1.);
            (v / unit).round() * unit
        };
        let settings = Metaball {
            reach: round(suggest(&shapes)).clamp(0., Metaball::LIMIT),
            soften: 0.,
            smooth: 0.,
        };
        self.wrap(Wrap::Metaball(settings))
    }
    /// Show the shapes as they were. Works from any item inside.
    pub fn release_metaball(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let groups = self
            .selected()
            .iter()
            .filter_map(|&id| {
                self.chain(id)
                    .into_iter()
                    .find(|g| self.doc().groups[g].metaball.is_some())
            })
            .collect();
        self.dissolve(groups, "先に Metaball の図形を選択してください")
    }
    /// Replace the whole metaball with its outline as an ordinary path.
    pub fn expand_metaball(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let Some(first) = self.primary() else {
            return Err("先に Metaball の図形を選択してください");
        };
        // Only the outermost one has an outline of its own.
        let g = self
            .merged(first)
            .ok_or("先に Metaball の図形を選択してください")?;
        let inside: Vec<_> = self
            .doc()
            .items()
            .filter(|i| self.doc().chain(i).any(|k| k == g))
            .map(|i| i.id)
            .collect();
        self.unsealed(&inside)?;
        let owner = inside
            .iter()
            .copied()
            .find(|&id| self.eval(id).owner)
            .ok_or("形がないため、パスにできません")?;
        let area = trace(self.eval(owner).merged_area().unwrap());
        let (kind, rect) = normalize_path(&area).ok_or("形がないため、パスにできません")?;
        let before = self.state.clone();
        self.clear_anchors();
        let mut item = self.item(owner).clone();
        let offset = self.index.offset(self.doc(), item.parent);
        item.kind = kind;
        item.rect = rect - offset;
        item.plain();
        item.deformers.clear();
        item.serifs.clear();
        item.widths.clear();
        item.min_width = 0.;
        item.group = self.doc().groups[&g].parent;
        item.name = self.doc().groups[&g].name.clone();
        if item.fill.is_none() {
            item.fill = item.stroke.take();
            item.appearance.fill_alpha = item.appearance.stroke_alpha;
        }
        let ids: HashSet<_> = inside.iter().copied().collect();
        self.state.doc.unlink(&ids);
        let items = &mut self.state.doc.items;
        let at = items.iter().rposition(|i| ids.contains(&i.id)).unwrap() + 1 - ids.len();
        items.retain(|i| !ids.contains(&i.id));
        items.insert(at, Arc::new(item));
        self.scope = None;
        self.state.selection = vec![owner];
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    /// Set one of the numbers, computed from its value at the start.
    pub(super) fn change_metaball(&mut self, before: &State, f: Field, new: impl Fn(f64) -> f64) {
        let Some((g, _)) = self.selected_metaball() else {
            return;
        };
        let Some(mut m) = before.doc.groups.get(&g).and_then(|g| g.metaball) else {
            return;
        };
        let (value, limit) = match f {
            Field::Reach => (&mut m.reach, Metaball::LIMIT),
            Field::Smooth => (&mut m.smooth, 1.),
            _ => (&mut m.soften, Metaball::LIMIT),
        };
        *value = new(*value).clamp(0., limit);
        self.state.doc.groups.get_mut(&g).unwrap().metaball = Some(m);
        self.index.refresh_effects(&self.state.doc);
    }
    /// The shape of a metaball under the pointer, or the item itself.
    pub(super) fn source_at(&self, id: Id, p: Point, t: f64) -> Id {
        let Some(g) = self.merged(id) else { return id };
        self.doc()
            .items()
            .rev()
            .filter(|i| self.doc().chain(i).any(|k| k == g) && !self.hidden(i.id))
            .find(|i| self.touches_source(i.id, p, t))
            .map_or(id, |i| i.id)
    }
    fn touches_source(&self, id: Id, p: Point, t: f64) -> bool {
        use kurbo::{ParamCurveNearest, Shape};
        let i = self.item(id);
        let path = self.eval(id).outline();
        let reach = t + i.line_reach(path);
        i.fill.is_some() && path.winding(p).abs() % 2 == 1
            || path
                .segments()
                .any(|s| s.nearest(p, 0.01).distance_sq <= reach * reach)
    }
}

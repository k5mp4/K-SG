//! Shape interpolation (Blend) on the canvas: create, adjust weight, check
//! compatibility/kinks, release, expand, or spread into steps.
use super::*;

impl Editor {
    /// The innermost Blend group around the whole selection.
    pub fn selected_morph(&self) -> Option<(Id, Morph)> {
        let (&first, rest) = self.selected().split_first()?;
        let g = self.chain(first).into_iter().find(|g| {
            self.doc().groups[g].morph.is_some()
                && rest.iter().all(|&id| self.chain(id).contains(g))
        })?;
        Some((g, self.doc().groups[&g].morph?))
    }
    /// Compatibility and kink diagnostics for a Blend group.
    pub fn morph_status(&self, g: Id) -> Option<&MorphStatus> {
        Some(&self.index.morphs.get(&g)?.status)
    }
    /// Current interpolated outline for a Blend group.
    pub(crate) fn morph_path(&self, g: Id) -> Option<&BezPath> {
        Some(&self.index.morphs.get(&g)?.path)
    }
    /// Kinks of the currently selected Blend group, if any.
    pub fn morph_kinks(&self) -> &[Kink] {
        self.selected_morph()
            .and_then(|(g, _)| self.morph_status(g))
            .map_or(&[], MorphStatus::kinks)
    }
    /// Wrap two compatible shapes into a Blend group.
    pub fn morph(&mut self) -> Result<(), String> {
        self.cancel();
        if let Some(g) = self.selected_group()
            && self.doc().groups[&g].morph.is_some()
        {
            return Err("すでに Blend です。右の Weight で調整できます".into());
        }
        let visible: Vec<Id> = self
            .selected()
            .iter()
            .copied()
            .filter(|&id| !self.hidden(id) && !self.item(id).kind.frame())
            .collect();
        if visible.len() != 2 {
            return Err("Blend には図形を2つ選択してください".into());
        }
        let a = self.eval(visible[0]).outline();
        let b = self.eval(visible[1]).outline();
        if let Err((na, nb)) = crate::morph::compatibility(a, b) {
            return Err(format!(
                "2つの図形の輪郭数か頂点数が一致しません（{na}点 / {nb}点）。Points の Count で頂点数をそろえてから試してください"
            ));
        }
        self.wrap(Wrap::Morph(Morph::default()))
            .map_err(String::from)
    }
    /// Dissolve the Blend group and restore the two original shapes.
    pub fn release_morph(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let groups = self
            .selected()
            .iter()
            .filter_map(|&id| {
                self.chain(id)
                    .into_iter()
                    .find(|g| self.doc().groups[g].morph.is_some())
            })
            .collect();
        self.dissolve(groups, "先に Blend の図形を選択してください")
    }
    /// Replace the Blend group with its current interpolated outline as an ordinary path.
    pub fn expand_morph(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let (g, _) = self
            .selected_morph()
            .ok_or("先に Blend の図形を選択してください")?;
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
        let area = self
            .index
            .morphs
            .get(&g)
            .ok_or("形がないため、パスにできません")?
            .path
            .clone();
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
    /// Replace the Blend group with `count` evenly spaced paths (0% to 100%)
    /// arranged side by side for comparison.
    pub fn spread_morph(&mut self, count: usize) -> Result<(), &'static str> {
        self.cancel();
        let count = count.clamp(2, 12);
        let (g, _) = self
            .selected_morph()
            .ok_or("先に Blend の図形を選択してください")?;
        let inside: Vec<_> = self
            .doc()
            .items()
            .filter(|i| self.doc().chain(i).any(|k| k == g))
            .map(|i| i.id)
            .collect();
        self.unsealed(&inside)?;
        let visible: Vec<_> = inside
            .iter()
            .copied()
            .filter(|&id| !self.hidden(id))
            .collect();
        if visible.len() < 2 {
            return Err("元の図形が2つそろっていません");
        }
        let path_a = self.eval(visible[0]).outline().clone();
        let path_b = self.eval(visible[1]).outline().clone();
        if crate::morph::compatibility(&path_a, &path_b).is_err() {
            return Err("2つの図形の輪郭数か頂点数が一致しません");
        }
        let template = self.item(visible[0]).clone();
        let offset = self.index.offset(self.doc(), template.parent);
        let parent_group = self.doc().groups[&g].parent;
        let base_name = self.doc().groups[&g].name.clone();

        // Compute all interpolated shapes and lay them out horizontally from the current origin.
        let mut generated = Vec::with_capacity(count);
        let mut max_w: f64 = 0.;
        let mut origin: Option<Point> = None;
        for step in 0..count {
            let t = step as f64 / (count - 1) as f64;
            let res = crate::morph::interpolate(&path_a, &path_b, t);
            let (kind, rect) = normalize_path(&res.path).ok_or("形がないため、展開できません")?;
            max_w = max_w.max(rect.width());
            if origin.is_none() {
                origin = Some(rect.origin());
            }
            generated.push((t, kind, rect));
        }
        let start = origin.unwrap_or(Point::ZERO);
        let pitch = (max_w * 1.25).max(max_w + 16.);

        let before = self.state.clone();
        self.clear_anchors();
        let ids: HashSet<_> = inside.iter().copied().collect();
        self.state.doc.unlink(&ids);
        let at = {
            let items = &mut self.state.doc.items;
            let pos = items.iter().rposition(|i| ids.contains(&i.id)).unwrap() + 1 - ids.len();
            items.retain(|i| !ids.contains(&i.id));
            pos
        };

        let mut created = Vec::with_capacity(count);
        for (step, (t, kind, rect)) in generated.into_iter().enumerate() {
            let id = self.state.doc.alloc();
            let mut item = template.clone();
            item.id = id;
            item.kind = kind;
            let shifted = Rect::from_origin_size(
                Point::new(start.x + pitch * step as f64, start.y),
                rect.size(),
            );
            item.rect = shifted - offset;
            item.plain();
            item.deformers.clear();
            item.serifs.clear();
            item.min_width = 0.;
            item.group = parent_group;
            item.name = format!("{base_name} {:.0}%", t * 100.);
            self.state.doc.items.insert(at + step, Arc::new(item));
            created.push(id);
        }
        self.scope = parent_group;
        self.state.selection = created;
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    /// Set the Blend weight from its value at the start of a drag or command.
    pub(super) fn change_morph(&mut self, before: &State, new: impl Fn(f64) -> f64) {
        let Some((g, _)) = self.selected_morph() else {
            return;
        };
        let Some(mut m) = before.doc.groups.get(&g).and_then(|g| g.morph) else {
            return;
        };
        m.weight = new(m.weight).clamp(0., 1.);
        self.state.doc.groups.get_mut(&g).unwrap().morph = Some(m);
        self.index.refresh_effects(&self.state.doc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closed_quad(pts: [(f64, f64); 4]) -> Item {
        let mut p = BezPath::new();
        p.move_to(pts[0]);
        p.line_to(pts[1]);
        p.line_to(pts[2]);
        p.line_to(pts[3]);
        p.close_path();
        let (kind, rect) = normalize_path(&p).unwrap();
        Item::new(kind, rect, 0x3b82f6)
    }

    fn editor_with_pair() -> (Editor, Id, Id) {
        let mut doc = Document::default();
        let a = doc.push(closed_quad([(0., 0.), (60., 0.), (60., 100.), (0., 100.)]));
        // Reversed winding and shifted start point to verify automatic alignment.
        let b = doc.push(closed_quad([
            (220., 120.),
            (220., 0.),
            (120., 0.),
            (120., 120.),
        ]));
        let mut ed = Editor::new(doc);
        ed.select(Some(a), false);
        ed.select(Some(b), true);
        (ed, a, b)
    }

    #[test]
    fn blend_scrub_escape_and_single_undo() {
        let (mut ed, _, _) = editor_with_pair();
        ed.morph().unwrap();
        assert_eq!(ed.selected_morph().unwrap().1.weight, 0.5);

        // Scrub weight, then cancel with Escape -> back to 0.5.
        ed.begin_scrub(Field::BlendWeight, 0.5);
        ed.drag_to(Point::new(0.25, 0.), false, 0.);
        assert!((ed.selected_morph().unwrap().1.weight - 0.75).abs() < 1e-9);
        ed.cancel();
        assert!((ed.selected_morph().unwrap().1.weight - 0.5).abs() < 1e-9);

        // Scrub and commit -> single Undo restores 0.5.
        ed.begin_scrub(Field::BlendWeight, 0.5);
        ed.drag_to(Point::new(-0.3, 0.), false, 0.);
        ed.finish();
        assert!((ed.selected_morph().unwrap().1.weight - 0.2).abs() < 1e-9);
        ed.undo();
        assert!((ed.selected_morph().unwrap().1.weight - 0.5).abs() < 1e-9);
    }

    #[test]
    fn blend_expand_spread_release_and_roundtrip() {
        let (mut ed, _, _) = editor_with_pair();
        ed.morph().unwrap();
        ed.command(Command::Set(Field::BlendWeight, 0.35));

        // Round-trip through .ksg JSON.
        let encoded = ed.doc().encode().unwrap();
        let decoded = Document::decode(&encoded).unwrap();
        assert_eq!(&decoded, ed.doc());

        // Expand replaces the Blend group with 1 path, and 1 Undo restores it.
        ed.expand_morph().unwrap();
        assert_eq!(ed.doc().items().count(), 1);
        assert!(ed.selected_morph().is_none());
        ed.undo();
        assert!(ed.selected_morph().is_some());

        // Spread creates 5 paths, and 1 Undo restores the Blend group.
        ed.spread_morph(5).unwrap();
        assert_eq!(ed.doc().items().count(), 5);
        assert_eq!(ed.selected().len(), 5);
        ed.undo();
        assert_eq!(ed.doc().items().count(), 2);
        assert!(ed.selected_morph().is_some());

        // Release dissolves the Blend group back to 2 independent items.
        ed.release_morph().unwrap();
        assert!(ed.selected_morph().is_none());
        assert_eq!(ed.doc().items().count(), 2);
    }

    #[test]
    fn blend_rejects_incompatible_and_detects_kinks() {
        let mut doc = Document::default();
        let a = doc.push(closed_quad([(0., 0.), (60., 0.), (60., 60.), (0., 60.)]));
        let mut tri = BezPath::new();
        tri.move_to((100., 0.));
        tri.line_to((160., 0.));
        tri.line_to((130., 60.));
        tri.close_path();
        let (kind, rect) = normalize_path(&tri).unwrap();
        let b = doc.push(Item::new(kind, rect, 0x3b82f6));
        let mut ed = Editor::new(doc);
        ed.select(Some(a), false);
        ed.select(Some(b), true);
        assert!(ed.morph().is_err());

        // Kink pair: both smooth at the middle anchor, mismatched handle ratios.
        let mut doc = Document::default();
        let mut pa = BezPath::new();
        pa.move_to((0., 100.));
        pa.curve_to((30., 100.), (80., 50.), (100., 50.));
        pa.curve_to((180., 50.), (220., 80.), (260., 100.));
        let (ka, ra) = normalize_path(&pa).unwrap();
        let mut ia = Item::new(ka, ra, 0x3b82f6);
        ia.fill = None;
        ia.stroke = Some(0x3b82f6);
        ia.width = 4.;
        let id_a = doc.push(ia);

        let mut pb = BezPath::new();
        pb.move_to((0., 100.));
        pb.curve_to((10., 110.), (20., 10.), (100., 90.));
        pb.curve_to((120., 110.), (220., 110.), (260., 100.));
        let (kb, rb) = normalize_path(&pb).unwrap();
        let mut ib = Item::new(kb, rb, 0x3b82f6);
        ib.fill = None;
        ib.stroke = Some(0x3b82f6);
        ib.width = 4.;
        let id_b = doc.push(ib);

        let mut ed = Editor::new(doc);
        ed.select(Some(id_a), false);
        ed.select(Some(id_b), true);
        ed.morph().unwrap();
        assert_eq!(ed.morph_kinks().len(), 1);
    }
}

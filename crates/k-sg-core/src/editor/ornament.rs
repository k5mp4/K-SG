//! Taking the ornaments of letters off their strokes. The ornaments become
//! copies of parts, so that all of the same shape stay linked.
use super::*;
use crate::{deform::unit, ornament};
use kurbo::Shape;

/// A shape that shows nothing but its own path.
fn bare(i: &Item) -> bool {
    matches!(i.kind, Kind::Path(_))
        && i.corner_overrides.is_empty()
        && i.skeleton.is_none()
        && i.serifs.is_empty()
        && i.widths.is_empty()
        && i.deformers.is_empty()
        && i.min_width == 0.
        && !i.hidden
}
impl Editor {
    /// Divide the selected letters into plain strokes and ornaments. Together
    /// they look the same as before.
    pub fn separate_uroko(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let ids = self.selected().to_vec();
        if ids.is_empty() || ids.iter().any(|&id| self.item(id).kind.frame()) {
            return Err("文字か、文字から作ったパスを選択してください");
        }
        self.unsealed(&ids)?;
        if ids
            .iter()
            .any(|&id| self.doc().copy_of(self.item(id)).is_some())
        {
            return Err("Part の中では分けられません   ·   Detach で連動を外してください");
        }
        if ids.iter().any(|&id| self.in_combination(id)) {
            return Err("先に Pathfinder を Release してください");
        }
        let mask = |id: Id| self.doc().groups.values().any(|g| g.mask == Some(id));
        if ids.iter().any(|&id| mask(id)) {
            return Err("先に Release mask でマスクを外してください");
        }
        // The skeleton only draws letters, but effects change their edges.
        let altered = |&id: &Id| {
            let i = self.item(id);
            self.has_effects(id)
                && (i.skeleton.is_none()
                    || !bare(&Item {
                        skeleton: None,
                        ..i.clone()
                    }))
        };
        if ids.iter().any(altered) {
            return Err("先に Effects、Serif、Min width を Expand してください");
        }
        let mut divided = Vec::new();
        for &id in &ids {
            let i = self.item(id);
            let outline = self.eval(id).outline();
            if !all_closed(outline) {
                continue;
            }
            let offset = Affine::translate(-self.index.offset(self.doc(), i.parent));
            let ink = offset * outline;
            let place = i.text_place();
            let place = place.or_else(|| Some(unit(i.rect) * i.skeleton.as_ref()?.frame));
            // Without a font size, the size of the shape has to do.
            let (place, em) =
                place.map_or_else(|| (Affine::IDENTITY, i.rect.size().max_side()), |p| (p, 1.));
            if let Some((plain, found)) = ornament::separate(&(place.inverse() * ink), em) {
                divided.push((i.clone(), place * plain, found, place))
            }
        }
        if divided.is_empty() {
            return Err("うろこが見つかりません   ·   明朝体の文字を選択してください");
        }
        self.clear_anchors();
        let before = self.state.clone();
        // Shapes without ornaments stay selected as they are.
        let mut chosen = ids;
        chosen.retain(|&id| divided.iter().all(|d| d.0.id != id));
        for (source, plain, found, place) in divided {
            let Some((kind, rect)) = normalize_path(&plain) else {
                continue;
            };
            let doc = &mut self.state.doc;
            let group = doc.alloc();
            let name = source
                .text()
                .map_or_else(|| source.name.clone(), Text::title);
            let outer = Group {
                name,
                parent: source.group,
                ..Default::default()
            };
            doc.groups.insert(group, outer);
            let mut strokes = source.clone();
            strokes.plain();
            strokes.point_ids.clear();
            (strokes.kind, strokes.rect) = (kind, rect);
            strokes.id = doc.alloc();
            strokes.name = "Strokes".into();
            strokes.group = Some(group);
            let mut all = vec![Arc::new(strokes.clone())];
            for (kind, path) in found {
                all.extend(self.place_ornament(kind, &(place * path), &strokes, group))
            }
            chosen.extend(all.iter().map(|i| i.id));
            let doc = &mut self.state.doc;
            doc.unlink(&HashSet::from([source.id]));
            let at = doc.items.iter().position(|i| i.id == source.id).unwrap();
            doc.items.splice(at..=at, all);
        }
        let last = chosen.last().copied();
        self.state.selection = chosen;
        self.commit(before);
        self.rebuild();
        // A document that would not be valid is taken back.
        if self.doc().items().any(|i| Some(i.id) == last) {
            Ok(())
        } else {
            Err("この図形は分けられません")
        }
    }
    /// A copy of the part with this shape, which may be a new one.
    fn place_ornament(
        &mut self,
        kind: ornament::Ornament,
        path: &BezPath,
        strokes: &Item,
        group: Id,
    ) -> Option<Arc<Item>> {
        let doc = &mut self.state.doc;
        let known = doc.parts.iter().find_map(|(&part, p)| {
            let [i] = &p.items[..] else { return None };
            let alike = p.groups.is_empty() && bare(i) && i.same_paint(strokes);
            let at = alike.then(|| ornament::fit(&i.kind.path(i.rect), path))??;
            Some((part, at))
        });
        let (part, at) = match known {
            Some(known) => known,
            None => {
                let home = path.bounding_box().origin().to_vec2();
                let (shape, rect) = normalize_path(&(Affine::translate(-home) * path))?;
                let mut item = strokes.clone();
                (item.kind, item.rect) = (shape, rect);
                (item.group, item.parent) = (None, None);
                item.id = doc.alloc();
                item.name = kind.name().into();
                let name = (1..)
                    .map(|k| format!("{} {k:02}", kind.name()))
                    .find(|n| doc.parts.values().all(|p| p.name != *n))
                    .unwrap();
                let part = doc.alloc();
                let new = Part {
                    name,
                    items: vec![Arc::new(item)],
                    ..Default::default()
                };
                doc.parts.insert(part, Arc::new(new));
                (part, Affine::translate(home))
            }
        };
        let (name, source) = (
            doc.parts[&part].name.clone(),
            doc.parts[&part].items[0].clone(),
        );
        let mut item = source.mapped(at)?;
        let mut copy = Placed::new(part, at);
        let g = doc.alloc();
        item.id = doc.alloc();
        (item.group, item.parent) = (Some(g), strokes.parent);
        copy.ids.insert(source.id, item.id);
        let around = Group {
            name,
            parent: Some(group),
            part: Some(copy),
            ..Default::default()
        };
        doc.groups.insert(g, around);
        Some(Arc::new(item))
    }
}

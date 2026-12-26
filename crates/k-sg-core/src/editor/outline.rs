//! Turn painted lines into shapes of their own.
use super::*;

impl Editor {
    /// Replace the lines of the selection with filled shapes. Artwork with a fill
    /// keeps it, and its line becomes a new shape directly in front.
    pub fn outline_stroke(&mut self) -> Result<usize, &'static str> {
        self.cancel();
        let ids: Vec<_> = self
            .selected()
            .iter()
            .copied()
            .filter(|&id| {
                let i = self.item(id);
                !i.kind.frame() && i.stroke.is_some() && i.width > 0.
            })
            .collect();
        if ids.is_empty() {
            return Err("Select a shape with a line first");
        }
        if ids.iter().any(|&id| self.in_combination(id)) {
            return Err("Release pathfinder operations before outlining lines");
        }
        let shapes: Vec<_> = ids
            .iter()
            .filter_map(|&id| {
                let (kind, rect) =
                    normalize_path(&stroke_shape(self.item(id), &self.eval(id).path))?;
                Some((id, kind, rect))
            })
            .collect();
        if shapes.is_empty() {
            return Err("This line is too thin to outline");
        }
        self.clear_anchors();
        let before = self.state.clone();
        let lines: Vec<_> = shapes
            .into_iter()
            .map(|(id, kind, rect)| {
                let source = self.item(id).clone();
                let offset = self.index.offset(self.doc(), source.parent);
                let mut line = Item::new(kind, rect - offset, 0);
                line.parent = source.parent;
                line.group = source.group;
                line.hidden = source.hidden;
                line.fill = source.stroke;
                line.appearance.fill_alpha = source.appearance.stroke_alpha;
                line.name = source.name;
                line.id = id;
                if source.fill.is_some() {
                    if line.name.len() < 240 {
                        line.name.push_str(" line");
                    }
                    line.id = self.state.doc.alloc();
                    self.edit(id).stroke = None;
                }
                (id, line)
            })
            .collect();
        self.state.selection = lines.iter().map(|(_, line)| line.id).collect();
        let items = &mut self.state.doc.items;
        for (id, line) in lines {
            let at = items.iter().position(|i| i.id == id).unwrap();
            if line.id == id {
                items[at] = Arc::new(line);
            } else {
                items.insert(at + 1, Arc::new(line));
            }
        }
        let n = self.state.selection.len();
        self.commit(before);
        self.rebuild();
        Ok(n)
    }
}

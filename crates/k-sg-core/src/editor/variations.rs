use super::*;

#[derive(Clone)]
struct VariationAxis {
    name: String,
    field: Field,
    base: f64,
    step: f64,
    limits: (f64, f64),
}
impl VariationAxis {
    fn values(&self, level: i32) -> [f64; 3] {
        let (lo, hi) = self.limits;
        let step = (self.step * 2f64.powi(level.clamp(-3, 3))).min((hi - lo) / 2.);
        let step = if matches!(self.field, Field::Count | Field::Effect(_, Param::Count)) {
            step.round().max(1.)
        } else {
            step
        };
        let mid = self.base.max(lo + step).min(hi - step);
        [mid - step, mid, mid + step]
    }
}

fn axes(i: &Item) -> Vec<VariationAxis> {
    use Field::*;
    let mut axes = vec![];
    let mut add = |name: &str, field, base, step, limits| {
        axes.push(VariationAxis {
            name: name.into(),
            field,
            base,
            step,
            limits,
        })
    };
    for (k, d) in i.deformers.iter().enumerate().filter(|(_, d)| !d.hidden) {
        for (p, v) in d.effect.numbers() {
            let limit = |n| {
                let mut e = d.effect;
                e.set(p, n);
                e.numbers().into_iter().find(|a| a.0 == p).unwrap().1
            };
            let step = match p {
                Param::Angle | Param::Phase => 30.,
                Param::Count => 2.,
                _ if p.relative() => 0.2,
                _ => (v.abs() * 0.3).max(2.),
            };
            add(
                &format!("{} {} · {}", k + 1, d.effect.name(), p.name()),
                Effect(k, p),
                v,
                step,
                (limit(-1e12), limit(1e12)),
            );
        }
    }
    let rect = i.rect;
    match i.made_from().0 {
        Kind::Radial(s) => {
            add("Count", Count, s.count as f64, 2., (3., 192.));
            add("Inner", Inner, s.inner, 0.22, (0., 2.));
            add(
                "Round",
                Round,
                s.roundness,
                0.22,
                (s.roundness.min(0.), Radial::ROUND),
            );
            add(
                "Twist",
                Twist,
                s.twist,
                0.35,
                (-Radial::TWIST, Radial::TWIST),
            );
            add(
                "Tip",
                Tip,
                s.outer_tension,
                0.5,
                (-Radial::TENSION, Radial::TENSION),
            );
            add(
                "Valley",
                Valley,
                s.inner_tension,
                0.5,
                (-Radial::TENSION, Radial::TENSION),
            );
        }
        Kind::Rectangle { radius } => {
            let max = rect.width().min(rect.height()) / 2.;
            add("Radius", Radius, *radius, max / 3., (0., max));
        }
        Kind::Superellipse(n) => add("Power", Power, *n, 1.5, (1., 12.)),
        _ => (),
    }
    if i.stroke.is_some() {
        add(
            "Stroke",
            Width,
            i.width,
            (i.width * 0.4).max(0.5),
            (0.1, 1024.),
        )
    }
    add("Width", W, rect.width(), rect.width() * 0.25, (0.01, 1e12));
    add(
        "Height",
        H,
        rect.height(),
        rect.height() * 0.25,
        (0.01, 1e12),
    );
    axes
}

#[derive(Clone)]
pub struct VariationGrid {
    source: Item,
    axes: Vec<VariationAxis>,
    indices: [usize; 2],
    levels: [i32; 2],
    cells: Vec<(Item, std::rc::Rc<Evaluated>)>,
}
impl VariationGrid {
    pub fn axis(&self, k: usize) -> (&str, [f64; 3]) {
        let axis = &self.axes[self.indices[k]];
        (&axis.name, axis.values(self.levels[k]))
    }
    pub fn cell(&self, k: usize) -> (&Item, &Evaluated) {
        let (i, e) = &self.cells[k];
        (i, e)
    }
    pub fn cycle(&mut self, k: usize) {
        self.indices[k] = (self.indices[k] + 1) % self.axes.len();
        if self.indices[0] == self.indices[1] {
            if self.axes.len() == 2 {
                self.indices[1 - k] = 1 - self.indices[k]
            } else {
                self.indices[k] = (self.indices[k] + 1) % self.axes.len()
            }
        }
        self.levels[k] = 0;
        self.refresh()
    }
    pub fn adjust(&mut self, k: usize, delta: i32) {
        self.levels[k] = (self.levels[k] + delta.signum()).clamp(-3, 3);
        self.refresh()
    }
    fn refresh(&mut self) {
        self.cells.clear();
        for y in self.axis(1).1 {
            for x in self.axis(0).1 {
                let mut item = self.source.clone();
                item.parent = None;
                item.group = None;
                // Set dimensions first so corner radii use the new bounds.
                let mut changes = [
                    (self.axes[self.indices[0]].field, x),
                    (self.axes[self.indices[1]].field, y),
                ];
                if matches!(changes[1].0, Field::W | Field::H) {
                    changes.swap(0, 1)
                }
                for (field, n) in changes {
                    item.change(field, n)
                }
                let eval = Evaluated::new(&item, Vec2::ZERO);
                self.cells.push((item, std::rc::Rc::new(eval)))
            }
        }
    }
}
impl Editor {
    pub fn variation_grid(&self) -> Result<VariationGrid, &'static str> {
        let [id] = self.selected() else {
            return Err("図形を1つ選んでください");
        };
        let source = self.item(*id);
        if source.kind.frame() || source.group.is_some() || self.hidden(*id) {
            return Err("グループに入っていない表示中の図形を選んでください");
        }
        let mut grid = VariationGrid {
            source: source.clone(),
            axes: axes(source),
            indices: [0, 1],
            levels: [0; 2],
            cells: vec![],
        };
        grid.refresh();
        Ok(grid)
    }
    pub fn expand_variations(
        &mut self,
        grid: &VariationGrid,
        picked: [bool; 9],
    ) -> Result<(), &'static str> {
        if self.selected() != [grid.source.id]
            || self.item(grid.source.id) != &grid.source
            || self.dragging()
        {
            return Err("元の図形が変わりました。もう一度開いてください");
        }
        if !picked.contains(&true) {
            return Err("残す候補を選んでください");
        }
        let mut x = self.artwork_bounds(false).unwrap_or(grid.source.rect).x1;
        let y = self.eval(grid.source.id).extent().center().y;
        let before = self.state.clone();
        let mut ids = vec![];
        for (k, yes) in picked.into_iter().enumerate() {
            if !yes {
                continue;
            }
            let (item, eval) = grid.cell(k);
            let mut copy = item.clone();
            let r = eval.extent();
            x += (r.width() * 0.18).max(16.);
            copy.rect = copy.rect + Vec2::new(x - r.x0, y - r.center().y);
            copy.name = format!("{} · {}", copy.name, k + 1);
            x += r.width();
            ids.push(self.state.doc.push(copy));
        }
        self.clear_anchors();
        self.state.selection = ids;
        self.commit(before);
        self.rebuild();
        if self.selected() == [grid.source.id] {
            return Err("候補を追加できませんでした");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variations_are_transient_and_commit_together() {
        let mut doc = Document::default();
        let id = doc.push(Item::new(
            Kind::Rectangle { radius: 0. },
            Rect::new(0., 0., 120., 100.),
            0xff0000,
        ));
        let mut ed = Editor::new(doc);
        ed.select(Some(id), false);
        let original = ed.doc().clone();
        let mut grid = ed.variation_grid().unwrap();
        grid.adjust(0, 1);
        grid.cycle(1);
        assert_eq!(ed.doc(), &original);
        assert!(ed.expand_variations(&grid, [false; 9]).is_err());
        ed.expand_variations(
            &grid,
            [true, false, false, false, false, false, false, false, true],
        )
        .unwrap();
        assert_eq!(ed.selected().len(), 2);
        assert!(matches!(ed.item(ed.selected()[1]).kind,Kind::Rectangle{radius} if radius==50.));
        ed.undo();
        assert_eq!(ed.doc(), &original);
        assert_eq!(ed.selected(), [id]);
        ed.redo();
        assert_eq!(ed.selected().len(), 2);
    }
}

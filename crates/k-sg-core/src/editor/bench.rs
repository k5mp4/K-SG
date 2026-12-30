//! Editing the artwork of a brush, of one copy or of a branch with all ordinary
//! tools. It happens in an editor of its own, whose shapes are the artwork, while
//! the document shows every step at once.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BenchTarget {
    /// The artwork that all linked copies share.
    Brush(Id),
    /// The artwork of one copy.
    Spot {
        item: Id,
        layer: usize,
        slot: u32,
    },
    Branch {
        item: Id,
        layer: usize,
    },
}
/// What the document was like when the edit began.
#[derive(Default)]
pub(super) struct Bench {
    before: State,
}
fn sheet(part: &Part) -> Document {
    let mut doc = Document::default();
    let top = part.items.iter().map(|i| i.id);
    doc.next = top.chain(part.groups.keys().copied()).max().unwrap_or(0) + 1;
    doc.items = part.items.clone();
    doc.groups = part.groups.clone();
    doc.combinations = part.combinations.clone();
    doc
}
impl Editor {
    /// An editor for the artwork, and where the artwork is on the canvas. The
    /// place belongs to the chosen copy, or to the first one.
    pub fn open_bench(&mut self, target: BenchTarget) -> Result<(Editor, Affine), &'static str> {
        const GONE: &str = "編集するブラシがありません";
        self.cancel();
        let to_canvas = |spot: &Spot, b: &Brush| {
            spot.frame
                * spot.local
                * Affine::scale(b.unit.recip())
                * Affine::translate(-b.anchor.to_vec2())
        };
        let result = match target {
            BenchTarget::Brush(id) => {
                let brush = self.doc().brushes.get(&id).ok_or(GONE)?;
                let mut doc = sheet(&brush.part);
                doc.anchor = Some(brush.anchor);
                let uses = |s: &&Spot| {
                    let i = self.decor_id().map(|id| self.item(id));
                    let layer = i.and_then(|i| i.decor()?.layers.get(s.layer));
                    layer
                        .and_then(DecorLayer::brush)
                        .is_some_and(|b| b.brush == id)
                };
                let chosen = self.spot().filter(uses);
                let first = || {
                    let shown = self.eval(self.decor_id()?).decor.as_ref()?;
                    shown.spots.iter().find(uses)
                };
                let to = chosen.or_else(first).map(|s| to_canvas(s, brush));
                (doc, to.unwrap_or(Affine::IDENTITY))
            }
            BenchTarget::Spot { item, layer, slot } => {
                let make = self.item(item).decor().and_then(|d| d.layers.get(layer));
                let b = make.and_then(DecorLayer::brush).ok_or(GONE)?;
                let brush = self.doc().brushes.get(&b.brush).ok_or(GONE)?;
                let own = b.edits.get(&slot).and_then(|e| e.shape.as_ref());
                let mut doc = sheet(own.unwrap_or(&Arc::new(brush.part.clone())));
                doc.anchor = Some(brush.anchor);
                let spots = &self.eval(item).decor.as_ref().ok_or(GONE)?.spots;
                let here = |s: &&Spot| s.layer == layer && s.slot == slot;
                let spot = self.spot().filter(here);
                let spot = spot.or_else(|| spots.iter().find(here)).ok_or(GONE)?;
                (doc, to_canvas(spot, brush))
            }
            BenchTarget::Branch { item, layer } => {
                let make = self.item(item).decor().and_then(|d| d.layers.get(layer));
                let Some(Make::Branch(b)) = make.map(|l| &l.make) else {
                    return Err("編集する Branch がありません");
                };
                let mut child = Item::clone(&b.child);
                (child.id, child.parent, child.group) = (1, None, None);
                let path = child
                    .kind
                    .path_with_corners(child.rect, &child.corner_overrides);
                let mut doc = Document::default();
                doc.next = self.doc().next.max(2);
                doc.items = vec![Arc::new(child)];
                doc.brushes = self.doc().brushes.clone();
                let mirrored = self.item(item).decor().is_some_and(|d| d.mirrored);
                let rails = Rail::all(self.eval(item).outline(), mirrored);
                let root = Rail::all(&path, false);
                let (Some(rail), Some(root)) = (rails.first(), root.first()) else {
                    return Err("編集する Branch がありません");
                };
                let c = rail.sample(b.at * rail.length());
                let to = b.place(&c, b.side.sides(0)[0]);
                (
                    doc,
                    to * Affine::translate(-root.sample(0.).position.to_vec2()),
                )
            }
        };
        self.bench = Some(Box::new(Bench {
            before: self.state.clone(),
        }));
        let (doc, to) = result;
        let mut child = Self::new(doc);
        child.snap = self.snap;
        child.smart = self.smart;
        if let BenchTarget::Branch { .. } = target {
            child.select(Some(1), false)
        }
        Ok((child, to))
    }
    /// Show the present artwork in the document without closing the edit.
    pub fn show_bench(&mut self, target: BenchTarget, child: &Editor) -> Result<(), &'static str> {
        const WRONG: &str = "この図形はブラシの形にできません";
        let old = self.state.clone();
        match target {
            BenchTarget::Brush(id) => {
                let part = child.sheet_part()?;
                let Some(brush) = self.state.doc.brushes.get_mut(&id) else {
                    return Err(WRONG);
                };
                let mut new = Brush::clone(brush);
                new.part = Part {
                    name: new.part.name.clone(),
                    ..part
                };
                new.anchor = child.doc().anchor.unwrap_or(new.anchor);
                if !new.valid() {
                    return Err(WRONG);
                }
                if new != **brush {
                    // It is no longer the preset that it was made from.
                    new.origin = None;
                    *brush = Arc::new(new)
                }
            }
            BenchTarget::Spot { item, layer, slot } => {
                let part = child.sheet_part()?;
                let mut new = self.item(item).clone();
                let brush = new
                    .decor()
                    .and_then(|d| d.layers.get(layer)?.brush())
                    .and_then(|b| self.doc().brushes.get(&b.brush))
                    .cloned()
                    .ok_or(WRONG)?;
                let part = Part {
                    name: brush.part.name.clone(),
                    ..part
                };
                let e = new.spot_mut(layer, slot).ok_or(WRONG)?;
                e.shape = (part != brush.part).then(|| Arc::new(part));
                new.tidy_spots(layer);
                if !new.valid() {
                    return Err(WRONG);
                }
                *self.edit(item) = new
            }
            BenchTarget::Branch { item, layer } => {
                let known = child.doc().items().find(|i| i.id == 1);
                let source = known.ok_or("枝のパスは消せません")?;
                let mut path = source.clone();
                path.hidden = false;
                if let Some(decor) = &mut path.decor {
                    let ids = self.state.doc.adopt_brushes(&child.doc().brushes);
                    decor.rename(&ids)
                }
                let mut new = self.item(item).clone();
                let layers = new.decor.as_mut().map(|d| &mut d.layers);
                if let Some(Make::Branch(b)) =
                    layers.and_then(|l| l.get_mut(layer)).map(|l| &mut l.make)
                {
                    b.child = Arc::new(path)
                }
                if !new.valid() {
                    self.state = old;
                    return Err("この形は Branch にできません");
                }
                *self.edit(item) = new
            }
        }
        self.rebuild();
        Ok(())
    }
    /// End the edit as one entry of the history, or take all of it back.
    pub fn close_bench(&mut self, keep: bool) {
        let Some(bench) = self.bench.take() else {
            return;
        };
        if keep {
            self.commit(bench.before)
        } else {
            self.state = bench.before
        }
        self.rebuild()
    }
    pub fn in_bench(&self) -> bool {
        self.bench.is_some()
    }
    /// Everything on the sheet as the artwork of a brush.
    fn sheet_part(&self) -> Result<Part, &'static str> {
        let ids: HashSet<Id> = self
            .doc()
            .items()
            .filter(|i| !i.kind.frame())
            .map(|i| i.id)
            .collect();
        self.artwork(&ids)
            .ok_or("ブラシには、塗りか線のある図形が1つ以上必要です")
    }
    /// Give the brush the artwork of the chosen copy, for all other copies too.
    pub fn push_spot(&mut self) -> Result<(), &'static str> {
        self.cancel();
        const NONE: &str = "このコピーの形はブラシと同じです";
        let (id, spot) = self
            .decor_id()
            .zip(self.spot().cloned())
            .ok_or("先に、ブラシのコピーを1つ選択してください")?;
        self.unsealed(&[id])?;
        let layer = self.item(id).decor().and_then(|d| d.layers.get(spot.layer));
        let b = layer.and_then(DecorLayer::brush).ok_or(NONE)?;
        let shape = b.edits.get(&spot.slot).and_then(|e| e.shape.clone());
        let (brush, shape) = (b.brush, shape.ok_or(NONE)?);
        let before = self.state.clone();
        if let Some(b) = self.state.doc.brushes.get_mut(&brush) {
            let b = Arc::make_mut(b);
            b.part = Part::clone(&shape);
            b.origin = None
        }
        if let Some(e) = self.edit(id).spot_mut(spot.layer, spot.slot) {
            e.shape = None
        }
        self.edit(id).tidy_spots(spot.layer);
        self.commit(before);
        self.rebuild();
        Ok(())
    }

    /// The anchor point of the brush that is being edited.
    pub fn brush_anchor(&self) -> Option<Point> {
        self.doc().anchor
    }
    pub fn press_anchor(&mut self, p: Point, z: f64) -> bool {
        let Some(at) = self.doc().anchor.filter(|a| a.distance(p) * z <= 9.) else {
            return false;
        };
        if self.dragging() {
            return false;
        }
        self.begin_anchor(p, at, z);
        true
    }
    fn begin_anchor(&mut self, p: Point, at: Point, z: f64) {
        // The anchor point moves without any selected shape.
        let magnets = snap::Magnets::collect(self, z, true);
        let before = self.state.clone();
        self.begin(p, Gesture::Anchor(at), before);
        if let Some(d) = &mut self.drag {
            d.magnets = magnets
        }
    }
    pub fn dragging_anchor(&self) -> bool {
        matches!(
            self.drag.as_ref().map(|d| &d.mode),
            Some(Gesture::Anchor(_))
        )
    }
    /// Put the anchor point at a part of the box around the artwork.
    pub fn place_anchor(&mut self, x: f64, y: f64) {
        self.cancel();
        let boxes = self.doc().items().filter(|i| !i.hidden).map(|i| i.rect);
        if let (Some(r), Some(_)) = (boxes.reduce(|a, b| a.union(b)), self.doc().anchor) {
            let before = self.state.clone();
            let at = Point::new(r.x0 + r.width() * x, r.y0 + r.height() * y);
            self.state.doc.anchor = Some(at);
            self.commit(before)
        }
    }

    /// The paint of all visible shapes after a motion, for a picture behind an
    /// edit.
    pub fn backdrop(&self, motion: Affine) -> Vec<Arc<Batch>> {
        let mut out = Vec::new();
        for i in self.doc().items().filter(|i| !self.hidden(i.id)) {
            let e = self.eval(i.id);
            let bare = i.decor().is_some_and(|d| d.bare);
            let mut add = |area: &BezPath, color, alpha| {
                if !area.is_empty() && alpha > 0. {
                    let path = motion * area;
                    out.push(Arc::new(Batch {
                        bounds: kurbo::Shape::bounding_box(&path),
                        path,
                        color,
                        alpha,
                        line: None,
                        count: 1,
                    }))
                }
            };
            if let Some(color) = i.fill.filter(|_| !bare) {
                for s in e.sides() {
                    add(&s.area, s.color(color), i.appearance.fill_alpha)
                }
                let area = e.fill_area.as_ref().unwrap_or(e.outline());
                add(area, color, i.appearance.fill_alpha)
            }
            if let Some(color) = i.stroke.filter(|_| !bare && i.width > 0.) {
                let line;
                let area = match &e.stroke_area {
                    Some(area) => area,
                    None => {
                        line = stroke_outline(i, e.outline());
                        &line
                    }
                };
                add(area, color, i.appearance.stroke_alpha)
            }
            for b in e.ornaments(i) {
                add(&b.area(), b.color, b.alpha)
            }
        }
        out
    }
}

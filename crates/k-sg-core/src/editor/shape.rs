//! Tools that work on the crossings of the selected outlines.
use super::*;
use crate::planar::{Planar, Source};

/// Derived from one revision and selection. None inside means the artwork is too complex.
#[derive(Default)]
pub(super) struct Cache {
    key: Option<(u64, Vec<Id>)>,
    ids: Vec<Id>,
    planar: Option<Arc<Planar>>,
    /// Lines without a fill, divided at the crossings.
    strands: Vec<Strand>,
}
/// Areas collected by one pointer stroke of the shape builder.
pub(super) struct Stroke {
    chosen: Vec<usize>,
    erase: bool,
    /// Collects strands of lines instead of areas.
    lines: bool,
    last: Point,
    step: f64,
}
#[derive(Clone)]
pub(super) struct Pivot {
    at: Point,
    /// One side of a single shape. None turns the whole items below.
    part: Option<PivotPart>,
    ids: Vec<Id>,
    /// Direction that counts as zero degrees, once the pointer is clear of the center.
    arm: Option<Vec2>,
    clear: f64,
    moved: bool,
    angle: f64,
}
/// A rotation with everything needed to repeat it with another angle.
#[derive(Clone)]
pub(super) struct Turned {
    rev: u64,
    pivot: Pivot,
    planar: Option<Arc<Planar>>,
    originals: Vec<Arc<Item>>,
}
/// Areas that become one object, styled like a source.
struct Piece {
    source: usize,
    regions: Vec<usize>,
}

/// Turn an item without giving up its parameters. This works for circles and for
/// radial shapes in a square box.
fn turn_item(item: &Item, turn: kurbo::Affine, angle: f64) -> Option<Item> {
    let r = item.rect;
    if (r.width() - r.height()).abs() > 1e-9 * r.width().max(1.) {
        return None;
    }
    let mut item = item.clone();
    match &mut item.kind {
        Kind::Ellipse => (),
        Kind::Radial(s) => s.rotation = (s.rotation + angle.to_degrees()) % 360.,
        _ => return None,
    }
    item.rect = r + (turn * r.center() - r.center());
    item.carry(r, turn);
    Some(item)
}

impl Pivot {
    /// How whole items turn, and which ones.
    pub fn motion(&self) -> Option<(Affine, &[Id])> {
        let whole = self.part.is_none() && self.angle != 0.;
        whole.then(|| (Affine::rotate_about(self.angle, self.at), &self.ids[..]))
    }
}

impl Editor {
    /// Insert anchors at the sharpest points without changing the outline.
    pub fn add_tips(&mut self, hover: Option<usize>) -> Result<usize, &'static str> {
        self.cancel();
        let id = self.curve_id().ok_or("先にパスを1つ選択してください")?;
        self.refresh_symmetry();
        let twins = |i| self.twin_spans(i).iter().map(|t| t.0).collect();
        let (path, added) = tips::add_tips(&self.eval(id).path, &self.points, hover, twins).ok_or(
            "先端が見つかりません   ·   隣り合う2点を選ぶか、曲線にポインターを重ねてください",
        )?;
        let before = self.state.clone();
        if !self.replace_curve(id, &path) {
            return Err("ここには点を追加できません");
        }
        self.link(id, &before.doc, None);
        let n = added.len();
        self.commit(before);
        self.index.refresh_effects(&self.state.doc);
        self.other_end = None;
        self.grips.clear();
        self.points = added;
        Ok(n)
    }

    /// Call before reading regions or pivots. Cheap while nothing changes.
    pub fn refresh_regions(&mut self) {
        if self.dragging() {
            return;
        }
        let key = (self.state.rev, self.state.selection.clone());
        if self.regions.key.as_ref() == Some(&key) {
            return;
        }
        let mut ids: Vec<_> = self
            .selected()
            .iter()
            .copied()
            .filter(|&id| !self.item(id).kind.frame() && !self.hidden(id))
            .collect();
        ids.sort_by_key(|id| self.index.slots[id]);
        let sources: Vec<_> = ids
            .iter()
            .map(|&id| Source {
                path: self.eval(id).outline(),
                filled: self.item(id).fill.is_some(),
            })
            .collect();
        let planar = Planar::new(&sources).map(Arc::new);
        let lines = (0..ids.len()).filter(|&k| !sources[k].filled);
        let strands = planar
            .iter()
            .flat_map(|p| lines.clone().flat_map(|k| p.strands(k)))
            .collect();
        self.regions = Cache {
            key: Some(key),
            ids,
            planar,
            strands,
        };
    }
    fn planar(&self) -> Option<&Planar> {
        self.regions.planar.as_deref()
    }
    pub fn regions(&self) -> &[Region] {
        self.planar().map_or(&[], |p| p.regions.as_slice())
    }
    pub fn region_at(&self, p: Point) -> Option<usize> {
        self.planar()?.region_at(p)
    }
    /// Pieces of lines without a fill, between their crossings.
    pub fn strands(&self) -> &[Strand] {
        &self.regions.strands
    }
    pub fn strand_at(&self, p: Point, z: f64) -> Option<usize> {
        use kurbo::ParamCurveNearest;
        let distance = |s: &Strand| {
            let all = s.outline.segments().map(|c| c.nearest(p, 0.01).distance_sq);
            all.fold(f64::INFINITY, f64::min).sqrt()
        };
        let strands = self.strands().iter().enumerate();
        strands
            .map(|(k, s)| {
                // A wide line can be taken anywhere on its paint.
                let wide = self.item(self.regions.ids[s.item]).width * 0.5;
                (k, distance(s), wide.max(6. / z))
            })
            .filter(|(_, d, reach)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, ..)| k)
    }
    /// Width of the line that this piece belongs to.
    pub fn strand_width(&self, k: usize) -> f64 {
        self.item(self.regions.ids[self.regions.strands[k].item])
            .width
    }
    /// Pieces of lines that the current stroke will remove.
    pub fn erasing_strands(&self) -> &[usize] {
        match self.drag.as_ref().map(|d| &d.mode) {
            Some(Gesture::Build(s)) if s.lines => &s.chosen,
            _ => &[],
        }
    }
    /// Areas collected so far, and whether they will be removed.
    pub fn building(&self) -> Option<(&[usize], bool)> {
        match &self.drag.as_ref()?.mode {
            Gesture::Build(s) if s.lines => Some((&[], true)),
            Gesture::Build(s) => Some((&s.chosen, s.erase)),
            _ => None,
        }
    }
    fn buildable(&self) -> Result<(), &'static str> {
        let ids = &self.regions.ids;
        if ids.is_empty() {
            return Err("先に図形を選択してください");
        }
        if self.planar().is_none() {
            return Err("点が多すぎて、シェイプ形成を使えません");
        }
        self.unsealed(ids)?;
        if ids.iter().any(|&id| self.in_combination(id)) {
            return Err("先に Pathfinder を Release してください");
        }
        if ids.iter().any(|&id| self.has_effects(id)) {
            return Err("先に Effects、Serif、Min width を Expand してください");
        }
        if ids
            .iter()
            .any(|&id| self.item(id).parent != self.item(ids[0]).parent)
        {
            return Err("同じフレーム内の図形を選択してください");
        }
        Ok(())
    }
    /// Begin a stroke on an area of the selection. Ok(false) if there is none here.
    pub fn press_region(&mut self, p: Point, z: f64, erase: bool) -> Result<bool, &'static str> {
        self.cancel();
        self.refresh_regions();
        // Along a line, its own piece is meant rather than the area beside it.
        let strand = self.strand_at(p, z).filter(|_| erase);
        let Some(r) = strand.or_else(|| self.region_at(p)) else {
            return Ok(false);
        };
        self.buildable()?;
        self.clear_anchors();
        let stroke = Stroke {
            chosen: vec![r],
            erase,
            lines: strand.is_some(),
            last: p,
            step: 3. / z,
        };
        self.begin(p, Gesture::Build(stroke), self.state.clone());
        Ok(true)
    }
    pub(super) fn apply_stroke(&mut self, stroke: Stroke) {
        if stroke.lines {
            return self.erase_strands(&stroke.chosen);
        }
        let regions = self.regions();
        let first = stroke.chosen[0];
        // An empty area between shapes takes the style of the front shape.
        let source = regions[first]
            .covers
            .last()
            .copied()
            .unwrap_or(self.regions.ids.len() - 1);
        let owners: std::collections::BTreeSet<_> = stroke
            .chosen
            .iter()
            .flat_map(|&r| regions[r].covers.iter().copied())
            .collect();
        if stroke.erase {
            if !owners.is_empty() {
                self.apply_regions(vec![], &stroke.chosen);
            }
            return;
        }
        // Clicking a whole, separate shape has nothing to split.
        let whole = owners.len() == 1
            && stroke.chosen.iter().all(|&r| !regions[r].covers.is_empty())
            && regions
                .iter()
                .enumerate()
                .all(|(k, r)| !r.covers.contains(&source) || stroke.chosen.contains(&k));
        if !whole {
            let piece = Piece {
                source,
                regions: stroke.chosen.clone(),
            };
            self.apply_regions(vec![piece], &stroke.chosen);
        }
    }
    /// Remove pieces of lines. What stays of one shape remains one object.
    fn erase_strands(&mut self, chosen: &[usize]) {
        let before = self.state.clone();
        let Cache {
            ids,
            planar: Some(planar),
            strands,
            ..
        } = std::mem::take(&mut self.regions)
        else {
            return;
        };
        for (k, &id) in ids.iter().enumerate() {
            let own = chosen.iter().map(|&c| &strands[c]).filter(|s| s.item == k);
            let gone: Vec<_> = own.collect();
            if gone.is_empty() {
                continue;
            }
            let path = planar.without(&self.eval(id).path, k, &gone);
            if path.elements().is_empty() {
                self.state.doc.items.retain(|i| i.id != id);
                self.state.selection.retain(|&i| i != id);
                self.rebuild()
            } else {
                self.reorder(id, &path);
            }
        }
        self.commit(before);
        self.rebuild();
    }
    /// Separate every visible area into its own object.
    pub fn divide(&mut self) -> Result<usize, &'static str> {
        self.cancel();
        self.refresh_regions();
        self.buildable()?;
        let regions = self.regions();
        let pieces: Vec<_> = regions
            .iter()
            .enumerate()
            .filter_map(|(k, r)| {
                Some(Piece {
                    source: *r.covers.last()?,
                    regions: vec![k],
                })
            })
            .collect();
        let sources = self.regions.ids.len();
        let unchanged = pieces.len() == sources
            && pieces
                .iter()
                .all(|p| regions[p.regions[0]].covers.len() == 1)
            && (0..sources).all(|k| pieces.iter().any(|p| p.source == k));
        if pieces.is_empty() || unchanged {
            return Err("分割できる交点がありません");
        }
        let removed: Vec<_> = pieces.iter().map(|p| p.regions[0]).collect();
        let n = pieces.len();
        self.apply_regions(pieces, &removed);
        Ok(n)
    }
    /// Cut the removed areas out of all sources, then add the pieces. A source
    /// that is used up passes its layer on to its first piece.
    fn apply_regions(&mut self, mut pieces: Vec<Piece>, removed: &[usize]) {
        let before = self.state.clone();
        let Cache {
            ids,
            planar: Some(planar),
            ..
        } = std::mem::take(&mut self.regions)
        else {
            return;
        };
        let locked: Vec<_> = ids
            .iter()
            .flat_map(|&id| {
                let el = self.eval(id).path.elements();
                self.item(id).g2_locks.iter().map(|&k| el[k].end_point())
            })
            .flatten()
            .collect();
        let locks = |path: &BezPath| smooth::transfer(locked.iter().copied(), path);
        let styles: Vec<_> = ids.iter().map(|&id| self.item(id).clone()).collect();
        let mut gone = HashSet::new();
        let mut built = None;
        // Remaining parts that no longer hang together.
        let mut loose = Vec::new();
        for (k, &id) in ids.iter().enumerate() {
            let covers = |r: usize| planar.regions[r].covers.contains(&k);
            if !removed.iter().any(|&r| covers(r)) {
                continue;
            }
            let mut islands = planar.islands(k, removed).into_iter();
            let rest = islands.next().unwrap_or_default();
            loose.extend(islands.map(|regions| Piece { source: k, regions }));
            let mut path = planar.outline(|r| rest.contains(&r));
            if path.elements().is_empty() {
                let Some(first) = pieces.iter().position(|p| p.source == k) else {
                    gone.insert(id);
                    continue;
                };
                let piece = pieces.remove(first);
                path = planar.outline(|r| piece.regions.contains(&r));
                built = Some(id);
            }
            let locks = locks(&path);
            self.store_curve(id, &path, locks);
        }
        // Later pieces of one source go in front of earlier ones.
        let mut added: Vec<(Id, Item)> = Vec::new();
        let split = loose.len();
        for (n, piece) in loose.into_iter().chain(pieces).enumerate() {
            let path = planar.outline(|r| piece.regions.contains(&r));
            let Some((kind, rect)) = normalize_path(&path) else {
                continue;
            };
            let mut item = styles[piece.source].clone();
            item.id = self.state.doc.alloc();
            item.name = format!("Shape {:02}", item.id);
            item.rect = rect - self.index.offset(self.doc(), item.parent);
            item.kind = kind;
            item.plain();
            item.g2_locks = locks(&path);
            if n >= split {
                built = Some(item.id)
            }
            added.push((ids[piece.source], item));
        }
        for (source, item) in added.into_iter().rev() {
            let items = &mut self.state.doc.items;
            let at = items.iter().position(|i| i.id == source).unwrap();
            items.insert(at + 1, Arc::new(item));
        }
        self.state.doc.items.retain(|i| !gone.contains(&i.id));
        self.state.selection = self
            .doc()
            .items()
            .map(|i| i.id)
            .filter(|id| {
                let old = before.doc.items().any(|i| i.id == *id);
                (!old || ids.contains(id)) && !gone.contains(id)
            })
            .collect();
        self.built = built;
        self.commit(before);
        self.rebuild();
    }
    /// The builder keeps all pieces selected. Other tools continue with the last one.
    pub fn leave_builder(&mut self) {
        if let Some(id) = self.built.take()
            && self.selected().contains(&id)
        {
            self.state.selection = vec![id]
        }
    }

    /// The artwork chosen last, as a whole group. Empty unless there is other
    /// selected artwork to turn it against.
    pub fn turning(&self) -> Vec<Id> {
        let ids = &self.regions.ids;
        let Some(&last) = self.selected().iter().rev().find(|id| ids.contains(id)) else {
            return vec![];
        };
        let group = self.unit_group(last);
        let mut result: Vec<_> = ids
            .iter()
            .copied()
            .filter(|&id| id == last || (group.is_some() && self.unit_group(id) == group))
            .collect();
        if result.len() == ids.len() {
            // Everything belongs to one group, so turn a single member.
            result = vec![last]
        }
        if ids.len() < 2 { vec![] } else { result }
    }
    /// Make a selected shape, with its group, the one that turns.
    pub fn turn_instead(&mut self, id: Id) {
        if self.dragging() || !self.selected().contains(&id) {
            return;
        }
        let group = self.unit_group(id);
        let mut order = self.state.selection.clone();
        let together = |k: Id| group.is_some() && self.unit_group(k) == group;
        order.sort_by_key(|&k| (k == id || together(k), k == id));
        self.state.selection = order;
        self.refresh_regions();
    }
    /// Possible centers: where the turning shape touches the others, or where a
    /// single shape crosses itself.
    pub fn pivots(&self) -> Vec<Point> {
        let Some(planar) = self.planar() else {
            return vec![];
        };
        let turning = self.turning();
        if turning.is_empty() {
            return planar.pivots().map(|(_, p)| p).collect();
        }
        let slots: Vec<_> = (0..self.regions.ids.len())
            .filter(|&k| turning.contains(&self.regions.ids[k]))
            .collect();
        planar.contacts(&slots)
    }
    /// The side of a single shape under the pointer, held at one of its crossings.
    pub fn pivot_at(&self, p: Point, z: f64, center: Point) -> Option<PivotPart> {
        // The parts belong to the source outline.
        if !self.turning().is_empty() || self.regions.ids.iter().any(|&id| self.has_effects(id)) {
            return None;
        }
        let planar = self.planar()?;
        let (v, _) = planar
            .pivots()
            .filter(|(_, q)| q.distance(center) * z < 0.5)
            .min_by(|a, b| a.1.distance(center).total_cmp(&b.1.distance(center)))?;
        let parts = planar.pivot_parts(v);
        let inside = parts
            .iter()
            .filter(|part| part.contains(p))
            .min_by(|a, b| a.size().total_cmp(&b.size()));
        inside
            .or_else(|| {
                parts
                    .iter()
                    .map(|part| (part.distance(p) * z, part))
                    .filter(|(d, _)| *d <= 6.)
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, part)| part)
            })
            .cloned()
    }
    /// Begin turning around a center. With several shapes the press may be
    /// anywhere, a single shape turns the side under the pointer.
    pub fn press_pivot(&mut self, p: Point, z: f64, center: Point) -> bool {
        self.cancel();
        self.refresh_regions();
        let ids = self.turning();
        let known = |q: &Point| q.distance(center) * z < 0.5;
        let Some(at) = self.pivots().into_iter().find(known) else {
            return false;
        };
        let part = self.pivot_at(p, z, at);
        if ids.is_empty() && part.is_none() {
            return false;
        }
        self.clear_anchors();
        let arm = p - at;
        let pivot = Pivot {
            at,
            ids: if part.is_some() {
                self.regions.ids.clone()
            } else {
                ids
            },
            part,
            arm: (arm.hypot() * z >= 12.).then_some(arm),
            clear: 12. / z,
            moved: false,
            angle: 0.,
        };
        self.begin(p, Gesture::Pivot(pivot), self.state.clone());
        true
    }
    /// Whether a drag from here turns the selection: outside its box, but close
    /// to a corner. Frames cannot turn.
    pub fn turn_at(&self, p: Point, z: f64) -> bool {
        let Some(r) = self.bounds(true) else {
            return false;
        };
        !r.contains(p)
            && corners(r).iter().any(|q| q.distance(p) * z <= 24.)
            && self.radial_corner().is_none()
            && self.pinned().is_none()
            && !self.selected().iter().any(|&id| self.item(id).kind.frame())
            && self.handle_at(p, z).is_none()
    }
    /// Begin turning the selection around the center of its box.
    pub fn press_turn(&mut self, p: Point, z: f64) -> bool {
        self.cancel();
        let Some(r) = self.bounds(true).filter(|_| self.turn_at(p, z)) else {
            return false;
        };
        self.clear_anchors();
        let pivot = Pivot {
            at: r.center(),
            part: None,
            ids: self.selected().to_vec(),
            arm: Some(p - r.center()),
            clear: 12. / z,
            moved: false,
            angle: 0.,
        };
        self.begin(p, Gesture::Pivot(pivot), self.state.clone());
        true
    }
    /// Whether the current press has become a drag rather than a click.
    pub fn pivot_moved(&self) -> bool {
        matches!(&self.drag, Some(Drag { mode: Gesture::Pivot(v), .. }) if v.moved)
    }
    /// The fixed crossing and the current angle in degrees, clockwise on screen.
    pub fn pivoting(&self) -> Option<(Point, f64)> {
        match &self.drag.as_ref()?.mode {
            Gesture::Pivot(v) => Some((v.at, v.angle.to_degrees())),
            _ => None,
        }
    }

    pub(super) fn drag_shape(&mut self, d: &mut Drag, p: Point, shift: bool) {
        match &mut d.mode {
            Gesture::Build(stroke) => {
                let n = (stroke.last.distance(p) / stroke.step).ceil().min(400.) as usize;
                for i in 1..=n {
                    let q = stroke.last.lerp(p, i as f64 / n as f64);
                    let reach = 3. / stroke.step;
                    let hit = if stroke.lines {
                        self.strand_at(q, reach)
                    } else {
                        self.region_at(q)
                    };
                    if let Some(r) = hit
                        && !stroke.chosen.contains(&r)
                    {
                        stroke.chosen.push(r)
                    }
                }
                stroke.last = p;
            }
            Gesture::Pivot(pivot) => {
                // A click may shake by a pixel or two.
                pivot.moved |= p.distance(d.start) >= pivot.clear * 0.25;
                if !pivot.moved {
                    return;
                }
                let b = p - pivot.at;
                // A drag that starts on the center has no direction yet.
                if pivot.arm.is_none() && b.hypot() >= pivot.clear {
                    pivot.arm = Some(b)
                }
                let a = pivot.arm.unwrap_or(b);
                let mut angle = a.cross(b).atan2(a.dot(b));
                if shift {
                    let step = 15_f64.to_radians();
                    angle = (angle / step).round() * step;
                }
                pivot.angle = angle;
                let originals: Vec<_> = pivot
                    .ids
                    .iter()
                    .map(|id| d.before.doc.items[self.index.slots[id]].clone())
                    .collect();
                let turned = Turned {
                    rev: 0,
                    pivot: pivot.clone(),
                    planar: self.regions.planar.clone(),
                    originals,
                };
                self.apply_turn(&turned);
                self.turned = (angle != 0.).then_some(turned);
            }
            _ => (),
        }
    }

    /// Turn the original items by the angle of a rotation.
    fn apply_turn(&mut self, turned: &Turned) {
        let Turned {
            pivot,
            planar,
            originals,
            ..
        } = turned;
        let angle = pivot.angle;
        let mut combined = false;
        for original in originals {
            let id = original.id;
            let offset = self.index.offset(self.doc(), original.parent);
            // In the coordinates of the item, and in those of the document.
            let turn = kurbo::Affine::rotate_about(angle, pivot.at - offset);
            let source = original
                .kind
                .path_with_corners(original.rect + offset, &original.corner_overrides);
            let result = match (&pivot.part, planar) {
                _ if angle == 0. => None,
                (Some(part), Some(planar)) => {
                    let (mut path, anchors) = planar.rotate(&source, part, angle);
                    let kept = original.g2_locks.iter().filter_map(|k| anchors.get(k));
                    let points: Vec<_> = kept.copied().collect();
                    let kinds = original.anchor_kinds.iter();
                    let kinds: Vec<_> = kinds
                        .filter_map(|(k, kind)| Some((*anchors.get(k)?, *kind)))
                        .collect();
                    if self.smooth_turn {
                        path = anchors::soften(&path, part.at, angle)
                    }
                    let locks = smooth::transfer(points.into_iter(), &path);
                    let kinds = anchors::place(&kinds, &path);
                    Some((path, locks, kinds))
                }
                _ => match turn_item(original, turn, angle) {
                    Some(item) => {
                        *self.edit(id) = item;
                        self.index.update(&self.state.doc, id);
                        combined |= self.derived(id);
                        continue;
                    }
                    None => Some((
                        kurbo::Affine::rotate_about(angle, pivot.at) * source,
                        original.g2_locks.clone(),
                        original.anchor_kinds.clone(),
                    )),
                },
            };
            *self.edit(id) = (**original).clone();
            self.index.update(&self.state.doc, id);
            if let Some((path, locks, kinds)) = result
                && self.restructure(id, &path, locks, kinds)
                && pivot.part.is_none()
            {
                // Everything on the outline turns along, and so do its numbers.
                let recipe = original.recipe.clone();
                let recipe = recipe.or_else(|| crate::recipe::Recipe::of(original));
                let item = self.edit(id);
                item.deformers = original.deformers.clone();
                item.widths = original.widths.clone();
                item.kept = original.kept.clone();
                item.symmetry = original.symmetry;
                item.recipe = recipe;
                item.text = original.text.clone();
                item.skeleton = original.skeleton.clone();
                item.carry(original.rect, turn);
                self.index.update(&self.state.doc, id);
            }
            combined |= self.derived(id);
        }
        if combined {
            self.index.refresh_effects(&self.state.doc);
        }
    }
    pub(super) fn remember_turn(&mut self, mut turned: Turned) {
        turned.rev = self.state.rev;
        self.turns.retain(|t| t.rev != turned.rev);
        if self.turns.len() >= 16 {
            self.turns.remove(0);
        }
        self.turns.push(turned)
    }
    fn last_turn(&self, rev: u64) -> Option<&Turned> {
        self.turns.iter().find(|t| t.rev == rev)
    }
    /// Angle of the rotation that led to the current state, in degrees.
    pub fn turn_value(&self) -> Option<f64> {
        let turned = self.turned.as_ref();
        let turned = turned.or_else(|| self.last_turn(self.state.rev))?;
        Some((turned.pivot.angle.to_degrees() * 1e6).round() / 1e6)
    }
    /// The center of that rotation. Both sides may only touch there now.
    pub fn turn_center(&self) -> Option<Point> {
        let turned = self.turned.as_ref();
        let turned = turned.or_else(|| self.last_turn(self.state.rev))?;
        Some(turned.pivot.at)
    }
    fn turned_around(&self, center: Point) -> bool {
        self.last_turn(self.state.rev).is_some_and(|t| {
            let same = t.pivot.part.is_some() || t.pivot.ids == self.turning();
            same && t.pivot.at.distance(center) < 1e-3
        })
    }
    /// The angle to show for a center. None before one side has been chosen.
    pub fn angle_at(&self, center: Point) -> Option<f64> {
        if self.turned.is_some() || self.turned_around(center) {
            return self.turn_value();
        }
        (!self.turning().is_empty()).then_some(0.)
    }
    /// Get ready to enter an angle for the chosen artwork around a contact.
    pub fn prepare_turn(&mut self, center: Point) -> bool {
        self.cancel();
        self.refresh_regions();
        if self.turned_around(center) {
            return true;
        }
        let ids = self.turning();
        let Some(at) = self
            .pivots()
            .into_iter()
            .find(|q| q.distance(center) < 1e-3)
            .filter(|_| !ids.is_empty())
        else {
            return false;
        };
        let originals = ids
            .iter()
            .map(|id| self.doc().items[self.index.slots[id]].clone())
            .collect();
        let pivot = Pivot {
            at,
            part: None,
            ids,
            arm: None,
            clear: 0.,
            moved: true,
            angle: 0.,
        };
        self.remember_turn(Turned {
            rev: 0,
            pivot,
            planar: None,
            originals,
        });
        true
    }
    /// Repeat the last rotation with another angle, from its original shapes.
    pub(super) fn change_turn(&mut self, before: &State, new: impl Fn(f64) -> f64) {
        let Some(mut turned) = self.last_turn(before.rev).cloned() else {
            return;
        };
        let old = turned.pivot.angle.to_degrees();
        let value = new(old).clamp(-360., 360.);
        if (value - old).abs() < 1e-6 {
            self.state = before.clone();
            self.rebuild();
            self.turned = None;
            return;
        }
        turned.pivot.angle = value.to_radians();
        self.apply_turn(&turned);
        self.turned = Some(turned)
    }
    pub fn turns_smoothly(&self) -> bool {
        self.smooth_turn
    }
    /// Whether the last rotation left a crossing that can be smooth.
    pub fn can_smooth_turn(&self) -> bool {
        let part = |t: &Turned| t.pivot.part.as_ref().is_some_and(PivotPart::joined);
        self.last_turn(self.state.rev).is_some_and(part)
    }
    /// Keep turned crossings smooth, or let them bend. The last rotation is
    /// repeated with this choice.
    pub fn set_smooth_turn(&mut self, on: bool) {
        self.cancel();
        if self.smooth_turn == on {
            return;
        }
        self.smooth_turn = on;
        if self.can_smooth_turn()
            && let Some(turned) = self.last_turn(self.state.rev).cloned()
        {
            let before = self.state.clone();
            self.clear_anchors();
            self.apply_turn(&turned);
            self.turned = Some(turned);
            self.commit(before);
            self.index.refresh_effects(&self.state.doc)
        }
    }
}

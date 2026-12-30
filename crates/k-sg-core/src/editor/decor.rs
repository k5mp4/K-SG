//! Commands and drags for the ornaments of a path.
use super::*;

/// The ornament that is being edited, and one copy of its brush. `twin` tells at
/// which reflection it was taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Chosen {
    item: Id,
    layer: usize,
    spot: Option<(u32, usize)>,
}
/// Things to pull on the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DecorHandle {
    Start,
    End,
    /// Size and rotation of a brush, or of the chosen copy.
    Size,
    Turn,
    Offset,
    Spacing,
    /// A stop of a width profile, left or right of the path.
    Width(usize, bool),
    Distance,
    /// Radius and rotation of the curl at the start or the end.
    Curl(usize),
    Center,
    Angle,
    Position,
    Tip,
    /// The chosen copy itself.
    Spot,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecorGrip {
    pub handle: DecorHandle,
    pub at: Point,
    /// Where a thin line to the grip starts.
    pub from: Point,
}
pub(super) struct Pull {
    handle: DecorHandle,
    item: Id,
    layer: usize,
    spot: Option<Spot>,
    from: Point,
    at: Point,
    /// The shape at the start, with a stop that the press added.
    source: Item,
}
pub(super) struct RampPull {
    item: Id,
    layer: usize,
    kind: RampKind,
    stop: usize,
    /// The curve at the start.
    ramp: Ramp,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpotParam {
    X,
    Y,
    ScaleX,
    ScaleY,
    Turn,
}
impl SpotParam {
    pub const ALL: [Self; 5] = [Self::X, Self::Y, Self::ScaleX, Self::ScaleY, Self::Turn];
    pub fn name(self) -> &'static str {
        match self {
            Self::X => "Shift X",
            Self::Y => "Shift Y",
            Self::ScaleX => "Scale X",
            Self::ScaleY => "Scale Y",
            Self::Turn => "Rotation",
        }
    }
    pub fn relative(self) -> bool {
        self != Self::Turn
    }
    /// The numbers at both ends of a slider.
    pub fn range(self) -> (f64, f64) {
        match self {
            Self::X | Self::Y => (-1., 1.),
            Self::ScaleX | Self::ScaleY => (0., 2.),
            Self::Turn => (-180., 180.),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum DecorEdit {
    Remove(usize),
    Toggle(usize),
    /// Towards the front, or towards the back.
    Move(usize, bool),
    Duplicate(usize),
    Color(usize, Option<u32>),
    /// Show or hide the path itself.
    Bare,
    Mode(usize, BrushMode),
    Side(usize, BrushSide),
    /// 0 for X, 1 for Y.
    Flip(usize, usize),
    Align(usize),
    Colors(usize),
    Fit(usize),
    Round(usize),
    /// Separate profiles for both sides, or the same again.
    Halves(usize),
    /// A curl at the start or the end.
    Curl(usize, usize),
    Swap(usize, usize),
    Tangent(usize),
    Inherit(usize),
    Mirror(usize, MirrorKind),
    Ramp(usize, RampKind, Ramp),
    /// Back to the number of a new ornament.
    Reset(usize, DecorParam),
    /// Copies stay as they are, but get places of their own.
    Attach(usize),
    RemoveStop(usize, u32),
    /// Forget everything that single copies do differently.
    ResetSpots(usize),
}
/// Changes of the chosen copy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpotEdit {
    Hide,
    Color(Option<u32>),
    Flip(usize),
    /// Use the artwork of the brush again.
    Relink,
    Reset,
    ResetParam(SpotParam),
}

const NONE: &str = "先に、フレーム以外の図形を選択してください";
const GONE: &str = "この装飾はもうありません";

impl Item {
    pub(super) fn spot_mut(&mut self, k: usize, slot: u32) -> Option<&mut Edit> {
        match &mut self.decor.as_mut()?.layers.get_mut(k)?.make {
            Make::Brush(b) => Some(b.edits.entry(slot).or_default()),
            _ => None,
        }
    }
    /// Copies without differences need no entry.
    pub(super) fn tidy_spots(&mut self, k: usize) {
        if let Some(l) = self.decor.as_mut().and_then(|d| d.layers.get_mut(k))
            && let Make::Brush(b) = &mut l.make
        {
            let plain = Edit::default();
            b.edits.retain(|_, e| *e != plain)
        }
    }
    pub(super) fn set_spot(&mut self, k: usize, slot: u32, param: SpotParam, v: f64) {
        if let Some(e) = self.spot_mut(k, slot).filter(|_| v.is_finite()) {
            let scale = |old: f64| {
                let v = v.abs().clamp(0.01, 100.);
                if old < 0. { -v } else { v }
            };
            match param {
                SpotParam::X => e.shift.x = v.clamp(-100., 100.),
                SpotParam::Y => e.shift.y = v.clamp(-100., 100.),
                SpotParam::ScaleX => e.scale.x = scale(e.scale.x),
                SpotParam::ScaleY => e.scale.y = scale(e.scale.y),
                SpotParam::Turn => e.turn = v.rem_euclid(360.),
            }
        }
        self.tidy_spots(k)
    }
}
impl Edit {
    pub fn get(&self, param: SpotParam) -> f64 {
        match param {
            SpotParam::X => self.shift.x,
            SpotParam::Y => self.shift.y,
            SpotParam::ScaleX => self.scale.x.abs(),
            SpotParam::ScaleY => self.scale.y.abs(),
            SpotParam::Turn => self.turn,
        }
    }
}
fn longest(rails: &[Rail]) -> Option<&Rail> {
    rails
        .iter()
        .max_by(|a, b| a.length().total_cmp(&b.length()))
}
impl Editor {
    /// The shape whose ornaments the inspector shows.
    pub fn decor_id(&self) -> Option<Id> {
        self.curve_id()
    }
    fn rails(&self, id: Id) -> Vec<Rail> {
        let mirrored = self.item(id).decor().is_some_and(|d| d.mirrored);
        Rail::all(self.eval(id).outline(), mirrored)
    }
    /// The ornament that is being edited.
    pub fn decor_layer(&self) -> Option<usize> {
        let c = self.chosen?;
        let count = self
            .item(self.decor_id().filter(|id| *id == c.item)?)
            .decor()?;
        (c.layer < count.layers.len()).then_some(c.layer)
    }
    pub fn choose_decor(&mut self, layer: Option<usize>) {
        self.cancel();
        self.chosen = self.decor_id().zip(layer).map(|(item, layer)| Chosen {
            item,
            layer,
            spot: None,
        })
    }
    /// The chosen copy of a brush.
    pub fn spot(&self) -> Option<&Spot> {
        let layer = self.decor_layer()?;
        let c = self.chosen?;
        let (slot, twin) = c.spot?;
        let all = &self.eval(c.item).decor.as_ref()?.spots;
        let here = |s: &&Spot| s.layer == layer && s.slot == slot;
        all.iter()
            .filter(here)
            .find(|s| s.twin == twin)
            .or_else(|| all.iter().find(here))
    }
    pub fn spot_edit(&self) -> Option<Edit> {
        let spot = self.spot()?;
        let brush = self.item(self.decor_id()?).decor()?.layers[spot.layer].brush()?;
        Some(brush.edits.get(&spot.slot).cloned().unwrap_or_default())
    }
    pub fn choose_spot(&mut self, spot: Option<(usize, u32, usize)>) {
        self.cancel();
        let Some(item) = self.decor_id() else { return };
        match spot {
            Some((layer, slot, twin)) => {
                self.chosen = Some(Chosen {
                    item,
                    layer,
                    spot: Some((slot, twin)),
                })
            }
            None => {
                if let Some(c) = &mut self.chosen {
                    c.spot = None
                }
            }
        }
    }
    /// The front copy of a brush at a point of the selected path.
    pub fn spot_at(&self, p: Point, z: f64) -> Option<(usize, u32, usize)> {
        use kurbo::{ParamCurveNearest, Shape};
        let d = self.eval(self.decor_id()?).decorated()?;
        let far = 4. / z;
        let piece = d.pieces.iter().rev().find(|v| {
            v.slot.is_some()
                && v.path.bounding_box().inflate(far, far).contains(p)
                && (v.path.winding(p) % 2 != 0
                    || v.path
                        .segments()
                        .any(|s| s.nearest(p, 0.01).distance_sq <= far * far))
        });
        if let Some(v) = piece {
            return Some((v.layer, v.slot?, v.twin));
        }
        // Hidden copies answer where they were.
        let hidden = d.spots.iter().filter(|s| s.hidden);
        hidden
            .filter(|s| s.anchor.distance(p) * z <= 8.)
            .map(|s| (s.layer, s.slot, s.twin))
            .next()
    }
    /// The ornament at a point of the selected path.
    pub fn decor_at(&self, p: Point, z: f64) -> Option<usize> {
        use kurbo::{ParamCurveNearest, Shape};
        let d = self.eval(self.decor_id()?).decorated()?;
        let far = 3. / z;
        let hit = |v: &&Piece| {
            v.path.bounding_box().inflate(far, far).contains(p)
                && (v.path.winding(p) % 2 != 0
                    || v.path
                        .segments()
                        .any(|s| s.nearest(p, 0.01).distance_sq <= far * far))
        };
        d.pieces.iter().rev().find(hit).map(|v| v.layer)
    }
    fn change_decor<T>(
        &mut self,
        ids: &[Id],
        change: impl Fn(&mut Item) -> Result<T, &'static str>,
    ) -> Result<(), &'static str> {
        if ids.is_empty() || ids.iter().any(|&id| self.item(id).kind.frame()) {
            return Err(NONE);
        }
        self.unsealed(ids)?;
        let before = self.state.clone();
        for &id in ids {
            let mut item = self.item(id).clone();
            if let Err(e) = change(&mut item) {
                self.state = before;
                return Err(e);
            }
            if item
                .decor
                .as_ref()
                .is_some_and(|d| d.layers.is_empty() && !d.mirrored)
            {
                item.decor = None
            }
            if !item.valid() {
                self.state = before;
                return Err("この設定にはできません");
            }
            *self.edit(id) = item
        }
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    /// Put an ornament in front of the others of all selected paths.
    pub fn add_decor(&mut self, make: Make) -> Result<(), &'static str> {
        self.cancel();
        let ids = self.state.selection.clone();
        self.change_decor(&ids, |i| {
            let bare_line = i.fill.is_none();
            let d = i.decor.get_or_insert_default();
            if d.layers.len() >= Decor::MANY {
                return Err("装飾は1つのパスに24個までです");
            }
            // Symmetry belongs to everything, so it stays last.
            let last = d
                .layers
                .iter()
                .rposition(|l| !matches!(l.make, Make::Symmetry(_)))
                .map_or(0, |k| k + 1);
            let at = if matches!(make, Make::Symmetry(_)) {
                d.layers.len()
            } else {
                last
            };
            // A line with a width of its own replaces the plain one.
            if matches!(make, Make::Width(_)) && d.layers.is_empty() && bare_line {
                d.bare = true
            }
            d.layers.insert(at, DecorLayer::new(make.clone()));
            Ok(())
        })?;
        if let Some(id) = self.decor_id() {
            let layers = self.item(id).decor().map_or(&[][..], |d| &d.layers);
            let symmetry = |l: &DecorLayer| matches!(l.make, Make::Symmetry(_));
            let k = if matches!(make, Make::Symmetry(_)) {
                layers.len().checked_sub(1)
            } else {
                layers.iter().rposition(|l| !symmetry(l))
            };
            self.choose_decor(k)
        }
        Ok(())
    }
    /// The number under which this document knows a brush.
    fn adopt(&mut self, brush: &Arc<Brush>) -> Id {
        let one = Brushes::from([(0, brush.clone())]);
        self.state.doc.adopt_brushes(&one)[&0]
    }
    /// Place a brush along all selected paths.
    pub fn add_brush(&mut self, brush: &Arc<Brush>) -> Result<(), &'static str> {
        self.cancel();
        if self.selected().is_empty() {
            return Err("先に、装飾するパスを選択してください");
        }
        let before = self.state.doc.clone();
        let id = self.adopt(brush);
        let plan = brush.plan;
        let make = Make::Brush(Box::new(CurveBrush {
            brush: id,
            mode: plan.mode,
            size: plan.size,
            spacing: plan.size * plan.spacing,
            side: plan.side,
            colors: plan.colors,
            ..Default::default()
        }));
        let kept = std::mem::replace(&mut self.state.doc, before);
        self.with_brushes(kept, |e| e.add_decor(make))
    }
    /// Use another brush for an ornament. Everything else stays.
    pub fn swap_brush(&mut self, layer: usize, brush: &Arc<Brush>) -> Result<(), &'static str> {
        self.cancel();
        let ids: Vec<_> = self.decor_id().into_iter().collect();
        let before = self.state.doc.clone();
        let id = self.adopt(brush);
        let colors = brush.plan.colors;
        let kept = std::mem::replace(&mut self.state.doc, before);
        self.with_brushes(kept, |e| {
            e.change_decor(&ids, |i| {
                let layers = i.decor.as_mut().map(|d| &mut d.layers);
                match layers.and_then(|l| l.get_mut(layer)).map(|l| &mut l.make) {
                    Some(Make::Brush(b)) => {
                        b.brush = id;
                        b.colors = colors;
                        // Artwork of single copies belongs to the old brush.
                        for e in b.edits.values_mut() {
                            e.shape = None
                        }
                        b.edits.retain(|_, e| *e != Edit::default());
                        Ok(())
                    }
                    _ => Err(GONE),
                }
            })
        })
    }
    /// One entry in the history for new brushes together with their use.
    fn with_brushes(
        &mut self,
        doc: Document,
        run: impl FnOnce(&mut Self) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        let old = self.state.clone();
        let (undo, redo) = (self.undo.len(), self.redo.clone());
        self.state.doc = doc;
        let result = run(self);
        if result.is_err() || self.state.rev == old.rev {
            self.state = old;
            self.redo = redo;
            self.rebuild()
        } else if self.undo.len() > undo || self.undo.len() >= 100 {
            *self.undo.last_mut().unwrap() = old
        }
        result
    }
    pub fn edit_decor(&mut self, edit: DecorEdit) -> Result<(), &'static str> {
        self.cancel();
        use DecorEdit as E;
        let ids: Vec<_> = self.decor_id().into_iter().collect();
        let mut place = self.decor_layer();
        let spots = match edit {
            // The present places, before the ramps and the range are gone.
            E::Attach(k) => ids.first().map(|&id| self.loose(id, k)),
            _ => None,
        };
        let work = |i: &mut Item| {
            let ink = i.ink();
            let d = i.decor.as_mut().ok_or(GONE)?;
            let count = d.layers.len();
            let symmetry = |l: &DecorLayer| matches!(l.make, Make::Symmetry(_));
            match edit {
                E::Bare => {
                    d.bare = !d.bare;
                    return Ok(());
                }
                E::Remove(k) if k < count => {
                    d.layers.remove(k);
                    // Nothing would show any more.
                    if d.layers.is_empty() {
                        d.bare = false
                    }
                    return Ok(());
                }
                E::Move(k, front) if k < count => {
                    let to = if front { k + 1 } else { k.wrapping_sub(1) };
                    if to >= count || symmetry(&d.layers[k]) != symmetry(&d.layers[to]) {
                        return Err("これ以上は動かせません");
                    }
                    d.layers.swap(k, to);
                    return Ok(());
                }
                E::Duplicate(k) if k < count => {
                    if count >= Decor::MANY {
                        return Err("装飾は1つのパスに24個までです");
                    }
                    d.layers.insert(k + 1, d.layers[k].clone());
                    return Ok(());
                }
                _ => (),
            }
            let k = match edit {
                E::Toggle(k)
                | E::Color(k, _)
                | E::Mode(k, _)
                | E::Side(k, _)
                | E::Flip(k, _)
                | E::Align(k)
                | E::Colors(k)
                | E::Fit(k)
                | E::Round(k)
                | E::Halves(k)
                | E::Curl(k, _)
                | E::Swap(k, _)
                | E::Tangent(k)
                | E::Inherit(k)
                | E::Mirror(k, _)
                | E::Ramp(k, ..)
                | E::Reset(k, _)
                | E::Attach(k)
                | E::RemoveStop(k, _)
                | E::ResetSpots(k) => k,
                _ => return Err(GONE),
            };
            let l = d.layers.get_mut(k).ok_or(GONE)?;
            match (&edit, &mut l.make) {
                (E::Toggle(_), _) => l.hidden = !l.hidden,
                (E::Color(_, c), _) => {
                    l.color = c.filter(|c| *c != ink);
                    // A chosen color wins over the colors of the artwork.
                    match &mut l.make {
                        Make::Brush(b) if c.is_some() => b.colors = false,
                        Make::Branch(b) if c.is_some() => b.colors = false,
                        _ => (),
                    }
                }
                (E::Mode(_, m), Make::Brush(b)) => {
                    b.mode = *m;
                    if *m == BrushMode::Attach && b.stops.is_empty() {
                        b.stops = [0., 0.5, 1.]
                            .into_iter()
                            .zip(0..)
                            .map(|(t, id)| SpotStop { id, contour: 0, t })
                            .collect()
                    }
                }
                (E::Attach(_), Make::Brush(b)) => {
                    let (stops, edits) = spots.clone().ok_or(GONE)?;
                    b.mode = BrushMode::Attach;
                    (b.stops, b.edits) = (stops, edits)
                }
                (E::RemoveStop(_, id), Make::Brush(b)) => {
                    b.stops.retain(|s| s.id != *id);
                    b.edits.retain(|n, _| n & ((1 << 20) - 1) >> 1 != *id)
                }
                (E::ResetSpots(_), Make::Brush(b)) => b.edits.clear(),
                (E::Side(_, s), Make::Brush(b)) => b.side = *s,
                (E::Side(_, s), Make::Offset(o)) => o.side = *s,
                (E::Side(_, s), Make::Branch(b)) => b.side = *s,
                (E::Flip(_, n @ 0..=1), Make::Brush(b)) => b.flip[*n] = !b.flip[*n],
                (E::Align(_), Make::Brush(b)) => b.align = !b.align,
                (E::Colors(_), Make::Brush(b)) => b.colors = !b.colors,
                (E::Colors(_), Make::Branch(b)) => b.colors = !b.colors,
                (E::Fit(_), Make::Brush(b)) => b.fit = !b.fit,
                (E::Round(_), Make::Width(w)) => w.round = !w.round,
                (E::Halves(_), Make::Width(w)) => {
                    w.right = match w.right {
                        Some(_) => None,
                        None => Some(w.shape.clone()),
                    }
                }
                (E::Curl(_, n @ 0..=1), Make::Spiral(s)) => s.ends[*n].on = !s.ends[*n].on,
                (E::Swap(_, n @ 0..=1), Make::Spiral(s)) => s.ends[*n].flip = !s.ends[*n].flip,
                (E::Tangent(_), Make::Branch(b)) => b.tangent = !b.tangent,
                (E::Inherit(_), Make::Branch(b)) => b.inherit = !b.inherit,
                (E::Mirror(_, m), Make::Symmetry(s)) => s.kind = *m,
                (E::Ramp(_, kind, ramp), _) => l.put_ramp(*kind, ramp.clone()),
                (E::Reset(_, p), _) => l.set(*p, l.home(*p)),
                _ => return Err(GONE),
            }
            Ok(())
        };
        self.change_decor(&ids, work)?;
        place = place.and_then(|p| match edit {
            E::Remove(k) if p == k => None,
            E::Remove(k) if p > k => Some(p - 1),
            E::Move(k, front) if p == k => Some(if front { k + 1 } else { k - 1 }),
            E::Move(k, true) if p == k + 1 => Some(k),
            E::Move(k, false) if p + 1 == k => Some(k),
            E::Duplicate(k) if p == k => Some(k + 1),
            E::Duplicate(k) if p > k => Some(p + 1),
            _ => Some(p),
        });
        if place != self.decor_layer() || matches!(edit, E::Mode(..) | E::Attach(_)) {
            self.choose_decor(place)
        }
        Ok(())
    }
    /// The places of all copies of a brush, as stops with the same differences.
    fn loose(&self, id: Id, k: usize) -> (Vec<SpotStop>, std::collections::BTreeMap<u32, Edit>) {
        let (mut stops, mut edits) = (vec![], std::collections::BTreeMap::new());
        let Some(b) = self
            .item(id)
            .decor()
            .and_then(|d| d.layers.get(k)?.brush().cloned())
        else {
            return (stops, edits);
        };
        let rails = self.rails(id);
        let mut last = None;
        for s in b.slots(&rails) {
            // Both sides of one place share a stop.
            let place = s.number >> 1;
            if last != Some(place) {
                if stops.len() >= 500 {
                    break;
                }
                let t = (s.s / rails[s.rail].length()).clamp(0., 1.);
                stops.push(SpotStop {
                    id: stops.len() as u32,
                    contour: s.rail as u32,
                    t,
                });
                last = Some(place)
            }
            if let Some(e) = b.edits.get(&s.number) {
                let stop = stops.len() as u32 - 1;
                edits.insert(CurveBrush::number(s.rail, stop, s.right), e.clone());
            }
        }
        (stops, edits)
    }
    pub fn edit_spot(&mut self, edit: SpotEdit) -> Result<(), &'static str> {
        self.cancel();
        let (k, slot) = self
            .spot()
            .map(|s| (s.layer, s.slot))
            .ok_or("先に、ブラシのコピーを1つ選択してください")?;
        let ids: Vec<_> = self.decor_id().into_iter().collect();
        self.change_decor(&ids, |i| {
            let e = i.spot_mut(k, slot).ok_or(GONE)?;
            match edit {
                SpotEdit::Hide => e.hidden = !e.hidden,
                SpotEdit::Color(c) => e.color = c,
                SpotEdit::Flip(0) => e.scale.x = -e.scale.x,
                SpotEdit::Flip(_) => e.scale.y = -e.scale.y,
                SpotEdit::Relink => e.shape = None,
                SpotEdit::Reset => *e = Edit::default(),
                SpotEdit::ResetParam(p) => match p {
                    SpotParam::X => e.shift.x = 0.,
                    SpotParam::Y => e.shift.y = 0.,
                    SpotParam::ScaleX => e.scale.x = 1.,
                    SpotParam::ScaleY => e.scale.y = 1.,
                    SpotParam::Turn => e.turn = 0.,
                },
            }
            i.tidy_spots(k);
            Ok(())
        })
    }
    /// Remove the chosen copy: its stop, or its paint where copies are counted.
    pub fn remove_spot(&mut self) -> bool {
        let Some((k, slot)) = self.spot().map(|s| (s.layer, s.slot)) else {
            return false;
        };
        let attached = self.decor_id().is_some_and(|id| {
            let l = self.item(id).decor().and_then(|d| d.layers.get(k));
            l.and_then(DecorLayer::brush)
                .is_some_and(|b| b.mode == BrushMode::Attach)
        });
        let done = if attached {
            let id = (slot & ((1 << 20) - 1)) >> 1;
            self.edit_decor(DecorEdit::RemoveStop(k, id)).is_ok()
        } else {
            self.edit_spot(SpotEdit::Hide).is_ok()
        };
        self.choose_spot(None);
        done
    }

    /// Mirror lines and centers of the selected path, with their ornament.
    pub fn decor_axes(&self) -> Vec<(usize, Point, Vec<Vec2>)> {
        let Some(id) = self.decor_id() else {
            return vec![];
        };
        let to = crate::deform::unit(self.eval(id).rect);
        let all = self.item(id).decor().map(Decor::symmetries);
        all.into_iter()
            .flatten()
            .map(|(k, s)| {
                let ways = s.lines().into_iter();
                let ways = ways.map(|a| Vec2::from_angle(a.to_radians())).collect();
                (k, to * s.at, ways)
            })
            .collect()
    }
    /// The grips of the ornament that is being edited.
    pub fn decor_grips(&self, z: f64) -> Vec<DecorGrip> {
        self.grips_of(z).unwrap_or_default()
    }
    fn grips_of(&self, z: f64) -> Option<Vec<DecorGrip>> {
        let (id, k) = (self.decor_id()?, self.decor_layer()?);
        if self.hidden(id) {
            return None;
        }
        let layer = &self.item(id).decor()?.layers[k];
        let rails = self.rails(id);
        let rail = longest(&rails)?;
        let whole = rail.length();
        let mut out = Vec::new();
        let mut add = |handle, at: Point, from: Point| out.push(DecorGrip { handle, at, from });
        if let Some(spot) = self.spot() {
            // One copy: its size and rotation, while its body moves it.
            let turn = spot.tip + away(spot) * (22. / z);
            add(DecorHandle::Size, spot.tip, spot.anchor);
            add(DecorHandle::Turn, turn, spot.tip);
            return Some(out);
        }
        // The last value is the room that other grips take at the two ends.
        type Add<'a> = &'a mut dyn FnMut(DecorHandle, Point, Point);
        let range = |add: Add, range: [f64; 2], room: [f64; 2]| {
            let ring = rail.closed();
            for (handle, t, sign, room) in [
                (DecorHandle::Start, range[0], 1., room[0]),
                (DecorHandle::End, range[1], -1., room[1]),
            ] {
                // Both would sit on one spot of a closed path.
                let nudge = if ring { sign * 9. / z } else { 0. };
                let c = rail.sample(t * whole + nudge);
                add(handle, c.position + c.normal * (16. / z + room), c.position)
            }
        };
        match &layer.make {
            Make::Width(l) => {
                let right = l.right.as_ref().unwrap_or(&l.shape);
                let room = [0., 1.].map(|t| l.width * 0.5 * right.at(t) + 5. / z);
                range(&mut add, l.range, room);
                let [from, to] = l.range.map(|v| v * whole);
                for right in [false, true] {
                    let ramp = match &l.right {
                        Some(r) if right => r,
                        _ => &l.shape,
                    };
                    for (j, s) in ramp.stops.iter().enumerate() {
                        let c = rail.beside(from + (to - from) * s.t, s.t >= 1.);
                        let side = if right { 1. } else { -1. };
                        let out = l.width * 0.5 * s.v;
                        // The grips stay apart where the line is thin.
                        let out = (out + 5. / z) * side;
                        add(
                            DecorHandle::Width(j, right),
                            c.position + c.normal * out,
                            c.position,
                        )
                    }
                }
            }
            Make::Offset(l) => {
                range(&mut add, l.range, [0.; 2]);
                let mid = (l.range[0] + l.range[1]) * 0.5;
                let c = rail.sample(mid * whole);
                let side = if l.side == BrushSide::Right { 1. } else { -1. };
                let out = l.distance * l.shape.at(0.5) * side;
                add(
                    DecorHandle::Distance,
                    c.position + c.normal * out,
                    c.position,
                )
            }
            Make::Spiral(l) => {
                for rail in rails.iter().filter(|r| !r.closed()).take(1) {
                    for (n, e) in l.ends.iter().enumerate().filter(|(_, e)| e.on) {
                        let (_, at) = Spiral::center(rail, n == 1, e);
                        let t = std::f64::consts::PI.min(e.turns * std::f64::consts::TAU);
                        add(DecorHandle::Curl(n), at(t).0, at(0.).0)
                    }
                }
            }
            Make::Brush(b) => {
                if b.mode != BrushMode::Attach {
                    range(&mut add, b.range, [0.; 2])
                }
                let shown = self.eval(id).decor.as_ref()?;
                let mut own = shown.spots.iter().filter(|s| s.layer == k && s.twin == 0);
                if let Some(first) = own.next() {
                    add(DecorHandle::Size, first.tip, first.anchor);
                    if !b.mode.whole() {
                        let turn = first.tip + away(first) * (22. / z);
                        add(DecorHandle::Turn, turn, first.tip)
                    }
                    add(DecorHandle::Offset, first.anchor, first.anchor);
                    if matches!(b.mode, BrushMode::Repeat | BrushMode::Bend)
                        && let Some(next) = own.find(|s| s.slot >> 1 != first.slot >> 1)
                    {
                        let (s, _) = rail.nearest(next.frame * Point::ORIGIN);
                        let c = rail.sample(s);
                        add(DecorHandle::Spacing, c.position, c.position)
                    }
                }
            }
            Make::Branch(b) => {
                if b.count > 1 {
                    range(&mut add, [b.at, b.end], [0.; 2])
                }
                let c = rail.sample(b.at * whole);
                if b.count == 1 {
                    add(DecorHandle::Position, c.position, c.position)
                }
                add(DecorHandle::Tip, self.branch_tip(id, b, &c)?, c.position)
            }
            Make::Symmetry(s) => {
                let at = crate::deform::unit(self.eval(id).rect) * s.at;
                add(DecorHandle::Center, at, at);
                if let Some(a) = s.lines().first() {
                    let way = Vec2::from_angle(a.to_radians());
                    add(DecorHandle::Angle, at + way * (72. / z), at)
                }
            }
        }
        Some(out)
    }
    /// The end of the first branch.
    fn branch_tip(&self, _id: Id, b: &Branch, c: &CurveSample) -> Option<Point> {
        let child = b.child();
        let path = child
            .kind
            .path_with_corners(child.rect, &child.corner_overrides);
        let rail = Rail::all(&path, false).into_iter().next()?;
        let root = rail.sample(0.).position;
        let points = (0..=24).map(|j| rail.sample(rail.length() * f64::from(j) / 24.).position);
        let far = points.max_by(|a, b| a.distance(root).total_cmp(&b.distance(root)))?;
        let right = b.side.sides(0)[0];
        Some(b.place(c, right) * (far - root).to_point())
    }
    pub fn decor_grip_at(&self, p: Point, z: f64) -> Option<DecorGrip> {
        // Grips that were drawn last lie on top.
        self.decor_grips(z)
            .into_iter()
            .rev()
            .filter(|g| g.at.distance(p) * z <= 8.)
            .min_by(|a, b| a.at.distance(p).total_cmp(&b.at.distance(p)))
    }
    /// Start to pull a grip.
    pub fn press_decor(&mut self, p: Point, z: f64) -> Option<DecorHandle> {
        if self.dragging() {
            return None;
        }
        let g = self.decor_grip_at(p, z)?;
        self.begin_pull(p, z, g)
    }
    fn begin_pull(&mut self, p: Point, z: f64, g: DecorGrip) -> Option<DecorHandle> {
        let (item, layer) = (self.decor_id()?, self.decor_layer()?);
        self.unsealed(&[item]).ok()?;
        let pull = Pull {
            handle: g.handle,
            item,
            layer,
            spot: self.spot().cloned(),
            from: g.from,
            at: g.at,
            source: self.item(item).clone(),
        };
        self.begin(p, Gesture::Decor(Box::new(pull)), self.state.clone());
        if g.handle == DecorHandle::Center {
            let magnets = snap::Magnets::collect(self, z, false);
            if let Some(d) = &mut self.drag {
                d.magnets = magnets
            }
        }
        Some(g.handle)
    }
    /// Choose the copy at a point and start to move it.
    pub fn press_spot(&mut self, p: Point, z: f64) -> bool {
        if self.dragging() {
            return false;
        }
        let Some(found) = self.spot_at(p, z) else {
            return false;
        };
        self.choose_spot(Some(found));
        let Some(at) = self.spot().map(|s| s.anchor) else {
            return false;
        };
        let handle = DecorHandle::Spot;
        let grip = DecorGrip {
            handle,
            at,
            from: at,
        };
        self.begin_pull(p, z, grip);
        true
    }
    /// Add something where the path was pressed: a copy at a place of its own, or
    /// a stop of the width. It moves on with the pointer.
    pub fn press_rail(&mut self, p: Point, z: f64) -> bool {
        if self.dragging() {
            return false;
        }
        let (Some(id), Some(k)) = (self.decor_id(), self.decor_layer()) else {
            return false;
        };
        if self.unsealed(&[id]).is_err() {
            return false;
        }
        let rails = self.rails(id);
        let near = rails
            .iter()
            .enumerate()
            .map(|(k, r)| (k, r.nearest(p)))
            .min_by(|a, b| a.1.1.total_cmp(&b.1.1));
        let Some((contour, (s, away))) = near else {
            return false;
        };
        let t = (s / rails[contour].length()).clamp(0., 1.);
        let before = self.state.clone();
        let mut item = self.item(id).clone();
        let Some(layer) = item.decor.as_mut().and_then(|d| d.layers.get_mut(k)) else {
            return false;
        };
        let handle = match &mut layer.make {
            Make::Brush(b) if b.mode == BrushMode::Attach && away * z <= 8. => {
                if b.stops.len() >= 500 {
                    return false;
                }
                let id = b.stops.iter().map(|s| s.id + 1).max().unwrap_or(0);
                b.stops.push(SpotStop {
                    id,
                    contour: contour as u32,
                    t,
                });
                let right = b.side.sides(id)[0];
                Some(CurveBrush::number(contour, id, right))
            }
            Make::Width(l) => {
                let [from, to] = l.range;
                let reach = l.width * 0.5 + 5. / z;
                if away > reach || t <= from || t >= to || to - from < 1e-9 {
                    return false;
                }
                let u = (t - from) / (to - from);
                if let Some(r) = &mut l.right {
                    // Both sides are split, so that they stay alike.
                    r.split(u);
                }
                match l.shape.split(u) {
                    Some(_) => None,
                    None => return false,
                }
            }
            _ => return false,
        };
        if !item.valid() {
            return false;
        }
        *self.edit(id) = item;
        self.index.update(&self.state.doc, id);
        self.index.refresh_effects(&self.state.doc);
        let grip = match handle {
            Some(slot) => {
                self.chosen = Some(Chosen {
                    item: id,
                    layer: k,
                    spot: Some((slot, 0)),
                });
                self.spot().map(|s| DecorGrip {
                    handle: DecorHandle::Spot,
                    at: s.anchor,
                    from: s.anchor,
                })
            }
            None => {
                let grips = self.decor_grips(z).into_iter();
                grips
                    .filter(|g| matches!(g.handle, DecorHandle::Width(..)))
                    .min_by(|a, b| a.at.distance(p).total_cmp(&b.at.distance(p)))
            }
        };
        let Some(grip) = grip else {
            self.state = before;
            self.rebuild();
            return false;
        };
        self.begin_pull(p, z, grip);
        // The new stop belongs to the drag. Escape takes it back as well.
        if let Some(d) = &mut self.drag {
            d.before = before
        }
        true
    }
    pub fn pulling_decor(&self) -> Option<DecorHandle> {
        match self.drag.as_ref().map(|d| &d.mode) {
            Some(Gesture::Decor(p)) => Some(p.handle),
            _ => None,
        }
    }
    pub(super) fn drag_decor(
        &mut self,
        d: &mut Drag,
        p: Point,
        shift: bool,
        grid: f64,
        bypass: bool,
    ) {
        let start = d.start;
        let Gesture::Decor(pull) = &d.mode else {
            return;
        };
        let mut item = pull.source.clone();
        let delta = p - start;
        if delta == Vec2::ZERO {
            let id = pull.item;
            self.put_decorated(id, item);
            return;
        }
        let rails = self.rails(pull.item);
        let Some(rail) = longest(&rails) else { return };
        let whole = rail.length();
        let to = pull.at + delta;
        let layers = item.decor.as_ref().map(|d| &d.layers);
        let Some(mut l) = layers.and_then(|l| l.get(pull.layer)).cloned() else {
            return;
        };
        let ratio = |a: Point| {
            let old = (pull.at - a).hypot().max(1e-9);
            ((to - a).hypot() / old).max(0.01)
        };
        let turned = |a: Point| {
            let (u, v) = (pull.at - a, to - a);
            u.cross(v).atan2(u.dot(v)).to_degrees()
        };
        let step = |v: f64| if shift { (v / 15.).round() * 15. } else { v };
        let place = |q: Point| (rail.nearest(q).0 / whole).clamp(0., 1.);
        let mut spot_change = None;
        match (pull.handle, &pull.spot) {
            (DecorHandle::Spot, Some(s)) => {
                let attached = matches!(&l.make, Make::Brush(b) if b.mode == BrushMode::Attach);
                if attached && !shift {
                    // Follow the pointer along the path, seen from the original.
                    let twins = &self.eval(pull.item).decor.as_ref().unwrap().twins;
                    let back = match s.twin.checked_sub(1).and_then(|t| twins.get(t)) {
                        Some(m) => m.inverse(),
                        None => Affine::IDENTITY,
                    };
                    let contour = (s.slot >> 20) as usize;
                    let foot = s.frame * Point::ORIGIN;
                    if let Some(rail) = rails.get(contour)
                        && let Make::Brush(b) = &mut l.make
                    {
                        let t = rail.nearest(back * (foot + delta)).0 / rail.length();
                        let id = (s.slot & ((1 << 20) - 1)) >> 1;
                        if let Some(stop) = b.stops.iter_mut().find(|v| v.id == id) {
                            stop.t = t.clamp(0., 1.)
                        }
                    }
                } else {
                    let back = s.frame.inverse();
                    let mut by = back * delta.to_point() - back * Point::ORIGIN;
                    if shift {
                        if by.x.abs() > by.y.abs() {
                            by.y = 0.
                        } else {
                            by.x = 0.
                        }
                    }
                    spot_change = Some((s.slot, by, 1., 0.))
                }
            }
            (DecorHandle::Size, Some(s)) => {
                spot_change = Some((s.slot, Vec2::ZERO, ratio(s.anchor), 0.))
            }
            (DecorHandle::Turn, Some(s)) => {
                let flip = s.frame.determinant().signum();
                spot_change = Some((s.slot, Vec2::ZERO, 1., turned(s.anchor) * flip))
            }
            (DecorHandle::Start, _) => {
                let t = place(to - (pull.at - pull.from));
                l.set(DecorParam::Start, t)
            }
            (DecorHandle::End, _) => {
                let mut t = place(to - (pull.at - pull.from));
                // The end of a ring is its start.
                if rail.closed() && t < 0.02 {
                    t = 1.
                }
                l.set(DecorParam::End, t)
            }
            (DecorHandle::Position, _) => l.set(DecorParam::Position, place(to)),
            (DecorHandle::Size, None) => {
                let size = l.get(DecorParam::Size).unwrap_or(1.) * ratio(pull.from);
                l.set(DecorParam::Size, size)
            }
            (DecorHandle::Turn, None) => {
                // The grip lies on a line from the anchor point through the tip.
                let first = self.first_spot(pull.item, pull.layer);
                let Some((a, flip)) = first else { return };
                let v = l.get(DecorParam::Rotation).unwrap_or(0.) + turned(a) * flip;
                l.set(DecorParam::Rotation, step(v))
            }
            (DecorHandle::Offset, _) => {
                let first = self.eval(pull.item).decor.as_ref();
                let first = first.and_then(|d| {
                    let mut all = d.spots.iter();
                    all.find(|s| s.layer == pull.layer && s.twin == 0).cloned()
                });
                let Some(first) = first else { return };
                let back = first.frame.inverse();
                let by = back * delta.to_point() - back * Point::ORIGIN;
                let v = l.get(DecorParam::Offset).unwrap_or(0.) - by.y;
                l.set(DecorParam::Offset, v)
            }
            (DecorHandle::Spacing, _) => {
                if let Make::Brush(b) = &l.make {
                    let first = b.range[0] * whole + b.phase * b.spacing;
                    let s = rail.nearest(to).0;
                    let gap = (s - first).max(whole * 1e-3);
                    let gap = if b.mode == BrushMode::Bend {
                        // Bent copies start half a step into the range.
                        gap / 1.5
                    } else {
                        gap
                    };
                    l.set(DecorParam::Spacing, gap)
                }
            }
            (DecorHandle::Distance, _) => {
                let way = pull.at - pull.from;
                if let Make::Offset(o) = &l.make {
                    let mid = (o.range[0] + o.range[1]) * 0.5;
                    let c = rail.sample(mid * whole);
                    let side = if o.side == BrushSide::Right { 1. } else { -1. };
                    let scale = o.shape.at(0.5).max(0.05);
                    let v = (way + delta).dot(c.normal * side) / scale;
                    l.set(DecorParam::Distance, v)
                }
            }
            (DecorHandle::Curl(n), _) => {
                if let Make::Spiral(s) = &mut l.make {
                    let e = &mut s.ends[n];
                    e.radius = (e.radius * ratio(pull.from)).clamp(0.1, 1e5);
                    let c = rail.sample(0.);
                    let right = c.normal.dot(Vec2::new(-c.tangent.y, c.tangent.x)) > 0.;
                    let sign = if right != e.flip { 1. } else { -1. };
                    if !shift {
                        let v = e.turn + turned(pull.from) * sign;
                        e.turn = (v + 180.).rem_euclid(360.) - 180.
                    }
                }
            }
            (DecorHandle::Width(j, right), _) => {
                if let Make::Width(w) = &mut l.make {
                    let [a, b] = w.range.map(|v| v * whole);
                    let ramp = match &mut w.right {
                        Some(r) if right => r,
                        _ => &mut w.shape,
                    };
                    let Some(&stop) = ramp.stops.get(j) else {
                        return;
                    };
                    let (s, _) = rail.nearest(to);
                    let end = j == 0 && stop.t == 0. || j + 1 == ramp.stops.len() && stop.t == 1.;
                    let t = if end {
                        stop.t
                    } else {
                        ((s - a) / (b - a).max(1e-9)).clamp(0., 1.)
                    };
                    let c = rail.beside(a + (b - a) * t, t >= 1.);
                    let old = (pull.at - pull.from).dot(c.normal).abs();
                    let gap = (old - w.width * 0.5 * stop.v).max(0.);
                    let side = if right { 1. } else { -1. };
                    let out = (to - c.position).dot(c.normal) * side - gap;
                    let v = out / (w.width * 0.5).max(1e-6);
                    let v = if shift { (v * 10.).round() / 10. } else { v };
                    *ramp = ramp.moved(j, t, v)
                }
            }
            (DecorHandle::Tip, _) => {
                if let Make::Branch(b) = &mut l.make {
                    let c = rail.sample(b.at * whole);
                    let right = b.side.sides(0)[0];
                    let flip = b.place(&c, right).determinant().signum();
                    b.size = (b.size * ratio(pull.from)).clamp(0.01, 100.);
                    let v = step(b.angle - turned(pull.from) * flip);
                    b.angle = (v + 180.).rem_euclid(360.) - 180.
                }
            }
            (DecorHandle::Center, _) => {
                let snapped = if self.snap && !bypass && grid > 0. {
                    Point::new((to.x / grid).round() * grid, (to.y / grid).round() * grid)
                } else {
                    to
                };
                let by = d
                    .magnets
                    .adjust(&[pull.at], delta, snapped - pull.at, shift, bypass);
                if let Make::Symmetry(s) = &mut l.make {
                    let unit = crate::deform::unit(self.eval(pull.item).rect);
                    s.at = unit.inverse() * (pull.at + by)
                }
            }
            (DecorHandle::Angle, _) => {
                let v = l.get(DecorParam::Angle).unwrap_or(0.) + turned(pull.from);
                l.set(DecorParam::Angle, step(v))
            }
            (DecorHandle::Spot, None) => return,
        }
        let Some(decor) = &mut item.decor else { return };
        decor.layers[pull.layer] = l;
        if let Some((slot, by, scale, turn)) = spot_change {
            let size = decor.layers[pull.layer].brush().map_or(1., |b| b.size);
            if let Some(e) = item.spot_mut(pull.layer, slot) {
                e.shift += by / size;
                for v in [&mut e.scale.x, &mut e.scale.y] {
                    *v = v.signum() * (v.abs() * scale).clamp(0.01, 100.)
                }
                if turn != 0. {
                    e.turn = step(e.turn + turn).rem_euclid(360.)
                }
            }
            item.tidy_spots(pull.layer)
        }
        let id = pull.item;
        self.put_decorated(id, item)
    }
    fn put_decorated(&mut self, id: Id, item: Item) {
        if !item.valid() {
            return;
        }
        *self.edit(id) = item;
        self.index.update(&self.state.doc, id);
        if self.derived(id) {
            self.index.refresh_effects(&self.state.doc)
        }
    }
    fn first_spot(&self, id: Id, layer: usize) -> Option<(Point, f64)> {
        let d = self.eval(id).decor.as_ref()?;
        let s = d.spots.iter().find(|s| s.layer == layer && s.twin == 0)?;
        Some((s.anchor, s.frame.determinant().signum()))
    }

    /// Start to pull a stop of a curve, or a new one. Places are given with the
    /// part of the length and the value.
    pub fn press_ramp(&mut self, layer: usize, kind: RampKind, stop: Option<usize>, at: Point) {
        self.cancel();
        let Some(id) = self.decor_id() else { return };
        if self.unsealed(&[id]).is_err() {
            return;
        }
        let ramp = self
            .item(id)
            .decor()
            .and_then(|d| d.layers.get(layer)?.ramp(kind).cloned());
        let Some(mut ramp) = ramp else { return };
        let before = self.state.clone();
        if ramp.stops.is_empty() {
            ramp = Ramp::default()
        }
        let stop = match stop.filter(|k| *k < ramp.stops.len()) {
            Some(k) => k,
            None => {
                let Some(k) = ramp.split(at.x.clamp(0., 1.)) else {
                    return;
                };
                let mut item = self.item(id).clone();
                let layers = item.decor.as_mut().map(|d| &mut d.layers);
                if let Some(l) = layers.and_then(|l| l.get_mut(layer)) {
                    l.put_ramp(kind, ramp.clone())
                }
                self.put_decorated(id, item);
                k
            }
        };
        let pull = RampPull {
            item: id,
            layer,
            kind,
            stop,
            ramp,
        };
        self.begin(at, Gesture::Ramp(pull), before)
    }
    pub(super) fn drag_ramp(&mut self, pull: &RampPull, by: Vec2) {
        let mut item = self.item(pull.item).clone();
        let layers = item.decor.as_mut().map(|d| &mut d.layers);
        let Some(l) = layers.and_then(|l| l.get_mut(pull.layer)) else {
            return;
        };
        let (stop, all) = (pull.stop, &pull.ramp.stops);
        let s = all[stop];
        let end = stop == 0 && s.t == 0. || stop + 1 == all.len() && s.t == 1.;
        let t = if end { s.t } else { s.t + by.x };
        l.put_ramp(pull.kind, pull.ramp.moved(stop, t, s.v + by.y));
        self.put_decorated(pull.item, item)
    }
    /// The stop of a curve that is being pulled.
    pub fn pulling_ramp(&self) -> Option<(usize, RampKind, usize)> {
        match self.drag.as_ref().map(|d| &d.mode) {
            Some(Gesture::Ramp(p)) => Some((p.layer, p.kind, p.stop)),
            _ => None,
        }
    }
    /// Take a stop out of a curve. The ends stay.
    pub fn remove_ramp_stop(&mut self, layer: usize, kind: RampKind, stop: usize) {
        let ramp = self.decor_id().and_then(|id| {
            let l = self.item(id).decor()?.layers.get(layer)?;
            l.ramp(kind).cloned()
        });
        if let Some(mut ramp) = ramp
            && stop > 0
            && stop + 1 < ramp.stops.len()
        {
            ramp.stops.remove(stop);
            let _ = self.edit_decor(DecorEdit::Ramp(layer, kind, ramp));
        }
    }

    /// Turn ornaments into ordinary shapes with editable curves. The path stays
    /// beside them, hidden if it was only a guide.
    pub fn expand_decor(&mut self) -> Result<usize, &'static str> {
        self.cancel();
        let ids: Vec<Id> = self
            .doc()
            .items()
            .filter(|i| self.selected().contains(&i.id) && i.decor.is_some())
            .map(|i| i.id)
            .collect();
        if ids.is_empty() {
            return Err("選択した図形に装飾がありません");
        }
        self.unsealed(&ids)?;
        let before = self.state.clone();
        self.clear_anchors();
        let mut selection = Vec::new();
        let mut made = 0;
        for id in ids {
            let source = self.item(id).clone();
            let offset = self.index.offset(self.doc(), source.parent);
            let decor = source.decor.clone().unwrap();
            let shown = self.eval(id).decor.clone().ok_or(GONE)?;
            let g = self.state.doc.alloc();
            let name = source.name.chars().take(60).collect::<String>();
            self.state.doc.groups.insert(
                g,
                Group {
                    name: format!("{name} ornament"),
                    parent: source.group,
                    ..Default::default()
                },
            );
            let mut front = Vec::new();
            if !decor.bare {
                let into = Affine::translate(offset);
                for m in &shown.twins {
                    let mut plain = source.clone();
                    plain.decor = None;
                    if let Some(twin) = plain.mapped(into.inverse() * *m * into) {
                        front.push(twin)
                    }
                }
            }
            for p in &shown.pieces {
                let Some((kind, rect)) = normalize_path(&p.path) else {
                    continue;
                };
                let mut item = Item::new(kind, rect - offset, p.color);
                item.appearance.fill_alpha = p.alpha.clamp(0., 1.);
                item.parent = source.parent;
                item.hidden = source.hidden;
                item.name = decor.layers[p.layer].name().into();
                front.push(item)
            }
            if self.state.doc.items.len() + front.len() > 50_000 {
                self.state = before;
                self.rebuild();
                return Err("図形が多くなりすぎます。Count か Spacing を変えてください");
            }
            made += front.len();
            selection.push(id);
            let guide = self.edit(id);
            guide.decor = None;
            guide.group = Some(g);
            guide.hidden |= decor.bare;
            let at = self.index.slots[&id] + 1;
            let new: Vec<Arc<Item>> = front
                .into_iter()
                .map(|mut i| {
                    i.id = self.state.doc.alloc();
                    i.group = Some(g);
                    selection.push(i.id);
                    Arc::new(i)
                })
                .collect();
            self.state.doc.items.splice(at..at, new);
            let slots = self.state.doc.items.iter().enumerate();
            self.index.slots = slots.map(|(k, i)| (i.id, k)).collect();
        }
        self.state.selection = selection;
        self.commit(before);
        self.rebuild();
        Ok(made)
    }
    /// Turn the reflections into independent paths, which keep their ornaments.
    pub fn release_twins(&mut self) -> Result<(), &'static str> {
        self.cancel();
        let ids: Vec<Id> = self
            .doc()
            .items()
            .filter(|i| self.selected().contains(&i.id))
            .filter(|i| i.decor().is_some_and(|d| d.symmetries().next().is_some()))
            .map(|i| i.id)
            .collect();
        if ids.is_empty() {
            return Err("選択した図形に Live symmetry がありません");
        }
        self.unsealed(&ids)?;
        let before = self.state.clone();
        self.clear_anchors();
        let mut selection = Vec::new();
        for id in ids {
            let mut source = self.item(id).clone();
            let into = Affine::translate(self.index.offset(self.doc(), source.parent));
            let twins = self.eval(id).decor.as_ref().map(|d| d.twins.clone());
            let decor = source.decor.as_mut().unwrap();
            decor
                .layers
                .retain(|l| l.hidden || !matches!(l.make, Make::Symmetry(_)));
            if decor.layers.is_empty() && !decor.bare {
                source.decor = None
            }
            let twins: Option<Vec<Item>> = twins
                .unwrap_or_default()
                .into_iter()
                .map(|m| source.mapped(into.inverse() * m * into))
                .collect();
            let Some(twins) = twins else {
                self.state = before;
                self.rebuild();
                return Err("この図形の対称は解除できません");
            };
            let g = self.state.doc.alloc();
            self.state.doc.groups.insert(
                g,
                Group {
                    name: "Symmetry".into(),
                    parent: source.group,
                    ..Default::default()
                },
            );
            source.group = Some(g);
            *self.edit(id) = source;
            selection.push(id);
            let at = self.index.slots[&id] + 1;
            let new: Vec<_> = twins
                .into_iter()
                .map(|mut i| {
                    i.id = self.state.doc.alloc();
                    i.group = Some(g);
                    selection.push(i.id);
                    Arc::new(i)
                })
                .collect();
            self.state.doc.items.splice(at..at, new);
            let slots = self.state.doc.items.iter().enumerate();
            self.index.slots = slots.map(|(k, i)| (i.id, k)).collect();
        }
        self.state.selection = selection;
        self.commit(before);
        self.rebuild();
        Ok(())
    }

    /// Register the selected shapes as a brush of this document.
    pub fn brush_from_selection(&mut self) -> Result<Id, &'static str> {
        self.cancel();
        if self.selected().is_empty() {
            return Err("先に、ブラシにする図形を選択してください");
        }
        let ids: HashSet<Id> = self
            .expanded()
            .into_iter()
            .filter(|&id| !self.item(id).kind.frame() && !self.hidden(id))
            .collect();
        let part = self
            .artwork(&ids)
            .ok_or("この図形はブラシにできません。塗りか線のある図形を選択してください")?;
        let name = (1..)
            .map(|k| format!("Brush {k:02}"))
            .find(|n| self.doc().brushes.values().all(|b| b.name != *n))
            .unwrap();
        let mut brush = Brush::new(&name, part).ok_or("図形が複雑すぎて、ブラシにできません")?;
        brush.kept = true;
        let colors: HashSet<_> = brush
            .part
            .items
            .iter()
            .flat_map(|i| [i.fill, i.stroke])
            .flatten()
            .collect();
        brush.plan.colors = colors.len() > 1;
        // Copies are as large as the artwork at first.
        brush.plan.size = brush.unit.clamp(0.01, 1e5);
        self.store_brush(Arc::new(brush))
    }
    /// Take a brush into this document without using it yet.
    pub fn store_brush(&mut self, brush: Arc<Brush>) -> Result<Id, &'static str> {
        self.cancel();
        let before = self.state.clone();
        let mut brush = brush;
        if !brush.kept {
            Arc::make_mut(&mut brush).kept = true
        }
        let id = self.adopt(&brush);
        if let Some(b) = self.state.doc.brushes.get_mut(&id)
            && !b.kept
        {
            Arc::make_mut(b).kept = true
        }
        self.commit(before);
        self.rebuild();
        if self.doc().brushes.contains_key(&id) {
            Ok(id)
        } else {
            Err("このブラシは保存できません")
        }
    }
    /// Shapes as they are shown, in one part. Ornaments become plain areas.
    pub(super) fn artwork(&self, ids: &HashSet<Id>) -> Option<Part> {
        let mut part = Part::default();
        let mut next = self.doc().next;
        for i in self.doc().items().filter(|i| ids.contains(&i.id)) {
            let offset = self.index.offset(self.doc(), i.parent);
            let mut plain = i.clone();
            plain.parent = None;
            plain.rect = i.rect + offset;
            plain.decor = None;
            let mut extra = Vec::new();
            if let Some(d) = i.decor() {
                let shown = self.eval(i.id).decor.clone()?;
                if !d.bare {
                    let twins = shown.twins.iter().filter_map(|m| plain.mapped(*m));
                    extra.extend(twins)
                }
                for p in &shown.pieces {
                    let Some((kind, rect)) = normalize_path(&p.path) else {
                        continue;
                    };
                    let mut item = Item::new(kind, rect, p.color);
                    item.appearance.fill_alpha = p.alpha.clamp(0., 1.);
                    item.name = d.layers[p.layer].name().into();
                    item.group = i.group;
                    extra.push(item)
                }
                plain.hidden |= d.bare
            }
            // Shapes without paint are only guides.
            let painted = i.fill.is_some() || i.stroke.is_some() && i.width > 0.;
            if painted || self.is_mask(i.id) {
                part.items.push(Arc::new(plain))
            }
            for mut e in extra {
                e.id = next;
                next += 1;
                part.items.push(Arc::new(e))
            }
        }
        part.items.retain(|i| !i.hidden);
        if part.items.is_empty() {
            return None;
        }
        // Groups of the selection, without those that reach beyond it.
        let kept: HashSet<Id> = part.items.iter().map(|i| i.id).collect();
        for (&g, group) in &self.doc().groups {
            let members = self.members(g);
            let whole = !members.is_empty()
                && members
                    .iter()
                    .all(|m| ids.contains(m) || self.item(*m).hidden);
            if whole {
                let mut group = group.clone();
                group.part = None;
                if group.mask.is_some_and(|m| !kept.contains(&m)) {
                    group.mask = None
                }
                part.groups.insert(g, group);
            }
        }
        let known: HashSet<Id> = part.groups.keys().copied().collect();
        for g in part.groups.values_mut() {
            g.parent = g.parent.filter(|p| known.contains(p))
        }
        for i in &mut part.items {
            if i.group.is_some_and(|g| !known.contains(&g)) {
                Arc::make_mut(i).group = None
            }
        }
        part.combinations = self
            .doc()
            .combinations
            .iter()
            .filter(|fx| fx.sources.iter().all(|id| kept.contains(id)))
            .cloned()
            .collect();
        Some(part)
    }
    /// Change a brush of this document in a way that is not a drawing.
    fn change_brush(
        &mut self,
        id: Id,
        change: impl FnOnce(&mut Brush),
    ) -> Result<(), &'static str> {
        self.cancel();
        let before = self.state.clone();
        let brush = self.state.doc.brushes.get_mut(&id);
        change(Arc::make_mut(brush.ok_or("このブラシはもうありません")?));
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    pub fn rename_brush(&mut self, id: Id, name: &str) -> Result<(), &'static str> {
        let name: String = name.trim().chars().take(60).collect();
        if name.is_empty() {
            return Err("名前を入力してください");
        }
        self.change_brush(id, |b| b.name = name)
    }
    pub fn duplicate_brush(&mut self, id: Id) -> Result<Id, &'static str> {
        self.cancel();
        let brush = self.doc().brushes.get(&id);
        let mut brush = Brush::clone(brush.ok_or("このブラシはもうありません")?);
        let name: String = brush.name.chars().take(55).collect();
        brush.name = format!("{name} copy");
        brush.kept = true;
        let before = self.state.clone();
        let new = self.state.doc.alloc();
        self.state.doc.brushes.insert(new, Arc::new(brush));
        self.commit(before);
        self.rebuild();
        Ok(new)
    }
    /// Take a brush out of the document. Brushes in use stay.
    pub fn remove_brush(&mut self, id: Id) -> Result<(), &'static str> {
        self.cancel();
        if self.doc().used_brushes().contains(&id) {
            return Err("このブラシは使われています。先に装飾を消すか、別のブラシに替えてください");
        }
        let before = self.state.clone();
        self.state.doc.brushes.remove(&id);
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    /// How often the ornaments of this document use a brush.
    pub fn brush_uses(&self, id: Id) -> usize {
        let layers = |i: &Item| {
            let all = i.decor().map_or(&[][..], |d| &d.layers);
            all.iter()
                .filter(|l| l.brush().is_some_and(|b| b.brush == id))
                .count()
        };
        self.doc().items().map(layers).sum()
    }
}
/// The direction in which the artwork of a copy points.
fn away(s: &Spot) -> Vec2 {
    let v = s.tip - s.anchor;
    if v.hypot() > 1e-9 {
        v.normalize()
    } else {
        Vec2::new(0., -1.)
    }
}

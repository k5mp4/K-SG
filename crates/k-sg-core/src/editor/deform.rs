//! The list of effects of the selection: add, reorder, hide, and pull its pins.
use super::*;
use crate::deform::unit;

/// Changes of the list. Numbers count from the effect that applies first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectEdit {
    Add(Effect),
    Remove(usize),
    /// Exchange an effect with the one before or after it.
    Earlier(usize),
    Later(usize),
    Toggle(usize),
    /// Put the pins back to the corners.
    ResetPins(usize),
    /// Choose the second of the two ways that an effect can work.
    Mode(usize, bool),
    /// Turn the visible result into ordinary paths.
    Expand,
}

impl Editor {
    /// The effects of the selection. None if its items have different ones.
    pub fn effect_list(&self) -> Option<&[Deformer]> {
        let list = self.item(self.primary()?).deformers();
        let same = |id: &Id| {
            let other = self.item(*id).deformers();
            let pairs = list.iter().zip(other);
            other.len() == list.len()
                && pairs.into_iter().all(|(a, b)| {
                    a.hidden == b.hidden
                        && std::mem::discriminant(&a.effect) == std::mem::discriminant(&b.effect)
                })
        };
        self.selected().iter().all(same).then_some(list)
    }
    /// The effect whose pins are on the canvas.
    pub fn pinned(&self) -> Option<usize> {
        let (ids, k) = self.pinned.as_ref()?;
        let d = self.effect_list()?.get(*k)?;
        (ids == self.selected() && !d.hidden && matches!(d.effect, Effect::CornerPin { .. }))
            .then_some(*k)
    }
    /// Show the pins of one effect in place of the box around the selection.
    pub fn show_pins(&mut self, effect: Option<usize>) {
        self.cancel();
        self.radial_corner = None;
        self.pinned = effect.map(|k| (self.state.selection.clone(), k));
    }
    /// The four pins on the canvas, clockwise from the top left.
    pub fn pins(&self) -> Option<[Point; 4]> {
        self.pins_in(self.doc())
    }
    pub(super) fn pins_in(&self, doc: &Document) -> Option<[Point; 4]> {
        let k = self.pinned()?;
        let i = &doc.items[self.index.slots[&self.primary()?]];
        pins(i, k, i.rect + self.index.offset(self.doc(), i.parent))
    }
    /// Show the pins, or hide them if they are shown. Adds the effect first if
    /// the selection has none.
    pub fn toggle_pins(&mut self) -> Result<bool, &'static str> {
        if self.pinned().is_some() {
            self.show_pins(None);
            return Ok(false);
        }
        self.unsealed(self.selected())?;
        let known = self.effect_list().and_then(|list| {
            list.iter()
                .rposition(|d| !d.hidden && matches!(d.effect, Effect::CornerPin { .. }))
        });
        if known.is_some() {
            self.show_pins(known);
            return Ok(true);
        }
        self.edit_effects(EffectEdit::Add(Effect::corner_pin()))?;
        Ok(true)
    }
    pub fn edit_effects(&mut self, edit: EffectEdit) -> Result<(), &'static str> {
        self.cancel();
        let ids = self.state.selection.clone();
        if ids.is_empty() || ids.iter().any(|&id| self.item(id).kind.frame()) {
            return Err("先に、フレーム以外の図形を選択してください");
        }
        self.unsealed(&ids)?;
        let number = match edit {
            EffectEdit::Remove(k)
            | EffectEdit::Earlier(k)
            | EffectEdit::Later(k)
            | EffectEdit::Toggle(k)
            | EffectEdit::ResetPins(k)
            | EffectEdit::Mode(k, _) => Some(k),
            _ => None,
        };
        if let Some(k) = number {
            let count = self
                .effect_list()
                .ok_or("Effects の構成が同じ図形だけを選択してください")?
                .len();
            if k >= count || edit == EffectEdit::Earlier(0) || edit == EffectEdit::Later(count - 1)
            {
                return Err("これ以上は動かせません");
            }
        }
        let shown = self.pinned();
        let before = self.state.clone();
        self.clear_anchors();
        match edit {
            EffectEdit::Add(effect) => {
                self.add_effect(&ids, effect)?;
            }
            EffectEdit::Expand => {
                if ids.iter().all(|&id| !self.has_effects(id)) {
                    return Err("選択した図形に Effects、Serif、Min width がありません");
                }
                self.expand_effects(&ids)?;
                self.pinned = None;
            }
            _ => {
                let k = number.unwrap();
                for &id in &ids {
                    let list = &mut self.edit(id).deformers;
                    match edit {
                        EffectEdit::Remove(_) => {
                            list.remove(k);
                        }
                        EffectEdit::Earlier(_) => list.swap(k, k - 1),
                        EffectEdit::Later(_) => list.swap(k, k + 1),
                        EffectEdit::Toggle(_) => list[k].hidden = !list[k].hidden,
                        EffectEdit::ResetPins(_) => {
                            if let (
                                Effect::CornerPin { pins, .. },
                                Effect::CornerPin { pins: home, .. },
                            ) = (&mut list[k].effect, Effect::corner_pin())
                            {
                                *pins = home
                            }
                        }
                        EffectEdit::Mode(_, second) => list[k].effect.set_mode(second),
                        EffectEdit::Add(_) | EffectEdit::Expand => unreachable!(),
                    }
                }
                // The pins stay with their effect.
                let place = shown.and_then(|p| match edit {
                    EffectEdit::Remove(_) if p == k => None,
                    EffectEdit::Remove(_) if p > k => Some(p - 1),
                    EffectEdit::Earlier(_) if p == k => Some(k - 1),
                    EffectEdit::Earlier(_) if p + 1 == k => Some(k),
                    EffectEdit::Later(_) if p == k => Some(k + 1),
                    EffectEdit::Later(_) if p == k + 1 => Some(k),
                    _ => Some(p),
                });
                self.pinned = place.map(|p| (ids.clone(), p));
            }
        }
        self.commit(before);
        self.rebuild();
        Ok(())
    }
    /// All items share one frame around what they show now.
    fn add_effect(&mut self, ids: &[Id], mut effect: Effect) -> Result<(), &'static str> {
        if ids
            .iter()
            .any(|&id| self.item(id).deformers.len() >= Deformer::MANY)
        {
            return Err("Effects は1つの図形に16個までです");
        }
        let around = |ids: &[Id]| {
            let area = ids
                .iter()
                .map(|&id| kurbo::Shape::bounding_box(self.eval(id).outline()))
                .reduce(|a, b| a.union(b))
                .unwrap();
            // A straight line has no height that pins could work with.
            let least = area.width().max(area.height()) * 0.1;
            area.inflate(
                ((least - area.width()) * 0.5).max(0.),
                ((least - area.height()) * 0.5).max(0.),
            )
        };
        let all = around(ids);
        effect.suit(all);
        // Sides move around the middle of their own shape.
        let own = matches!(effect, Effect::Pucker { .. });
        let areas: Vec<_> = ids
            .iter()
            .map(|&id| if own { around(&[id]) } else { all })
            .collect();
        for (&id, area) in ids.iter().zip(areas) {
            let frame = unit(self.eval(id).rect).inverse() * unit(area);
            let deformer = Deformer::new(effect, frame);
            if !deformer.valid() {
                return Err("この図形には Effects をかけられません");
            }
            self.edit(id).deformers.push(deformer);
        }
        self.pinned = matches!(effect, Effect::CornerPin { .. })
            .then(|| (ids.to_vec(), self.item(ids[0]).deformers.len() - 1))
            .filter(|_| self.effect_list().is_some());
        Ok(())
    }
    /// Sides become darker shapes of their own, directly behind.
    fn expand_effects(&mut self, ids: &[Id]) -> Result<(), &'static str> {
        const COMPLEX: &str = "形が複雑すぎて、パスに変換できません";
        let mut results = Vec::new();
        for &id in ids {
            let e = self.eval(id);
            let front = e.deformed.as_ref().map(normalize_path);
            if front == Some(None) {
                return Err(COMPLEX);
            }
            // A combination or a metaball does not paint them.
            let joined = self.in_combination(id) || self.merged(id).is_some();
            let relief: &[Side] = if joined { &[] } else { &e.relief };
            let sides: Option<Vec<_>> = relief
                .iter()
                .filter(|s| !s.area.is_empty())
                .map(|s| Some((normalize_path(&s.area)?, s.clone())))
                .collect();
            results.push((id, front.flatten(), sides.ok_or(COMPLEX)?))
        }
        let mut backs = Vec::new();
        for (id, front, sides) in results {
            let offset = self.index.offset(self.doc(), self.item(id).parent);
            let i = self.edit(id);
            i.deformers.clear();
            i.serifs.clear();
            i.widths.clear();
            i.skeleton = None;
            i.min_width = 0.;
            if let Some((kind, rect)) = front {
                i.kind = kind;
                i.rect = rect - offset;
                i.plain();
            }
            let source = i.clone();
            for ((kind, rect), side) in sides {
                let mut back = Item::new(kind, rect - offset, 0);
                back.fill = source.fill.map(|c| side.color(c));
                back.parent = source.parent;
                back.group = source.group;
                back.hidden = source.hidden;
                back.appearance.fill_alpha = source.appearance.fill_alpha;
                back.name = source.name.clone();
                if back.name.len() < 240 {
                    back.name.push_str(" side")
                }
                back.id = self.state.doc.alloc();
                self.state.selection.push(back.id);
                backs.push((id, back))
            }
        }
        // Places of items stay valid until all of them are changed.
        let items = &mut self.state.doc.items;
        for (id, back) in backs {
            let at = items.iter().position(|i| i.id == id).unwrap();
            items.insert(at, Arc::new(back))
        }
        Ok(())
    }
    /// Artwork that an operation on the source outline would change differently
    /// from what the canvas shows.
    pub(super) fn has_effects(&self, id: Id) -> bool {
        let i = self.item(id);
        !(i.deformers.is_empty()
            && i.serifs.is_empty()
            && i.widths.is_empty()
            && i.skeleton.is_none()
            && i.min_width == 0.)
    }
    /// Move a pin of every item that shares the frame of the primary one. With
    /// Shift the pin at the other end of its side moves the opposite way.
    pub(super) fn drag_pin(
        &self,
        i: &mut Item,
        before: &Document,
        pin: usize,
        delta: Vec2,
        even: bool,
    ) {
        let (Some(k), Some(lead)) = (self.pinned(), self.primary()) else {
            return;
        };
        let lead = &before.items[self.index.slots[&lead]];
        let place = i.rect + self.index.offset(self.doc(), i.parent);
        let (Some(a), Some(b)) = (self.pins_in(before), pins(i, k, place)) else {
            return;
        };
        let size = lead.rect.width().max(lead.rect.height());
        if (0..4).any(|n| a[n].distance(b[n]) > size * 1e-6) {
            return;
        }
        let frame = unit(i.rect) * i.deformers[k].frame;
        let [xx, xy, yx, yy, ..] = frame.as_coeffs();
        let back = frame.inverse();
        let mut step = back * delta.to_point() - back * Point::ZERO;
        let mut twin = None;
        if even {
            let (x, y) = (Vec2::new(xx, xy) * step.x, Vec2::new(yx, yy) * step.y);
            if x.hypot() >= y.hypot() {
                step.y = 0.;
                twin = Some(pin ^ 1)
            } else {
                step.x = 0.;
                twin = Some(3 - pin)
            }
        }
        if let Effect::CornerPin { pins, .. } = &mut i.deformers[k].effect {
            pins[pin] += step;
            if let Some(twin) = twin {
                pins[twin] -= step
            }
        }
    }
}
fn pins(i: &Item, k: usize, rect: Rect) -> Option<[Point; 4]> {
    let d = i.deformers.get(k)?;
    let Effect::CornerPin { pins, .. } = d.effect else {
        return None;
    };
    let frame = unit(rect) * d.frame;
    Some(pins.map(|p| frame * p))
}

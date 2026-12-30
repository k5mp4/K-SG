//! Drag lines of the left panel: to another place among the layers, into a
//! relation, and out of one. Lists its relations with what they hold.
use super::*;
use crate::{
    icons::*,
    relations::{INK, RED},
    workspace::{Layers, tip},
};
use gpui::{
    CursorStyle, Div, FontWeight, ScrollStrategy, UniformListScrollHandle, div, rgb, rgba,
    uniform_list,
};
use std::collections::{HashMap, HashSet};

/// Height of a line of the layers.
pub(crate) const LINE: f32 = 31.;
/// Height of a line of the relations.
const TIE: f32 = 27.;
/// Seconds in which lines get most of the way to a new place.
const EASE: f64 = 0.045;
/// So far from the ends of a list, it scrolls during a drag.
const EDGE: f64 = 26.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Held {
    Layer(Layer),
    Member { tie: Id, item: Id },
}
/// What happens when the button is released here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Goal {
    Stack {
        gap: usize,
        depth: usize,
        to: Landing,
    },
    Join(Id),
    Leave(Id),
}
pub(crate) struct Lift {
    held: Held,
    from: Point,
    at: Point,
    /// From the corner of the line to the pointer.
    grip: Vec2,
    /// Until then it is only a click.
    moved: bool,
    /// A click leaves only this one of several selected lines.
    several: bool,
    taken: Vec<Layer>,
    /// All other lines that are open.
    rows: Vec<(Layer, usize)>,
    depth: usize,
    goal: Option<Goal>,
    fault: Option<&'static str>,
    scrolled: Option<Instant>,
}
impl Lift {
    pub(crate) fn at(&self) -> Point {
        self.at
    }
}
/// The relations as containers.
#[derive(Default)]
pub(crate) struct Ties {
    /// A relation, or one of its shapes.
    lines: Vec<(Id, Option<Id>)>,
    scroll: UniformListScrollHandle,
    followed: Vec<Id>,
    count: usize,
}

/// Where a list is in the window, and how far it is scrolled down.
fn area(list: &UniformListScrollHandle) -> (Rect, f64) {
    let handle = &list.0.borrow().base_handle;
    let b = handle.bounds();
    let size = Vec2::new(
        f32::from(b.size.width).into(),
        f32::from(b.size.height).into(),
    );
    let at = pt(b.origin);
    (
        Rect::from_points(at, at + size),
        -f64::from(f32::from(handle.offset().y)),
    )
}

impl Layers {
    /// Lines on the screen, with a gap where the dragged ones would go.
    pub(crate) fn arrange(&mut self, lift: Option<&Lift>) {
        self.lines.clear();
        let all = |rows: &[(Layer, usize)]| -> Vec<_> {
            rows.iter().map(|&(l, depth)| (Some(l), depth)).collect()
        };
        self.lines = match lift {
            Some(Lift {
                goal: Some(Goal::Stack { gap, depth, .. }),
                rows,
                ..
            }) => {
                let mut lines = all(rows);
                lines.insert((*gap).min(lines.len()), (None, *depth));
                lines
            }
            _ => all(&self.order),
        }
    }
    /// Let the lines in view glide to their places. They start where they were.
    pub(crate) fn glide(&mut self) {
        let now = Instant::now();
        let dt = self.stepped.map_or(1. / 60., |t| (now - t).as_secs_f64());
        let part = 1. - (-dt.min(0.05) / EASE).exp() as f32;
        let (view, top) = area(&self.scroll);
        let first = ((top as f32 / LINE).floor() as usize).saturating_sub(2);
        let count = (view.height() as f32 / LINE).ceil() as usize + 5;
        let mut place = HashMap::new();
        let mut moving = false;
        for (k, line) in self.lines.iter().enumerate().skip(first).take(count) {
            let Some(layer) = line.0 else { continue };
            let goal = k as f32 * LINE;
            let far = 8. * LINE;
            let from = self.place.get(&layer).copied().unwrap_or(goal);
            let mut off = (from - goal).clamp(-far, far) * (1. - part);
            if off.abs() < 0.4 {
                off = 0.
            }
            moving |= off != 0.;
            place.insert(layer, goal + off);
        }
        self.place = place;
        self.stepped = moving.then_some(now)
    }
    pub(crate) fn gliding(&self) -> bool {
        self.stepped.is_some()
    }
    /// How far a line still is from its place.
    pub(crate) fn offset(&self, k: usize) -> Pixels {
        let layer = self.lines.get(k).and_then(|l| l.0);
        let place = layer.and_then(|l| self.place.get(&l));
        px(place.map_or(0., |y| y - k as f32 * LINE))
    }
}

impl Studio {
    /// The button went down on a line. True if others are selected with it.
    pub(crate) fn press_line(&mut self, layer: Layer, e: &MouseDownEvent) -> bool {
        let several =
            !e.modifiers.shift && e.click_count == 1 && self.editor.lifted(layer).len() > 1;
        if !several {
            self.select_line(layer, e.modifiers.shift)
        }
        self.layers.stay(&self.editor);
        if e.click_count == 1 && !self.scripted() {
            self.lift(Held::Layer(layer), pt(e.position), several)
        }
        several
    }
    /// Where a line of the layers or of the relations is in the window, counted
    /// from 1 like in a script.
    pub(crate) fn line_point(&self, relations: bool, k: usize) -> Point {
        let (list, height) = if relations {
            (&self.layers.ties.scroll, TIE)
        } else {
            (&self.layers.scroll, LINE)
        };
        let (view, top) = area(list);
        let y = (k as f64 - 0.5) * f64::from(height);
        Point::new(view.x0 + 70., view.y0 - top + y)
    }
    /// Scroll the relations so that a line can be reached.
    pub(crate) fn show_relation(&mut self, k: usize) {
        let list = &self.layers.ties.scroll;
        let (view, top) = area(list);
        let y = k as f64 * f64::from(TIE);
        let goal = top.clamp((y - view.height()).max(0.), (y - f64::from(TIE)).max(0.));
        let handle = list.0.borrow().base_handle.clone();
        handle.set_offset(gpui::point(px(0.), px(-goal as f32)))
    }
    /// Take hold of a line without a pointer.
    pub(crate) fn take_line(&mut self, relations: bool, k: usize) -> bool {
        let p = self.line_point(relations, k);
        let k = k.wrapping_sub(1);
        if relations {
            let Some(&(tie, Some(item))) = self.layers.ties.lines.get(k) else {
                return false;
            };
            self.editor.select_item(item, false);
            self.lift(Held::Member { tie, item }, p, false)
        } else {
            let Some(&(Some(layer), _)) = self.layers.lines.get(k) else {
                return false;
            };
            if self.editor.lifted(layer).len() < 2 {
                self.select_line(layer, false)
            }
            self.layers.stay(&self.editor);
            self.lift(Held::Layer(layer), p, false)
        }
        true
    }
    fn select_line(&mut self, layer: Layer, extend: bool) {
        match layer {
            Layer::Item(id) => self.editor.select_item(id, extend),
            Layer::Group(id) => self.editor.select_group(id, extend),
        }
    }
    pub(crate) fn lift(&mut self, held: Held, p: Point, several: bool) {
        let (list, height, line) = match held {
            Held::Layer(l) => {
                let line = self.layers.lines.iter().position(|v| v.0 == Some(l));
                (area(&self.layers.scroll), LINE, line)
            }
            Held::Member { tie, item } => {
                let lines = &self.layers.ties.lines;
                let line = lines.iter().position(|&v| v == (tie, Some(item)));
                (area(&self.layers.ties.scroll), TIE, line)
            }
        };
        let Some(line) = line else { return };
        let ((view, top), y) = (list, line as f64 * f64::from(height));
        self.lift = Some(Lift {
            held,
            from: p,
            at: p,
            grip: p - Point::new(view.x0, view.y0 - top + y),
            moved: false,
            several,
            taken: vec![],
            rows: vec![],
            depth: 0,
            goal: None,
            fault: None,
            scrolled: None,
        })
    }
    /// Follow the pointer. True while a line is held.
    pub(crate) fn lift_to(&mut self, p: Point) -> bool {
        let Some(l) = &mut self.lift else {
            return false;
        };
        l.at = p;
        if !l.moved && p.distance(l.from) >= 4. {
            l.moved = true;
            if let Held::Layer(layer) = l.held {
                self.start_lift(layer)
            }
        }
        self.aim();
        true
    }
    fn start_lift(&mut self, layer: Layer) {
        let taken = self.editor.lifted(layer);
        if taken == [layer] {
            // One line inside of something that is selected as a whole.
            self.select_line(layer, false);
            self.layers.stay(&self.editor)
        }
        let mut skip = usize::MAX;
        let mut rows = self.layers.order.clone();
        let mut own = 0;
        rows.retain(|&(l, depth)| {
            if l == layer {
                own = depth
            }
            if depth > skip {
                return false;
            }
            skip = if taken.contains(&l) {
                depth
            } else {
                usize::MAX
            };
            skip == usize::MAX
        });
        if let Some(l) = &mut self.lift {
            (l.taken, l.rows, l.depth) = (taken, rows, own)
        }
    }
    /// Shapes that would join a relation.
    fn lifted_items(&self, l: &Lift) -> Vec<Id> {
        match l.held {
            Held::Layer(_) => {
                let all = l.taken.iter().flat_map(|&t| self.editor.layer_items(t));
                all.collect()
            }
            Held::Member { item, .. } => vec![item],
        }
    }
    /// Find out what the pointer is on.
    fn aim(&mut self) {
        let Some(l) = self.lift.as_ref().filter(|l| l.moved) else {
            return;
        };
        let p = l.at;
        let ed = &self.editor;
        let (ties, down) = area(&self.layers.ties.scroll);
        let over = !self.layers.ties.lines.is_empty() && ties.contains(p);
        let (goal, fault) = if over {
            let line = ((p.y - ties.y0 + down) / f64::from(TIE)) as usize;
            let tie = self.layers.ties.lines.get(line).map(|v| v.0);
            let own = |t: &Id| matches!(l.held, Held::Member { tie, .. } if tie == *t);
            match tie.filter(|t| !own(t)) {
                Some(t) => (
                    Some(Goal::Join(t)),
                    ed.can_join(t, &self.lifted_items(l)).err(),
                ),
                None => (None, None),
            }
        } else if let Held::Member { tie, item } = l.held {
            let stays = "外すと成り立たなくなります。関係ごとなくすには Remove を押してください";
            let fault = (!ed.can_leave(tie, &[item])).then_some(stays);
            (Some(Goal::Leave(tie)), fault)
        } else {
            let (view, top) = area(&self.layers.scroll);
            let zone = Rect::new(view.x0 - 20., view.y0 - 46., LEFT + 30., view.y1 + 7.);
            if zone.contains(p) {
                let line = f64::from(LINE);
                let gap = ((p.y - l.grip.y - view.y0 + top) / line).round().max(0.);
                let aside = ((p.x - l.from.x) / 14.).round();
                let depth = (l.depth as f64 + aside).max(0.);
                let (gap, depth, to) = ed.land_at(&l.taken, &l.rows, gap as usize, depth as usize);
                let fault = ed.can_land(&l.taken, to).err();
                (Some(Goal::Stack { gap, depth, to }), fault)
            } else {
                (None, None)
            }
        };
        let l = self.lift.as_mut().unwrap();
        (l.goal, l.fault) = (goal, fault)
    }
    /// Let go of a line. False if none was held.
    pub(crate) fn drop_lift(&mut self) -> bool {
        let Some(l) = self.lift.take() else {
            return false;
        };
        if !l.moved {
            if let (Held::Layer(layer), true) = (l.held, l.several) {
                self.select_line(layer, false);
                self.layers.stay(&self.editor)
            }
            return true;
        }
        if let Some(fault) = l.fault {
            self.note = fault.into();
            return true;
        }
        let done = match l.goal {
            None => return true,
            Some(Goal::Stack { to, .. }) => {
                let done = self.editor.move_layers(&l.taken, to);
                if done.is_ok() {
                    // It lands from where the pointer has let it go.
                    let (view, top) = area(&self.layers.scroll);
                    let y = (l.at.y - l.grip.y - view.y0 + top) as f32;
                    for (k, &t) in l.taken.iter().enumerate() {
                        self.layers.place.insert(t, y + k as f32 * LINE);
                    }
                    if let Some(Layer::Item(id) | Layer::Group(id)) = to.container() {
                        self.layers.open(id)
                    }
                    self.layers.stay(&self.editor)
                }
                done.map(|_| String::new())
            }
            Some(Goal::Join(tie)) => {
                let name = self.tie_name(tie);
                let items = self.lifted_items(&l);
                let done = self.editor.join(tie, &items);
                done.map(|_| format!("{name} に加えました"))
            }
            Some(Goal::Leave(tie)) => {
                let items = self.lifted_items(&l);
                self.take_out(tie, items[0])
            }
        };
        self.note = done.unwrap_or_else(str::to_owned);
        true
    }
    pub(crate) fn take_out(&mut self, tie: Id, item: Id) -> Result<String, &'static str> {
        let name = self.tie_name(tie);
        let shape = self.editor.item(item).name.clone();
        self.editor.leave(tie, &[item])?;
        Ok(format!("{shape} を {name} から外しました"))
    }
    /// Scroll a list whose end the held line has reached. True while it moves.
    pub(crate) fn scroll_lift(&mut self) -> bool {
        let Some(l) = self.lift.as_mut().filter(|l| l.moved) else {
            return false;
        };
        let now = Instant::now();
        let dt = l.scrolled.map_or(0., |t| (now - t).as_secs_f64().min(0.05));
        let p = l.at;
        for list in [self.layers.scroll.clone(), self.layers.ties.scroll.clone()] {
            let (view, top) = area(&list);
            if !view.inflate(20., 0.).contains(p) {
                continue;
            }
            let up = (view.y0 + EDGE - p.y).max(0.);
            let down = (p.y - view.y1 + EDGE).max(0.);
            let handle = list.0.borrow().base_handle.clone();
            let end = f64::from(f32::from(handle.max_offset().height));
            let goal = (top + (down - up) / EDGE * 700. * dt).clamp(0., end.max(0.));
            let more = if up > 0. {
                top > 0.
            } else {
                down > 0. && top < end
            };
            l.scrolled = more.then_some(now);
            if more {
                handle.set_offset(gpui::point(px(0.), px(-goal as f32)));
                self.aim();
                return true;
            }
        }
        if let Some(l) = &mut self.lift {
            l.scrolled = None
        }
        false
    }
    /// The gap that shows where a line goes, with the depth that it gets.
    pub(crate) fn gap_row(&self, depth: usize) -> Div {
        let fault = self.lift.as_ref().is_some_and(|l| l.fault.is_some());
        let ink = if fault { RED } else { self.theme().accent };
        div()
            .w_full()
            .h(px(LINE))
            .py(px(2.))
            .pl(Self::indent(depth) + px(4.))
            .child(
                div()
                    .size_full()
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(ink))
                    .bg(rgba((ink << 8) | 0x1c)),
            )
    }
    /// Whether the held lines would go into this one.
    pub(crate) fn lands_in(&self, layer: Layer) -> bool {
        let goal = self.lift.as_ref().and_then(|l| l.goal);
        matches!(goal, Some(Goal::Stack { to, .. }) if to.container() == Some(layer))
    }
    /// Whether this line is held outside of the list, and stays pale in it.
    pub(crate) fn taken_away(&self, layer: Layer) -> bool {
        let held = self.lift.as_ref().filter(|l| l.moved);
        held.is_some_and(|l| l.taken.contains(&layer))
    }
    /// Why letting go here would change nothing.
    pub(crate) fn lift_fault(&self) -> Option<&'static str> {
        match &self.lift {
            Some(Lift {
                fault: None,
                goal: Some(_),
                ..
            }) => None,
            Some(l) => l.fault.or(Some("nothing would happen here")),
            None => Some("nothing is held"),
        }
    }
    pub(crate) fn lift_hint(&self) -> Option<String> {
        let l = self.lift.as_ref().filter(|l| l.moved)?;
        if let Some(fault) = l.fault {
            return Some(fault.into());
        }
        let name = |id| self.tie_name(id);
        Some(match l.goal {
            Some(Goal::Stack { .. }) => {
                "離すとここへ移動   ·   左右に動かすとグループの中と外を切り替え   ·   Esc で取り消し"
                    .into()
            }
            Some(Goal::Join(id)) => {
                format!("離すと {} に加える   ·   Esc で取り消し", name(id))
            }
            Some(Goal::Leave(id)) => {
                format!("離すと {} から外す   ·   Esc で取り消し", name(id))
            }
            None if self.layers.ties.lines.is_empty() => {
                "Layers の中で離すと順序を変更   ·   Esc で取り消し".into()
            }
            None => "Layers で順序を変更   ·   Relations に重ねて関係に加える   ·   Esc で取り消し".into(),
        })
    }
    /// The held line under the pointer.
    pub(crate) fn held_line(&self) -> Option<Div> {
        let t = self.theme();
        let l = self.lift.as_ref().filter(|l| l.moved)?;
        let (glyph, color, name) = match l.held {
            Held::Layer(Layer::Group(id)) => (
                STACK,
                t.ink,
                self.editor.doc().groups().get(&id)?.name.clone(),
            ),
            Held::Layer(Layer::Item(item)) | Held::Member { item, .. } => {
                let i = self.editor.item(item);
                (
                    glyph(i),
                    i.fill.or(i.stroke).unwrap_or(t.ink),
                    i.name.clone(),
                )
            }
        };
        let more = l.taken.len();
        // The name of a relation stays readable below it.
        let aside = match l.goal {
            Some(Goal::Join(_)) => Vec2::new(36., 20.),
            _ => Vec2::ZERO,
        };
        let at = l.at - l.grip + aside;
        let left = Self::indent(l.depth) + px(at.x as f32 + 4.);
        let edge = if l.fault.is_some() { RED } else { t.accent };
        let tip = l.at;
        let arrow = gpui::canvas(
            |_, _, _| (),
            move |_, _, w, _| crate::review::paint_arrow(w, tip, true),
        );
        Some(
            row()
                .absolute()
                .occlude()
                .left(left)
                .top(px(at.y as f32))
                .w(px(LEFT as f32 - 40.))
                .h(px(LINE - 2.))
                .px(px(10.))
                .gap(px(8.))
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(edge))
                .bg(rgb(t.panel))
                .shadow_md()
                .cursor(CursorStyle::ClosedHand)
                .text_size(px(12.5))
                .child(icon(glyph, color, 15.))
                .child(div().truncate().flex_1().child(name))
                .when(more > 1, |b| {
                    b.child(
                        div()
                            .px(px(6.))
                            .rounded(px(8.))
                            .bg(rgb(t.accent))
                            .text_color(rgb(0xffffff))
                            .text_size(px(10.5))
                            .child(format!("{more}")),
                    )
                })
                .when(self.scripted(), |b| b.child(arrow.absolute().size_full())),
        )
    }

    // Relations as containers

    fn tie_head(&self, id: Id, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        let ed = &self.editor;
        let Some(tie) = ed.relation(id) else {
            return row();
        };
        let (target, fault) = match &self.lift {
            Some(l) => (l.goal == Some(Goal::Join(id)), l.fault.is_some()),
            None => (false, false),
        };
        let ink = if fault { RED } else { self.tie_ink(tie) };
        let text = format!(
            "{}\nクリックで、つながる図形を選択\nLayers の行をここへドラッグすると加わります",
            tie.kind.about()
        );
        let off = tie.strength == Strength::Off;
        let title = row()
            .id(("tie", id))
            .h_full()
            .min_w_0()
            .flex_1()
            .gap(px(7.))
            .cursor_pointer()
            .text_size(px(12.))
            .when(off, |b| b.text_color(rgb(t.muted)))
            .child(self.tie_chip(tie))
            .child(div().truncate().flex_1().child(self.tie_name(id)))
            .when(!off && tie.strength != Strength::Hard, |b| {
                b.child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgb(t.muted))
                        .child(tie.strength.name()),
                )
            })
            .tooltip(tip(text))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, _, w, cx| {
                    s.act(Action::RelationShapes(id), w, cx);
                    s.layers.ties.followed = s.editor.selected().to_vec();
                    cx.notify()
                }),
            );
        let eye = self
            .button(
                cx,
                format!("tie-eye{id}"),
                Action::Strength(id, if off { Strength::Hard } else { Strength::Off }),
            )
            .px_0()
            .w(px(26.))
            .h(px(TIE))
            .child(icon(
                if off { CLOSED } else { EYE },
                if off { t.accent } else { t.muted },
                15.,
            ))
            .tooltip(tip(if off {
                "この関係をオンに戻します"
            } else {
                "この関係を一時的にオフにします"
            }));
        row()
            .w_full()
            .h(px(TIE))
            .rounded(px(5.))
            .when(target, |b| b.bg(rgba((ink << 8) | 0x40)))
            .child(self.fold_button(id, t.ink, cx))
            .child(title)
            .child(eye)
    }
    fn tie_member(&self, tie: Id, item: Id, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        let ed_tie = self.editor.relation(tie);
        let i = self.editor.item(item);
        let active = self.editor.selected().contains(&item);
        let lift = self.lift.as_ref().filter(|l| l.moved);
        let target = lift.is_some_and(|l| l.goal == Some(Goal::Join(tie)));
        let away = lift.is_some_and(|l| {
            l.held == Held::Member { tie, item } && matches!(l.goal, Some(Goal::Leave(_)))
        });
        let own = ed_tie.map_or(INK, |t| self.tie_ink(t));
        let ink = if lift.is_some_and(|l| l.fault.is_some()) {
            RED
        } else {
            own
        };
        let line = format!("tie-line{tie}-{item}");
        let title = row()
            .id(gpui::SharedString::from(format!("member{tie}-{item}")))
            .h_full()
            .min_w_0()
            .flex_1()
            .gap(px(8.))
            .cursor_pointer()
            .text_size(px(12.))
            .text_color(rgb(if active { t.accent } else { t.ink }))
            .child(icon(glyph(i), i.fill.or(i.stroke).unwrap_or(t.ink), 14.))
            .child(div().truncate().flex_1().child(i.name.clone()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    s.act(Action::Tool(Tool::Select), w, cx);
                    s.editor.select_item(item, e.modifiers.shift);
                    s.layers.ties.followed = s.editor.selected().to_vec();
                    if !s.scripted() {
                        s.lift(Held::Member { tie, item }, pt(e.position), false)
                    }
                    cx.notify()
                }),
            );
        row()
            .w_full()
            .h(px(TIE))
            .pl(px(27.))
            .relative()
            .rounded(px(5.))
            .group(line.clone())
            .child(
                // The color goes down along everything that the relation holds.
                div()
                    .absolute()
                    .left(px(11.))
                    .top_0()
                    .h_full()
                    .w(px(2.))
                    .bg(rgba((own << 8) | 0x99)),
            )
            .when(away, |b| b.opacity(0.35))
            .when(active, |b| b.bg(rgb(t.selected)))
            .when(!active && !target, |b| b.hover(move |s| s.bg(rgb(t.field))))
            .when(target, |b| b.bg(rgba((ink << 8) | 0x20)))
            .child(title)
            .when(self.editor.can_leave(tie, &[item]), |b| {
                let key = format!("take-out{tie}-{item}");
                b.child(
                    self.button(cx, key, Action::TakeOut(tie, item))
                        .px_0()
                        .w(px(26.))
                        .h(px(TIE))
                        .opacity(0.)
                        .group_hover(line, |s| s.opacity(1.))
                        .child(icon(REMOVE, t.muted, 11.))
                        .tooltip(tip("この関係から外します")),
                )
            })
    }
    /// All relations below the layers, open or folded like groups.
    pub(crate) fn tie_list(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let t = self.theme();
        let ed = &self.editor;
        let folded = &self.layers.collapsed;
        let mut lines = Vec::new();
        for tie in ed.doc().relations() {
            lines.push((tie.id, None));
            if !folded.contains(&tie.id) {
                let mut seen = HashSet::new();
                let items = tie.items().filter(|&id| seen.insert(id));
                lines.extend(items.map(|id| (tie.id, Some(id))))
            }
        }
        let n = lines.len();
        self.layers.ties.lines = lines;
        let count = ed.doc().relations().len();
        let old = std::mem::replace(&mut self.layers.ties.count, count);
        if n == 0 {
            return None;
        }
        let list = &mut self.layers.ties;
        if count == old + 1 {
            // The new one is the last.
            let head = list.lines.iter().rposition(|l| l.1.is_none());
            list.followed = ed.selected().to_vec();
            list.scroll
                .scroll_to_item(head.unwrap_or(0), ScrollStrategy::Top)
        } else if list.followed != ed.selected() && self.lift.is_none() {
            list.followed = ed.selected().to_vec();
            let holds = |id: Id| {
                let tie = ed.relation(id);
                tie.is_some_and(|t| t.items().any(|i| ed.selected().contains(&i)))
            };
            if let Some(k) = list.lines.iter().position(|l| holds(l.0)) {
                list.scroll.scroll_to_item(k, ScrollStrategy::Top)
            }
        }
        let rows = uniform_list(
            "ties",
            n,
            cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                range
                    .filter_map(|k| {
                        Some(match *s.layers.ties.lines.get(k)? {
                            (tie, None) => s.tie_head(tie, cx),
                            (tie, Some(item)) => s.tie_member(tie, item, cx),
                        })
                    })
                    .collect()
            }),
        )
        .track_scroll(self.layers.ties.scroll.clone())
        .size_full();
        Some(
            div()
                .flex()
                .flex_col()
                .h(px((n as f32 * TIE).min(8. * TIE) + 45.))
                .min_h(px(45. + 2. * TIE))
                .border_t_1()
                .border_color(rgb(t.edge))
                .child(
                    row()
                        .flex_none()
                        .px(px(15.))
                        .gap(px(8.))
                        .h(px(37.))
                        .child(icon(LINK, t.muted, 15.))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child("Relations"))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(t.muted))
                                .child(format!("{count}")),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .px(px(7.))
                        .pb(px(7.))
                        .child(rows),
                ),
        )
    }
}
fn row() -> Div {
    div().flex().items_center()
}
pub(crate) fn glyph(i: &Item) -> &'static str {
    match *i.made_from().0 {
        _ if i.text().is_some() => TEXT,
        Kind::Frame { .. } => FRAME,
        Kind::Ellipse => ELLIPSE,
        Kind::Rectangle { .. } => RECT,
        Kind::Superellipse(_) => SUPER,
        Kind::Radial(_) => RADIAL,
        Kind::Path(_) => CURVE,
    }
}

//! The list of parts, their section in the inspector, and what the canvas shows
//! while the content of a copy is edited.
use super::*;
use crate::{icons::*, paint, workspace::tip};
use gpui::{Div, FontWeight, Stateful, canvas, div, rgb, rgba};
use k_sg_core::{BezPath, Brushes, LinkedCopy, Part, Swatch};
use std::{collections::HashMap, rc::Rc, sync::Arc};

/// Buttons and keys for parts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PartAction {
    Make,
    Unique,
    Detach,
    /// Give a copy the colors of its part again.
    Reset,
    Insert(Id),
    Remove(Id),
}
/// A part that is being dragged out of the list, before it reaches the canvas.
#[derive(Clone, Copy)]
pub struct Carried {
    part: Id,
    from: Point,
    moved: bool,
}
impl Carried {
    pub(crate) fn new(part: Id, from: Point) -> Self {
        Self {
            part,
            from,
            moved: false,
        }
    }
}
/// Small pictures, made again when their part changes.
#[derive(Default)]
pub struct Pictures(HashMap<Id, (Arc<Part>, Rc<Vec<Swatch>>)>);
impl Pictures {
    fn get(&mut self, id: Id, part: &Arc<Part>, brushes: &Brushes) -> Rc<Vec<Swatch>> {
        match self.0.get(&id) {
            Some((known, picture)) if Arc::ptr_eq(known, part) => picture.clone(),
            _ => {
                let picture = Rc::new(part.picture(brushes));
                self.0.insert(id, (part.clone(), picture.clone()));
                picture
            }
        }
    }
}

const THUMB: f32 = 34.;

fn row() -> Div {
    div().flex().items_center()
}
/// The picture of a part, as large as fits.
pub(crate) fn thumb(picture: Rc<Vec<Swatch>>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            let all = picture.iter().map(|s| s.bounds);
            let Some(r) = all.reduce(|a, b| a.union(b)) else {
                return;
            };
            let room = f32::from(b.size.width) as f64 - 6.;
            let zoom = room / r.width().max(r.height()).max(1e-6);
            let center = pt(b.center());
            let map = |p: Point| center + (p - r.center()) * zoom;
            for s in picture.iter() {
                if let Some(mesh) = paint::build(&s.path, map, None) {
                    let alpha = (s.alpha * 255.).round() as u32;
                    w.paint_path(mesh, rgba((s.color << 8) | alpha))
                }
            }
        },
    )
    .size_full()
}

impl Studio {
    /// The color of everything that is linked.
    pub(crate) fn part_color(&self) -> u32 {
        if self.dark { 0xc79bff } else { 0x8b35d6 }
    }
    pub(crate) fn part_action(&mut self, a: PartAction) {
        let ed = &mut self.editor;
        self.note = match a {
            PartAction::Make => match ed.make_part() {
                Ok(()) => {
                    "Part にしました   ·   Alt＋ドラッグで連動するコピー   ·   ダブルクリックで中を編集".into()
                }
                Err(msg) => msg.into(),
            },
            PartAction::Unique => match ed.make_unique() {
                Ok(()) => "別の Part に分けました   ·   ほかのコピーとは連動しません".into(),
                Err(msg) => msg.into(),
            },
            PartAction::Detach => match ed.detach() {
                Ok(()) => "連動を外し、普通の図形に戻しました".into(),
                Err(msg) => msg.into(),
            },
            PartAction::Reset => match ed.reset_look() {
                Ok(()) => "Part と同じ色と線に戻しました".into(),
                Err(msg) => msg.into(),
            },
            PartAction::Remove(id) => match ed.remove_part(id) {
                Ok(()) => "使っていない Part を消しました".into(),
                Err(msg) => msg.into(),
            },
            PartAction::Insert(id) => {
                let at = self.camera.world(Point::ZERO);
                self.editor.insert_part(id, at);
                self.tool = Tool::Select;
                String::new()
            }
        }
    }
    /// Follow a part from the list. True as long as it has not become a copy.
    pub(crate) fn carry(&mut self, p: Point) -> bool {
        let Some(c) = &mut self.carried else {
            return false;
        };
        c.moved |= p.distance(c.from) >= 4.;
        if c.moved && self.view.contains(p) {
            let part = c.part;
            self.carried = None;
            self.tool = Tool::Select;
            self.leave_tools();
            self.cursor = self.world(p);
            self.editor.press_part(part, self.cursor, self.camera.zoom);
        }
        true
    }
    /// Let go of a part. Without a movement this was a click, which places a
    /// copy in the middle of the view.
    pub(crate) fn drop_carried(&mut self) -> bool {
        let Some(c) = self.carried.take() else {
            return false;
        };
        if !c.moved {
            self.part_action(PartAction::Insert(c.part))
        }
        true
    }
    fn part_row(&mut self, id: Id, part: &Arc<Part>, chosen: bool, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        let uses = self.editor.doc().copies(id).count();
        let picture = self.pictures.get(id, part, self.editor.doc().brushes());
        let title = row()
            .id(("part", id))
            .h_full()
            .min_w_0()
            .flex_1()
            .gap(px(9.))
            .cursor(gpui::CursorStyle::OpenHand)
            .child(
                div()
                    .size(px(THUMB))
                    .flex_none()
                    .rounded(px(5.))
                    .bg(rgb(if self.dark { 0xe4e5ea } else { t.surface }))
                    .child(thumb(picture)),
            )
            .child(
                div()
                    .truncate()
                    .flex_1()
                    .text_size(px(12.5))
                    .child(part.name.clone()),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(if uses == 0 {
                        t.muted
                    } else {
                        self.part_color()
                    }))
                    .child(format!("{uses}個")),
            )
            .tooltip(tip("ドラッグでキャンバスに置く   ·   クリックで中央に置く"))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    if s.scripted() || s.editor.dragging() {
                        return;
                    }
                    // Finish what the pen draws, like any other tool change.
                    s.act(Action::Tool(Tool::Select), w, cx);
                    s.carried = Some(Carried::new(id, pt(e.position)));
                    cx.stop_propagation()
                }),
            );
        row()
            .w_full()
            .h(px(42.))
            .flex_none()
            .px(px(4.))
            .rounded(px(6.))
            .when(chosen, |b| b.bg(rgb(t.selected)))
            .when(!chosen, |b| b.hover(move |s| s.bg(rgb(t.field))))
            .child(title)
            .when(uses == 0, |b| {
                b.child(
                    self.button(
                        cx,
                        format!("remove-part{id}"),
                        Action::Part(PartAction::Remove(id)),
                    )
                    .px_0()
                    .w(px(24.))
                    .child(icon(REMOVE, t.muted, 12.)),
                )
            })
    }
    /// In view below the layers as soon as there is a part.
    pub(crate) fn parts_panel(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let t = self.theme();
        let parts: Vec<_> = self
            .editor
            .doc()
            .parts()
            .iter()
            .map(|(&id, p)| (id, p.clone()))
            .collect();
        self.pictures
            .0
            .retain(|id, _| parts.iter().any(|p| p.0 == *id));
        if parts.is_empty() {
            return None;
        }
        let chosen = self.editor.selected_copy().map(|c| c.part);
        let mut list = div()
            .id("parts")
            .flex()
            .flex_col()
            .px(px(7.))
            .pb(px(7.))
            .max_h(px(224.))
            .overflow_y_scroll();
        for (id, part) in &parts {
            list = list.child(self.part_row(*id, part, chosen == Some(*id), cx))
        }
        Some(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .border_t_1()
                .border_color(rgb(t.edge))
                .child(
                    row()
                        .px(px(15.))
                        .gap(px(8.))
                        .h(px(38.))
                        .child(icon(PART, t.muted, 15.))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child("Parts")),
                )
                .child(list),
        )
    }
    pub(crate) fn part_section(&self, cx: &mut Context<Self>, copy: LinkedCopy) -> Stateful<Div> {
        let others = copy.uses - 1;
        let state = match (copy.entered, others) {
            (_, 0) => None,
            (true, _) => Some(format!("ほかのコピー {others}個も変わります")),
            (false, _) => Some(format!("コピー {}個が連動", copy.uses)),
        };
        let button =
            |cx: &mut Context<Self>, name, tip: &str, a| self.tile(cx, name, tip, Action::Part(a));
        self.section("Part")
            .children(state.map(|text| self.hint(text).text_color(rgb(self.part_color()))))
            .child(
                row()
                    .gap(px(4.))
                    .when(others > 0, |b| {
                        b.child(button(
                            cx,
                            "Make unique",
                            "このコピーだけを別の Part に分けます",
                            PartAction::Unique,
                        ))
                    })
                    .child(button(
                        cx,
                        "Detach",
                        "普通の図形に戻します\nCtrl Shift K",
                        PartAction::Detach,
                    )),
            )
            .when(copy.recolored, |b| {
                b.child(row().child(button(
                    cx,
                    "Reset colors",
                    "Part と同じ色と線に戻します",
                    PartAction::Reset,
                )))
            })
    }
    /// The copy whose content the current tool changes.
    fn edited_copy(&self) -> Option<LinkedCopy> {
        let inside = matches!(
            self.tool,
            Tool::Direct | Tool::Serif | Tool::Width | Tool::Build
        );
        self.editor.selected_copy().filter(|c| c.entered || inside)
    }
    /// Outline what changes along with the edited copy, and name that copy.
    pub(crate) fn draw_copies(
        &self,
        w: &mut Window,
        cx: &mut App,
        map: impl Fn(Point) -> Point + Copy,
    ) {
        let ed = &self.editor;
        let Some(copy) = self.edited_copy() else {
            return;
        };
        let color = self.part_color();
        for id in ed.twins(copy.group) {
            let r = ed.eval(id).rect;
            let shown = Rect::from_points(map(r.origin()), map(Point::new(r.x1, r.y1)));
            if shown
                .inflate(200., 200.)
                .intersect(self.view)
                .is_zero_area()
            {
                continue;
            }
            let shape: Option<&BezPath> = match ed.flowing(id) {
                Some(whole) => whole,
                None => Some(ed.eval(id).outline()),
            };
            if let Some(shape) = shape {
                if let Some(glow) = paint::build(shape, map, Some(7.)) {
                    w.paint_path(glow, rgba((color << 8) | 0x38))
                }
                paint::path(w, shape, map, Some(1.75), color)
            }
        }
        let members = ed
            .doc()
            .items()
            .filter(|i| ed.doc().copy_of(i) == Some(copy.group) && !ed.hidden(i.id));
        let Some(r) = members
            .map(|i| ed.eval(i.id).rect)
            .reduce(|a, b| a.union(b))
        else {
            return;
        };
        let corner = map(Point::new(r.x0, r.y1)) + Vec2::new(-8., 14.);
        let name = &ed.doc().parts()[&copy.part].name;
        let text = if copy.uses > 1 {
            format!("{name}   ·   {}個すべてに反映", copy.uses)
        } else {
            name.clone()
        };
        paint::flag(w, cx, corner, text, color)
    }
}

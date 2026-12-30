//! Relations between shapes and kept symmetry, in the inspector and on the
//! canvas.
use super::*;
use crate::{
    paint::{flag, path, pos},
    workspace::tip,
};
use gpui::{App, Div, PathBuilder, Stateful, div, quad, rgb, rgba};

/// The color of everything that ties shapes together.
pub(crate) const INK: u32 = 0x9a4dff;
pub(crate) const RED: u32 = 0xd51b50;
/// Colors that tell relations from each other, and those on a dark ground.
/// Blue is the selection, and red a conflict.
const HUES: [(u32, u32); Tag::HUES] = [
    (INK, 0xc9a4ff),
    (0xb85c00, 0xffb066),
    (0x0b857a, 0x62d6c8),
    (0xc0339f, 0xf59adf),
    (0x64780f, 0xc3d65c),
    (0x0a79b5, 0x7cc8f5),
];
/// Parts of a new radial symmetry.
pub(crate) const PETALS: u32 = 6;
/// More of them would only push the rest of the inspector away.
const LISTED: usize = 6;

/// Signs in one row of Layers. The name needs the rest.
const SIGNS: usize = 3;

/// A sign on the canvas that can be pressed.
pub(crate) struct Badge {
    /// In the coordinates of the window.
    pub area: Rect,
    pub relation: Id,
    pub sign: usize,
    text: String,
    ink: u32,
}

impl Studio {
    fn relating(&self) -> bool {
        matches!(self.tool, Tool::Select | Tool::Direct) && self.shaping.is_none()
    }
    /// Signs of the relations at the selection, without covering each other.
    pub(crate) fn badges(&self) -> Vec<Badge> {
        let mut all: Vec<Badge> = Vec::new();
        if !self.relating() {
            return all;
        }
        let ed = &self.editor;
        for m in ed.relation_marks() {
            let clash = m.broken || ed.clashing().contains(&m.relation);
            let ink = match m.strength {
                _ if clash => RED,
                Strength::Off => 0x8c929c,
                _ => self.hue(m.relation),
            };
            let text = m.text();
            for (k, &p) in m.signs.iter().enumerate() {
                let width = 16. + text.chars().count() as f64 * 6.6;
                let p = self.view.center() + self.camera.screen(p).to_vec2();
                let mut area = Rect::from_center_size(p, (width, 22.));
                while let Some(b) = all.iter().find(|b| b.area.overlaps(area)) {
                    let down = b.area.y1 + 2. - area.y0;
                    area = area + Vec2::new(0., down)
                }
                all.push(Badge {
                    area,
                    relation: m.relation,
                    sign: k,
                    text: text.clone(),
                    ink,
                })
            }
        }
        all
    }
    pub(crate) fn badge_at(&self, q: Point) -> Option<(Id, usize)> {
        if self.editor.dragging() {
            return None;
        }
        let p = self.view.center() + self.camera.screen(q).to_vec2();
        let all = self.badges();
        let hit = all.iter().rev().find(|b| b.area.contains(p))?;
        Some((hit.relation, hit.sign))
    }
    pub(crate) fn draw_relations(
        &self,
        w: &mut Window,
        cx: &mut App,
        map: impl Fn(Point) -> Point + Copy,
    ) {
        let badges = self.badges();
        if badges.is_empty() {
            return;
        }
        for m in self.editor.relation_marks() {
            let ink = badges
                .iter()
                .find(|b| b.relation == m.relation)
                .map_or(INK, |b| b.ink);
            let dashed = matches!(m.strength, Strength::Guide | Strength::Off);
            for span in &m.spans {
                let [a, b] = span.map(map);
                if a.distance(b) < 1. {
                    continue;
                }
                let tick = {
                    let v = (b - a).normalize() * 5.;
                    Vec2::new(-v.y, v.x)
                };
                let mut line = BezPath::new();
                for (p, q) in [(a, b), (a - tick, a + tick), (b - tick, b + tick)] {
                    line.move_to(p);
                    line.line_to(q)
                }
                if dashed {
                    dash(w, a, b, ink)
                } else {
                    path(w, &line, |p| p, Some(4.), 0xffffff);
                    path(w, &line, |p| p, Some(1.6), ink)
                }
            }
        }
        let hot = self.badge_at(self.cursor).filter(|_| self.pointing());
        for b in badges {
            let typing = self.number.as_ref().and_then(|n| {
                (n.field == Field::Relation(b.relation)).then(|| format!("{}│", n.text))
            });
            if typing.is_some() || hot == Some((b.relation, b.sign)) {
                let area = b.area.inflate(2.5, 2.5);
                w.paint_quad(quad(
                    crate::paint::bounds(area),
                    px(7.),
                    rgba(0),
                    px(2.),
                    rgb(b.ink),
                    gpui::BorderStyle::Solid,
                ))
            }
            flag(w, cx, b.area.origin(), typing.unwrap_or(b.text), b.ink)
        }
    }

    // Symmetry

    /// The axis or center that the selected shape keeps.
    pub(crate) fn draw_axis(&self, w: &mut Window, map: impl Fn(Point) -> Point + Copy) {
        if !self.relating() {
            return;
        }
        let Some(axis) = self.editor.symmetry_axis() else {
            return;
        };
        let z = self.camera.zoom;
        if let [a, b] = self.editor.axis_grips(z)[..] {
            dash(w, map(a), map(b), INK);
            let hot = self.pointing() && self.editor.axis_grip_at(self.cursor, z)
                || self.editor.dragging_axis();
            for p in [map(a), map(b)] {
                let r = if hot { 8.5 } else { 6.5 };
                let mut diamond = BezPath::new();
                diamond.move_to(p - Vec2::new(r, 0.));
                for v in [(0., -r), (r, 0.), (0., r)] {
                    diamond.line_to(p + Vec2::from(v))
                }
                diamond.close_path();
                path(w, &diamond, |p| p, Some(4.), 0xffffff);
                path(w, &diamond, |p| p, None, INK)
            }
        } else {
            let r = self.editor.curve_id().map(|id| self.editor.eval(id).rect);
            let reach = r.map_or(0., |r| r.width().max(r.height()) * 0.5);
            center(w, map, &axis, reach)
        }
    }
    /// What a click would make of the shape under the pointer.
    pub(crate) fn draw_plan(&self, w: &mut Window, map: impl Fn(Point) -> Point + Copy) {
        let Some(Ok((axis, new))) = self.plan() else {
            return;
        };
        if let Some(area) = crate::paint::build(&new, map, None) {
            w.paint_path(area, rgba((INK << 8) | 0x38))
        }
        path(w, &new, map, Some(2.4), INK);
        let r = self.editor.curve_id().map(|id| self.editor.eval(id).rect);
        let reach = r.map_or(0., |r| r.width().hypot(r.height()) * 0.5) + 24. / self.camera.zoom;
        if axis.kind == SymmetryKind::Mirror {
            let n = axis.normal() * reach;
            let along = Vec2::new(-n.y, n.x);
            dash(w, map(axis.at - along), map(axis.at + along), INK)
        } else {
            center(w, map, &axis, reach)
        }
    }
    fn plan(&self) -> Option<Result<(Axis, BezPath), &'static str>> {
        let kind = self.shaping?;
        self.pointing()
            .then(|| self.editor.plan_symmetry(kind, PETALS, self.cursor))
    }
    /// Make the shape symmetric from the side under the pointer.
    pub(crate) fn apply_plan(&mut self, q: Point) {
        let Some(kind) = self.shaping else { return };
        match self.editor.make_symmetric(kind, PETALS, q) {
            Ok(()) => {
                self.shaping = None;
                self.target = None;
                self.note = "対称にしました   ·   点を動かすと、ほかの側も同じように動きます".into()
            }
            Err(msg) => self.note = msg.into(),
        }
    }
    /// Whether the pointer could pull the axis.
    pub(crate) fn over_axis(&self) -> bool {
        self.relating()
            && self.pointing()
            && !self.editor.dragging()
            && self.editor.axis_grip_at(self.cursor, self.camera.zoom)
    }
    pub(crate) fn plan_hint(&self) -> &'static str {
        match self.plan() {
            Some(Err(msg)) => msg,
            _ => "残す側にポインターを重ねてクリック   ·   紫の線が結果   ·   Esc で取り消し",
        }
    }
    pub(crate) fn symmetry_panel(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        self.editor.curve_id()?;
        let axis = self.editor.symmetry_axis();
        let kinds = SymmetryKind::ALL.map(|kind| {
            let on = self
                .shaping
                .map_or(axis.is_some_and(|a| a.kind == kind), |k| k == kind);
            let text = match kind {
                SymmetryKind::Mirror => {
                    "左右か上下を対称にします\nポインターがある側の形が残ります"
                }
                SymmetryKind::Point => "180° 回すと重なる形にします",
                SymmetryKind::Radial => "中心の周りに同じ形を並べます",
            };
            self.choice(cx, kind.name(), on, text, Action::Shape(kind))
        });
        let mut panel = self.section("Symmetry").child(line().children(kinds));
        if self.shaping.is_some() {
            return Some(panel.child(self.hint("キャンバスで、残す側をクリックします。")));
        }
        let Some(axis) = axis else {
            return Some(panel);
        };
        let release = self.tile(
            cx,
            "Release",
            "今の形のまま、連動をやめます",
            Action::ReleaseSymmetry,
        );
        let number = match axis.kind {
            SymmetryKind::Mirror => {
                Some(self.field(cx, "Axis angle", Field::AxisAngle, axis.angle(), 0.5))
            }
            SymmetryKind::Point => None,
            SymmetryKind::Radial => Some(self.field(
                cx,
                "Count",
                Field::SymmetryCount,
                f64::from(axis.count),
                0.1,
            )),
        };
        panel = panel.child(line().children(number).child(release));
        Some(panel)
    }

    // Relations

    pub(crate) fn relation_panel(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let t = self.theme();
        let ed = &self.editor;
        let clash = ed.clashing();
        let mut list: Vec<&Tie> = ed.selected_relations().collect();
        list.extend(
            clash
                .iter()
                .filter(|id| !list.iter().any(|t| t.id == **id))
                .filter_map(|&id| ed.relation(id))
                .collect::<Vec<_>>(),
        );
        // What cannot be used is only shown where several shapes ask for it.
        let several = ed.selected().len() > 1 || ed.anchors().len() > 1;
        let kinds = RelationKind::ALL.into_iter().filter_map(|kind| {
            let fits = ed.can_relate(kind);
            if !fits && !several {
                return None;
            }
            let name = kind.name();
            let tile = if fits {
                let on = ed.related(kind).is_some();
                self.choice(cx, name, on, kind.about(), Action::Relate(kind))
            } else {
                let note = format!("{}\nこの選択には付けられません", kind.about());
                self.tile(cx, name, "", Action::Relate(kind))
                    .cursor_default()
                    .bg(rgb(t.panel))
                    .text_color(rgb(t.dot))
                    .tooltip(tip(note))
            };
            Some(tile.h(px(25.)))
        });
        let kinds: Vec<_> = kinds.collect();
        if kinds.is_empty() && list.is_empty() {
            return None;
        }
        let mut panel = self.section("Relations");
        if !clash.is_empty() {
            panel = panel
                .child(self.error("赤い関係が両立しません。片方を Soft にするか、外してください。"))
        }
        // Relations in trouble come first.
        list.sort_by_key(|t| !clash.contains(&t.id));
        let more = list.len().saturating_sub(LISTED);
        for tie in list.into_iter().take(LISTED) {
            panel = panel.child(self.relation_entry(cx, tie, clash.contains(&tie.id)))
        }
        Some(
            panel
                .when(more > 0, |b| b.child(self.hint(format!("ほかに {more}件"))))
                .children(pairs(kinds)),
        )
    }
    /// The sign of a relation in the left panel. A filled one also holds something
    /// that is selected.
    pub(crate) fn tie_chip(&self, tie: &Tie) -> Div {
        let ed = &self.editor;
        let ink = self.tie_ink(tie);
        let on = tie.items().any(|id| ed.selected().contains(&id));
        let light = HUES.iter().find(|h| h.0 == ink).map(|h| h.1);
        let plain = match ink {
            RED if self.dark => 0xff7684,
            _ if self.dark => light.unwrap_or(ink),
            _ => ink,
        };
        let fg = if on { 0xffffff } else { plain };
        let number = self.tag(tie.id).number;
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .flex_none()
            .h(px(18.))
            .px(px(4.))
            .rounded(px(5.))
            .bg(rgba((ink << 8) | if on { 0xff } else { 0x26 }))
            .text_color(rgb(fg))
            .text_size(px(9.5))
            .child(crate::icons::icon(
                crate::menus::relation_icon(tie.kind),
                fg,
                12.,
            ))
            .when_some(number, |b, n| b.child(format!("{n}")))
    }
    fn tag(&self, id: Id) -> Tag {
        self.layers.tags.get(&id).copied().unwrap_or_default()
    }
    fn hue(&self, id: Id) -> u32 {
        HUES[self.tag(id).hue].0
    }
    /// What a relation is called beside others of its kind.
    pub(crate) fn tie_name(&self, id: Id) -> String {
        let tie = self.editor.relation(id);
        tie.map_or(String::new(), |t| self.tag(id).name(t.kind))
    }
    pub(crate) fn tie_ink(&self, tie: &Tie) -> u32 {
        if self.editor.clashing().contains(&tie.id) {
            RED
        } else if tie.strength == Strength::Off {
            0x8c929c
        } else {
            self.hue(tie.id)
        }
    }
    fn chip(&self, ink: u32, on: bool, text: String) -> Div {
        let light = HUES.iter().find(|h| h.0 == ink).map(|h| h.1);
        let plain = match ink {
            RED if self.dark => 0xff7684,
            _ if self.dark => light.unwrap_or(ink),
            _ => ink,
        };
        div()
            .flex_none()
            .px(px(4.))
            .rounded(px(4.))
            .text_size(px(10.))
            .bg(rgba((ink << 8) | if on { 0xff } else { 0x26 }))
            .text_color(rgb(if on { 0xffffff } else { plain }))
            .child(text)
    }
    /// Signs of the relations of a shape, for its row in Layers.
    pub(crate) fn layer_ties(&self, cx: &mut Context<Self>, item: Id, ties: &[&Tie]) -> Div {
        let (shown, rest) = ties.split_at(ties.len().min(SIGNS));
        let signs = shown.iter().map(|tie| {
            let id = tie.id;
            let ink = self.tie_ink(tie);
            let text = format!(
                "{}   ·   {}\nクリックで、つながる図形を選択",
                self.tie_name(id),
                tie.members()
            );
            self.tie_chip(tie)
                .id(gpui::SharedString::from(format!("tie-{item}-{id}")))
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(ink)).text_color(rgb(0xffffff)))
                .tooltip(tip(text))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |s, _, w, cx| {
                        cx.stop_propagation();
                        s.act(Action::RelationShapes(id), w, cx);
                        s.layers.stay(&s.editor);
                        cx.notify()
                    }),
                )
        });
        let signs: Vec<_> = signs.collect();
        line()
            .flex_none()
            .gap(px(3.))
            .children(signs)
            .when(!rest.is_empty(), |b| {
                let names: Vec<_> = rest.iter().map(|t| self.tie_name(t.id)).collect();
                let more = self.chip(INK, false, format!("+{}", rest.len()));
                let more = more.id(gpui::SharedString::from(format!("ties-{item}")));
                b.child(more.tooltip(tip(names.join("\n"))))
            })
    }
    fn relation_entry(&self, cx: &mut Context<Self>, tie: &Tie, clash: bool) -> Div {
        let t = self.theme();
        let id = tie.id;
        let head = line()
            .child(
                self.button(cx, format!("relation-{id}"), Action::RelationShapes(id))
                    .flex_1()
                    .h(px(24.))
                    .px(px(5.))
                    .justify_start()
                    .text_size(px(12.))
                    .child(self.tie_chip(tie))
                    .child(self.tie_name(id))
                    .child(
                        div()
                            .text_color(rgb(t.muted))
                            .child(format!("{}", tie.members())),
                    )
                    .tooltip(tip(format!(
                        "{}\nクリックで、つながる図形を選択\nShift＋クリックで図形を選び足すと、Add selected で加えられます",
                        tie.kind.about()
                    ))),
            )
            .child(
                self.button(cx, format!("untie-{id}"), Action::Unrelate(id))
                    .h(px(24.))
                    .px(px(7.))
                    .text_size(px(12.))
                    .child("Remove")
                    .tooltip(tip("この関係をなくします")),
            );
        let joining = self.editor.joining(id).map(|how| {
            let (name, text) = match how {
                Joining::Add(n) => (
                    "Add selected",
                    format!("選択中の {n}つを、この関係に加えます"),
                ),
                Joining::TakeOut(n) => (
                    "Take out selected",
                    format!("選択中の {n}つを、この関係から外します"),
                ),
            };
            self.button(cx, format!("join-{id}"), Action::Join(id))
                .w_full()
                .h(px(24.))
                .text_size(px(12.))
                .bg(rgb(t.field))
                .child(name)
                .tooltip(tip(text))
        });
        let strengths = Strength::ALL.map(|s| {
            let text = match s {
                Strength::Hard => "必ず守ります",
                Strength::Soft => "なるべく守ります。Hard の関係と操作が優先です",
                Strength::Guide => "見せるだけで、形は変えません",
                Strength::Off => "一時的に無効にします",
            };
            let on = tie.strength == s;
            self.choice(cx, s.name(), on, text, Action::Strength(id, s))
                .id(gpui::SharedString::from(format!("{}-{id}", s.name())))
                .h(px(22.))
                .text_size(px(11.))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(5.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(if clash { RED } else { t.edge }))
            .child(head)
            .children(joining)
            .child(line().children(strengths))
            .children(tie.kind.measure().map(|name| {
                let value = self.editor.relation_value(id).unwrap_or_default();
                line().child(self.field(cx, name, Field::Relation(id), value, 1.))
            }))
    }
}
fn line() -> Div {
    div().flex().items_center().gap(px(4.))
}
fn pairs(all: Vec<Stateful<Div>>) -> Vec<Div> {
    let mut lines = vec![];
    let mut rest = all.into_iter();
    while let Some(first) = rest.next() {
        let second = rest.next();
        let filler = second.is_none().then(|| div().flex_1());
        lines.push(line().child(first).children(second).children(filler))
    }
    lines
}
fn dash(w: &mut Window, a: Point, b: Point, ink: u32) {
    for (width, color) in [(3.6, 0xffffff), (1.6, ink)] {
        let mut line = PathBuilder::stroke(px(width)).dash_array(&[px(7.), px(5.)]);
        line.move_to(pos(a));
        line.line_to(pos(b));
        if let Ok(line) = line.build() {
            w.paint_path(line, rgb(color))
        }
    }
}
/// A center with the borders of its parts.
fn center(w: &mut Window, map: impl Fn(Point) -> Point, axis: &Axis, reach: f64) {
    let c = map(axis.at);
    if axis.kind == SymmetryKind::Radial {
        let step = std::f64::consts::TAU / f64::from(axis.count);
        for k in 0..axis.count {
            let v = Vec2::from_angle(axis.toward + (f64::from(k) + 0.5) * step);
            dash(w, c + v * 8., map(axis.at + v * reach), INK)
        }
    }
    let r = 5.5;
    w.paint_quad(quad(
        crate::paint::bounds(Rect::from_center_size(c, (2. * r, 2. * r))),
        px(r as f32),
        rgb(INK),
        px(2.),
        rgb(0xffffff),
        gpui::BorderStyle::Solid,
    ))
}

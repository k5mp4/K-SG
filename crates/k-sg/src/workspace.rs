//! Layer hierarchy and floating tool palette.
use super::*;
use crate::icons::*;
use gpui::{
    Div, FontWeight, ScrollStrategy, UniformListScrollHandle, div, rgb, rgba, uniform_list,
};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Layers {
    pub(crate) collapsed: HashSet<Id>,
    /// Show the separate Parts panel instead of Layers + Relations.
    pub(crate) parts_tab: bool,
    /// Each line with its depth.
    pub(crate) order: Vec<(Layer, usize)>,
    /// The same on the screen. During a drag there is a gap instead of what is
    /// held.
    pub(crate) lines: Vec<(Option<Layer>, usize)>,
    /// Where lines are at the moment, from the top of the list.
    pub(crate) place: HashMap<Layer, f32>,
    pub(crate) stepped: Option<Instant>,
    pub(crate) ties: lift::Ties,
    /// Colors and numbers of the relations.
    pub(crate) tags: HashMap<Id, Tag>,
    generation: Option<(u64, usize)>,
    pub(crate) scroll: UniformListScrollHandle,
    /// The selection that the list has last moved to, with its line.
    followed: Vec<Id>,
    target: Option<Layer>,
    row: Option<usize>,
}
impl Layers {
    pub fn toggle(&mut self, id: Id) {
        if !self.collapsed.insert(id) {
            self.collapsed.remove(&id);
        }
        self.generation = None
    }
    pub fn open(&mut self, id: Id) {
        if self.collapsed.contains(&id) {
            self.toggle(id)
        }
    }
    /// Show the selection again, even if it stays the same.
    pub fn refollow(&mut self) {
        self.followed.clear();
        self.target = None
    }
    /// Lines above and below which nothing is shown.
    #[cfg(test)]
    pub fn window(&self) -> (f32, f32) {
        let state = self.scroll.0.borrow();
        let top = -f32::from(state.base_handle.offset().y) / 31.;
        let size = state.last_item_size.unwrap();
        (top, top + f32::from(size.item.height) / 31.)
    }
    #[cfg(test)]
    pub fn scroll_by_hand(&self, line: f32) {
        let state = self.scroll.0.borrow();
        state
            .base_handle
            .set_offset(gpui::point(px(0.), px(-31. * line)))
    }
    /// The pointer is on the list, so its lines must not move.
    pub fn stay(&mut self, ed: &Editor) {
        self.followed = ed.selected().to_vec();
        self.target = ed.selected_layer()
    }
    /// Open what hides the line of the selection and return where to scroll.
    /// Scrolling and folding by hand last until the selection or its line changes.
    fn follow(&mut self, ed: &Editor) -> Option<usize> {
        let edited = self
            .generation
            .is_some_and(|g| g != (ed.revision(), ed.roots().len()));
        let mut chosen = false;
        if edited || self.followed != ed.selected() {
            let target = ed.selected_layer();
            chosen = target != self.target;
            self.stay(ed);
            if chosen && let Some(id) = ed.primary() {
                let item = ed.item(id);
                let groups: Vec<_> = ed.doc().chain(item).collect();
                let whole = groups.iter().position(|&g| target == Some(Layer::Group(g)));
                let around = groups.into_iter().skip(whole.map_or(0, |k| k + 1));
                for id in around.chain(item.parent) {
                    self.open(id)
                }
            }
        }
        self.sync(ed);
        let before = self.row;
        self.row = self
            .target
            .and_then(|t| self.order.iter().position(|&(l, _)| l == t));
        self.row.filter(|_| chosen || edited && self.row != before)
    }
    fn sync(&mut self, ed: &Editor) {
        let generation = (ed.revision(), ed.doc().items().count());
        if self.generation == Some(generation) {
            return;
        }
        self.tags = ed.doc().relation_tags();
        self.order.clear();
        for (layer, depth) in ed.layers(None, &self.collapsed) {
            self.order.push((layer, depth));
            if let Layer::Item(id) = layer
                && ed.item(id).kind.frame()
                && !self.collapsed.contains(&id)
            {
                let inside = ed.layers(Some(id), &self.collapsed);
                self.order.extend(inside.iter().map(|&(l, d)| (l, d + 1)))
            }
        }
        self.generation = Some(generation)
    }
}

struct Tip(String);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(rgb(0x24262e))
            .rounded(px(5.))
            .py(px(5.))
            .px(px(9.))
            .text_color(rgb(0xffffff))
            .text_size(px(12.))
            .max_w(px(300.))
            .children(self.0.lines().map(str::to_owned))
    }
}
/// Explain a control while the pointer rests on it.
pub(crate) fn tip(text: impl Into<String>) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView {
    let text = text.into();
    move |_, cx| {
        let text = text.clone();
        cx.new(|_| Tip(text)).into()
    }
}
fn row() -> Div {
    div().flex().items_center()
}
impl Studio {
    /// Space on the left. Deep nesting must not push the names out of view.
    pub(crate) fn indent(depth: usize) -> Pixels {
        px(depth.min(6) as f32 * 14.)
    }
    pub(crate) fn fold_button(
        &self,
        id: Id,
        color: u32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let glyph = if self.layers.collapsed.contains(&id) {
            NEXT
        } else {
            DOWN
        };
        self.button(cx, format!("fold{id}"), Action::Collapse(id))
            .px_0()
            .w(px(21.))
            .child(icon(glyph, color, 14.))
    }
    /// Stays out of the way until the pointer is on the line, unless hidden.
    fn eye(&self, id: Id, hidden: bool, a: Action, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let (glyph, color) = if hidden {
            (CLOSED, t.accent)
        } else {
            (EYE, t.muted)
        };
        self.button(cx, format!("eye{id}"), a)
            .w(px(26.))
            .px_0()
            .when(!hidden, |b| {
                b.opacity(0.)
                    .group_hover(format!("line{id}"), |s| s.opacity(1.))
            })
            .child(icon(glyph, color, 15.))
    }
    fn group_row(&self, id: Id, depth: usize, chosen: bool, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        let group = &self.editor.doc().groups()[&id];
        let hidden = self.editor.group_hidden(id);
        let color = if hidden {
            t.dot
        } else if chosen {
            t.accent
        } else {
            t.ink
        };
        let linked = group.part.is_some();
        let glyph = if linked {
            PART
        } else if group.mask.is_some() {
            MASK
        } else if group.metaball.is_some() || group.morph.is_some() {
            METABALL
        } else {
            STACK
        };
        let title = row()
            .id(("group", id))
            .h_full()
            .min_w_0()
            .flex_1()
            .cursor_pointer()
            .gap(px(8.))
            .text_color(rgb(color))
            .text_size(px(12.5))
            .rounded(px(4.))
            .when(!chosen, |b| b.hover(move |s| s.bg(rgb(t.field))))
            .child(icon(
                glyph,
                if linked && !hidden {
                    self.part_color()
                } else {
                    color
                },
                15.,
            ))
            .child(div().truncate().flex_1().child(group.name.clone()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    if s.editor.group_hidden(id) {
                        return;
                    }
                    let keep = matches!(
                        s.tool,
                        Tool::Build | Tool::Pivot | Tool::Serif | Tool::Width
                    );
                    let tool = if keep { s.tool } else { Tool::Select };
                    s.act(Action::Tool(tool), w, cx);
                    s.press_line(Layer::Group(id), e);
                    if e.click_count >= 2 {
                        s.act(Action::Rename, w, cx)
                    }
                    cx.notify()
                }),
            );
        row()
            .w_full()
            .h(px(31.))
            .rounded(px(5.))
            .pl(Self::indent(depth))
            .group(format!("line{id}"))
            .when(chosen, |b| b.bg(rgb(t.selected)))
            .when(self.lands_in(Layer::Group(id)), |b| {
                b.bg(rgba((t.accent << 8) | 0x38))
            })
            .when(self.taken_away(Layer::Group(id)), |b| b.opacity(0.35))
            .child(self.fold_button(id, color, cx))
            .child(title)
            .child(self.eye(id, hidden, Action::GroupVisibility(id), cx))
    }
    fn layer_row(&self, id: Id, depth: usize, ties: &[&Tie], cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        let i = self.editor.item(id);
        let active = self.editor.selected().contains(&id);
        let muted = self.editor.hidden(id);
        let color = if muted {
            t.dot
        } else if active {
            t.accent
        } else {
            t.ink
        };
        let frame = i.kind.frame();
        let symbol = lift::glyph(i);
        let mut line = row()
            .w_full()
            .h(px(31.))
            .rounded(px(5.))
            .pl(Self::indent(depth))
            .group(format!("line{id}"))
            .when(active, |b| b.bg(rgb(t.selected)))
            .when(!active && self.hover == Some(id), |b| b.bg(rgb(t.field)))
            .when(self.lands_in(Layer::Item(id)), |b| {
                b.bg(rgba((t.accent << 8) | 0x38))
            })
            .when(self.taken_away(Layer::Item(id)), |b| b.opacity(0.35));
        if frame && !self.editor.children(id).is_empty() {
            line = line.child(self.fold_button(id, color, cx))
        } else {
            line = line.child(div().w(px(21.)))
        }
        let title = row()
            .id(("layer", id))
            .h_full()
            .min_w_0()
            .flex_1()
            .cursor_pointer()
            .gap(px(8.))
            .text_color(rgb(color))
            .text_size(px(12.5))
            .rounded(px(4.))
            .when(!active, |b| b.hover(move |s| s.bg(rgb(t.field))))
            .when(frame, |b| b.font_weight(FontWeight::SEMIBOLD))
            .child(icon(
                symbol,
                if muted {
                    t.dot
                } else if frame {
                    color
                } else {
                    i.fill.or(i.stroke).unwrap_or(color)
                },
                15.,
            ))
            .child(div().truncate().flex_1().child(i.name.clone()))
            .when(self.editor.in_combination(id), |b| {
                b.child(
                    div()
                        .text_color(rgb(t.accent))
                        .bg(rgb(t.selected))
                        .rounded(px(4.))
                        .px(px(4.))
                        .text_size(px(10.))
                        .child("FX"),
                )
            })
            .when(self.editor.is_mask(id), |b| {
                b.child(
                    div()
                        .text_color(rgb(t.accent))
                        .bg(rgb(t.selected))
                        .rounded(px(4.))
                        .px(px(4.))
                        .text_size(px(10.))
                        .child("Mask"),
                )
            })
            .when(!ties.is_empty(), |b| b.child(self.layer_ties(cx, id, ties)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    if s.editor.hidden(id) {
                        return;
                    }
                    // These tools work on the selection, so keep them while choosing it.
                    let keep = matches!(
                        s.tool,
                        Tool::Direct | Tool::Build | Tool::Pivot | Tool::Serif | Tool::Width
                    );
                    s.act(
                        Action::Tool(if keep { s.tool } else { Tool::Select }),
                        w,
                        cx,
                    );
                    s.press_line(Layer::Item(id), e);
                    if e.click_count >= 2 {
                        s.act(Action::Rename, w, cx)
                    }
                    cx.notify()
                }),
            );
        line.child(title)
            .child(self.eye(id, i.hidden, Action::Visibility(id), cx))
    }
    pub fn layer_panel(&mut self, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        if let Some(row) = self.layers.follow(&self.editor) {
            self.layers
                .scroll
                .scroll_to_item(row, ScrollStrategy::Center)
        }
        self.layers.arrange(self.lift.as_ref());
        self.layers.glide();
        let n = self.layers.lines.len();
        let chosen = self.editor.selected_group();
        let list = uniform_list(
            "layers",
            n,
            cx.processor(move |s, range: std::ops::Range<usize>, _, cx| {
                let ties = s.editor.relations_by_shape();
                range
                    .filter_map(|ix| {
                        let (layer, depth) = *s.layers.lines.get(ix)?;
                        let line = match layer {
                            Some(Layer::Item(id)) => {
                                let ties = ties.get(&id).map_or(&[][..], |t| t);
                                s.layer_row(id, depth, ties, cx)
                            }
                            Some(Layer::Group(id)) => {
                                s.group_row(id, depth, chosen == Some(id), cx)
                            }
                            None => s.gap_row(depth),
                        };
                        Some(line.relative().top(s.layers.offset(ix)))
                    })
                    .collect()
            }),
        )
        .track_scroll(self.layers.scroll.clone())
        .h_full()
        .w_full();
        let mut footer = row()
            .gap(px(3.))
            .px(px(10.))
            .h(px(45.))
            .flex_none()
            .border_t_1()
            .border_color(rgb(t.edge));
        for (name, key, glyph, cmd) in [
            ("Raise", "Ctrl ]", RAISE, Command::Raise),
            ("Lower", "Ctrl [", LOWER, Command::Lower),
            ("Duplicate", "Ctrl D", DUPLICATE, Command::Duplicate),
        ] {
            footer = footer.child(
                self.button(cx, name, Action::Edit(cmd))
                    .px_0()
                    .size(px(28.))
                    .child(icon(glyph, t.muted, 16.))
                    .tooltip(tip(format!("{name}   {key}"))),
            )
        }
        footer = footer.child(div().flex_1()).child(
            self.text_button(cx, "Export all", Action::ExportAll)
                .text_size(px(12.)),
        );
        let parts_count = self.editor.doc().parts().len();
        let show_parts = self.layers.parts_tab;
        let tab =
            |id: &'static str, glyph: &'static str, label: String, active: bool, to_parts: bool| {
                div()
                    .id(id)
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .h(px(30.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .bg(rgb(if active { t.selected } else { t.panel }))
                    .text_color(rgb(if active { t.accent } else { t.muted }))
                    .when(!active, |b| b.hover(move |s| s.bg(rgb(t.field))))
                    .child(icon(glyph, if active { t.accent } else { t.muted }, 14.))
                    .child(label)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, _, _, cx| {
                            s.layers.parts_tab = to_parts;
                            cx.notify();
                        }),
                    )
            };
        let parts_label = if parts_count > 0 {
            format!("Parts ({parts_count})")
        } else {
            "Parts".into()
        };
        let mut body = div()
            .flex()
            .flex_col()
            .w(px(LEFT as f32))
            .h_full()
            .flex_none()
            .border_r_1()
            .border_color(rgb(t.edge))
            .child(
                row()
                    .px(px(8.))
                    .gap(px(4.))
                    .h(px(46.))
                    .flex_none()
                    .border_b_1()
                    .border_color(rgb(t.edge))
                    .child(tab(
                        "tab-layers",
                        STACK,
                        "Layers".into(),
                        !show_parts,
                        false,
                    ))
                    .child(tab("tab-parts", PART, parts_label, show_parts, true)),
            );
        if show_parts {
            body = body.child(self.parts_panel_view(cx));
        } else {
            body = body
                .child(
                    div()
                        .flex_1()
                        .min_h(px(3. * lift::LINE + 14.))
                        .overflow_hidden()
                        .p(px(7.))
                        .when(n == 0, |b| {
                            b.child(
                                div()
                                    .p(px(12.))
                                    .text_color(rgb(t.muted))
                                    .child("レイヤーはありません"),
                            )
                        })
                        .when(n > 0, |b| b.child(list)),
                )
                .children(self.tie_list(cx));
        }
        body.child(footer)
    }

    pub fn dock(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        // Smaller buttons leave room for panels on both sides.
        let compact = self.free().width() < 610.;
        let (left, right) = self.dock_margins(if compact { 519. } else { 583. });
        let mut dock = div()
            .absolute()
            .bottom(px(17.))
            .left(px(left as f32))
            .right(px(right as f32))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(5.));
        if self.palette {
            let mut presets = row()
                .occlude()
                .flex_wrap()
                .justify_center()
                .max_w_full()
                .p(px(5.))
                .gap(px(2.))
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(t.edge))
                .bg(rgb(t.panel))
                .shadow_sm();
            for tool in PRESETS {
                let active = self.tool == tool;
                let color = if active { 0xffffff } else { t.ink };
                let thumb = icon(tool.name(), color, 20.);
                presets = presets.child(
                    self.button(cx, format!("preset-{}", tool.name()), Action::Tool(tool))
                        .px_0()
                        .w(px(49.))
                        .h(px(45.))
                        .gap(px(2.))
                        .flex_col()
                        .rounded(px(6.))
                        .when(active, |b| b.bg(rgb(t.accent)))
                        .child(thumb)
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(rgb(if active { color } else { t.muted }))
                                .child(if tool == Tool::Super {
                                    "Squircle"
                                } else {
                                    tool.name()
                                }),
                        ),
                );
            }
            dock = dock.child(presets)
        }
        let mut bar = row()
            .occlude()
            .flex_wrap()
            .justify_center()
            .max_w_full()
            .p(px(6.))
            .gap(px(3.))
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(t.edge))
            .bg(rgb(t.panel))
            .shadow_md();
        for (tool, d, key) in [
            (Tool::Select, POINTER, "V"),
            (Tool::Direct, DIRECT, "A"),
            (Tool::Build, BUILD, "Shift M"),
            (Tool::Pivot, PIVOT, "Shift R"),
            (Tool::Serif, SERIF, "Shift S"),
            (Tool::Width, WIDTH, "W"),
            (Tool::Ornament, ORNAMENT, ""),
            (Tool::Pan, HAND, "H"),
            (Tool::Pen, PEN, "P"),
            (Tool::Pencil, PENCIL, "N"),
            (Tool::Text, TEXT, "T"),
            (Tool::Frame, FRAME, "Shift F"),
            (Tool::Radial, RADIAL, "S"),
        ] {
            if tool == Tool::Pen {
                bar = bar.child(self.separator())
            }
            let active = tool == self.tool;
            bar = bar.child(
                self.button(cx, tool.name(), Action::Tool(tool))
                    .px_0()
                    .size(px(if compact { 28. } else { 32. }))
                    .rounded(px(7.))
                    .when(active, |b| b.bg(rgb(t.accent)))
                    .child(icon(
                        d,
                        if active { 0xffffff } else { t.ink },
                        if compact { 18. } else { 20. },
                    ))
                    .tooltip(tip(format!("{}   {key}", tool.name())
                        .trim_end()
                        .to_owned())),
            )
        }
        bar = bar.child(self.separator());
        for (active, d, label, action) in [
            (self.editor.snap, SNAP, "Snap  X", Action::Snap),
            (self.grid, GRID, "Grid  G", Action::Grid),
            (
                self.palette,
                if self.palette { DOWN } else { UP },
                "Shape presets",
                Action::Palette,
            ),
        ] {
            bar = bar.child(
                self.button(cx, label, action)
                    .px_0()
                    .size(px(if compact { 24. } else { 28. }))
                    .when(active, |b| b.bg(rgb(t.selected)))
                    .child(icon(d, if active { t.accent } else { t.muted }, 17.))
                    .tooltip(tip(label)),
            )
        }
        dock.child(bar)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use gpui::AssetSource;

    #[test]
    fn glyphs_and_presets_produce_valid_svg_paths() {
        for key in [
            DIRECT,
            PEN,
            CURVE,
            EYE,
            CLOSED,
            RAISE,
            LOWER,
            DUPLICATE,
            DOWN,
            UP,
            NEXT,
            STACK,
            POINTER,
            FRAME,
            RECT,
            ELLIPSE,
            RADIAL,
            SUPER,
            HAND,
            UNDO,
            REDO,
            EXPORT,
            THEME,
            GRID,
            SNAP,
            LOGO,
            BUILD,
            PIVOT,
            SERIF,
            MASK,
            METABALL,
            PART,
            ORNAMENT,
            PENCIL,
            STAR,
            RESET,
            ALIGN_LEFT,
            ALIGN_CENTER,
            ALIGN_RIGHT,
            ALIGN_TOP,
            ALIGN_MIDDLE,
            ALIGN_BOTTOM,
            SPREAD_X,
            SPREAD_Y,
        ]
        .into_iter()
        .chain(PRESETS.map(Tool::name))
        {
            let bytes = Icons.load(key).unwrap().unwrap();
            let xml = std::str::from_utf8(&bytes).unwrap();
            let data = xml
                .split_once(" d=\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap();
            let path = BezPath::from_svg(data).unwrap_or_else(|err| panic!("{key}: {err:?}"));
            assert!(
                path.is_finite() && path.segments().next().is_some(),
                "{key}"
            );
        }
    }

    #[test]
    fn layers_follow_stacking_collapse_and_undo() {
        let mut ed = Editor::new(Document::sample());
        let mut layers = Layers::default();
        layers.sync(&ed);
        let original = layers.order.clone();
        let item = |k: usize| match original[k] {
            (Layer::Item(id), depth) => {
                assert_eq!(depth, k.min(1));
                id
            }
            other => panic!("{other:?}"),
        };
        let (frame, top) = (item(0), item(1));
        assert_eq!(Some(&top), ed.children(frame).last());
        layers.toggle(frame);
        layers.sync(&ed);
        assert_eq!(layers.order, vec![(Layer::Item(frame), 0)]);
        layers.toggle(frame);
        ed.select(Some(top), false);
        ed.command(Command::Duplicate);
        layers.sync(&ed);
        assert!(layers.order.len() > original.len());
        ed.undo();
        layers.sync(&ed);
        assert_eq!(layers.order, original);
    }

    /// Thirty squares in a frame. The two at the back are a group.
    pub(crate) fn many() -> (Editor, Vec<Id>, Id) {
        let mut e = Editor::default();
        for k in 0..30 {
            let at = Point::new((k % 6) as f64 * 100., (k / 6) as f64 * 100.);
            let r = Rect::from_origin_size(at, (80., 80.));
            e.insert(
                vec![Item::new(Kind::Rectangle { radius: 0. }, r, INK)],
                Vec2::ZERO,
            )
        }
        let ids: Vec<_> = e.doc().items().map(|i| i.id).collect();
        e.select(Some(ids[0]), false);
        e.select(Some(ids[1]), true);
        e.group().unwrap();
        let group = e.selected_group().unwrap();
        e.select(None, false);
        (e, ids, group)
    }

    #[test]
    fn layers_follow_the_selection_but_not_folding() {
        let (mut e, ids, group) = many();
        let mut layers = Layers::default();
        assert_eq!(layers.follow(&e), None);
        e.select(Some(ids[29]), false);
        assert_eq!(layers.follow(&e), Some(0));
        // Nothing happens until the selection or its line changes.
        assert_eq!(layers.follow(&e), None);
        e.nudge(Vec2::new(1., 0.), false);
        assert_eq!(layers.follow(&e), None);
        e.command(Command::Lower);
        assert_eq!(layers.follow(&e), Some(1));
        layers.refollow();
        assert_eq!(layers.follow(&e), Some(1));
        // The whole group is one line and stays folded. A member opens it.
        layers.toggle(group);
        e.select(Some(ids[0]), false);
        assert_eq!(layers.follow(&e), Some(28));
        assert!(layers.collapsed.contains(&group));
        e.select_item(ids[0], false);
        assert_eq!(layers.follow(&e), Some(30));
        assert!(!layers.collapsed.contains(&group));
        // Folding by hand lasts, also while the shape is edited.
        layers.toggle(group);
        assert_eq!(layers.follow(&e), None);
        e.nudge(Vec2::new(1., 0.), false);
        assert_eq!(layers.follow(&e), None);
        assert!(layers.collapsed.contains(&group));
        // A click on the list never moves it.
        e.select(Some(ids[5]), false);
        layers.stay(&e);
        assert_eq!(layers.follow(&e), None);
        e.select(None, false);
        assert_eq!(layers.follow(&e), None);
        assert_eq!(layers.follow(&e), None);
    }
}

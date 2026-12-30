use super::*;
use crate::{
    icons::*,
    ornaments::{OrnamentAction, Reach},
    panels::Content,
    parts::PartAction,
    workspace::tip,
};
use gpui::{CursorStyle, Div, FontWeight, KeyUpEvent, Stateful, canvas, div, rgb, rgba};
use std::collections::{BTreeMap, BTreeSet};
pub struct Theme {
    pub panel: u32,
    pub surface: u32,
    pub field: u32,
    pub ink: u32,
    pub muted: u32,
    pub edge: u32,
    pub accent: u32,
    pub dot: u32,
    pub selected: u32,
}
fn row() -> Div {
    div().flex().items_center().gap(px(6.))
}
/// Controls that share one line of the inspector.
fn line() -> Div {
    row().gap(px(4.))
}
/// Two buttons on each line.
fn pairs(all: Vec<Stateful<Div>>) -> Vec<Div> {
    let mut lines = vec![];
    let mut rest = all.into_iter();
    while let Some(first) = rest.next() {
        lines.push(line().child(first).children(rest.next()))
    }
    lines
}
fn col() -> Div {
    div().flex().flex_col()
}
fn heading(name: &'static str) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .mb(px(3.))
        .child(name)
}
fn cell() -> Div {
    row().justify_center().h(px(30.)).px(px(9.)).rounded(px(5.))
}
fn relation(s: Symmetry) -> &'static str {
    match s {
        _ if s.vertical() => "左右対称",
        _ if s.horizontal() => "上下対称",
        Symmetry::Line { .. } => "斜めの軸で線対称",
        Symmetry::Point(_) => "点対称",
        Symmetry::Turn { .. } => "放射状に対称",
    }
}
impl Studio {
    pub fn theme(&self) -> Theme {
        Self::colors_of(self.dark)
    }
    /// Whether the canvas is dark. Brushes are mostly black, so they are edited
    /// on a light ground in both themes.
    pub(crate) fn night(&self) -> bool {
        self.dark && !self.benched()
    }
    /// The colors on the canvas.
    pub(crate) fn ground(&self) -> Theme {
        Self::colors_of(self.night())
    }
    fn colors_of(dark: bool) -> Theme {
        if dark {
            Theme {
                panel: 0x222428,
                surface: 0x17181c,
                field: 0x303238,
                ink: 0xf4f5fa,
                muted: 0xa8acb8,
                edge: 0x393c42,
                accent: 0x838afa,
                dot: 0x41434b,
                selected: 0x393d61,
            }
        } else {
            Theme {
                panel: 0xffffff,
                surface: 0xeff0f2,
                field: 0xf3f4f6,
                ink: 0x21232a,
                muted: 0x686d79,
                edge: 0xe2e4e9,
                accent: 0x4854df,
                dot: 0xc3c6cf,
                selected: 0xe9ebff,
            }
        }
    }
    pub(crate) fn button(
        &self,
        cx: &mut Context<Self>,
        key: impl Into<String>,
        action: Action,
    ) -> Stateful<Div> {
        let t = self.theme();
        // Buttons on a coloured ground stay on it. Alpha is in the last byte.
        let hover = match action {
            Action::Export(false) => 0x3337ceff,
            Action::Tool(v) if self.tool == v => t.accent << 8 | 0xff,
            Action::Ornament(OrnamentAction::Open(Reach::Brush)) => 0x7529b8ff,
            Action::Ornament(OrnamentAction::Open(Reach::Copy)) => 0xc26800ff,
            Action::Ornament(OrnamentAction::Close(true)) => 0xffffffdd,
            Action::Ornament(OrnamentAction::Close(false)) => 0xffffff55,
            _ => t.selected << 8 | 0xff,
        };
        cell()
            .id(gpui::SharedString::from(key.into()))
            .cursor_pointer()
            .hover(move |s| s.bg(rgba(hover)))
            .on_click(cx.listener(move |s, _, w, cx| s.act(action.clone(), w, cx)))
    }
    pub(crate) fn text_button(
        &self,
        cx: &mut Context<Self>,
        name: &'static str,
        a: Action,
    ) -> Stateful<Div> {
        self.button(cx, name, a).child(name)
    }
    /// A command in the inspector. What it does and its keys are in the tip.
    pub(crate) fn tile(
        &self,
        cx: &mut Context<Self>,
        name: &'static str,
        text: &str,
        a: Action,
    ) -> Stateful<Div> {
        self.text_button(cx, name, a)
            .flex_1()
            .px(px(4.))
            .text_size(px(12.))
            .bg(rgb(self.theme().field))
            .when(!text.is_empty(), |b| b.tooltip(tip(text.to_owned())))
    }
    /// The same for something that is on or off, or one of several.
    pub(crate) fn choice(
        &self,
        cx: &mut Context<Self>,
        name: &'static str,
        on: bool,
        text: &str,
        a: Action,
    ) -> Stateful<Div> {
        let t = self.theme();
        self.tile(cx, name, text, a).when(on, |b| {
            b.bg(rgb(t.selected))
                .text_color(rgb(if self.dark { 0xc9ccff } else { t.accent }))
        })
    }
    pub(crate) fn separator(&self) -> Div {
        div()
            .h(px(20.))
            .w(px(1.))
            .mx(px(4.))
            .bg(rgb(self.theme().edge))
    }
    fn header(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        let mut bar = row()
            .h(px(TOP as f32))
            .flex_none()
            .bg(rgb(t.panel))
            .px(px(16.))
            .border_b_1()
            .border_color(rgb(t.edge))
            .child(icon(LOGO, t.ink, 22.))
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(15.))
                    .child("K-SG"),
            )
            .child(self.separator())
            .child(
                div()
                    .max_w(px(188.))
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!(
                        "{}{}",
                        self.title,
                        if self.unsaved() { "  •" } else { "" }
                    )),
            )
            .child(self.separator())
            .child(self.text_button(cx, "New", Action::New))
            .child(self.text_button(cx, "Open", Action::Open))
            .child(self.text_button(cx, "Save", Action::Save(false)))
            .child(self.separator());
        for (enabled, key, d, a) in [
            (
                self.editor.can_undo() || self.pen.active(),
                "undo",
                UNDO,
                Action::Undo,
            ),
            (
                self.editor.can_redo() || self.pen.can_redo(),
                "redo",
                REDO,
                Action::Redo,
            ),
        ] {
            bar = bar.child(self.button(cx, key, a).w(px(30.)).px_0().child(icon(
                d,
                if enabled { t.ink } else { t.dot },
                18.,
            )));
        }
        bar.child(div().flex_1())
            .child(
                self.button(cx, "theme", Action::Theme)
                    .child(icon(THEME, t.muted, 18.)),
            )
            .child(self.separator())
            .child(
                self.text_button(cx, "−", Action::Zoom(1. / 1.2))
                    .text_size(px(18.)),
            )
            .child(
                self.button(cx, "zoom", Action::Zoom(0.))
                    .w(px(64.))
                    .child(format!("{:.0}%", self.camera.zoom * 100.)),
            )
            .child(
                self.text_button(cx, "+", Action::Zoom(1.2))
                    .text_size(px(17.)),
            )
            .child(self.text_button(cx, "Fit", Action::Fit(false)))
            .child(self.separator())
            .child(
                self.button(cx, "export", Action::Export(false))
                    .bg(rgb(BLUE))
                    .text_color(rgb(0xffffff))
                    .px(px(13.))
                    .h(px(34.))
                    .child(icon(EXPORT, 0xffffff, 16.))
                    .child("Export SVG"),
            )
    }
    /// A section of the inspector.
    pub(crate) fn section(&self, name: &'static str) -> Stateful<Div> {
        self.bare(name).p(px(16.)).child(heading(name))
    }
    /// A section of a panel. Controls are as wide as in the inspector.
    pub(crate) fn part(&self, name: &'static str) -> Stateful<Div> {
        self.bare(name).child(heading(name))
    }
    /// The same where the name of the panel already tells what it is.
    pub(crate) fn bare(&self, name: &'static str) -> Stateful<Div> {
        col()
            // Several sections have buttons of the same name.
            .id(name)
            .gap(px(6.))
            .p(px(12.))
            .border_b_1()
            .border_color(rgb(self.theme().edge))
            .flex_none()
    }
    pub(crate) fn field(
        &self,
        cx: &mut Context<Self>,
        name: &'static str,
        f: Field,
        value: f64,
        scale: f64,
    ) -> Stateful<Div> {
        let v = if matches!(
            f,
            Field::HandleAngle | Field::HandleLength | Field::Turn | Field::AxisAngle
        ) {
            // Up to two decimals, so that a typed value stays recognizable.
            let text = format!("{value:.2}");
            let text = text.trim_end_matches('0').trim_end_matches('.');
            let text = if text == "-0" { "0" } else { text };
            format!("{text}{}", if f == Field::HandleLength { "" } else { "°" })
        } else if scale < 0.1 {
            format!("{:.0}%", value * 100.)
        } else if value.fract().abs() < 0.01 {
            format!("{value:.0}")
        } else {
            format!("{value:.1}")
        };
        self.cell(cx, Some(name), f, value, scale, scale < 0.1, v)
    }
    /// A number that is changed by dragging or typing.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cell(
        &self,
        cx: &mut Context<Self>,
        name: Option<&'static str>,
        f: Field,
        value: f64,
        scale: f64,
        percent: bool,
        shown: String,
    ) -> Stateful<Div> {
        let t = self.theme();
        let editing = self.number.as_ref().filter(|n| n.field == f);
        let v = match editing {
            Some(n) => format!("{}│{}", n.text, if n.percent { "%" } else { "" }),
            None => shown,
        };
        row()
            .id(gpui::SharedString::from(format!("{f:?}")))
            .text_size(px(12.))
            .bg(rgb(if editing.is_some() {
                t.selected
            } else {
                t.field
            }))
            .rounded(px(5.))
            .flex_1()
            .min_w_0()
            .h(px(30.))
            // The same padding as tiles, for equal widths on one line.
            .px(px(4.))
            .justify_between()
            .cursor(CursorStyle::ResizeLeftRight)
            .hover(move |s| s.bg(rgb(t.selected)))
            .children(name.map(|name| {
                div()
                    .text_color(rgb(t.muted))
                    .text_size(px(11.))
                    .pl(px(5.))
                    .child(name)
            }))
            .when(name.is_none(), |b| b.justify_center())
            .child(
                div()
                    .truncate()
                    .when(name.is_some(), |b| b.pr(px(5.)))
                    .child(v),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    s.abort();
                    s.note.clear();
                    s.focus.focus(w);
                    if e.click_count >= 2 {
                        if f == Field::Turn {
                            s.prepare_turn()
                        }
                        s.number = Some(NumberInput {
                            field: f,
                            percent,
                            text: String::new(),
                        });
                    } else {
                        if f == Field::Turn {
                            s.prepare_turn()
                        }
                        s.editor.begin_scrub(f, value);
                        s.scrub = Some(Scrub::new(pt(e.position).x, scale));
                    }
                    cx.notify()
                }),
            )
    }
    fn swatches(&self, cx: &mut Context<Self>, fill: bool, current: Option<u32>) -> Div {
        let t = self.theme();
        let mut line = row().gap(px(5.));
        for color in [
            Some(INK),
            Some(0xffffff),
            Some(BLUE),
            Some(0xa48bff),
            Some(ORANGE),
            Some(0xffbf38),
            Some(0x00ae85),
            Some(0x8c929c),
            None,
        ] {
            let action = Action::Edit(if fill {
                Command::Fill(color)
            } else {
                Command::Stroke(color)
            });
            line = line.child(
                self.button(cx, format!("color-{fill}-{color:?}"), action)
                    .size(px(21.))
                    .px_0()
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(if current == color { t.accent } else { t.edge }))
                    .child(
                        div()
                            .size(px(if current == color { 15. } else { 20. }))
                            .rounded(px(4.))
                            .bg(rgb(color.unwrap_or(t.panel)))
                            .when(color.is_none(), |b| {
                                b.flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(rgb(ORANGE))
                                    .child("╱")
                            }),
                    ),
            )
        }
        line
    }
    fn pathfinder_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme();
        let ed = &self.editor;
        let mut panel = self.bare("Pathfinder");
        let lines = ed.selected().iter().any(|&id| ed.item(id).stroke.is_some());
        for channel in [Channel::Fill, Channel::Stroke] {
            let current = ed.selected_effect(channel);
            if channel == Channel::Stroke && !lines && current.is_none() {
                continue;
            }
            let release = current.is_some().then(|| {
                self.button(
                    cx,
                    format!("release-{channel:?}"),
                    Action::Boolean(channel, None),
                )
                .h(px(20.))
                .px(px(6.))
                .text_size(px(12.))
                .text_color(rgb(t.accent))
                .child("Release")
            });
            let operations = [
                Operation::Union,
                Operation::Subtract,
                Operation::Intersect,
                Operation::Xor,
            ]
            .map(|op| {
                let on = current.is_some_and(|fx| fx.operation == op);
                let name = if op == Operation::Xor {
                    "XOR"
                } else {
                    op.name()
                };
                self.choice(cx, name, on, "", Action::Boolean(channel, Some(op)))
            });
            panel = panel
                .child(
                    line()
                        .h(px(20.))
                        .justify_between()
                        .text_size(px(12.))
                        .child(div().text_color(rgb(t.muted)).child(channel.name()))
                        .children(release),
                )
                .child(line().id(channel.name()).children(operations))
        }
        panel
    }
    /// Everything that changes the look of the selection but keeps the original.
    /// Without any of it, these are the effects to choose from.
    fn effects_panel(&self, cx: &mut Context<Self>, used: bool) -> Stateful<Div> {
        let t = self.theme();
        let ed = &self.editor;
        let items = || ed.selected().iter().map(|&id| ed.item(id));
        let mut panel = self.bare("Effects");
        match ed.effect_list() {
            Some(list) => {
                let last = list.len().saturating_sub(1);
                for (k, d) in list.iter().enumerate() {
                    panel = panel.child(self.effect_entry(cx, k, d, last))
                }
            }
            None => {
                panel = panel.child(self.hint("図形ごとに Effects が違うため、一覧は出せません。"))
            }
        }
        for (tool, count) in self.tool_effects() {
            if count > 0 && self.tool != tool {
                panel = panel.child(
                    self.button(cx, tool.name(), Action::Tool(tool))
                        .justify_between()
                        .text_size(px(12.))
                        .bg(rgb(t.field))
                        .child(tool.name())
                        .child(
                            line()
                                .text_color(rgb(t.muted))
                                .child(count.to_string())
                                .child(icon(NEXT, t.muted, 12.)),
                        ),
                )
            }
        }
        if let Some(item) = items().rev().find(|i| i.fill.is_some()) {
            panel = panel.child(
                line().child(
                    self.field(cx, "Min width", Field::MinWidth, item.min_width, 0.2)
                        .tooltip(tip("これより細い部分だけを太くします")),
                ),
            )
        }
        let any = items().any(|i| {
            !i.deformers().is_empty()
                || !i.serifs().is_empty()
                || !i.widths().is_empty()
                || i.skeleton().is_some()
                || i.min_width > 0.
        });
        // The list starts open as long as there is nothing else to see.
        let adding = self.adding == used;
        panel = panel.child(
            line()
                .child(self.choice(cx, "+ Add effect", adding, "", Action::AddEffect))
                .when(any, |b| {
                    b.child(self.tile(
                        cx,
                        "Expand",
                        "見た目のまま、普通のパスに変換します",
                        Action::Effect(EffectEdit::Expand),
                    ))
                }),
        );
        if adding {
            let all = Effect::all().into_iter().map(|effect| {
                let key = if matches!(effect, Effect::CornerPin { .. }) {
                    "Q"
                } else {
                    ""
                };
                let add = Action::Effect(EffectEdit::Add(effect));
                self.tile(cx, effect.name(), key, add)
            });
            let mut all: Vec<_> = all.collect();
            if ed.selected_metaball().is_none() {
                all.push(self.tile(
                    cx,
                    "Metaball",
                    "離れた図形を滑らかにつなぎます\nCtrl B",
                    Action::Metaball,
                ))
            }
            if ed.selected().len() == 2 && ed.selected_morph().is_none() {
                all.push(self.tile(
                    cx,
                    "Blend",
                    "2つの図形の中間の形を作ります\nCtrl Alt B",
                    Action::Blend,
                ))
            }
            panel = panel.children(pairs(all))
        }
        panel
    }
    fn effect_entry(
        &self,
        cx: &mut Context<Self>,
        k: usize,
        d: &Deformer,
        last: usize,
    ) -> Stateful<Div> {
        let t = self.theme();
        let tool = |cx: &mut Context<Self>, key: &'static str, edit, picture, enabled: bool| {
            self.button(cx, key, Action::Effect(edit))
                .w(px(24.))
                .h(px(26.))
                .px_0()
                .flex_none()
                .child(icon(picture, if enabled { t.ink } else { t.dot }, 14.))
        };
        let eye = if d.hidden { CLOSED } else { EYE };
        let mut entry = col().gap(px(4.)).id(("effect", k)).child(
            row()
                .gap(px(1.))
                .child(tool(cx, "eye", EffectEdit::Toggle(k), eye, !d.hidden))
                .child(
                    div()
                        .flex_1()
                        .pl(px(3.))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(rgb(if d.hidden { t.muted } else { t.ink }))
                        .child(d.effect.name()),
                )
                .when(last > 0, |b| {
                    b.child(tool(cx, "up", EffectEdit::Earlier(k), UP, k > 0))
                        .child(tool(cx, "down", EffectEdit::Later(k), DOWN, k < last))
                })
                .child(tool(cx, "remove", EffectEdit::Remove(k), REMOVE, true)),
        );
        if d.hidden {
            return entry;
        }
        if let Some((names, second)) = d.effect.mode() {
            entry = entry.child(line().children([(names[0], false), (names[1], true)].map(
                |(name, on)| {
                    let edit = Action::Effect(EffectEdit::Mode(k, on));
                    self.choice(cx, name, second == on, "", edit)
                },
            )))
        }
        if matches!(d.effect, Effect::CornerPin { .. }) {
            let editing = self.editor.pinned() == Some(k);
            let name = if editing { "Done" } else { "Edit pins" };
            let show = Action::Pins((!editing).then_some(k));
            let reset = Action::Effect(EffectEdit::ResetPins(k));
            entry = entry.child(
                line()
                    .child(self.choice(cx, name, editing, "Q", show))
                    .child(self.tile(cx, "Reset", "", reset)),
            )
        }
        for pair in d.effect.numbers().chunks(2) {
            entry = entry.child(line().children(pair.iter().map(|&(param, value)| {
                let step = match param {
                    _ if param.relative() => 0.01,
                    Param::Count => 0.1,
                    Param::Angle | Param::Phase => 1.,
                    _ => 0.5,
                };
                self.field(cx, param.name(), Field::Effect(k, param), value, step)
            })))
        }
        entry
    }
    fn serif_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut panel = self.bare("Serif");
        for styles in SerifStyle::ALL.chunks(3) {
            panel = panel.child(line().children(styles.iter().map(|&style| {
                let on = style == self.editor.serif_style();
                self.choice(cx, style.name(), on, "", Action::SerifStyle(style))
            })))
        }
        let Some(serif) = self.editor.picked_serif() else {
            return panel;
        };
        if let Some(flare) = serif.ends.iter().find(|e| e.radius > 0.) {
            let modes = [
                ("Circle", "円弧に巻きます", CurlMode::Circle),
                ("Arch", "等間隔の渦巻きにします", CurlMode::Archimedean),
                (
                    "Log",
                    "中心ほど間隔が狭い渦巻きにします",
                    CurlMode::Logarithmic,
                ),
            ];
            panel = panel.child(line().children(modes.map(|(name, tip, mode)| {
                self.choice(cx, name, flare.mode == mode, tip, Action::CurlMode(mode))
            })))
        }
        let field = |end: usize, param: SerifParam, cx: &mut Context<Self>| {
            let value = serif.get(end, param);
            self.field(cx, param.name(), Field::Serif(end, param), value, 0.01)
        };
        for (end, name) in ["A", "B"].into_iter().enumerate() {
            let flare = serif.ends[end];
            let extra = if flare.radius > 0. || flare.wrap > 0. {
                if flare.mode == CurlMode::Circle {
                    &SerifParam::CURL[..6]
                } else {
                    &SerifParam::CURL[..]
                }
            } else if flare.thickness > 0. {
                &[SerifParam::Width][..]
            } else {
                &[]
            };
            let mut lines = col().gap(px(4.)).flex_1().min_w_0();
            for pair in SerifParam::END.chunks(2).chain(extra.chunks(2)) {
                lines =
                    lines.child(line().children(pair.iter().map(|&param| field(end, param, cx))))
            }
            panel = panel.child(
                row()
                    .child(
                        div()
                            .w(px(12.))
                            .flex_none()
                            .text_color(rgb(crate::paint::SERIF_ENDS[end]))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(lines),
            )
        }
        panel
            .child(line().child(field(0, SerifParam::Swell, cx)))
            .child(
                line()
                    .child(self.tile(
                        cx,
                        "Flip ends",
                        "両端の形を入れ替えます\nShift O",
                        Action::SwapSerif,
                    ))
                    .child(self.tile(cx, "Remove", "Delete", Action::RemoveSerif)),
            )
    }
    /// Controls for width regions of closed shapes in the Width tool.
    fn profile_panel(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (id, r) = self.editor.selected_width_region()?;
        let region = &self.editor.item(id).widths()[r];
        let stop = self.editor.selected_width_stop().unwrap_or(0);
        let stop = region.stops[stop.min(region.stops.len() - 1)];
        Some(
            self.bare("Width")
                .child(
                    line()
                        .child(self.field(cx, "Left", Field::WidthLeft, stop.left, 0.01))
                        .child(self.field(cx, "Right", Field::WidthRight, stop.right, 0.01)),
                )
                .child(
                    line().child(
                        self.field(cx, "Position", Field::WidthPos, stop.t, 0.01)
                            .tooltip(tip("区間の中での点の位置")),
                    ),
                )
                .child(
                    line()
                        .child(self.tile(cx, "Add stop", "", Action::AddWidthStop))
                        .child(self.tile(cx, "Remove stop", "Delete", Action::RemoveWidthStop)),
                )
                .child(
                    line()
                        .child(self.tile(
                            cx,
                            "Reset",
                            "幅を 100% に戻します",
                            Action::ResetWidthRegion,
                        ))
                        .child(self.tile(cx, "Remove region", "", Action::RemoveWidthRegion)),
                ),
        )
    }
    fn paint_panel(&self, cx: &mut Context<Self>, item: &Item, ch: Channel) -> Stateful<Div> {
        let t = self.theme();
        let is_fill = ch == Channel::Fill;
        let color = item.color(ch);
        let editing = self.hex.as_ref().filter(|(c, _)| *c == Paint::Item(ch));
        let value = if let Some((_, text)) = editing {
            format!("#{text}│")
        } else {
            color.map_or("None".to_string(), |c| format!("#{c:06X}"))
        };
        let section = self
            .section(ch.name())
            .child(
                line()
                    .child(
                        self.button(cx, "hex", Action::Hex(Paint::Item(ch)))
                            .flex_1()
                            .justify_start()
                            .text_size(px(12.))
                            .bg(rgb(if editing.is_some() {
                                t.selected
                            } else {
                                t.field
                            }))
                            .child(
                                div()
                                    .size(px(13.))
                                    .rounded(px(3.))
                                    .bg(rgb(color.unwrap_or(t.panel)))
                                    .border_1()
                                    .border_color(rgb(t.edge)),
                            )
                            .child(value),
                    )
                    .when(color.is_some(), |b| {
                        let opacity = item.appearance.opacity(ch);
                        b.child(self.field(cx, "Opacity", Field::Opacity(ch), opacity, 0.01))
                    }),
            )
            .child(self.swatches(cx, is_fill, color));
        if is_fill || color.is_none() {
            return section;
        }
        let look = &item.appearance;
        let open = look.align != Align::Center && !all_closed(&self.editor.eval(item.id).path);
        let options = |cx: &mut Context<Self>,
                       name: &'static str,
                       all: [(&'static str, bool, Command); 3]| {
            line()
                .id(name)
                .child(
                    div()
                        .w(px(32.))
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(rgb(t.muted))
                        .child(name),
                )
                .children(all.map(|(name, on, c)| self.choice(cx, name, on, "", Action::Edit(c))))
        };
        let sides = [
            ("Inside", Align::Inside),
            ("Center", Align::Center),
            ("Outside", Align::Outside),
        ];
        let caps = [
            ("Butt", Cap::Butt),
            ("Round", Cap::Round),
            ("Square", Cap::Square),
        ];
        let joins = [
            ("Miter", Join::Miter),
            ("Round", Join::Round),
            ("Bevel", Join::Bevel),
        ];
        section
            .child(line().child(self.field(cx, "Width", Field::Width, item.width, 0.2)))
            .child(options(
                cx,
                "Align",
                sides.map(|(name, v)| (name, look.align == v, Command::LineAlign(v))),
            ))
            .when(open, |b| {
                b.child(self.hint("開いたパスは常に中央になります。"))
            })
            .child(options(
                cx,
                "Cap",
                caps.map(|(name, v)| (name, look.cap == v, Command::LineCap(v))),
            ))
            .child(options(
                cx,
                "Join",
                joins.map(|(name, v)| (name, look.join == v, Command::LineJoin(v))),
            ))
            .when(!item.kind.frame(), |b| {
                b.child(line().child(self.tile(
                    cx,
                    "Outline line",
                    "線を塗りのシェイプに変換します\nCtrl Shift O",
                    Action::Outline,
                )))
            })
    }
    /// Start from the chosen artwork as it is now, unless it was just turned.
    pub(crate) fn prepare_turn(&mut self) {
        if let Some(at) = self.center {
            self.editor.prepare_turn(at);
        }
    }
    fn skeleton_panel(&self, cx: &mut Context<Self>, sk: SkeletonStyle) -> Stateful<Div> {
        let line = || div().flex().items_center().gap(px(4.));
        self.part("Skeleton")
            .child(
                line()
                    .child(
                        self.field(cx, "Vertical", Field::SkeletonVertical, sk.vertical, 0.2)
                            .tooltip(tip("縦画の太さを調整します")),
                    )
                    .child(
                        self.field(
                            cx,
                            "Horizontal",
                            Field::SkeletonHorizontal,
                            sk.horizontal,
                            0.2,
                        )
                        .tooltip(tip("横画の太さを調整します")),
                    ),
            )
            .child(
                line()
                    .child(
                        self.field(cx, "Harai", Field::SkeletonHarai, sk.harai, 0.01)
                            .tooltip(tip("払いを書体から変えます。0%で元のまま、プラスで長く鋭く、マイナスで太くします")),
                    )
                    .child(
                        self.field(cx, "Hane", Field::SkeletonHane, sk.hane, 0.01)
                            .tooltip(tip("ハネを書体から変えます。0%で元のまま。プラスで伸ばし、ない縦画には加えます")),
                    ),
            )
            .child(
                line()
                    .child(
                        self.field(cx, "Uroko", Field::SkeletonUroko, sk.uroko, 0.01)
                            .tooltip(tip("ウロコを書体から変えます。0%で元のまま。プラスで大きくし、ない横画には加えます")),
                    )
                    .child(self.tile(
                        cx,
                        "Expand",
                        "今の輪郭を通常のパスに変換します",
                        Action::Effect(EffectEdit::Expand),
                    )),
            )
    }
    /// Text for what the controls cannot show: problems, and what to do next.
    pub(crate) fn hint(&self, text: impl Into<String>) -> Div {
        div()
            .text_size(px(12.))
            .text_color(rgb(self.theme().muted))
            .child(text.into())
    }
    fn warning(&self, text: impl Into<String>) -> Div {
        self.hint(text)
            .text_color(rgb(if self.dark { 0xffba51 } else { 0xb06700 }))
    }
    pub(crate) fn error(&self, text: impl Into<String>) -> Div {
        self.hint(text)
            .text_color(rgb(if self.dark { 0xff7684 } else { 0xda3856 }))
    }
    /// The last inspection. It only runs when the button is pressed.
    fn check_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme();
        let panel = self.part("Check");
        let close = |cx: &mut Context<Self>| self.tile(cx, "Close", "Esc", Action::CloseReport);
        let report = match self.editor.report() {
            None => return panel,
            Some(None) => {
                return panel.child(self.hint("図形が変わりました。")).child(
                    line()
                        .child(self.tile(cx, "Inspect again", "N", Action::Inspect))
                        .child(close(cx)),
                );
            }
            Some(Some(r)) => r,
        };
        let open = report.problems.iter().filter(|p| !p.kept).count();
        let mut panel = panel.child(
            line()
                .when(open > 0, |b| {
                    b.child(self.tile(cx, "Next", "", Action::Problem(ProblemStep::Next)))
                })
                .child(self.choice(
                    cx,
                    "Guides",
                    self.guides,
                    "点のない極値、変曲点、最も急な場所を示します",
                    Action::Guides,
                ))
                .child(close(cx)),
        );
        if report.problems.is_empty() {
            panel = panel.child(self.hint("問題は見つかりませんでした。"))
        }
        // Long lists would push everything else out of reach.
        const SHOWN: usize = 8;
        let from = self.problem.map_or(0, |k| (k + 1).saturating_sub(SHOWN));
        for (k, p) in report.problems.iter().enumerate().skip(from).take(SHOWN) {
            let chosen = self.problem == Some(k);
            let color = if p.kept {
                t.muted
            } else {
                crate::paint::problem_color(p.kind, self.dark)
            };
            let small = |cx: &mut Context<Self>, name: &'static str, tip: &str, step| {
                self.tile(cx, name, tip, Action::Problem(step))
                    .flex_auto()
                    .flex_none()
                    .h(px(22.))
                    .px(px(6.))
            };
            panel = panel.child(
                self.button(
                    cx,
                    format!("problem-{k}"),
                    Action::Problem(ProblemStep::Show(k)),
                )
                .justify_start()
                .bg(rgb(if chosen { t.selected } else { t.field }))
                .child(div().size(px(8.)).rounded(px(4.)).bg(rgb(color)))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .when(p.kept, |b| b.text_color(rgb(t.muted)))
                        .child(format!("{}  {}", k + 1, p.kind.name())),
                )
                .when(!p.kept, |b| {
                    b.child(small(
                        cx,
                        "Fix",
                        "この場所だけを直します",
                        ProblemStep::Fix(k),
                    ))
                })
                .child(small(
                    cx,
                    if p.kept { "Kept" } else { "Keep" },
                    "意図した形として、数えないようにします",
                    ProblemStep::Keep(k),
                )),
            )
        }
        panel.when(report.problems.len() > SHOWN, |b| {
            b.child(self.hint(format!(
                "{}件中 {}〜{}件目",
                report.problems.len(),
                from + 1,
                (from + SHOWN).min(report.problems.len())
            )))
        })
    }
    /// What became of the numbers after points were edited.
    fn edits_panel(&self, cx: &mut Context<Self>, item: &Item) -> Option<Stateful<Div>> {
        let (used, waiting) = item.point_edits()?;
        Some(
            self.part("Edits")
                .child(self.hint(format!("点の編集 {used}か所")))
                .when(waiting > 0, |b| {
                    b.child(self.warning(format!("保留 {waiting}か所。角の数を戻すと復活します。")))
                        .child(line().child(self.tile(
                            cx,
                            "Discard waiting",
                            "保留中の編集を捨てます",
                            Action::Edits(EditsStep::Discard),
                        )))
                })
                .child(
                    line()
                        .child(self.tile(
                            cx,
                            "Reset edits",
                            "点の編集をすべて取り消します",
                            Action::Edits(EditsStep::Reset),
                        ))
                        .child(self.tile(
                            cx,
                            "Make path",
                            "今の形のまま、数値のない普通のパスにします",
                            Action::Edits(EditsStep::MakePath),
                        )),
                ),
        )
    }
    /// Modes and commands for the whole path. Their place does not depend on
    /// which of its points are selected.
    fn direct_panel(&self, cx: &mut Context<Self>, id: Id) -> Stateful<Div> {
        let t = self.theme();
        let ed = &self.editor;
        let found = ed.mirroring();
        let partner = match &found {
            None if !ed.mirror => "対称な相手や反対側を連動させます".into(),
            None => "対称な相手はありません".into(),
            Some(m) => match (&m.partners[..], m.own) {
                (_, Some(s)) => format!("{}な反対側が連動します", relation(s)),
                ([(id, s)], _) => {
                    format!("{}な「{}」が連動します", relation(*s), ed.item(*id).name)
                }
                (all, _) => format!("対称な{}個の図形が連動します", all.len()),
            },
        };
        let mut panel = self
            .bare("Direct selection")
            .child(
                line()
                    .child(self.choice(
                        cx,
                        "Symmetry",
                        ed.mirror,
                        &format!("{partner}\nB"),
                        Action::Symmetry,
                    ))
                    .child(self.choice(
                        cx,
                        "Proportional",
                        ed.proportional,
                        "近くの点も一緒に動かします\nD",
                        Action::Proportional,
                    )),
            )
            .child(
                line()
                    .child(self.choice(
                        cx,
                        "Joints",
                        self.diagnostics,
                        "接続の滑らかさを色で示します\n赤 G0（角）   黄 G1（接線）   緑 G2（曲率）\nJ",
                        Action::Continuity,
                    ))
                    .child(self.choice(
                        cx,
                        "Curvature",
                        self.comb,
                        "曲がりの強さを線の長さで示します\nK",
                        Action::Curvature,
                    )),
            );
        if let Some(m) = found.filter(|m| m.count > 1) {
            panel = panel.child(
                self.button(cx, "next-symmetry", Action::NextSymmetry)
                    .text_size(px(12.))
                    .bg(rgb(t.field))
                    .child(format!("Next symmetry  {} / {}", m.index + 1, m.count))
                    .tooltip(tip("別の対称軸や相手に切り替えます\nShift B")),
            )
        }
        if ed.proportional {
            let mode = ed.proportional_mode;
            let range = ed.range.map_or("Auto".into(), |v| format!("{v:.1}"));
            let step = |cx: &mut Context<Self>, name, key: &str, factor| {
                self.tile(cx, name, key, Action::Range(Some(factor)))
                    .flex_auto()
                    .flex_none()
                    .w(px(30.))
            };
            panel = panel
                .child(
                    line()
                        .child(self.choice(
                            cx,
                            "Distance",
                            mode == ProportionalMode::Distance,
                            "直線距離で近い点が動きます\nShift D",
                            Action::ProportionalMode(ProportionalMode::Distance),
                        ))
                        .child(self.choice(
                            cx,
                            "Connected",
                            mode == ProportionalMode::Connected,
                            "輪郭に沿って近い点が動きます\nShift D",
                            Action::ProportionalMode(ProportionalMode::Connected),
                        )),
                )
                .child(
                    line()
                        .text_size(px(12.))
                        .child(div().text_color(rgb(t.muted)).child("Range"))
                        .child(div().flex_1().child(range))
                        .when(ed.range.is_some(), |b| {
                            let auto = self.tile(cx, "Auto", "", Action::Range(None));
                            b.child(auto.flex_auto().flex_none().px(px(8.)))
                        })
                        .child(step(cx, "−", "[", 1. / RANGE))
                        .child(step(cx, "+", "]", RANGE)),
                )
        }
        let mut commands = vec![
            self.tile(
                cx,
                "Inspect",
                "交差、急な曲がり、とがりを探します\nN",
                Action::Inspect,
            ),
            self.tile(
                cx,
                "Harmonize",
                "接続点を少し動かして G2 にします\nY",
                Action::Harmonize,
            ),
            self.tile(
                cx,
                "Add tip points",
                "カーブの先端に点を追加します\nE",
                Action::Tips(None),
            ),
        ];
        if ed.join_target().is_some() || !all_closed(&ed.eval(id).path) {
            commands.push(self.tile(
                cx,
                "Join",
                "端をつなぐか、パスを閉じます\nCtrl J",
                Action::JoinPaths,
            ))
        }
        let locks = &ed.item(id).g2_locks;
        let conflicts = junctions(&ed.eval(id).path)
            .iter()
            .filter(|j| locks.contains(&j.index) && j.continuity != Continuity::Smooth)
            .count();
        panel.children(pairs(commands)).when(conflicts > 0, |b| {
            b.child(self.error(format!("G2 の固定が {conflicts}か所で競合しています。")))
        })
    }
    /// Controls for the selected anchors.
    fn anchor_panel(&self, cx: &mut Context<Self>, id: Id) -> Option<Stateful<Div>> {
        let ed = &self.editor;
        let anchors = ed.anchors();
        let kind = ed.selected_kind().filter(|_| !anchors.is_empty());
        let mut lines = vec![];
        if let Some(now) = kind {
            let kinds = AnchorKind::ALL.map(|kind| {
                let tip = match kind {
                    AnchorKind::Corner => "左右のハンドルが別々に動きます",
                    AnchorKind::Smooth => "左右のハンドルが一直線を保ちます",
                    AnchorKind::Symmetric => "左右のハンドルが同じ長さで一直線を保ちます",
                    AnchorKind::Auto => "隣の点に合わせて、ハンドルを自動で決めます",
                };
                // The names differ too much in length for equal widths.
                self.choice(
                    cx,
                    kind.name(),
                    now == Some(kind),
                    tip,
                    Action::Anchor(kind),
                )
                .flex_auto()
            });
            lines.push(line().children(kinds))
        }
        let joints = ed.selected_junctions();
        let mut lockable = joints.iter().filter(|j| j.lockable).peekable();
        let mut commands = vec![];
        if lockable.peek().is_some() {
            let locks = &ed.item(id).g2_locks;
            let locked = lockable.all(|j| locks.contains(&j.index));
            commands.push(self.choice(
                cx,
                "Lock G2",
                locked,
                "点を動かしても滑らかさを保ちます\nL",
                Action::LockG2,
            ))
        }
        if anchors.len() == 1 && kind.is_some() {
            commands.push(self.tile(
                cx,
                "Open",
                "この点でパスを切り開きます\nC",
                Action::OpenPath,
            ))
        }
        lines.extend(pairs(commands));
        if let [index] = *anchors
            && let Some(radius) = ed.fillet_value(index)
        {
            lines.push(line().child(self.field(
                cx,
                "Round corner",
                Field::Fillet(index),
                radius,
                1.,
            )))
        }
        if self.diagnostics
            && let [j] = joints.as_slice()
        {
            lines.push(self.hint(match (j.angle, j.curvature) {
                (Some(a), Some((l, r))) => {
                    format!("{}   {a:.2}°   κ {l:+.4} / {r:+.4}", j.continuity.name())
                }
                _ => "接線の長さが 0 のため、判定できません。".into(),
            }))
        }
        (!lines.is_empty()).then(|| self.part("Anchor").children(lines))
    }
    /// How full the selected curve is.
    fn curve_panel(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let curve = self.editor.tunni(self.editor.tension_target()?)?;
        let (values, names, scale) = match curve.tensions() {
            Some(v) => (v, ["Tension A", "Tension B"], 0.01),
            // Parallel handles never meet, so there is nothing to compare with.
            None => (curve.lengths(), ["Length A", "Length B"], 1.),
        };
        Some(
            self.part("Curve")
                .child(line().children(
                    [0, 1].map(|k| self.field(cx, names[k], Field::Tension(k), values[k], scale)),
                ))
                .child(line().child(self.tile(
                    cx,
                    "Balance",
                    "左右の張りをそろえます",
                    Action::Balance,
                ))),
        )
    }
    fn handle_panel(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (angle, length) = self.editor.handle_value()?;
        let t = self.theme();
        let pair = self.handle_pair(self.curve_hover);
        let ready = pair.is_some_and(|p| !p.1.is_empty());
        let align = [
            (
                "Parallel",
                "別のハンドルを、最初に選んだハンドルと平行にします\nI",
                Relation::Parallel,
            ),
            (
                "90°",
                "別のハンドルを、最初に選んだハンドルと直角にします\nT",
                Relation::Perpendicular,
            ),
        ]
        .map(|(name, tip, relation)| {
            self.tile(cx, name, tip, Action::Align(relation, None))
                .when(!ready, |b| b.text_color(rgb(t.muted)))
        });
        Some(
            self.part("Handle")
                .child(
                    line()
                        .child(self.field(cx, "Angle", Field::HandleAngle, angle, 1.))
                        .child(self.field(cx, "Length", Field::HandleLength, length, 1.)),
                )
                .child(line().children(align)),
        )
    }
    fn pen_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme();
        let end = |cx: &mut Context<Self>, name, tip: &str, closed, ready: bool| {
            self.tile(cx, name, tip, Action::EndPen(closed))
                .when(!ready, |b| b.text_color(rgb(t.muted)))
        };
        let (open, closed) = (self.pen.nodes().len() >= 2, self.pen.can_close());
        self.bare("Pen").child(
            line()
                .child(end(cx, "Finish open", "Enter", false, open))
                .child(end(
                    cx,
                    "Close path",
                    "最初の点をクリックしても閉じます",
                    true,
                    closed,
                )),
        )
    }
    fn build_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let panel = self.bare("Shape builder");
        if self.editor.regions().is_empty() && self.editor.strands().is_empty() {
            return panel.child(self.hint("重なった図形か、自己交差した図形を選択してください。"));
        }
        panel.child(line().child(self.tile(
            cx,
            "Divide all",
            "すべての領域を別々の図形にします\nEnter",
            Action::Divide,
        )))
    }
    fn pivot_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let panel = self.bare("Pivot rotate");
        let several = !self.editor.turning().is_empty();
        if self.editor.pivots().is_empty() {
            return panel.child(self.hint(if several {
                "回す図形が、選択中のほかの図形に接していません。"
            } else {
                "接している図形を2つ選択してください。"
            }));
        }
        let angle = self.center.and_then(|at| self.editor.angle_at(at));
        let smooth = self.editor.turns_smoothly();
        panel
            .children(
                angle.map(|angle| line().child(self.field(cx, "Angle", Field::Turn, angle, 1.))),
            )
            .when(!several, |b| {
                b.child(
                    line()
                        .child(self.choice(
                            cx,
                            "Corner",
                            !smooth,
                            "回した交点を角のまま残します",
                            Action::SmoothTurn(false),
                        ))
                        .child(self.choice(
                            cx,
                            "Smooth",
                            smooth,
                            "回した交点を滑らかにつなぎます",
                            Action::SmoothTurn(true),
                        )),
                )
            })
    }
    fn metaball_panel(&self, cx: &mut Context<Self>, m: Metaball) -> Stateful<Div> {
        self.part("Metaball")
            .child(
                line()
                    .child(
                        self.field(cx, "Reach", Field::Reach, m.reach, 1.)
                            .tooltip(tip("離れた図形がつながる距離")),
                    )
                    .child(
                        self.field(cx, "Soften", Field::Soften, m.soften, 1.)
                            .tooltip(tip("外側の角の丸み")),
                    ),
            )
            .child(
                line()
                    .child(self.choice(
                        cx,
                        "Round",
                        m.smooth <= 0.,
                        "つなぎ目を円弧にします",
                        Action::Squircle(false),
                    ))
                    .child(self.choice(
                        cx,
                        "Squircle",
                        m.smooth > 0.,
                        "つなぎ目の曲がり方を少しずつ変えます",
                        Action::Squircle(true),
                    )),
            )
            .when(m.smooth > 0., |b| {
                b.child(line().child(self.field(cx, "Smooth", Field::Smooth, m.smooth, 0.01)))
            })
            .child(
                line()
                    .child(self.tile(
                        cx,
                        "Release",
                        "元の図形に戻します\nCtrl Shift B",
                        Action::ReleaseMetaball,
                    ))
                    .child(self.tile(
                        cx,
                        "Expand",
                        "1つのパスに変換します",
                        Action::ExpandMetaball,
                    )),
            )
    }
    fn blend_panel(&self, cx: &mut Context<Self>, group: Id, weight: f64) -> Stateful<Div> {
        let status = match self.editor.morph_status(group) {
            Some(MorphStatus::Incompatible { a, b }) => Some(self.error(format!(
                "輪郭数か頂点数が違います（{a}点 / {b}点）。ダブルクリックで中に入り、点の数をそろえてください。"
            ))),
            Some(MorphStatus::Ready { kinks }) if !kinks.is_empty() => {
                let worst = kinks.iter().map(|k| k.angle).fold(0_f64, f64::max);
                Some(self.warning(format!(
                    "{}か所で折れています（最大 {worst:.1}°）。元の図形で、ハンドルの長さの比率をそろえてください。",
                    kinks.len()
                )))
            }
            _ => None,
        };
        self.part("Blend")
            .child(line().child(self.field(cx, "Weight", Field::BlendWeight, weight, 0.01)))
            .children(status)
            .child(
                line()
                    .child(self.tile(
                        cx,
                        "Release",
                        "元の2つの図形に戻します",
                        Action::ReleaseBlend,
                    ))
                    .child(self.tile(
                        cx,
                        "Expand",
                        "今の形を1つのパスに変換します",
                        Action::ExpandBlend,
                    ))
                    .child(self.tile(
                        cx,
                        "Spread 5",
                        "0〜100% の5段階を横に並べます",
                        Action::SpreadBlend,
                    )),
            )
    }
    fn radial_panel(
        &self,
        cx: &mut Context<Self>,
        s: Radial,
        corners: &BTreeMap<u32, f64>,
        edited: bool,
    ) -> Stateful<Div> {
        let mut panel = self.part("Radial");
        for pair in [
            [
                ("Count", Field::Count, s.count as f64, 0.2),
                ("Rotate", Field::Rotation, s.rotation, 1.),
            ],
            [
                ("Outer", Field::Outer, s.outer, 0.01),
                ("Inner", Field::Inner, s.inner, 0.01),
            ],
            [
                ("Round", Field::Round, s.roundness, 0.01),
                ("Twist", Field::Twist, s.twist, 0.01),
            ],
            [
                ("Tip", Field::Tip, s.outer_tension, 0.01),
                ("Valley", Field::Valley, s.inner_tension, 0.01),
            ],
        ] {
            panel = panel.child(line().children(pair.map(|(name, f, v, step)| {
                self.field(cx, name, f, v, step)
                    .when(matches!(f, Field::Tip | Field::Valley), |b| {
                        b.tooltip(tip("丸めた角の接線の強さ"))
                    })
            })))
        }
        let mut commands = vec![];
        if let Some(k) = self.editor.radial_corner() {
            let total = 2 * s.count;
            let amount = corners.get(&k).copied().unwrap_or(s.roundness);
            let name = if k % 2 == 0 { "Tip" } else { "Valley" };
            let step = |cx: &mut Context<Self>, name, to| {
                self.tile(cx, name, "", Action::Corners(Some(to % total)))
                    .flex_auto()
                    .flex_none()
                    .w(px(30.))
            };
            panel = panel
                .child(
                    line()
                        .justify_between()
                        .text_size(px(12.))
                        .child(step(cx, "‹", k + total - 1))
                        .child(format!("{name} {} / {}", k / 2 + 1, s.count))
                        .child(step(cx, "›", k + 1)),
                )
                .child(line().child(self.field(cx, "Corner", Field::CornerRound(k), amount, 0.01)));
            commands.push(self.choice(cx, "Done", true, "Esc", Action::Corners(None)))
        } else if !edited {
            commands.push(self.tile(
                cx,
                "Edit corners",
                "角を1つずつ丸めます",
                Action::Corners(Some(0)),
            ))
        }
        if !corners.is_empty() {
            commands.push(self.reset_corners(cx))
        }
        panel = panel.children(pairs(commands));
        if let Some(Kind::Radial(preset)) = self.tool.shape() {
            panel = panel.child(line().child(self.tile(
                cx,
                "Apply to selection",
                "選択中のプリセットの数値に置き換えます",
                Action::Edit(Command::Preset(preset)),
            )))
        }
        panel
    }
    fn reset_corners(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        self.tile(
            cx,
            "Reset corners",
            "角ごとの指定を消します",
            Action::Edit(Command::ResetCorners),
        )
    }
    /// Icons for one axis on each line. Nothing without something to align to.
    fn align_panel(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let t = self.theme();
        let count = self.editor.arrangeable()?;
        let mut buttons = Arrange::ALL
            .map(|how| {
                let (glyph, text) = match how {
                    Arrange::Left => (ALIGN_LEFT, "左端をそろえます"),
                    Arrange::Center => (ALIGN_CENTER, "左右の中央をそろえます"),
                    Arrange::Right => (ALIGN_RIGHT, "右端をそろえます"),
                    Arrange::Horizontal => (SPREAD_X, "左右の間隔を均等にします"),
                    Arrange::Top => (ALIGN_TOP, "上端をそろえます"),
                    Arrange::Middle => (ALIGN_MIDDLE, "上下の中央をそろえます"),
                    Arrange::Bottom => (ALIGN_BOTTOM, "下端をそろえます"),
                    Arrange::Vertical => (SPREAD_Y, "上下の間隔を均等にします"),
                };
                let on = count > 2 || !how.distributes();
                let more = if !on {
                    "\n図形を3つ以上選択すると使えます"
                } else if count == 1 && !how.distributes() {
                    "\nフレームに合わせます"
                } else {
                    ""
                };
                self.button(cx, how.name(), Action::Arrange(how))
                    .flex_1()
                    .px_0()
                    .bg(rgb(t.field))
                    .child(icon(glyph, if on { t.ink } else { t.dot }, 17.))
                    .tooltip(tip(format!("{}\n{text}{more}", how.name())))
            })
            .into_iter();
        Some(
            self.section("Align")
                .child(line().children(buttons.by_ref().take(4)))
                .child(line().children(buttons)),
        )
    }
    fn arrange_panel(&self, cx: &mut Context<Self>, item: &Item) -> Stateful<Div> {
        let ed = &self.editor;
        let count = ed.selected().len();
        let (sealed, copy, group) = (ed.sealed(), ed.selected_copy(), ed.selected_group());
        let frame = item.kind.frame();
        let mut all = vec![
            self.tile(cx, "Flip H", "左右に反転します", Action::Flip(false)),
            self.tile(cx, "Flip V", "上下に反転します", Action::Flip(true)),
        ];
        if count > 1 && !(sealed && copy.is_some()) {
            all.push(self.tile(cx, "Group", "Ctrl G", Action::Group));
            all.push(self.tile(
                cx,
                "Mask",
                "一番手前の図形で切り抜きます\nCtrl M",
                Action::Mask,
            ))
        }
        if group.is_some() && !sealed {
            all.push(self.tile(cx, "Ungroup", "Ctrl Shift G", Action::Ungroup))
        }
        let masked = ed.selected().iter().any(|&id| {
            let groups = ed.doc().groups();
            let mut chain = ed.doc().chain(ed.item(id));
            chain.any(|g| groups[&g].mask.is_some())
        });
        if masked {
            all.push(self.tile(cx, "Release mask", "Ctrl Shift M", Action::ReleaseMask))
        }
        if !frame && copy.is_none() && !sealed {
            all.push(self.tile(
                cx,
                "Make part",
                "コピーが連動する Part にします\nCtrl K",
                Action::Part(PartAction::Make),
            ));
            all.push(self.tile(
                cx,
                "Create brush",
                "Ornament でパスに並べられるブラシにします",
                crate::library::act(crate::library::LibraryAction::Create),
            ))
        }
        if count == 1 && !frame && item.group.is_none() {
            all.push(self.tile(
                cx,
                "Variation Grid",
                "数値を変えた形を並べて選びます\nShift G",
                Action::Variations,
            ))
        }
        self.section("Arrange").children(pairs(all))
    }
    fn shortcuts(&self) -> Stateful<Div> {
        let t = self.theme();
        self.section("Shortcuts").children(
            [
                ("Select", "V"),
                ("Direct selection", "A"),
                ("Pen", "P"),
                ("Text", "T"),
                ("Shape builder", "Shift M"),
                ("Pivot rotate", "Shift R"),
                ("Serif", "Shift S"),
                ("Width", "W"),
                ("Ornament", "Shift F"),
                ("Pencil", "N"),
                ("Frame", "F"),
                ("Rectangle", "R"),
                ("Ellipse", "E"),
                ("Radial", "S"),
                ("Superellipse", "U"),
                ("Hand", "H"),
                ("Flip toward pointer", "O"),
                ("Flip the other way", "Shift O"),
                ("Group", "Ctrl G"),
                ("Make part", "Ctrl K"),
                ("Mask", "Ctrl M"),
                ("Metaball", "Ctrl B"),
                ("Corner pin", "Q"),
                ("Vertex / Edge / Face", "1 / 2 / 3"),
                ("Fit all", "Home"),
                ("Focus", "F"),
                ("Actual size", "0"),
            ]
            .map(|(name, key)| {
                row()
                    .justify_between()
                    .text_size(px(12.))
                    .child(name)
                    .child(div().text_color(rgb(t.muted)).child(key))
            }),
        )
    }
    /// The name of the selection. The whole row renames it.
    fn name_row(&self, cx: &mut Context<Self>, item: &Item) -> Stateful<Div> {
        let t = self.theme();
        let count = self.editor.selected().len();
        let group = self.editor.selected_group();
        let one = count == 1 || group.is_some();
        let naming = self.ornaments.naming.is_some();
        let name = if let Some(name) = self.rename.as_ref().filter(|_| !naming) {
            format!("{}│", name.text)
        } else if let Some(g) = group {
            self.editor.doc().groups()[&g].name.clone()
        } else if one {
            item.name.clone()
        } else {
            format!("{count}個を選択中")
        };
        row()
            .id("name")
            .px(px(16.))
            .h(px(46.))
            .flex_none()
            .border_b_1()
            .border_color(rgb(t.edge))
            .child(
                div()
                    .size(px(10.))
                    .rounded(px(2.))
                    .bg(rgb(item.fill.unwrap_or(t.dot))),
            )
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .when(one, |b| {
                b.cursor_pointer()
                    .hover(move |s| s.bg(rgb(t.field)))
                    .on_click(cx.listener(|s, _, w, cx| s.act(Action::Rename, w, cx)))
                    .tooltip(tip("名前を変更\nF2"))
            })
    }
    /// What every shape has: its name, place, colors and order. Everything else
    /// is in the panels beside the canvas.
    fn inspector(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut panel = col()
            .id("inspector")
            .overflow_y_scroll()
            .track_scroll(&self.inspector)
            .flex_1()
            .min_h_0();
        let item = self.editor.primary().map(|id| self.editor.item(id));
        panel = panel
            .children(item.map(|item| self.name_row(cx, item)))
            .children(self.panel_switches(cx));
        let Some(item) = item else {
            let quiet = matches!(self.tool, Tool::Pen | Tool::Text | Tool::Ornament);
            return panel.when(!quiet, |b| b.child(self.shortcuts()));
        };
        // The other tools work inside of a shape or between two of them.
        if self.tool == Tool::Select || self.tool.shape().is_some() {
            panel = panel.children(self.align_panel(cx))
        }
        if self.editor.selected().len() == 1 {
            let r = item.rect;
            panel = panel.child(
                self.section("Transform")
                    .child(
                        line()
                            .child(self.field(cx, "X", Field::X, r.x0, 1.))
                            .child(self.field(cx, "Y", Field::Y, r.y0, 1.)),
                    )
                    .child(
                        line()
                            .child(self.field(cx, "W", Field::W, r.width(), 1.))
                            .child(self.field(cx, "H", Field::H, r.height(), 1.)),
                    ),
            )
        }
        // A chosen copy of a brush has a color of its own in the panel.
        if self.tool != Tool::Ornament || self.editor.spot().is_none() {
            panel = panel
                .child(self.paint_panel(cx, item, Channel::Fill))
                .child(self.paint_panel(cx, item, Channel::Stroke))
        }
        panel.child(self.arrange_panel(cx, item)).child(
            self.section("Export").child(
                line()
                    .child(self.tile(
                        cx,
                        "Export selection",
                        "選択部分を SVG で保存します\nCtrl Shift E",
                        Action::Export(true),
                    ))
                    .child(self.tile(cx, "Copy SVG", "Ctrl Shift C", Action::CopySvg)),
            ),
        )
    }

    // What the panels beside the canvas have for the selection.

    /// None if a panel has nothing for the tool and the selection.
    pub(crate) fn panel_content(&self, kind: PanelKind) -> Option<Content> {
        let ed = &self.editor;
        // These tools need all the attention, and have everything in one panel.
        let alone = matches!(self.tool, Tool::Pen | Tool::Ornament);
        let shape = ed.primary().map(|id| ed.item(id)).filter(|_| !alone);
        let sealed = ed.sealed();
        let opens = |opens| Some(Content { used: 0, opens });
        match kind {
            PanelKind::Tool => (self.tool_settings() || self.adjusts_brush()).then_some(Content {
                used: 0,
                opens: true,
            }),
            PanelKind::Shape => {
                let item = shape?;
                let text = self.shows_letters() && self.tool != Tool::Text;
                if text || ed.selected_copy().is_some() {
                    return opens(true);
                }
                if sealed {
                    return None;
                }
                let one = ed.selected().len() == 1;
                let numbers = one
                    && match item.made_from().0 {
                        Kind::Radial(_) | Kind::Rectangle { .. } | Kind::Superellipse(_) => true,
                        Kind::Path(_) => item.corner_radius().is_some_and(|r| r > 0.),
                        _ => false,
                    };
                // The other tools work on points and sides, not on these numbers.
                let front = self.tool == Tool::Select || self.tool.shape().is_some();
                let edited = one && item.point_edits().is_some();
                if numbers && front || edited || item.skeleton().is_some() {
                    return opens(true);
                }
                // These are commands, and nothing to keep an eye on.
                let frame = one && item.kind.frame();
                let points = self.tool != Tool::Direct && ed.point_count().is_some();
                (numbers || frame || points || self.separates()).then_some(Content::default())
            }
            PanelKind::Effects => {
                shape?;
                let items = || ed.selected().iter().map(|&id| ed.item(id));
                let own = !sealed && !items().any(|i| i.kind.frame());
                let joined = usize::from(self.own_metaball().is_some())
                    + usize::from(self.own_morph().is_some());
                if !own && joined == 0 {
                    return None;
                }
                let mut used = joined;
                let mut elsewhere = 0;
                if own {
                    used += items().map(|i| i.deformers().len()).max().unwrap_or(0);
                    used += usize::from(items().any(|i| i.min_width > 0.));
                    for (tool, count) in self.tool_effects() {
                        used += usize::from(count > 0);
                        // Its own numbers are in the panel of the tool.
                        elsewhere += usize::from(count > 0 && tool == self.tool)
                    }
                }
                Some(Content {
                    used,
                    opens: used > elsewhere,
                })
            }
            PanelKind::Pathfinder => {
                shape?;
                let channels = [Channel::Fill, Channel::Stroke];
                let used = |ch: &&Channel| ed.selected_effect(**ch).is_some();
                let used = channels.iter().filter(used).count();
                if ed.selected().len() < 2 && used == 0 || sealed && ed.selected_copy().is_some() {
                    return None;
                }
                Some(Content {
                    used,
                    opens: used > 0,
                })
            }
            PanelKind::Relations | PanelKind::Symmetry => {
                shape?;
                if sealed || !matches!(self.tool, Tool::Select | Tool::Direct) {
                    return None;
                }
                let used = if kind == PanelKind::Symmetry {
                    ed.curve_id()?;
                    usize::from(ed.symmetry_axis().is_some())
                } else {
                    let ties = ed.selected_relations().map(|t| t.id);
                    let all: BTreeSet<Id> = ties.chain(ed.clashing().iter().copied()).collect();
                    all.len()
                };
                let placing = kind == PanelKind::Symmetry && self.shaping.is_some();
                Some(Content {
                    used,
                    opens: used > 0 || placing,
                })
            }
        }
    }
    /// Why a panel has nothing.
    pub(crate) fn panel_lacks(&self, kind: PanelKind) -> &'static str {
        let ed = &self.editor;
        match kind {
            PanelKind::Tool => "このツールに設定はありません",
            _ if matches!(self.tool, Tool::Pen | Tool::Ornament) => {
                "Pen と Ornament では使えません"
            }
            _ if ed.primary().is_none() => "図形を選択すると使えます",
            _ if ed.sealed() => "Part の中に入ると使えます",
            PanelKind::Shape => "この図形だけの数値はありません",
            PanelKind::Effects => "フレームには使えません",
            PanelKind::Pathfinder => "図形を2つ以上選択すると使えます",
            PanelKind::Symmetry if ed.curve_id().is_none() => "図形を1つだけ選択すると使えます",
            PanelKind::Relations | PanelKind::Symmetry => "Select と Direct selection で使えます",
        }
    }
    fn tool_settings(&self) -> bool {
        match self.tool {
            Tool::Pen | Tool::Ornament | Tool::Build | Tool::Pivot | Tool::Serif | Tool::Text => {
                true
            }
            Tool::Width => self.editor.selected_width_region().is_some(),
            Tool::Direct => self.editor.curve_id().is_some(),
            _ => false,
        }
    }
    /// What other tools have made on the selection, and how much of it.
    fn tool_effects(&self) -> [(Tool, usize); 3] {
        let ed = &self.editor;
        let items = || ed.selected().iter().map(|&id| ed.item(id));
        let ornaments = items().filter_map(|i| Some(i.decor()?.layers.len())).sum();
        [
            (Tool::Serif, items().map(|i| i.serifs().len()).sum()),
            (Tool::Width, ed.width_count()),
            (Tool::Ornament, ornaments),
        ]
    }
    /// Whether a group is inside of a copy that is chosen from the outside.
    fn shared(&self, g: Id) -> bool {
        self.editor.sealed() && self.editor.doc().copy_around(Some(g)).is_some()
    }
    fn own_metaball(&self) -> Option<Metaball> {
        let found = self.editor.selected_metaball();
        found.filter(|v| !self.shared(v.0)).map(|v| v.1)
    }
    fn own_morph(&self) -> Option<(Id, f64)> {
        let found = self.editor.selected_morph();
        found
            .filter(|v| !self.shared(v.0))
            .map(|v| (v.0, v.1.weight))
    }
    /// Whether uroko may be drawn into the selected outlines. Texts have the same
    /// button beside their letters.
    fn separates(&self) -> bool {
        let ed = &self.editor;
        let outlined = |&id: &Id| {
            let i = ed.item(id);
            matches!(i.kind, Kind::Path(_))
                && i.text().is_none()
                && all_closed(ed.eval(id).outline())
        };
        !ed.sealed() && ed.selected().iter().all(outlined)
    }
    pub(crate) fn panel_title(&self, kind: PanelKind) -> &'static str {
        match kind {
            PanelKind::Tool if !self.tool_settings() => "Brush",
            PanelKind::Tool => self.tool.name(),
            _ => kind.name(),
        }
    }
    pub(crate) fn panel_body(&self, kind: PanelKind, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let ed = &self.editor;
        let item = ed.primary().map(|id| ed.item(id));
        let sealed = ed.sealed();
        let mut all = vec![];
        match kind {
            PanelKind::Tool => {
                all.extend(self.anchor_section(cx));
                match self.tool {
                    Tool::Pen => all.push(self.pen_panel(cx)),
                    Tool::Build => all.push(self.build_panel(cx)),
                    Tool::Pivot => all.push(self.pivot_panel(cx)),
                    Tool::Serif => all.push(self.serif_panel(cx)),
                    Tool::Width => all.extend(self.profile_panel(cx)),
                    Tool::Ornament => all.extend(self.ornament_panel(cx)),
                    Tool::Text => all.push(self.letters_panel(cx)),
                    Tool::Direct => {
                        let Some(id) = ed.curve_id() else {
                            return all;
                        };
                        all.push(self.direct_panel(cx, id));
                        if ed.report().is_some() {
                            all.push(self.check_panel(cx))
                        }
                        all.extend(self.anchor_panel(cx, id));
                        all.extend(self.curve_panel(cx));
                        all.extend(self.handle_panel(cx));
                        all.extend(self.points_panel(cx))
                    }
                    _ => (),
                }
            }
            PanelKind::Shape => {
                let Some(item) = item else {
                    return all;
                };
                if self.tool != Tool::Text && self.shows_letters() {
                    all.push(self.letters_panel(cx))
                }
                // From the outside, a copy only changes its place and colors.
                if let Some(copy) = ed.selected_copy() {
                    all.push(self.part_section(cx, copy))
                }
                if sealed {
                    return all;
                }
                all.extend(item.skeleton().map(|sk| self.skeleton_panel(cx, sk)));
                if ed.selected().len() == 1 {
                    all.extend(self.shape_panel(cx, item));
                    all.extend(self.edits_panel(cx, item))
                }
                if self.tool != Tool::Direct {
                    all.extend(self.points_panel(cx))
                }
                if self.separates() {
                    let tile = self.separate_tile(cx);
                    all.push(self.bare("Uroko").child(line().child(tile)))
                }
            }
            PanelKind::Effects => {
                let mut items = ed.selected().iter().map(|&id| ed.item(id));
                if !sealed && !items.any(|i| i.kind.frame()) {
                    let used = self.panel_content(kind).is_some_and(|c| c.used > 0);
                    all.push(self.effects_panel(cx, used))
                }
                all.extend(self.own_metaball().map(|m| self.metaball_panel(cx, m)));
                all.extend(self.own_morph().map(|(g, v)| self.blend_panel(cx, g, v)))
            }
            PanelKind::Pathfinder => all.push(self.pathfinder_panel(cx)),
            PanelKind::Relations => all.push(self.relation_panel(cx).unwrap_or_else(|| {
                let text = "図形を2つ以上選択すると、そろえた位置や大きさを保てます。";
                self.bare("Relations").child(self.hint(text))
            })),
            PanelKind::Symmetry => all.extend(self.symmetry_panel(cx)),
        }
        all
    }
    fn points_panel(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let ed = &self.editor;
        let count = ed.selected().len();
        // A shape with edited points still has numbers, and a count of its own.
        let numbered = count == 1
            && ed
                .primary()
                .is_some_and(|id| ed.item(id).point_edits().is_some());
        let points = ed.point_count().filter(|_| !ed.sealed() && !numbered)?;
        // Cross the whole range in a few hundred pixels.
        let step = (points as f64 / 300.).clamp(0.12, 4.);
        let join = count == 2
            && self.tool != Tool::Direct
            && ed.selected().iter().all(|&id| {
                matches!(ed.item(id).kind, Kind::Path(_)) && !all_closed(&ed.eval(id).path)
            });
        Some(
            self.part("Points")
                .child(
                    line()
                        .child(self.field(cx, "Count", Field::Points, points as f64, step))
                        .child(self.tile(
                            cx,
                            "Simplify",
                            "見た目を保って点を減らします",
                            Action::Simplify,
                        )),
                )
                .when(join, |b| {
                    b.child(line().child(self.tile(
                        cx,
                        "Join paths",
                        "近い端同士をつなぎます\nCtrl J",
                        Action::JoinPaths,
                    )))
                }),
        )
    }
    /// The numbers that a basic shape is made from.
    fn shape_panel(&self, cx: &mut Context<Self>, item: &Item) -> Option<Stateful<Div>> {
        let (made, corners) = item.made_from();
        Some(match *made {
            Kind::Radial(s) => self.radial_panel(cx, s, corners, item.point_edits().is_some()),
            Kind::Frame { clip } => self.part("Frame").child(
                line()
                    .child(self.choice(
                        cx,
                        "Clip content",
                        clip,
                        "フレームからはみ出した部分を隠します",
                        Action::Edit(Command::Clip),
                    ))
                    .child(self.tile(
                        cx,
                        "Fit to content",
                        "フレームの大きさを中身に合わせます",
                        Action::Edit(Command::FitContent),
                    )),
            ),
            Kind::Rectangle { radius } => {
                let r = item.made_in();
                let radii = rectangle_radii(r, radius, corners);
                let all = radius.min(r.width().min(r.height()) * 0.5);
                let mut section = self.part("Corners").child(line().child(self.field(
                    cx,
                    "All",
                    Field::Radius,
                    all,
                    1.,
                )));
                for pair in [[(0, "Top L"), (1, "Top R")], [(3, "Btm L"), (2, "Btm R")]] {
                    section = section.child(line().children(pair.map(|(k, name)| {
                        self.field(cx, name, Field::CornerRound(k), radii[k as usize], 1.)
                    })))
                }
                section.when(!corners.is_empty(), |b| {
                    b.child(line().child(self.reset_corners(cx)))
                })
            }
            Kind::Path(_) => {
                let radius = item.corner_radius()?;
                self.part("Corners").child(line().child(self.field(
                    cx,
                    "All",
                    Field::Radius,
                    radius,
                    1.,
                )))
            }
            Kind::Superellipse(n) => self.part("Superellipse").child(line().child(self.field(
                cx,
                "Power",
                Field::Power,
                n,
                0.1,
            ))),
            _ => return None,
        })
    }
}

impl Render for Studio {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let v = w.viewport_size();
        self.view = Rect::new(
            LEFT,
            TOP,
            f32::from(v.width) as f64 - RIGHT,
            f32::from(v.height) as f64 - BOTTOM,
        );
        if self.initial && self.view.width() > 0. {
            self.sync_panels(None);
            self.fit(false);
            self.initial = false
        }
        if self.animate_variations(Instant::now()) {
            let weak = cx.weak_entity();
            w.on_next_frame(move |_, cx| {
                let _ = weak.update(cx, |_, cx| cx.notify());
            });
        }
        if self.glide.is_some() {
            self.step_glide();
            let weak = cx.weak_entity();
            w.on_next_frame(move |_, cx| {
                let _ = weak.update(cx, |_, cx| cx.notify());
            });
        }
        if self.editor.curve_id().is_none() {
            self.shaping = None
        }
        self.sync_crossings();
        self.sync_bench();
        self.load_fonts();
        if self.tool == Tool::Direct {
            self.editor.refresh_symmetry()
        }
        if let Some(probe) = self.probe.as_mut() {
            if let Some(result) = probe.step(&mut self.camera, &mut self.editor) {
                if std::env::args().any(|v| v == "--measure-report") {
                    let name = format!("K-SG-{}-timings.txt", std::process::id());
                    let report = format!(
                        "{result}\nCanvas {:.0} x {:.0}   Zoom {:.3}\n",
                        self.view.width(),
                        self.view.height(),
                        self.camera.zoom
                    );
                    if let Ok(mut file) = std::fs::File::create_new(name) {
                        use std::io::Write;
                        let _ = file.write_all(report.as_bytes());
                    }
                    w.on_next_frame(|_, cx| cx.quit());
                }
                self.note = result;
                self.probe = None;
            } else {
                let weak = cx.weak_entity();
                w.on_next_frame(move |_, cx| {
                    let _ = weak.update(cx, |_, cx| cx.notify());
                });
            }
        }
        // Scripts and tests must not depend on where the real pointer is.
        let real = !(self.scripted() || cfg!(test));
        let mouse = real.then(|| pt(w.mouse_position()));
        self.sync_panels(mouse);
        let entity = cx.entity().clone();
        let preview = self.tool == Tool::Select
            && self.held(w).alt
            && !self.editor.dragging()
            && self.editor.curve_id().is_some();
        let cursor = if self.pan.is_some() {
            CursorStyle::ClosedHand
        } else if self.space || self.tool == Tool::Pan {
            CursorStyle::OpenHand
        } else if self.shaping.is_some() {
            CursorStyle::Crosshair
        } else if self.badge_at(self.cursor).is_some_and(|(id, _)| {
            self.editor
                .relation(id)
                .is_some_and(|t| t.kind.measure().is_some())
        }) {
            CursorStyle::ResizeLeftRight
        } else if self.over_anchor()
            || self.badge_at(self.cursor).is_some()
            || self.over_axis()
            || (self.tool == Tool::Direct || preview)
                && (self.curve_hover.is_some()
                    || self.over_round()
                    || self.tunni_at(self.cursor).is_some()
                    || self.joint_badge().is_some_and(|(r, _, _)| {
                        r.contains(self.view.center() + self.camera.screen(self.cursor).to_vec2())
                    }))
        {
            CursorStyle::PointingHand
        } else if self.tool == Tool::Pivot {
            if self.editor.pivoting().is_some() {
                CursorStyle::ClosedHand
            } else if self.pivot_marker().is_some() {
                CursorStyle::PointingHand
            } else if self.center.is_some_and(|at| {
                !self.editor.turning().is_empty()
                    || self
                        .editor
                        .pivot_at(self.cursor, self.camera.zoom, at)
                        .is_some()
            }) {
                CursorStyle::OpenHand
            } else {
                CursorStyle::Arrow
            }
        } else if self.tool == Tool::Serif {
            let (q, z) = (self.cursor, self.camera.zoom);
            let near = (self.editor.dragging() && self.editor.marquee().is_none())
                || self.editor.serif_handle_at(q, z).is_some()
                || self.editor.serif_edge_at(q, z).is_some();
            if near {
                CursorStyle::PointingHand
            } else {
                CursorStyle::Arrow
            }
        } else if self.tool == Tool::Width {
            let (q, z) = (self.cursor, self.camera.zoom);
            let radius = 11. / z;
            let near = self.editor.dragging()
                || self.editor.width_handle_at(q, radius).is_some()
                || self.editor.width_spine_at(q, radius).is_some();
            if near {
                CursorStyle::PointingHand
            } else {
                CursorStyle::Crosshair
            }
        } else if self.tool == Tool::Ornament {
            self.ornament_cursor()
        } else if self.tool == Tool::Text {
            CursorStyle::IBeam
        } else if self.tool != Tool::Select {
            CursorStyle::Crosshair
        } else if self.turn_cursor(w).is_some() {
            // The canvas draws a curved arrow at the pointer.
            CursorStyle::None
        } else if self.editor.copying()
            || (self.held(w).alt && !self.editor.dragging() && self.curve_hover.is_none())
        {
            CursorStyle::DragCopy
        } else if self.hot.is_some() || self.over_round() {
            CursorStyle::PointingHand
        } else {
            CursorStyle::Arrow
        };
        // GPUI captures the mouse on Windows, but Div::on_mouse_move only
        // dispatches inside its hitbox. Listen once in the window capture phase.
        let motion = cx.listener(Self::motion);
        let up = cx.listener(Self::up);
        let surface = canvas(
            |_, _, _| (),
            move |b, _, w, cx| {
                w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                    if phase.capture() {
                        motion(e, w, cx)
                    }
                });
                w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                    if phase.capture()
                        && matches!(e.button, MouseButton::Left | MouseButton::Middle)
                    {
                        up(e, w, cx)
                    }
                });
                entity.update(cx, |s, cx| {
                    s.listen(b, w, cx);
                    s.draw(w, cx, b);
                    s.draw_bench(w, cx);
                    if cx.has_active_drag() {
                        Self::drop_frame(w, s.free().inflate(-6., -6.), s.theme().accent)
                    }
                    s.draw_turn_cursor(w);
                    s.draw_script_pointer(w, cx)
                })
            },
        )
        .size_full();
        let center = div()
            .flex_1()
            .h_full()
            .bg(rgb(self.ground().surface))
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::right_down))
            .on_scroll_wheel(cx.listener(Self::wheel))
            .child(surface);
        let sidebar = col()
            .w(px(RIGHT as f32))
            .h_full()
            .flex_none()
            .border_l_1()
            .border_color(rgb(t.edge))
            .children(self.review_card(cx))
            .child(self.inspector(cx));
        let range = self
            .editor
            .influence(None)
            .filter(|_| self.editor.proportional_drag())
            .map(|i| {
                format!(
                    "ホイールか [ ] で範囲を変更   ·   Range {:.1}   ·   Esc で取り消し",
                    i.range
                )
            });
        let lifted = self.lift_hint();
        let menu_hint = self.menu_hint();
        let hint = if self.variations.is_some() {
            "軸名で項目を切替   ·   − / + で間隔を調整   ·   クリックで選択   ·   Enter で追加"
        } else if let Some(text) = self.panel_hint() {
            text
        } else if let Some(text) = &menu_hint {
            text
        } else if cx.has_active_drag() {
            "SVG をドロップすると My brushes に登録"
        } else if let Some(text) = &lifted {
            text
        } else if !self.note.is_empty() {
            self.note.as_str()
        } else if let Some(text) = &range {
            text
        } else if self.hex.is_some() {
            "16進数を6桁入力   ·   Enter で確定   ·   Esc で取り消し"
        } else if self.number.is_some() {
            "数値を入力   ·   Enter で確定   ·   Esc で取り消し"
        } else if self.rename.is_some() {
            "名前を入力   ·   Enter で確定   ·   Esc で取り消し"
        } else if self.scrub.is_some() {
            "Shift で5倍速   ·   ダブルクリックで数値入力   ·   Esc で取り消し"
        } else if self.shaping.is_some() {
            self.plan_hint()
        } else if self.editor.pulling_ramp().is_some() {
            "左右で位置、上下で強さを変更   ·   Esc で取り消し"
        } else if self.editor.dragging_anchor() {
            "パスに乗せる位置を移動   ·   Ctrl で吸着を解除   ·   Esc で取り消し"
        } else if self.over_anchor() {
            "ドラッグで、ブラシがパスに乗る位置を変更"
        } else if self.tool == Tool::Ornament && self.editor.marquee().is_none() {
            self.ornament_hint()
        } else if self.tool == Tool::Pencil {
            "ドラッグで自由に描くと、点の少ない曲線に変換します   ·   始点に戻ると閉じる   ·   Esc で終了"
        } else if self.editor.dragging_axis() {
            "残した側は動かず、反対側が動きます   ·   Esc で取り消し"
        } else if self.over_axis() {
            "ドラッグで対称軸を動かして幅を変更"
        } else if let Some((id, _)) = self.badge_at(self.cursor) {
            if self
                .editor
                .relation(id)
                .is_some_and(|t| t.kind.measure().is_some())
            {
                "左右にドラッグで数値を変更   ·   クリックで直接入力   ·   Shift で5倍速"
            } else {
                "クリックで、この図形だけ関係から外す   ·   オン・オフは左の Relations で切り替え"
            }
        } else if self.editor.join_target().is_some() {
            "端点を選択中   ·   Ctrl J で結合"
        } else if self.editor.pulling_tunni().is_some() {
            "カーブの張りを変更中   ·   両端とハンドルの向きは保たれます   ·   Esc で取り消し"
        } else if self.tool == Tool::Direct && self.tunni_at(self.cursor).is_some() {
            "ドラッグでカーブの張りを変更   ·   ダブルクリックで左右をそろえる"
        } else if let Some((mode, _, locked)) = self.editor.tangent_drag() {
            match mode {
                TangentMode::Linked if locked => "G2 を保って編集中   ·   Esc で取り消し",
                TangentMode::Linked => {
                    "両側のハンドルが連動   ·   Shift で45°単位   ·   Esc で取り消し"
                }
                _ if locked => "この点の G2 固定を外して編集中   ·   Esc で元に戻す",
                TangentMode::Pull => {
                    "左右同じ長さのハンドルを引き出し中   ·   Shift で45°単位   ·   Esc で取り消し"
                }
                TangentMode::Independent => {
                    "片側だけを編集中   ·   Shift で45°単位   ·   Esc で取り消し"
                }
            }
        } else if preview {
            "図形をドラッグで複製   ·   点やハンドルをドラッグで変形"
        } else if self.editor.rounding() || self.over_round() {
            "リングを角から離すと丸くなります   ·   Shift ですべての角   ·   Esc で取り消し"
        } else if self.editor.halo().is_some() {
            "右へドラッグすると離れた図形までつながります   ·   Esc で取り消し"
        } else if let Some(t) = self.editor.transforming() {
            match t.kind {
                Transform::Grab => {
                    "X か Y で軸を固定   ·   クリックか Enter で確定   ·   Esc か右クリックで取り消し"
                }
                Transform::Rotate if t.sliding == Some(true) => {
                    "両側の辺の向きを保って傾斜   ·   R でそのまま回転   ·   Shift で15°単位   ·   Esc で取り消し"
                }
                Transform::Rotate if t.sliding == Some(false) => {
                    "そのまま回転   ·   R で両側の辺の向きを保って傾斜   ·   Shift で15°単位   ·   Esc で取り消し"
                }
                Transform::Rotate if self.tool == Tool::Serif => {
                    "T で辺を傾斜   ·   Shift で15°単位   ·   クリックか Enter で確定   ·   Esc で取り消し"
                }
                Transform::Rotate => {
                    "Shift で15°単位   ·   クリックか Enter で確定   ·   Esc か右クリックで取り消し"
                }
                Transform::Stretch => {
                    "基点から離すと長くなります   ·   クリックか Enter で確定   ·   Esc か右クリックで取り消し"
                }
            }
        } else if self.editor.marquee().is_some() {
            if self.tool == Tool::Direct {
                "離すと点やハンドルを選択   ·   Esc で取り消し"
            } else if self.tool == Tool::Serif {
                "離すと Serif の辺か点を選択   ·   Esc で取り消し"
            } else {
                "離すと選択   ·   Esc で取り消し"
            }
        } else if self.carried.is_some() {
            "キャンバスにドラッグすると、連動するコピーを置きます   ·   Esc で取り消し"
        } else if self.editor.copying() {
            "離すと複製を配置   ·   Shift で水平・垂直に固定   ·   Esc で取り消し"
        } else if self.editor.dragging() && self.tool == Tool::Direct {
            "Shift で水平・垂直に固定   ·   Ctrl で吸着を解除   ·   Esc で取り消し"
        } else if let Some((_, erase)) = self.editor.building() {
            if !self.editor.erasing_strands().is_empty() {
                "ドラッグでなぞった線を、交点まで消去   ·   Esc で取り消し"
            } else if erase {
                "ドラッグでなぞった領域を消去   ·   Esc で取り消し"
            } else {
                "ドラッグでなぞった領域を合体   ·   Esc で取り消し"
            }
        } else if self.editor.pivoting().is_some() {
            "Shift で15°単位   ·   Esc で取り消し"
        } else if let Some(h) = self.editor.pulling_serif() {
            match h.part {
                SerifPart::Spacing => "中心に近づけると巻きの間隔が広がります   ·   Esc で取り消し",
                SerifPart::Radius => "巻き始めから中心までの距離を変更   ·   Esc で取り消し",
                SerifPart::Wrap => "中心の周りに回して巻き具合を変更   ·   Esc で取り消し",
                SerifPart::Root => "曲線が始まる位置を変更   ·   Esc で取り消し",
                _ => "Shift で水平・垂直に固定   ·   Ctrl で吸着を解除   ·   Esc で取り消し",
            }
        } else if self.editor.width_preview().is_some() {
            "ドラッグで幅を調整する区間を選択   ·   離すと確定   ·   Esc で取り消し"
        } else if let Some((_, _, _, part, asym)) = self.editor.active_width_handle() {
            match part {
                WidthPart::Center => "軸に沿ってポイントの位置を移動   ·   Esc で取り消し",
                WidthPart::Left | WidthPart::Right if asym => {
                    "片側だけの幅を調整中   ·   Esc で取り消し"
                }
                WidthPart::Left | WidthPart::Right => {
                    "両側対称に幅を調整中   ·   Alt＋ドラッグで片側のみ   ·   Esc で取り消し"
                }
            }
        } else if self.editor.creating() {
            "Alt で中心から作成   ·   Shift で縦横同寸   ·   Esc で取り消し"
        } else if self.editor.dragging() {
            "離すと確定   ·   Esc で取り消し"
        } else if self.tool == Tool::Text {
            self.letters_hint()
        } else if self.tool == Tool::Serif {
            if self.editor.serif_edges().is_empty() {
                "辺をクリックして端の形を付ける   ·   辺や面をドラッグで移動   ·   余白から囲んで選択   ·   Esc で終了"
            } else if self.editor.chosen_serif_handles().is_empty() {
                "点をドラッグで変形   ·   S で両端を伸縮   ·   R か T で辺を傾斜   ·   G で辺を移動   ·   O で反転   ·   Shift＋クリックで追加   ·   Delete で外す"
            } else {
                "S で伸縮   ·   G で移動   ·   R で回転   ·   T で辺を傾斜   ·   Shift＋クリックで点を追加   ·   Alt＋ドラッグで両端を対称に"
            }
        } else if self.tool == Tool::Width {
            if self.editor.selected_width_region().is_none() {
                "シェイプ上をドラッグして区間を選択（クリックで全体）   ·   Esc で終了"
            } else {
                "丸をドラッグで幅を調整   ·   Alt＋ドラッグで片側のみ   ·   軸をクリックで区間追加   ·   Delete で削除"
            }
        } else if self.tool == Tool::Build {
            "クリックで切り離し   ·   ドラッグで合体   ·   Alt で消去   ·   Shift＋クリックで図形を追加"
        } else if self.tool == Tool::Pivot {
            if self.center.is_none() {
                "接している図形を選択   ·   Shift＋クリックで追加"
            } else if self.editor.turning().is_empty() {
                "片側をドラッグして回転   ·   Shift で15°単位"
            } else {
                "ドラッグで回転   ·   点をクリックで中心を変更   ·   Shift で15°単位"
            }
        } else if self.tool == Tool::Pen {
            "クリックで角、ドラッグで曲線   ·   最初の点で閉じる   ·   Backspace で最後の点を消す   ·   Enter で確定   ·   Esc で取り消し"
        } else if self.editor.selection_mode != SelectionMode::Auto {
            "1 で頂点   ·   2 で辺   ·   3 で面   ·   A で自動判別"
        } else if self.tool == Tool::Direct && !self.editor.selected_handles().is_empty() {
            if self.editor.selected_handles().len() > 1 {
                "S で伸縮   ·   G で移動   ·   R で回転   ·   I で平行   ·   T で直角"
            } else {
                "S で伸縮   ·   G で移動   ·   R で回転   ·   別のハンドルに重ねて I で平行、T で直角"
            }
        } else if self.tool == Tool::Direct && self.editor.curve_id().is_none() {
            "図形をクリックして選択"
        } else if self.tool == Tool::Direct && !self.editor.anchors().is_empty() {
            "Alt＋ドラッグでハンドルを引き出す   ·   Alt＋クリックで消す   ·   S で伸縮   ·   G で移動   ·   R で回転"
        } else if self.tool == Tool::Direct {
            "点・辺・面をドラッグで移動   ·   Alt＋ドラッグで辺を曲げる   ·   A で全選択   ·   D で隣の点も連動   ·   E で先端に点を追加"
        } else if self.tool == Tool::Select && self.editor.pinned().is_some() {
            crate::PINNING
        } else if self.tool == Tool::Select
            && self.editor.selected_copy().is_some_and(|c| c.entered)
        {
            "Part の中を編集中   ·   A で点を編集   ·   Esc で外に出る"
        } else if self.tool == Tool::Select && self.editor.scope().is_some() {
            "グループの中を選択中   ·   ダブルクリックでさらに中へ   ·   Esc で外側のグループへ"
        } else if self.tool.shape().is_some() {
            "ドラッグで作成   ·   Alt で中心から   ·   Shift で縦横同寸   ·   Esc で取り消し"
        } else if self.turn_cursor(w).is_some() {
            "ドラッグで回転   ·   Shift で15°単位"
        } else if let Some(h) = self.hot {
            match h {
                Handle::Inner => "ドラッグで内径を変更",
                Handle::Rotate => "ドラッグで回転   ·   Shift で15°単位",
                Handle::Radius(_) => "ドラッグでこの角を丸める   ·   Shift で四隅すべて",
                Handle::Round(_) => "左右にドラッグしてこの角を変更",
                Handle::Reach => "左右にドラッグして図形のつながり方を調整",
                Handle::Pin(_) => "ドラッグで変形   ·   Shift で対称な台形   ·   Esc で終了",
                Handle::Power => "ドラッグで指数を変更",
                Handle::Corner(_) => "ドラッグで拡縮   ·   Shift で比率を固定",
            }
        } else if self
            .editor
            .primary()
            .is_some_and(|id| matches!(self.editor.item(id).kind, Kind::Radial(_)))
        {
            if self.editor.radial_corner().is_some() {
                "角を左右にドラッグ   ·   Esc で終了"
            } else {
                "金色の点をドラッグして変形   ·   数値はダブルクリックで入力"
            }
        } else if self.tool == Tool::Select
            && self
                .editor
                .curve_id()
                .is_some_and(|id| self.editor.item(id).text().is_some())
        {
            "ダブルクリックか Enter で文字を編集   ·   A で点を編集   ·   Alt＋ドラッグで複製"
        } else if self.tool == Tool::Select && self.editor.primary().is_some() {
            // The direction follows the pointer, so tell it before the key.
            if self.flips_vertically() {
                "O で上下に反転   ·   Shift O で左右に反転   ·   Alt＋ドラッグで複製   ·   矢印キーで移動"
            } else {
                "O で左右に反転   ·   Shift O で上下に反転   ·   Alt＋ドラッグで複製   ·   矢印キーで移動"
            }
        } else {
            "ドラッグで範囲選択   ·   Alt＋ドラッグで複製   ·   矢印キーで移動   ·   Space＋ドラッグで画面移動"
        };
        let footer = row()
            .h(px(BOTTOM as f32))
            .flex_none()
            .px(px(16.))
            .gap(px(14.))
            .border_t_1()
            .border_color(rgb(t.edge))
            .text_color(rgb(t.muted))
            .text_size(px(11.5))
            .child(
                div()
                    .text_color(rgb(t.ink))
                    .child(if self.variations.is_some() {
                        "Variation Grid"
                    } else {
                        match self.editor.selection_mode {
                            SelectionMode::Vertex => "Vertex",
                            SelectionMode::Edge => "Edge",
                            SelectionMode::Face => "Face",
                            SelectionMode::Auto => self.tool.name(),
                        }
                    }),
            )
            .child(self.separator())
            .child(div().truncate().flex_1().child(hint.to_string()))
            .child(
                self.button(cx, "magnetic-guides", Action::Smart)
                    .h(px(22.))
                    .text_color(rgb(if self.editor.smart { t.accent } else { t.muted }))
                    .child(if self.editor.smart {
                        "Smart guides"
                    } else {
                        "Smart guides off"
                    })
                    .tooltip(tip("ほかの図形の位置に吸着します\nM")),
            )
            .child(self.separator())
            .child(format!(
                "X  {:.0}      Y  {:.0}",
                self.cursor.x, self.cursor.y
            ));
        let dock = self.variations.is_none().then(|| self.dock(cx));
        let scrolling = self.scroll_lift();
        let left = self.layer_panel(cx);
        if scrolling || self.layers.gliding() {
            let weak = cx.weak_entity();
            w.on_next_frame(move |_, cx| {
                let _ = weak.update(cx, |_, cx| cx.notify());
            });
        }
        let middle = div()
            .flex()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(center)
            .children(dock)
            .children(self.bench_banner(cx))
            .children(self.panel_layer(cx));
        col()
            .size_full()
            .font_family("Segoe UI")
            .text_size(px(13.))
            .bg(rgb(t.panel))
            .text_color(rgb(t.ink))
            .track_focus(&self.focus)
            .on_modifiers_changed(cx.listener(Self::modifiers))
            .on_drop(cx.listener(|s, files: &gpui::ExternalPaths, _, cx| {
                if !s.scripted() && s.variations.is_none() {
                    s.abort();
                    s.take_brush_files(files.paths());
                    cx.notify()
                }
            }))
            .on_key_down(cx.listener(Self::key))
            .on_key_up(cx.listener(|s, e: &KeyUpEvent, w, cx| {
                if e.keystroke.key == "space" {
                    s.space = false;
                    cx.notify()
                } else if e.keystroke.key == "tab" && !s.scripted() {
                    s.release_radial(w, cx)
                }
            }))
            .child(self.header(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(left)
                    .child(middle)
                    .child(sidebar),
            )
            .child(footer)
            .children(self.held_line())
            .children(self.held_panel(cx))
            .children(self.menu_overlay(cx))
            .children(self.variations.as_ref().map(|grid| grid.render(self, cx)))
    }
}

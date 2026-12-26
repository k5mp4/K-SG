use super::*;
use crate::icons::*;
use gpui::{CursorStyle, Div, FontWeight, KeyUpEvent, Stateful, canvas, div, rgb};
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
fn col() -> Div {
    div().flex().flex_col()
}
fn cell() -> Div {
    row().justify_center().h(px(30.)).px(px(9.)).rounded(px(5.))
}
impl Studio {
    pub fn theme(&self) -> Theme {
        if self.dark {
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
        let hover = if matches!(action, Action::Export(false)) {
            0x3337ce
        } else if matches!(action,Action::Tool(v) if self.tool==v) {
            t.accent
        } else {
            t.selected
        };
        cell()
            .id(gpui::SharedString::from(key.into()))
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(hover)))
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
                        if self.editor.dirty() { "  •" } else { "" }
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
    fn section(&self, name: &'static str) -> Div {
        let t = self.theme();
        col()
            .gap(px(9.))
            .p(px(16.))
            .border_b_1()
            .border_color(rgb(t.edge))
            .flex_none()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .mb(px(3.))
                    .child(name),
            )
    }
    fn field(
        &self,
        cx: &mut Context<Self>,
        key: &'static str,
        f: Field,
        value: f64,
        scale: f64,
    ) -> Stateful<Div> {
        let t = self.theme();
        let editing = self.number.as_ref().filter(|n| n.field == f);
        let v = if let Some(n) = editing {
            format!("{}│{}", n.text, if n.percent { "%" } else { "" })
        } else if matches!(f, Field::HandleAngle | Field::HandleLength) {
            // Up to two decimals, so that a typed value stays recognizable.
            let text = format!("{value:.2}");
            let text = text.trim_end_matches('0').trim_end_matches('.');
            let text = if text == "-0" { "0" } else { text };
            format!("{text}{}", if f == Field::HandleAngle { "°" } else { "" })
        } else if scale < 0.1 {
            format!("{:.0}%", value * 100.)
        } else if value.fract().abs() < 0.01 {
            format!("{value:.0}")
        } else {
            format!("{value:.1}")
        };
        row()
            .id(key)
            .text_size(px(12.))
            .bg(rgb(if editing.is_some() {
                t.selected
            } else {
                t.field
            }))
            .rounded(px(5.))
            .flex_1()
            .min_w_0()
            .h(px(31.))
            .px(px(9.))
            .justify_between()
            .cursor(CursorStyle::ResizeLeftRight)
            .hover(move |s| s.bg(rgb(t.selected)))
            .child(div().text_color(rgb(t.muted)).text_size(px(11.)).child(key))
            .child(div().truncate().child(v))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    s.abort();
                    s.note.clear();
                    s.focus.focus(w);
                    if e.click_count >= 2 {
                        s.number = Some(NumberInput {
                            field: f,
                            percent: scale < 0.1,
                            text: String::new(),
                        });
                    } else {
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
    fn pathfinder_panel(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        let mut panel = self.section("Pathfinder");
        for channel in [Channel::Fill, Channel::Stroke] {
            let current = self.editor.selected_effect(channel);
            let mut head = row().justify_between().child(channel.name());
            if let Some(fx) = current {
                head = head
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(t.muted))
                            .child(format!("{} layers", fx.sources.len())),
                    )
                    .child(
                        self.button(
                            cx,
                            format!("release-{channel:?}"),
                            Action::Boolean(channel, None),
                        )
                        .h(px(22.))
                        .text_size(px(11.))
                        .text_color(rgb(t.accent))
                        .child("Release"),
                    );
            }
            let mut buttons = row().gap(px(2.));
            for op in [
                Operation::Union,
                Operation::Subtract,
                Operation::Intersect,
                Operation::Xor,
            ] {
                let on = current.is_some_and(|fx| fx.operation == op);
                buttons = buttons.child(
                    self.button(
                        cx,
                        format!("{channel:?}-{op:?}"),
                        Action::Boolean(channel, Some(op)),
                    )
                    .flex_1()
                    .px_0()
                    .text_size(px(11.))
                    .bg(rgb(if on { t.accent } else { t.field }))
                    .text_color(rgb(if on { 0xffffff } else { t.ink }))
                    .child(if op == Operation::Xor {
                        "XOR"
                    } else {
                        op.name()
                    }),
                );
            }
            panel = panel.child(head).child(buttons);
        }
        panel.child(
            div()
                .text_color(rgb(t.muted))
                .text_size(px(11.))
                .child("Uses the back layer’s color. Edit sources in Layers."),
        )
    }
    fn paint_panel(&self, cx: &mut Context<Self>, item: &Item, ch: Channel) -> Div {
        let t = self.theme();
        let is_fill = ch == Channel::Fill;
        let color = item.color(ch);
        let editing = self.hex.as_ref().filter(|(c, _)| *c == ch);
        let value = if let Some((_, text)) = editing {
            format!("#{text}│")
        } else {
            color.map_or("None".to_string(), |c| format!("#{c:06X}"))
        };
        let mut section = self
            .section(ch.name())
            .child(
                row()
                    .child(
                        self.button(cx, format!("hex-{ch:?}"), Action::Hex(ch))
                            .w(px(102.))
                            .px(px(6.))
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
                    .child(self.field(
                        cx,
                        if is_fill { "Fill α" } else { "Line α" },
                        Field::Opacity(ch),
                        item.appearance.opacity(ch),
                        0.01,
                    )),
            )
            .child(self.swatches(cx, is_fill, color));
        if !is_fill {
            section =
                section.child(row().child(self.field(cx, "Width", Field::Width, item.width, 0.2)));
            let closed = all_closed(&self.editor.eval(item.id).path);
            let mut sides = row()
                .gap(px(3.))
                .child(div().w(px(36.)).text_color(rgb(t.muted)).child("Align"));
            for align in [Align::Inside, Align::Center, Align::Outside] {
                let selected = item.appearance.align == align;
                sides = sides.child(
                    self.button(
                        cx,
                        format!("align-{align:?}"),
                        Action::Edit(Command::LineAlign(align)),
                    )
                    .flex_1()
                    .px_0()
                    .h(px(26.))
                    .text_size(px(11.5))
                    .bg(rgb(if selected { t.selected } else { t.field }))
                    .text_color(rgb(if selected { t.accent } else { t.ink }))
                    .child(format!("{align:?}")),
                );
            }
            section = section.child(sides);
            if !closed && item.appearance.align != Align::Center {
                section = section.child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(t.muted))
                        .child("Open paths always use the center."),
                );
            }
            let mut caps = row()
                .gap(px(3.))
                .child(div().w(px(36.)).text_color(rgb(t.muted)).child("Cap"));
            let mut joins = row()
                .gap(px(3.))
                .child(div().w(px(36.)).text_color(rgb(t.muted)).child("Join"));
            for cap in [Cap::Butt, Cap::Round, Cap::Square] {
                let selected = item.appearance.cap == cap;
                caps = caps.child(
                    self.button(
                        cx,
                        format!("cap-{cap:?}"),
                        Action::Edit(Command::LineCap(cap)),
                    )
                    .flex_1()
                    .px_0()
                    .h(px(26.))
                    .text_size(px(11.5))
                    .bg(rgb(if selected { t.selected } else { t.field }))
                    .text_color(rgb(if selected { t.accent } else { t.ink }))
                    .child(format!("{cap:?}")),
                );
            }
            for join in [Join::Miter, Join::Round, Join::Bevel] {
                let selected = item.appearance.join == join;
                joins = joins.child(
                    self.button(
                        cx,
                        format!("join-{join:?}"),
                        Action::Edit(Command::LineJoin(join)),
                    )
                    .flex_1()
                    .px_0()
                    .h(px(26.))
                    .text_size(px(11.5))
                    .bg(rgb(if selected { t.selected } else { t.field }))
                    .text_color(rgb(if selected { t.accent } else { t.ink }))
                    .child(format!("{join:?}")),
                );
            }
            section = section.child(caps).child(joins);
            if item.stroke.is_some() && !item.kind.frame() {
                section = section.child(
                    self.text_button(cx, "Outline line    Ctrl Shift O", Action::Outline)
                        .bg(rgb(t.field)),
                );
            }
        }
        section
    }
    fn handle_controls(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        let pair = self.handle_pair(self.curve_hover);
        let ready = pair.as_ref().is_some_and(|p| !p.1.is_empty());
        let values = self.editor.handle_value().map(|(angle, length)| {
            row()
                .child(self.field(cx, "Angle", Field::HandleAngle, angle, 1.))
                .child(self.field(cx, "Length", Field::HandleLength, length, 1.))
        });
        let mut button = |name, relation| {
            self.text_button(cx, name, Action::Align(relation, None))
                .flex_1()
                .text_size(px(12.))
                .bg(rgb(t.field))
                .when(!ready, |b| b.text_color(rgb(t.muted)))
        };
        col()
            .gap(px(6.))
            .children(values)
            .child(
                row()
                    .child(button("Parallel  I", Relation::Parallel))
                    .child(button("90°  T", Relation::Perpendicular)),
            )
            .child(div().text_size(px(11.5)).text_color(rgb(t.muted)).child(
                match pair {
                    None => "Click a handle, Shift-click more, or drag a box around them. S stretches, G moves, and R rotates them.",
                    Some((_, others)) if others.is_empty() => "S stretches, G moves, and R rotates this handle. Double-click Angle or Length to type a value. Point at another handle and press I or T to match its angle.",
                    Some(_) => "S stretches, G moves, and R rotates these handles. Angle and Length show the amber one, and a typed value applies to all. I or T turns the pink ones to match the amber one.",
                },
            ))
    }
    fn continuity_controls(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        let selected = self.editor.selected_junctions();
        let locks = self
            .editor
            .curve_id()
            .map(|id| &self.editor.item(id).g2_locks);
        let locked = locks.is_some_and(|locks| {
            selected.iter().any(|j| j.lockable)
                && selected
                    .iter()
                    .filter(|j| j.lockable)
                    .all(|j| locks.contains(&j.index))
        });
        let mut info = col().gap(px(6.)).child(
            row()
                .child(
                    self.text_button(
                        cx,
                        if self.diagnostics {
                            "Joints on  J"
                        } else {
                            "Joints off  J"
                        },
                        Action::Continuity,
                    )
                    .text_size(px(12.))
                    .flex_1()
                    .bg(rgb(if self.diagnostics {
                        t.selected
                    } else {
                        t.field
                    })),
                )
                .child(
                    self.text_button(
                        cx,
                        if locked { "Unlock G2  L" } else { "Lock G2  L" },
                        Action::LockG2,
                    )
                    .flex_1()
                    .text_size(px(12.))
                    .bg(rgb(if locked { t.selected } else { t.field })),
                ),
        );
        if self.diagnostics {
            let mut legend = row().justify_between().text_size(px(11.));
            for (grade, caption) in [
                (Continuity::Corner, "G0 corner"),
                (Continuity::Tangent, "G1 tangent"),
                (Continuity::Smooth, "G2 smooth"),
            ] {
                legend = legend.child(
                    div()
                        .text_color(rgb(crate::paint::grade_color(grade, self.dark)))
                        .child(caption),
                )
            }
            info = info.child(legend);
            if let [j] = selected.as_slice() {
                let value = if let (Some(a), Some((l, r))) = (j.angle, j.curvature) {
                    format!(
                        "{}   ·   {:.2}°   ·   κ {:+.4} / {:+.4}",
                        j.continuity.name(),
                        a,
                        l,
                        r
                    )
                } else {
                    "Undefined   ·   Zero tangent".into()
                };
                info = info.child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(t.muted))
                        .child(value),
                );
            }
        }
        if let Some(id) = self.editor.curve_id()
            && let Some(locks) = locks
            && !locks.is_empty()
        {
            let errors = junctions(&self.editor.eval(id).path)
                .iter()
                .filter(|j| locks.contains(&j.index) && j.continuity != Continuity::Smooth)
                .count();
            info = info.child(
                div()
                    .text_size(px(11.5))
                    .text_color(rgb(if errors > 0 { 0xef435b } else { t.muted }))
                    .child(format!(
                        "{} locked    ·    {} conflicts",
                        locks.len(),
                        errors
                    )),
            );
        }
        info
    }
    fn panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme();
        let mut panel = col().id("inspector").overflow_y_scroll().flex_1().min_h_0();
        if self.tool == Tool::Pen {
            return panel.child(
                self.section("Pen")
                    .child(format!("{} anchors", self.pen.nodes().len()))
                    .child("Click for a corner. Drag for a curve.")
                    .child("Click the first anchor to close.")
                    .child("Backspace removes the last point.")
                    .when(self.pen.nodes().len() >= 2, |b| {
                        b.child(
                            self.text_button(cx, "Finish open  ·  Enter", Action::EndPen(false))
                                .bg(rgb(t.field)),
                        )
                        .when(self.pen.can_close(), |b| {
                            b.child(
                                self.text_button(cx, "Close path", Action::EndPen(true))
                                    .bg(rgb(t.field)),
                            )
                        })
                    }),
            );
        }
        if self.tool == Tool::Build {
            let areas = self.editor.regions().len();
            panel = panel.child(
                self.section("Shape builder")
                    .child(if areas == 0 {
                        "Select overlapping or self-crossing shapes".to_string()
                    } else {
                        format!("{areas} area{}", if areas == 1 { "" } else { "s" })
                    })
                    .child(
                        self.text_button(cx, "Divide all   ·   Enter", Action::Divide)
                            .bg(rgb(t.field)),
                    )
                    .child(div().text_size(px(11.5)).text_color(rgb(t.muted)).child(
                        "Click an area to split it off. Drag across areas to merge them. Hold Alt to erase. Shift-click adds a shape to the selection.",
                    )),
            );
        }
        if self.tool == Tool::Pivot {
            let n = self.editor.pivots().len();
            let turning = self.editor.turning();
            let several = !turning.is_empty();
            let name = match turning[..] {
                [] => None,
                [id] => Some(self.editor.item(id).name.clone()),
                _ => Some(format!("Group of {}", turning.len())),
            };
            panel = panel.child(
                self.section("Pivot rotate")
                    .children(name.map(|name| format!("Turning: {name}")))
                    .child(match n {
                        0 if several => "The turning shape touches no other selected shape".to_string(),
                        0 => "Select two shapes that touch".into(),
                        1 => "1 crossing".into(),
                        _ => format!("{n} crossings"),
                    })
                    .child(div().text_size(px(11.5)).text_color(rgb(t.muted)).child(
                        if several {
                            "The shape selected last turns around the ringed point. Drag anywhere. Click another point to move the center, or another selected shape to turn that one."
                        } else {
                            "Shift-click another shape to turn it around a shared point. On a shape that crosses itself, drag one side."
                        },
                    )),
            );
        }
        if self.tool == Tool::Direct {
            let parametric = self
                .editor
                .curve_id()
                .is_some_and(|id| !matches!(self.editor.item(id).kind, Kind::Path(_)));
            panel = panel.child(
                self.section("Direct selection")
                    .child(
                        row()
                            .justify_between()
                            .child(format!(
                                "{} selected",
                                self.editor.anchors().len()
                                    + self.editor.selected_handles().len()
                                    + usize::from(self.editor.join_target().is_some())
                            ))
                            .child(
                                self.text_button(cx, "Join   Ctrl J", Action::JoinPaths)
                                    .bg(rgb(t.field)),
                            ),
                    )
                    .child(
                        self.text_button(
                            cx,
                            if self.comb {
                                "Curvature   ·   On     K"
                            } else {
                                "Curvature   ·   Off     K"
                            },
                            Action::Curvature,
                        )
                        .bg(rgb(if self.comb {
                            t.selected
                        } else {
                            t.field
                        })),
                    )
                    .child(
                        self.text_button(cx, "Add tip points     E", Action::Tips(None))
                            .bg(rgb(t.field)),
                    )
                    .child(self.continuity_controls(cx))
                    .child(self.handle_controls(cx))
                    .child(div().text_size(px(11.5)).text_color(rgb(t.muted)).child(
                        "Alt-drag a point to pull handles, or Alt-click it to remove them. Alt-drag a handle to bend one side. Drag the gold ring to round a corner.",
                    ))
                    .when_some(
                        self.target.and_then(|target| {
                            if let CurveTarget::Anchor(index) = target
                                && self.editor.anchors().len() == 1
                            {
                                self.editor
                                    .fillet_value(index)
                                    .map(|radius| (index, radius))
                            } else {
                                None
                            }
                        }),
                        |b, (index, radius)| {
                            b.child(row().child(self.field(
                                cx,
                                "Round corner",
                                Field::Fillet(index),
                                radius,
                                1.,
                            )))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(t.muted))
                                    .child("Applies as a Bézier curve."),
                            )
                        },
                    )
                    .when(parametric, |b| {
                        b.child(div().text_color(rgb(t.accent)).child(
                            "Editing points converts this shape to a path. Undo restores it.",
                        ))
                    }),
            );
        }
        let Some(id) = self.editor.primary() else {
            return panel
                .child(
                    self.section("Canvas")
                        .child(
                            self.text_button(cx, "Toggle grid   ·   G", Action::Grid)
                                .bg(rgb(t.field)),
                        )
                        .child(
                            self.text_button(cx, "Snap to grid   ·   X", Action::Snap)
                                .bg(rgb(t.field)),
                        ),
                )
                .child(
                    self.section("Shortcuts").children(
                        [
                            ("Select", "V"),
                            ("Direct selection", "A"),
                            ("Pen", "P"),
                            ("Shape builder", "Shift M"),
                            ("Pivot rotate", "Shift R"),
                            ("Frame", "F"),
                            ("Rectangle", "R"),
                            ("Ellipse", "O"),
                            ("Radial", "S"),
                            ("Superellipse", "U"),
                            ("Hand", "H"),
                            ("Fit all", "1"),
                            ("Fit selection", "2"),
                            ("Actual size", "0"),
                        ]
                        .into_iter()
                        .map(|(k, v)| {
                            row()
                                .justify_between()
                                .child(k)
                                .child(div().text_color(rgb(t.muted)).child(v))
                        }),
                    ),
                );
        };
        let item = self.editor.item(id);
        let r = item.rect;
        let count = self.editor.selected().len();
        let name = if let Some(name) = &self.rename {
            format!("{name}│")
        } else if count == 1 {
            item.name.clone()
        } else {
            format!("{count} selected")
        };
        panel = panel.child(
            row()
                .px(px(16.))
                .h(px(48.))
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
                .when(count == 1, |b| {
                    b.child(
                        self.text_button(cx, "F2", Action::Rename)
                            .text_color(rgb(t.muted)),
                    )
                }),
        );
        if let Some(points) = self.editor.point_count() {
            panel = panel.child(
                self.section("Points")
                    .child(
                        row()
                            .child(self.field(
                                cx,
                                "Count",
                                Field::Points,
                                points as f64,
                                // Cross the whole range in a few hundred pixels.
                                (points as f64 / 300.).clamp(0.12, 4.),
                            ))
                            .child(
                                self.text_button(cx, "Simplify", Action::Simplify)
                                    .bg(rgb(t.field)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(t.muted))
                            .child("Drag left for fewer points. Corners and G2 locks stay."),
                    ),
            );
        }
        if count == 2
            && self.tool != Tool::Direct
            && self
                .editor
                .selected()
                .iter()
                .all(|&id| matches!(self.editor.item(id).kind, Kind::Path(_)))
        {
            panel = panel.child(
                self.text_button(cx, "Join paths    Ctrl J", Action::JoinPaths)
                    .bg(rgb(t.selected))
                    .mx(px(16.))
                    .mt(px(8.))
                    .flex_none(),
            );
        }
        if count > 1
            || [Channel::Fill, Channel::Stroke]
                .iter()
                .any(|&ch| self.editor.selected_effect(ch).is_some())
        {
            panel = panel.child(self.pathfinder_panel(cx));
        }
        if count == 1 {
            panel = panel.child(
                self.section("Transform")
                    .child(
                        row()
                            .child(self.field(cx, "X", Field::X, r.x0, 1.))
                            .child(self.field(cx, "Y", Field::Y, r.y0, 1.)),
                    )
                    .child(
                        row()
                            .child(self.field(cx, "W", Field::W, r.width(), 1.))
                            .child(self.field(cx, "H", Field::H, r.height(), 1.)),
                    ),
            );
            match item.kind {
                Kind::Radial(s) => {
                    let mut radial = self.section("Radial");
                    for ((key, f, v, step), (key2, f2, v2, step2)) in [
                        (
                            ("Count", Field::Count, s.count as f64, 0.2),
                            ("Rotate", Field::Rotation, s.rotation, 1.),
                        ),
                        (
                            ("Outer", Field::Outer, s.outer, 0.01),
                            ("Inner", Field::Inner, s.inner, 0.01),
                        ),
                        (
                            ("Round", Field::Round, s.roundness, 0.01),
                            ("Twist", Field::Twist, s.twist, 0.01),
                        ),
                        (
                            ("Tip", Field::Tip, s.outer_tension, 0.01),
                            ("Valley", Field::Valley, s.inner_tension, 0.01),
                        ),
                    ] {
                        radial = radial.child(
                            row()
                                .child(self.field(cx, key, f, v, step))
                                .child(self.field(cx, key2, f2, v2, step2)),
                        )
                    }
                    if let Some(k) = self.editor.radial_corner() {
                        let total = 2 * s.count;
                        let amount = item
                            .corner_overrides
                            .get(&k)
                            .copied()
                            .unwrap_or(s.roundness);
                        let name = if k % 2 == 0 { "Tip" } else { "Valley" };
                        radial = radial
                            .child(
                                row()
                                    .justify_between()
                                    .child(
                                        self.text_button(
                                            cx,
                                            "‹",
                                            Action::Corners(Some((k + total - 1) % total)),
                                        )
                                        .bg(rgb(t.field)),
                                    )
                                    .child(format!("{} {} / {}", name, k / 2 + 1, s.count))
                                    .child(
                                        self.text_button(
                                            cx,
                                            "›",
                                            Action::Corners(Some((k + 1) % total)),
                                        )
                                        .bg(rgb(t.field)),
                                    ),
                            )
                            .child(
                                row()
                                    .child(self.field(
                                        cx,
                                        "Corner",
                                        Field::CornerRound(k),
                                        amount,
                                        0.01,
                                    ))
                                    .child(
                                        self.text_button(cx, "Done", Action::Corners(None))
                                            .bg(rgb(t.selected)),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(t.muted))
                                    .child("Drag a point left or right to round it."),
                            );
                    } else {
                        radial = radial.child(
                            self.text_button(cx, "Edit corners", Action::Corners(Some(0)))
                                .bg(rgb(t.field)),
                        );
                    }
                    if !item.corner_overrides.is_empty() {
                        radial = radial.child(
                            self.text_button(
                                cx,
                                "Reset corners",
                                Action::Edit(Command::ResetCorners),
                            )
                            .bg(rgb(t.field)),
                        )
                    }
                    if let Some(Kind::Radial(preset)) = self.tool.shape() {
                        radial = radial.child(
                            self.text_button(
                                cx,
                                "Apply to selection",
                                Action::Edit(Command::Preset(preset)),
                            )
                            .bg(rgb(t.selected)),
                        )
                    }
                    panel = panel.child(radial)
                }
                Kind::Frame { clip } => {
                    panel = panel.child(
                        self.section("Frame")
                            .child(
                                self.text_button(
                                    cx,
                                    if clip {
                                        "Clip content  ·  On"
                                    } else {
                                        "Clip content  ·  Off"
                                    },
                                    Action::Edit(Command::Clip),
                                )
                                .bg(rgb(t.field)),
                            )
                            .child(
                                self.text_button(
                                    cx,
                                    "Fit to content",
                                    Action::Edit(Command::FitContent),
                                )
                                .bg(rgb(t.field)),
                            ),
                    )
                }
                Kind::Rectangle { radius } => {
                    let radii = rectangle_radii(r, radius, &item.corner_overrides);
                    let mut section = self.section("Corners").child(row().child(self.field(
                        cx,
                        "All",
                        Field::Radius,
                        radius.min(r.width().min(r.height()) * 0.5),
                        1.,
                    )));
                    for ((k, left), (j, right)) in
                        [((0, "Top L"), (1, "Top R")), ((3, "Btm L"), (2, "Btm R"))]
                    {
                        section = section.child(
                            row()
                                .child(self.field(
                                    cx,
                                    left,
                                    Field::CornerRound(k),
                                    radii[k as usize],
                                    1.,
                                ))
                                .child(self.field(
                                    cx,
                                    right,
                                    Field::CornerRound(j),
                                    radii[j as usize],
                                    1.,
                                )),
                        );
                    }
                    if !item.corner_overrides.is_empty() {
                        section = section.child(
                            self.text_button(
                                cx,
                                "Reset corners",
                                Action::Edit(Command::ResetCorners),
                            )
                            .bg(rgb(t.field)),
                        )
                    }
                    panel = panel.child(section)
                }
                Kind::Superellipse(n) => {
                    panel =
                        panel.child(self.section("Superellipse").child(row().child(self.field(
                            cx,
                            "Power",
                            Field::Power,
                            n,
                            0.1,
                        ))))
                }
                _ => (),
            }
        }
        panel = panel
            .child(self.paint_panel(cx, item, Channel::Fill))
            .child(self.paint_panel(cx, item, Channel::Stroke));
        let mut actions = self
            .section("Arrange")
            .child(
                row()
                    .child(
                        self.text_button(cx, "Lower", Action::Edit(Command::Lower))
                            .flex_1()
                            .bg(rgb(t.field)),
                    )
                    .child(
                        self.text_button(cx, "Raise", Action::Edit(Command::Raise))
                            .flex_1()
                            .bg(rgb(t.field)),
                    ),
            )
            .child(
                self.text_button(
                    cx,
                    "Duplicate   ·   Ctrl D",
                    Action::Edit(Command::Duplicate),
                )
                .bg(rgb(t.field)),
            );
        if count > 1 {
            actions = actions.child(
                row()
                    .child(self.text_button(cx, "Group", Action::Edit(Command::Group)))
                    .child(self.text_button(cx, "Ungroup", Action::Edit(Command::Ungroup))),
            )
        }
        panel.child(actions).child(
            self.section("Selection")
                .child(
                    self.text_button(cx, "Export selection", Action::Export(true))
                        .bg(rgb(t.field)),
                )
                .child(
                    self.text_button(cx, "Copy SVG", Action::CopySvg)
                        .bg(rgb(t.field)),
                ),
        )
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
            self.fit(false);
            self.initial = false
        }
        if self.glide.is_some() {
            self.step_glide();
            let weak = cx.weak_entity();
            w.on_next_frame(move |_, cx| {
                let _ = weak.update(cx, |_, cx| cx.notify());
            });
        }
        self.sync_crossings();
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
        let entity = cx.entity().clone();
        let preview = self.tool == Tool::Select
            && self.held(w).alt
            && !self.editor.dragging()
            && self.editor.curve_id().is_some();
        let cursor = if self.pan.is_some() {
            CursorStyle::ClosedHand
        } else if self.space || self.tool == Tool::Pan {
            CursorStyle::OpenHand
        } else if (self.tool == Tool::Direct || preview)
            && (self.curve_hover.is_some()
                || self.over_round()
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
        } else if self.tool != Tool::Select {
            CursorStyle::Crosshair
        } else if self.turn_cursor(w).is_some() {
            // The canvas draws a curved arrow at the pointer.
            CursorStyle::None
        } else if self.editor.copying()
            || (self.held(w).alt && !self.editor.dragging() && self.curve_hover.is_none())
        {
            CursorStyle::DragCopy
        } else if self.hot.is_some() {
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
                    s.draw(w, cx, b);
                    s.draw_turn_cursor(w);
                    s.draw_script_pointer(w)
                })
            },
        )
        .size_full();
        let center = div()
            .flex_1()
            .h_full()
            .bg(rgb(t.surface))
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::cancel_transform))
            .on_scroll_wheel(cx.listener(Self::wheel))
            .child(surface);
        let tabs = row()
            .h(px(46.))
            .flex_none()
            .px(px(16.))
            .border_b_1()
            .border_color(rgb(t.edge))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Design"))
            .child(div().flex_1())
            .child(
                div()
                    .text_color(rgb(t.muted))
                    .text_size(px(12.))
                    .child(self.tool.name()),
            );
        let sidebar = col()
            .w(px(RIGHT as f32))
            .h_full()
            .flex_none()
            .border_l_1()
            .border_color(rgb(t.edge))
            .child(tabs)
            .children(self.review_card(cx))
            .child(self.panel(cx));
        let hint = if !self.note.is_empty() {
            self.note.as_str()
        } else if self.hex.is_some() {
            "Type six hex digits   ·   Enter to apply   ·   Esc to cancel"
        } else if self.number.is_some() {
            "Type a value   ·   Enter to apply   ·   Esc to cancel"
        } else if self.rename.is_some() {
            "Type name   ·   Enter to finish"
        } else if self.scrub.is_some() {
            "Shift for 5× speed   ·   Double-click to type   ·   Esc to cancel"
        } else if self.editor.join_target().is_some() {
            "Endpoints selected   ·   Ctrl J to join"
        } else if let Some((mode, _, locked)) = self.editor.tangent_drag() {
            match mode {
                TangentMode::Linked if locked => "G2 locked   ·   Esc to cancel",
                TangentMode::Linked => {
                    "Linked handles   ·   Shift snaps to 45°   ·   Esc to cancel"
                }
                _ if locked => "Manual tangent releases G2 here   ·   Esc to restore",
                TangentMode::Pull => {
                    "Symmetric handles   ·   Shift snaps to 45°   ·   Esc to cancel"
                }
                TangentMode::Independent => {
                    "One handle   ·   Shift snaps to 45°   ·   Esc to cancel"
                }
            }
        } else if preview {
            "Drag the shape to duplicate   ·   Drag a point or handle to bend"
        } else if self.tool == Tool::Direct && (self.editor.rounding() || self.over_round()) {
            "Drag the gold ring away from the corner to increase radius   ·   Esc to cancel"
        } else if let Some(t) = self.editor.transforming() {
            match t.kind {
                Transform::Grab => {
                    "X or Y keeps one axis   ·   Click or Enter to apply   ·   Esc or right-click to cancel"
                }
                Transform::Rotate => {
                    "Shift for 15° steps   ·   Click or Enter to apply   ·   Esc or right-click to cancel"
                }
                Transform::Stretch => {
                    "Move away from the point to lengthen   ·   Click or Enter to apply   ·   Esc or right-click to cancel"
                }
            }
        } else if self.editor.marquee().is_some() {
            if self.tool == Tool::Direct {
                "Release to select points or handles   ·   Esc to cancel"
            } else {
                "Release to select   ·   Esc to cancel"
            }
        } else if self.editor.copying() {
            "Release to place the copy   ·   Shift locks an axis   ·   Esc to cancel"
        } else if self.editor.dragging() && self.tool == Tool::Direct {
            "Shift locks an axis   ·   Ctrl bypasses snapping   ·   Esc to cancel"
        } else if let Some((_, erase)) = self.editor.building() {
            if erase {
                "Drag across areas to erase them   ·   Esc to cancel"
            } else {
                "Drag across areas to merge them   ·   Esc to cancel"
            }
        } else if self.editor.pivoting().is_some() {
            "Shift for 15° steps   ·   Esc to cancel"
        } else if self.editor.creating() {
            "Alt draws from the center   ·   Shift for equal sides   ·   Esc to cancel"
        } else if self.editor.dragging() {
            "Release to apply   ·   Esc to cancel"
        } else if self.tool == Tool::Build {
            "Click to split   ·   Drag to merge   ·   Alt to erase   ·   Enter divides all"
        } else if self.tool == Tool::Pivot {
            if self.center.is_none() {
                "Select shapes that touch   ·   Shift + click to add"
            } else if self.editor.turning().is_empty() {
                "Drag one side to turn it   ·   Shift for 15° steps"
            } else {
                "Drag to turn   ·   Click a point to move the center   ·   Shift for 15° steps"
            }
        } else if self.tool == Tool::Pen {
            "Click or drag   ·   Enter to finish   ·   Esc to cancel"
        } else if self.tool == Tool::Direct && !self.editor.selected_handles().is_empty() {
            if self.editor.selected_handles().len() > 1 {
                "S to stretch   ·   G to move   ·   R to rotate   ·   I for parallel   ·   T for 90°"
            } else {
                "S to stretch   ·   G to move   ·   R to rotate   ·   Shift + click to add handles"
            }
        } else if self.tool == Tool::Direct {
            "A selects all   ·   Alt-drag a point pulls handles, Alt-click removes them   ·   E adds a tip point"
        } else if self.tool.shape().is_some() {
            "Drag to draw   ·   Alt from the center   ·   Shift for equal sides   ·   Esc to cancel"
        } else if self.turn_cursor(w).is_some() {
            "Drag to rotate   ·   Shift for 15° steps"
        } else if let Some(h) = self.hot {
            match h {
                Handle::Inner => "Drag to change inner radius",
                Handle::Rotate => "Drag to rotate   ·   Shift for 15° steps",
                Handle::Radius(_) => "Drag to round this corner   ·   Shift for all four",
                Handle::Round(_) => "Drag left or right to change this corner",
                Handle::Power => "Drag to change exponent",
                Handle::Corner(_) => "Drag to resize   ·   Shift to lock ratio",
            }
        } else if self
            .editor
            .primary()
            .is_some_and(|id| matches!(self.editor.item(id).kind, Kind::Radial(_)))
        {
            if self.editor.radial_corner().is_some() {
                "Drag a corner horizontally   ·   Esc to finish"
            } else {
                "Drag the gold point to reshape   ·   Double-click a value to type"
            }
        } else {
            "Drag to select   ·   Alt + drag to duplicate   ·   Arrows to move   ·   Space + drag to pan"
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
            .child(div().text_color(rgb(t.ink)).child(self.tool.name()))
            .child(self.separator())
            .child(div().truncate().flex_1().child(hint.to_string()))
            .child(
                self.button(cx, "magnetic-guides", Action::Smart)
                    .h(px(22.))
                    .text_color(rgb(if self.editor.smart { t.accent } else { t.muted }))
                    .child(if self.editor.smart {
                        "Smart guides on   M"
                    } else {
                        "Smart guides off   M"
                    }),
            )
            .child(if self.editor.snap {
                "Grid snap on"
            } else {
                "Grid snap off"
            })
            .child(self.separator())
            .child(format!(
                "X  {:.0}      Y  {:.0}",
                self.cursor.x, self.cursor.y
            ));
        let dock = self.dock(cx);
        let left = self.layer_panel(cx);
        let middle = div()
            .flex()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(center)
            .child(dock);
        col()
            .size_full()
            .font_family("Segoe UI")
            .text_size(px(13.))
            .bg(rgb(t.panel))
            .text_color(rgb(t.ink))
            .track_focus(&self.focus)
            .on_modifiers_changed(cx.listener(Self::modifiers))
            .on_key_down(cx.listener(Self::key))
            .on_key_up(cx.listener(|s, e: &KeyUpEvent, _, cx| {
                if e.keystroke.key == "space" {
                    s.space = false;
                    cx.notify()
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
    }
}

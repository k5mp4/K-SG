//! The inspector of the Ornament tool: ornaments of the path, their numbers and
//! curves, single copies, and the brushes to choose from.
use super::*;
use crate::{
    icons::*,
    library::{self, BrushKey, LibraryAction, Naming, Shelf},
    ornaments::{CurveBox, LINKED, NewOrnament, OrnamentAction, Reach, shown},
    paint,
    workspace::tip,
};
use gpui::{
    BorderStyle, CursorStyle, Div, FontWeight, HitboxBehavior, SharedString, Stateful, canvas, div,
    fill, outline, rgb, rgba,
};
use std::sync::Arc;

/// Height of the curve editor.
const CURVE: f32 = 104.;

fn line() -> Div {
    div().flex().items_center().gap(px(4.))
}
fn col() -> Div {
    div().flex().flex_col().gap(px(4.))
}
fn send(a: OrnamentAction) -> Action {
    Action::Ornament(a)
}
fn edit(e: DecorEdit) -> Action {
    send(OrnamentAction::Edit(e))
}
/// Two buttons on each line.
fn pairs(all: impl IntoIterator<Item = Stateful<Div>>) -> Vec<Div> {
    let mut out = vec![];
    let mut rest = all.into_iter();
    while let Some(first) = rest.next() {
        out.push(line().child(first).children(rest.next()))
    }
    out
}

impl Studio {
    /// A number with its name, a slider and a way back to the usual value.
    #[allow(clippy::too_many_arguments)]
    fn amount(
        &self,
        cx: &mut Context<Self>,
        name: &'static str,
        f: Field,
        value: f64,
        range: (f64, f64),
        relative: bool,
        degrees: bool,
        reset: Option<Action>,
    ) -> Div {
        let t = self.theme();
        let shown = shown(value, relative, degrees);
        // Turns are kept from 0 to 360 for single copies.
        let value = if degrees && value > 180. {
            value - 360.
        } else {
            value
        };
        let step = (range.1 - range.0) / 200.;
        line()
            .child(
                div()
                    .w(px(68.))
                    .flex_none()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(rgb(t.muted))
                    .child(name),
            )
            .child(self.slider(cx, f, value, range))
            .child(
                self.cell(cx, None, f, value, step, relative, shown)
                    .flex_none()
                    .flex_basis(px(52.)),
            )
            .child(match reset {
                Some(a) => self
                    .button(cx, format!("reset-{f:?}"), a)
                    .px_0()
                    .size(px(16.))
                    .flex_none()
                    .child(icon(RESET, t.muted, 12.))
                    .tooltip(tip("元の値に戻します"))
                    .into_any_element(),
                None => div().size(px(16.)).flex_none().into_any_element(),
            })
    }
    fn slider(
        &self,
        cx: &mut Context<Self>,
        f: Field,
        value: f64,
        range: (f64, f64),
    ) -> impl IntoElement + use<> {
        let t = self.theme();
        let entity = cx.entity();
        let (low, size) = (range.0, range.1 - range.0);
        let part = move |v: f64| ((v - low) / size).clamp(0., 1.);
        let held = self.editor.scrubbing() == Some(f);
        canvas(
            |b, w, _| w.insert_hitbox(b, HitboxBehavior::Normal),
            move |b, hitbox, w, _| {
                let (x, width) = (
                    f32::from(b.origin.x) as f64 + 5.,
                    f32::from(b.size.width) as f64 - 10.,
                );
                let y = pt(b.center()).y;
                let bar = |a: f64, b: f64| {
                    paint::bounds(Rect::new(x + width * a, y - 1.5, x + width * b, y + 1.5))
                };
                w.paint_quad(fill(bar(0., 1.), rgb(t.edge)).corner_radii(px(1.5)));
                let (zero, now) = (part(0.), part(value));
                w.paint_quad(
                    fill(bar(zero.min(now), zero.max(now)), rgb(t.accent)).corner_radii(px(1.5)),
                );
                let at = Point::new(x + width * now, y);
                let hot = held || hitbox.is_hovered(w);
                paint::marker_sized(w, at, if hot { 12. } else { 10. }, held, t.accent);
                w.set_cursor_style(CursorStyle::PointingHand, &hitbox);
                w.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
                    if !phase.bubble() || e.button != MouseButton::Left || !hitbox.is_hovered(w) {
                        return;
                    }
                    cx.stop_propagation();
                    let p = pt(e.position).x;
                    let to = low + ((p - x) / width).clamp(0., 1.) * size;
                    entity.update(cx, |s, cx| {
                        if s.scripted() {
                            return;
                        }
                        s.abort();
                        s.note.clear();
                        s.focus.focus(w);
                        // Everything is measured from the value before the press.
                        s.editor.begin_scrub(f, value);
                        let mut scrub = Scrub::new(p, size / width);
                        scrub.delta = to - value;
                        s.editor.drag_to(Point::new(scrub.delta, 0.), false, 0.);
                        s.scrub = Some(scrub);
                        cx.notify()
                    })
                });
            },
        )
        .h(px(26.))
        .flex_1()
    }
    fn colors(
        &self,
        cx: &mut Context<Self>,
        paint: Paint,
        current: Option<u32>,
        plain: &'static str,
        text: &'static str,
        set: impl Fn(Option<u32>) -> Action,
    ) -> Vec<Div> {
        let t = self.theme();
        let editing = self.hex.as_ref().filter(|(p, _)| *p == paint);
        let value = match (editing, current) {
            (Some((_, text)), _) => format!("#{text}│"),
            (None, Some(c)) => format!("#{c:06X}"),
            (None, None) => "Hex".into(),
        };
        let first = line()
            .child(self.choice(cx, plain, current.is_none(), text, set(None)))
            .child(
                self.button(cx, format!("hex-{paint:?}"), Action::Hex(paint))
                    .flex_1()
                    .justify_start()
                    .text_size(px(12.))
                    .bg(rgb(if editing.is_some() {
                        t.selected
                    } else {
                        t.field
                    }))
                    .children(current.map(|c| div().size(px(13.)).rounded(px(3.)).bg(rgb(c))))
                    .child(value),
            );
        let all = [
            INK, 0xffffff, BLUE, 0xa48bff, ORANGE, 0xffbf38, 0x00ae85, 0x8c929c,
        ];
        let swatches = line().gap(px(5.)).children(all.map(|c| {
            let on = current == Some(c);
            self.button(cx, format!("ink-{paint:?}-{c:06x}"), set(Some(c)))
                .size(px(21.))
                .px_0()
                .rounded(px(5.))
                .border_1()
                .border_color(rgb(if on { t.accent } else { t.edge }))
                .child(
                    div()
                        .size(px(if on { 15. } else { 20. }))
                        .rounded(px(4.))
                        .bg(rgb(c)),
                )
        }));
        vec![first, swatches]
    }
    /// Everything for the tool.
    pub(crate) fn ornament_panel(&self, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let mut all = vec![if self.editor.selected().is_empty() {
            self.bare("Ornament")
                .child(self.hint("装飾するパスをクリックするか、P で描きます"))
        } else {
            self.ornament_list(cx)
        }];
        let (Some(layer), Some(k)) = (self.chosen_layer(), self.editor.decor_layer()) else {
            all.push(self.brushes_panel(cx));
            return all;
        };
        if self.editor.spot().is_some() {
            // One copy at a time, clearly apart from what all copies share.
            all.push(self.spot_panel(cx, k, layer));
            return all;
        }
        all.push(self.layer_section(cx, k, layer));
        let curves = self.curve_section(cx, k, layer);
        let brushes = self.brushes_panel(cx);
        if self.ornaments.swapping {
            all.push(brushes);
            all.extend(curves)
        } else {
            all.extend(curves);
            all.push(brushes)
        }
        all
    }
    fn ornament_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme();
        let mut section = self.bare("Ornament");
        let item = self.editor.decor_id().map(|id| self.editor.item(id));
        let decor = item.and_then(|i| i.decor());
        let layers = decor.map_or(&[][..], |d| &d.layers);
        let chosen = self.editor.decor_layer();
        let last = layers.len().saturating_sub(1);
        // The front comes first, as in Layers.
        for (k, l) in layers.iter().enumerate().rev() {
            let on = chosen == Some(k);
            let small = |cx: &mut Context<Self>, key: &str, a, glyph, enabled: bool| {
                self.button(cx, format!("{key}-ornament{k}"), a)
                    .w(px(22.))
                    .h(px(26.))
                    .px_0()
                    .flex_none()
                    .child(icon(glyph, if enabled { t.ink } else { t.dot }, 13.))
            };
            let name = match l.brush() {
                Some(b) => self
                    .editor
                    .doc()
                    .brushes()
                    .get(&b.brush)
                    .map_or_else(|| l.name().into(), |b| b.name.clone()),
                None => l.name().to_string(),
            };
            let eye = if l.hidden { CLOSED } else { EYE };
            let pick = send(OrnamentAction::Choose((!on).then_some(k)));
            section = section.child(
                line()
                    .gap(px(1.))
                    .rounded(px(5.))
                    .when(on, |b| b.bg(rgb(t.selected)))
                    .child(small(cx, "eye", edit(DecorEdit::Toggle(k)), eye, !l.hidden))
                    .child(
                        self.button(cx, format!("ornament{k}"), pick)
                            .h(px(28.))
                            .flex_1()
                            .min_w_0()
                            .px(px(4.))
                            .gap(px(6.))
                            .justify_start()
                            .text_size(px(12.))
                            .text_color(rgb(if l.hidden { t.muted } else { t.ink }))
                            .children(l.brush().and_then(|b| {
                                let brush = self.editor.doc().brushes().get(&b.brush)?;
                                Some(self.brush_picture(brush).size(px(22.)).flex_none())
                            }))
                            .child(div().truncate().child(name)),
                    )
                    .when(last > 0, |b| {
                        b.child(small(
                            cx,
                            "up",
                            edit(DecorEdit::Move(k, true)),
                            UP,
                            k < last,
                        ))
                        .child(small(
                            cx,
                            "down",
                            edit(DecorEdit::Move(k, false)),
                            DOWN,
                            k > 0,
                        ))
                    })
                    .child(
                        small(cx, "copy", edit(DecorEdit::Duplicate(k)), DUPLICATE, true)
                            .tooltip(tip("Duplicate")),
                    )
                    .child(
                        small(cx, "remove", edit(DecorEdit::Remove(k)), REMOVE, true)
                            .tooltip(tip("Remove\nDelete")),
                    ),
            )
        }
        let new = NewOrnament::ALL
            .map(|n| self.tile(cx, n.name(), n.tip(), send(OrnamentAction::Add(n))));
        section = section.children(pairs(new));
        let Some(d) = decor else { return section };
        let twins = layers
            .iter()
            .any(|l| matches!(l.make, Make::Symmetry(_)) && !l.hidden);
        section
            .child(
                line()
                    .child(self.choice(
                        cx,
                        "Path",
                        !d.bare,
                        "元のパスも表示します。オフにすると、装飾だけが残ります",
                        edit(DecorEdit::Bare),
                    ))
                    .child(self.choice(
                        cx,
                        "Guide",
                        self.ornaments.guide,
                        "キャンバスのガイド線とハンドルを表示します。書き出しには含まれません",
                        send(OrnamentAction::Guide),
                    )),
            )
            .child(
                line()
                    .child(self.tile(
                        cx,
                        "Expand",
                        "装飾を、普通の図形に変換します",
                        send(OrnamentAction::Expand),
                    ))
                    .when(twins, |b| {
                        b.child(self.tile(
                            cx,
                            "Release symmetry",
                            "対称の部分を、別々に編集できるパスに分けます",
                            send(OrnamentAction::Release),
                        ))
                    }),
            )
    }
    fn layer_section(&self, cx: &mut Context<Self>, k: usize, l: &DecorLayer) -> Stateful<Div> {
        let mut section = self.part(l.name());
        match &l.make {
            Make::Brush(b) => section = self.brush_settings(cx, section, k, b),
            Make::Width(w) => {
                let round = edit(DecorEdit::Round(k));
                let halves = edit(DecorEdit::Halves(k));
                section = section.child(
                    line()
                        .child(self.choice(cx, "Round ends", w.round, "", round))
                        .child(self.choice(
                            cx,
                            "Split sides",
                            w.right.is_some(),
                            "左右の太さを別々に設定します",
                            halves,
                        )),
                )
            }
            Make::Offset(o) => section = section.child(self.sides(cx, k, o.side)),
            Make::Spiral(s) => {
                for (n, names) in [["Start", "Swap start"], ["End", "Swap end"]]
                    .into_iter()
                    .enumerate()
                {
                    let e = s.ends[n];
                    section = section.child(
                        line()
                            .child(self.choice(
                                cx,
                                names[0],
                                e.on,
                                "この端に渦を付けます",
                                edit(DecorEdit::Curl(k, n)),
                            ))
                            .child(self.choice(
                                cx,
                                names[1],
                                e.flip,
                                "巻く向きを反対にします",
                                edit(DecorEdit::Swap(k, n)),
                            )),
                    )
                }
            }
            Make::Branch(b) => {
                section = section
                    .child(self.sides(cx, k, b.side))
                    .child(
                        line()
                            .child(self.choice(
                                cx,
                                "Follow tangent",
                                b.tangent,
                                "親のパスの向きに合わせて枝を傾けます",
                                edit(DecorEdit::Tangent(k)),
                            ))
                            .child(self.choice(
                                cx,
                                "Follow width",
                                b.inherit,
                                "枝の根元を、親の太さに合わせます",
                                edit(DecorEdit::Inherit(k)),
                            )),
                    )
                    .child(line().child(self.tile(
                        cx,
                        "Edit branch",
                        "枝のパスと、枝に付ける装飾を編集します",
                        send(OrnamentAction::Open(Reach::Branch)),
                    )))
            }
            Make::Symmetry(s) => {
                for kinds in MirrorKind::ALL.chunks(3) {
                    section = section.child(line().children(kinds.iter().map(|&kind| {
                        let a = edit(DecorEdit::Mirror(k, kind));
                        self.choice(cx, kind.name(), s.kind == kind, "", a)
                    })))
                }
            }
        }
        for (title, params) in l.params() {
            if !title.is_empty() {
                section = section.child(
                    self.hint(title)
                        .mt(px(5.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(11.)),
                )
            }
            for p in params {
                let Some(v) = l.get(p) else { continue };
                let moved = (v - l.home(p)).abs() > 1e-9;
                let reset = moved.then(|| edit(DecorEdit::Reset(k, p)));
                section = section.child(self.amount(
                    cx,
                    p.name(),
                    Field::Decor(k, p),
                    v,
                    p.range(),
                    p.relative(),
                    p.degrees(),
                    reset,
                ))
            }
        }
        if matches!(l.make, Make::Symmetry(_)) {
            return section;
        }
        if l.brush().is_some_and(|b| b.colors) {
            return section.child(self.hint("ブラシの色を使っています。"));
        }
        section.children(self.colors(
            cx,
            Paint::Layer(k),
            l.color,
            "Path color",
            "パスと同じ色にします",
            move |c| edit(DecorEdit::Color(k, c)),
        ))
    }
    fn sides(&self, cx: &mut Context<Self>, k: usize, side: BrushSide) -> Div {
        line().children(BrushSide::ALL.map(|s| {
            self.choice(cx, s.name(), s == side, "", edit(DecorEdit::Side(k, s)))
                .text_size(px(11.))
        }))
    }
    fn brush_settings(
        &self,
        cx: &mut Context<Self>,
        mut section: Stateful<Div>,
        k: usize,
        b: &CurveBrush,
    ) -> Stateful<Div> {
        let t = self.theme();
        let brush = self.editor.doc().brushes().get(&b.brush);
        let name = brush.map_or("", |b| &b.name).to_string();
        section = section.child(
            line()
                .gap(px(8.))
                .children(brush.map(|b| self.brush_picture(b).size(px(56.)).flex_none()))
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().text_size(px(12.)).child(name))
                        .child(
                            line()
                                .child(
                                    self.tile(
                                        cx,
                                        "Edit brush",
                                        "ブラシの形を編集します。リンクしたコピーがすべて変わります\nダブルクリック",
                                        send(OrnamentAction::Open(Reach::Brush)),
                                    )
                                    .text_color(rgb(0xffffff))
                                    .bg(rgb(LINKED[0])),
                                )
                                .child(self.choice(
                                    cx,
                                    "Change",
                                    self.ornaments.swapping,
                                    "別のブラシに差し替えます。ほかの設定は残ります",
                                    send(OrnamentAction::Swap),
                                )),
                        ),
                ),
        );
        let modes = [
            (BrushMode::Repeat, "一定の間隔で繰り返します"),
            (BrushMode::Distribute, "決めた数を均等に並べます"),
            (BrushMode::Attach, "クリックした位置だけに置きます"),
            (BrushMode::Bend, "コピーを1つずつ曲線に沿って曲げます"),
            (BrushMode::Stretch, "1つのブラシをパス全体に伸ばします"),
            (
                BrushMode::Between,
                "両端の形を保ち、間だけをパスに合わせて伸ばします",
            ),
        ];
        for three in modes.chunks(3) {
            section = section.child(line().children(three.iter().map(|&(mode, text)| {
                let a = edit(DecorEdit::Mode(k, mode));
                self.choice(cx, mode.name(), b.mode == mode, text, a)
                    .text_size(px(11.))
            })))
        }
        let toggles = [
            Some(self.choice(
                cx,
                "Flip X",
                b.flip[0],
                "パスに沿う向きを反転します",
                edit(DecorEdit::Flip(k, 0)),
            )),
            Some(self.choice(
                cx,
                "Flip Y",
                b.flip[1],
                "パスと直角の向きを反転します",
                edit(DecorEdit::Flip(k, 1)),
            )),
            (!b.mode.bends()).then(|| {
                self.choice(
                    cx,
                    "Align to path",
                    b.align,
                    "パスの向きに合わせて回します",
                    edit(DecorEdit::Align(k)),
                )
            }),
            matches!(b.mode, BrushMode::Repeat | BrushMode::Bend).then(|| {
                self.choice(
                    cx,
                    "Even spacing",
                    b.fit,
                    "端まで均等に収まるように、間隔を少し調整します",
                    edit(DecorEdit::Fit(k)),
                )
            }),
            Some(self.choice(
                cx,
                "Brush colors",
                b.colors,
                "ブラシに付けた色を使います。オフにすると1色になります",
                edit(DecorEdit::Colors(k)),
            )),
            (!b.mode.whole() && b.mode != BrushMode::Attach).then(|| {
                self.tile(
                    cx,
                    "Free places",
                    "見た目を保って、コピーを1つずつ動かせる Attach に変えます",
                    edit(DecorEdit::Attach(k)),
                )
            }),
        ];
        section = section
            .child(self.sides(cx, k, b.side))
            .children(pairs(toggles.into_iter().flatten()));
        if b.mode == BrushMode::Attach && b.stops.is_empty() {
            section = section.child(self.hint("パスをクリックすると、その位置に置きます。"))
        }
        if !b.edits.is_empty() {
            section = section.child(
                line()
                    .justify_between()
                    .child(
                        self.hint(format!("個別に変更したコピー {}個", b.edits.len()))
                            .text_color(rgb(self.single_color())),
                    )
                    .child(
                        self.button(cx, "reset-spots", edit(DecorEdit::ResetSpots(k)))
                            .h(px(22.))
                            .px(px(6.))
                            .text_size(px(12.))
                            .text_color(rgb(t.accent))
                            .child("Reset all")
                            .tooltip(tip("すべてのコピーをブラシと同じに戻します")),
                    ),
            )
        }
        section
    }
    /// Settings of one copy.
    fn spot_panel(&self, cx: &mut Context<Self>, k: usize, l: &DecorLayer) -> Stateful<Div> {
        let color = self.single_color();
        let edit_of = self.editor.spot_edit().unwrap_or_default();
        let slot = self.editor.spot().map_or(0, |s| s.slot);
        let spot = |e| send(OrnamentAction::Spot(e));
        let own = edit_of.own_shape();
        let mut section = self
            .part("This copy")
            .child(
                line()
                    .child(
                        div()
                            .size(px(8.))
                            .rounded(px(4.))
                            .flex_none()
                            .bg(rgb(if own { color } else { self.linked_color() })),
                    )
                    .child(self.hint(if own {
                        "形はこのコピーだけのものです。"
                    } else {
                        "形はブラシとリンクしています。"
                    })),
            )
            .child(
                line().child(
                    self.tile(
                        cx,
                        "Edit this copy",
                        "このコピーの形だけを編集します\nAlt＋ダブルクリック",
                        send(OrnamentAction::Open(Reach::Copy)),
                    )
                    .text_color(rgb(0xffffff))
                    .bg(rgb(color)),
                ),
            );
        if own {
            section = section.child(
                line()
                    .child(self.tile(
                        cx,
                        "Relink",
                        "ブラシと同じ形に戻します",
                        spot(SpotEdit::Relink),
                    ))
                    .child(self.tile(
                        cx,
                        "Push to brush",
                        "この形をブラシに反映し、ほかのコピーも同じ形にします",
                        send(OrnamentAction::Push),
                    )),
            )
        }
        for p in SpotParam::ALL {
            let v = edit_of.get(p);
            let home = Edit::default().get(p);
            let reset = (v != home).then(|| spot(SpotEdit::ResetParam(p)));
            let value = if matches!(p, SpotParam::ScaleX | SpotParam::ScaleY) {
                v.abs()
            } else {
                v
            };
            section = section.child(self.amount(
                cx,
                p.name(),
                Field::Spot(k, slot, p),
                value,
                p.range(),
                p.relative(),
                !p.relative(),
                reset,
            ))
        }
        let shape = [
            self.choice(
                cx,
                "Flip X",
                edit_of.scale.x < 0.,
                "",
                spot(SpotEdit::Flip(0)),
            ),
            self.choice(
                cx,
                "Flip Y",
                edit_of.scale.y < 0.,
                "",
                spot(SpotEdit::Flip(1)),
            ),
            self.choice(
                cx,
                "Hidden",
                edit_of.hidden,
                "このコピーだけを隠します\nDelete",
                spot(SpotEdit::Hide),
            ),
            self.tile(
                cx,
                "Reset copy",
                "このコピーの変更をすべて取り消します",
                spot(SpotEdit::Reset),
            ),
        ];
        section
            .children(pairs(shape))
            .children(self.colors(
                cx,
                Paint::Copy,
                edit_of.color,
                "Same color",
                "ほかのコピーと同じ色にします",
                move |c| spot(SpotEdit::Color(c)),
            ))
            .child(line().child(self.tile(
                cx,
                "Back to all copies",
                if l.brush().is_some() { "Esc" } else { "" },
                send(OrnamentAction::Choose(Some(k))),
            )))
    }

    // Curves over the length.

    fn curve_section(
        &self,
        cx: &mut Context<Self>,
        k: usize,
        l: &DecorLayer,
    ) -> Option<Stateful<Div>> {
        let (kind, ramp) = self.shown_curve()?;
        let t = self.theme();
        let mut section = self.part("Curves");
        let all = l.ramps();
        if all.len() > 1 {
            for some in all.chunks(3) {
                section = section.child(line().children(some.iter().map(|&other| {
                    // A dot marks curves that change something.
                    let used = l.ramp(other).is_some_and(|r| !r.neutral());
                    let a = send(OrnamentAction::Curve(other));
                    self.choice(cx, other.name(), other == kind, "", a)
                        .when(used, |b| {
                            b.child(div().size(px(5.)).rounded(px(3.)).bg(rgb(t.accent)))
                        })
                })))
            }
        }
        let set = |r: Ramp| edit(DecorEdit::Ramp(k, kind, r));
        let shapes = RampShape::ALL.map(|s| {
            let r = Ramp::shape(s);
            let on = r.stops == ramp.stops || (s == RampShape::Flat && ramp.stops.is_empty());
            self.choice(cx, s.name(), on, "", set(r))
                .text_size(px(11.))
                .px(px(1.))
        });
        let turned = Ramp {
            smooth: !ramp.smooth,
            stops: if ramp.stops.is_empty() {
                Ramp::default().stops
            } else {
                ramp.stops.clone()
            },
        };
        section = section
            .child(self.curve_editor(cx, k, kind, ramp))
            .child(
                self.hint("クリックで点を追加、ダブルクリックで外す")
                    .text_size(px(11.)),
            )
            .child(line().children(shapes))
            .child(
                line()
                    .child(self.choice(
                        cx,
                        "Smooth",
                        ramp.smooth,
                        "点の間をなめらかにつなぎます",
                        set(turned),
                    ))
                    .child(self.tile(
                        cx,
                        "Save curve",
                        "このカーブに名前を付けて、ほかの装飾でも使えるようにします",
                        library::act(LibraryAction::SaveProfile),
                    )),
            );
        for (n, p) in self.ornaments.library.known.profiles.iter().enumerate() {
            let naming = self.ornaments.naming == Some(Naming::Profile(n));
            let name = match &self.rename {
                Some(e) if naming => format!("{}│", e.text),
                _ => p.name.clone(),
            };
            let small = |cx: &mut Context<Self>, key: &str, a, glyph| {
                self.button(cx, format!("{key}-curve{n}"), library::act(a))
                    .px_0()
                    .size(px(24.))
                    .flex_none()
                    .child(icon(glyph, t.muted, 12.))
            };
            section = section.child(
                line()
                    .child(
                        self.button(
                            cx,
                            format!("curve{n}"),
                            library::act(LibraryAction::Profile(n)),
                        )
                        .h(px(26.))
                        .flex_1()
                        .min_w_0()
                        .justify_start()
                        .bg(rgb(if naming { t.selected } else { t.field }))
                        .text_size(px(12.))
                        .child(div().truncate().child(name)),
                    )
                    .child(small(
                        cx,
                        "name",
                        LibraryAction::Name(Naming::Profile(n)),
                        PEN,
                    ))
                    .child(small(cx, "drop", LibraryAction::DropProfile(n), REMOVE)),
            )
        }
        Some(section)
    }
    fn curve_editor(
        &self,
        cx: &mut Context<Self>,
        layer: usize,
        kind: RampKind,
        ramp: &Ramp,
    ) -> impl IntoElement + use<> {
        let t = self.theme();
        let entity = cx.entity();
        let ramp = if ramp.stops.is_empty() {
            Ramp::default()
        } else {
            ramp.clone()
        };
        let most = ramp.stops.iter().map(|s| s.v).fold(0., f64::max);
        let held = self.ornaments.pull;
        let pulled = self.editor.pulling_ramp().map(|p| p.2);
        // The scale stays while a stop is pulled.
        let top = held.map_or(if most > 2. { Ramp::MOST } else { 2. }, |b| b.top);
        let color = if self.dark { 0xc9ccff } else { t.accent };
        canvas(
            |b, w, _| w.insert_hitbox(b, HitboxBehavior::Normal),
            move |b, hitbox, w, _| {
                let whole = Rect::from_origin_size(
                    pt(b.origin),
                    (
                        f32::from(b.size.width) as f64,
                        f32::from(b.size.height) as f64,
                    ),
                );
                w.paint_quad(fill(b, rgb(t.field)).corner_radii(px(6.)));
                let shape = CurveBox {
                    area: whole.inflate(-9., -9.),
                    top,
                };
                let r = shape.area;
                let map = |p: Point| {
                    Point::new(
                        r.x0 + r.width() * p.x,
                        r.y1 - r.height() * p.y.min(top) / top,
                    )
                };
                // 100% leaves everything as it is.
                for v in [0., 1.] {
                    let mut rule = BezPath::new();
                    rule.move_to((0., v));
                    rule.line_to((1., v));
                    paint::path(w, &rule, map, Some(1.), t.dot)
                }
                let mut line = BezPath::new();
                for i in 0..=80 {
                    let u = f64::from(i) / 80.;
                    let p = Point::new(u, ramp.at(u));
                    if i == 0 {
                        line.move_to(p)
                    } else {
                        line.line_to(p)
                    }
                }
                let mut area = line.clone();
                area.line_to((1., 0.));
                area.line_to((0., 0.));
                area.close_path();
                if let Some(area) = paint::build(&area, map, None) {
                    w.paint_path(area, rgba((t.accent << 8) | 0x24))
                }
                paint::path(w, &line, map, Some(1.8), color);
                let mouse = pt(w.mouse_position());
                let near = |p: Point| {
                    ramp.stops
                        .iter()
                        .enumerate()
                        .map(|(k, s)| (k, map(Point::new(s.t, s.v)).distance(p)))
                        .filter(|v| v.1 <= 9.)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|v| v.0)
                };
                let hot = pulled.or_else(|| {
                    let free = held.is_none() && hitbox.is_hovered(w);
                    free.then(|| near(mouse)).flatten()
                });
                for (k, s) in ramp.stops.iter().enumerate() {
                    let on = hot == Some(k);
                    let p = map(Point::new(s.t, s.v));
                    paint::marker_sized(w, p, if on { 13. } else { 10. }, on, color)
                }
                w.set_cursor_style(CursorStyle::PointingHand, &hitbox);
                let stops: Vec<Point> = ramp
                    .stops
                    .iter()
                    .map(|s| map(Point::new(s.t, s.v)))
                    .collect();
                w.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
                    if !phase.bubble() || e.button != MouseButton::Left || !hitbox.is_hovered(w) {
                        return;
                    }
                    cx.stop_propagation();
                    let p = pt(e.position);
                    let near = stops
                        .iter()
                        .enumerate()
                        .map(|(k, s)| (k, s.distance(p)))
                        .filter(|v| v.1 <= 9.)
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|v| v.0);
                    entity.update(cx, |s, cx| {
                        if s.scripted() {
                            return;
                        }
                        s.abort();
                        s.note.clear();
                        s.focus.focus(w);
                        match near {
                            Some(k) if e.click_count >= 2 => {
                                s.editor.remove_ramp_stop(layer, kind, k)
                            }
                            _ => {
                                s.editor.press_ramp(layer, kind, near, shape.place(p));
                                s.ornaments.pull = s.editor.dragging().then_some(shape)
                            }
                        }
                        cx.notify()
                    })
                });
            },
        )
        .w_full()
        .h(px(CURVE))
    }

    // Brushes.

    pub(crate) fn brush_picture(&self, brush: &Arc<Brush>) -> Div {
        let picture = self.ornaments.library.picture(brush);
        div()
            .rounded(px(5.))
            .bg(rgb(if self.dark { 0xe4e5ea } else { 0xf3f4f6 }))
            .child(parts::thumb(picture))
    }
    fn brushes_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme();
        let swapping = self.ornaments.swapping;
        let shelf = self.ornaments.shelf;
        let mut section = self.part("Brushes").child(if swapping {
            self.hint("差し替えるブラシをクリックしてください。")
                .text_color(rgb(t.accent))
        } else {
            self.hint("クリックでパスに付けます。右クリックで名前変更など。")
                .text_size(px(11.))
        });
        for some in Shelf::ALL.chunks(4) {
            section = section.child(line().children(some.iter().map(|&s| {
                let a = send(OrnamentAction::Shelf(s));
                self.choice(cx, s.name(), s == shelf, "", a)
                    .text_size(px(10.5))
                    .px(px(1.))
                    .h(px(26.))
            })))
        }
        let groups = self.shelf(shelf);
        if groups.iter().all(|g| g.1.is_empty()) {
            section = section.child(self.hint(match shelf {
                Shelf::Favorites => {
                    "お気に入りはまだありません。ブラシを右クリックして Favorite を押します。"
                }
                Shelf::Document => "このドキュメントで使うブラシが、ここに並びます。",
                _ => "SVG を読み込むか、図形を選択して Create brush を押すと登録できます。",
            }))
        }
        for (title, keys) in groups {
            if !title.is_empty() {
                section = section.child(self.hint(title).text_size(px(11.)))
            }
            for four in keys.chunks(4) {
                let mut row = line().gap(px(5.));
                for &key in four {
                    row = row.children(self.brush_tile(cx, key))
                }
                for _ in four.len()..4 {
                    row = row.child(div().flex_1())
                }
                section = section.child(row)
            }
        }
        section = section.children(self.picked_brush(cx));
        section
            .child(
                line()
                    .child(self.tile(
                        cx,
                        "Create brush",
                        "選択した図形をブラシにします",
                        library::act(LibraryAction::Create),
                    ))
                    .child(self.tile(
                        cx,
                        "Import",
                        "SVG か書き出したブラシを読み込みます。ウィンドウにドロップしても読み込めます",
                        library::act(LibraryAction::Import),
                    )),
            )
            .when(shelf == Shelf::Mine, |b| {
                b.child(line().child(self.tile(
                    cx,
                    "Export all brushes",
                    "My brushes を1つのファイルに書き出します",
                    library::act(LibraryAction::ExportAll),
                )))
            })
    }
    fn brush_tile(&self, cx: &mut Context<Self>, key: BrushKey) -> Option<Stateful<Div>> {
        let t = self.theme();
        let brush = self.brush(key)?;
        let picked = self.ornaments.picked == Some(key);
        let name: SharedString = brush.name.clone().into();
        Some(
            self.button(
                cx,
                format!("brush-{key:?}"),
                send(OrnamentAction::Apply(key)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, _, w, cx| s.act(send(OrnamentAction::Pick(key)), w, cx)),
            )
            .flex_1()
            .min_w_0()
            .h(px(64.))
            .p(px(2.))
            .flex_col()
            .gap(px(1.))
            .border_1()
            .border_color(rgb(if picked { t.accent } else { t.panel }))
            .child(self.brush_picture(&brush).w(px(46.)).h(px(44.)))
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_center()
                    .text_size(px(9.))
                    .text_color(rgb(t.muted))
                    .child(name.clone()),
            )
            .when(self.starred(key), |b| {
                b.relative().child(
                    div()
                        .absolute()
                        .top(px(3.))
                        .right(px(4.))
                        .child(icon(STAR, 0xe09a00, 10.)),
                )
            })
            .tooltip(tip(name)),
        )
    }
    /// What can be done with the picked brush.
    fn picked_brush(&self, cx: &mut Context<Self>) -> Option<Div> {
        let t = self.theme();
        let key = self.ornaments.picked?;
        let brush = self.brush(key)?;
        if !self
            .shelf(self.ornaments.shelf)
            .iter()
            .any(|g| g.1.contains(&key))
        {
            return None;
        }
        let text = |what: Naming, plain: String| match &self.rename {
            Some(e) if self.ornaments.naming == Some(what) => format!("{}│", e.text),
            _ => plain,
        };
        let tile = |cx: &mut Context<Self>, name, tip: &str, a| {
            self.tile(cx, name, tip, library::act(a)).text_size(px(11.))
        };
        let mut all = vec![];
        if !matches!(key, BrushKey::Document(_)) {
            all.push(
                self.choice(
                    cx,
                    "Favorite",
                    self.starred(key),
                    "Favorites にも表示します",
                    library::act(LibraryAction::Star(key)),
                )
                .text_size(px(11.)),
            )
        }
        let own = !matches!(key, BrushKey::Preset(_));
        if own {
            all.push(tile(
                cx,
                "Rename",
                "",
                LibraryAction::Name(Naming::Brush(key)),
            ))
        }
        if let BrushKey::Mine(k) = key {
            all.push(tile(
                cx,
                "Category",
                "分類の名前を付けます",
                LibraryAction::Name(Naming::Category(k)),
            ))
        }
        if let BrushKey::Document(id) = key {
            all.push(
                self.tile(
                    cx,
                    "Edit",
                    "ブラシの形を編集します。使っている図形がすべて変わります",
                    send(OrnamentAction::OpenBrush(id)),
                )
                .text_size(px(11.)),
            )
        }
        if !matches!(key, BrushKey::Mine(_)) {
            all.push(tile(
                cx,
                "Save to mine",
                "My brushes に保存し、ほかのドキュメントでも使えるようにします",
                LibraryAction::Keep(key),
            ))
        }
        if own {
            all.push(tile(cx, "Duplicate", "", LibraryAction::Duplicate(key)));
        }
        all.push(tile(
            cx,
            "Export",
            "ほかの人に渡せるファイルに書き出します",
            LibraryAction::Export(key),
        ));
        if own {
            all.push(tile(cx, "Delete", "", LibraryAction::Delete(key)))
        }
        let category = match key {
            BrushKey::Mine(k) => {
                let plain = self.ornaments.library.known.brushes[k].category.clone();
                Some(text(Naming::Category(k), plain)).filter(|c| !c.is_empty())
            }
            _ => None,
        };
        let mut rows = col().p(px(7.)).rounded(px(6.)).bg(rgb(t.selected)).child(
            line()
                .justify_between()
                .text_size(px(12.))
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text(Naming::Brush(key), brush.name.clone())),
                )
                .children(category.map(|c| self.hint(c).text_size(px(11.)).truncate())),
        );
        let mut rest = all.into_iter().peekable();
        while rest.peek().is_some() {
            rows = rows.child(line().children(rest.by_ref().take(3)))
        }
        Some(rows)
    }
    /// Whether the place of a brush on its path can be chosen.
    pub(crate) fn adjusts_brush(&self) -> bool {
        self.benched_brush() && self.editor.brush_anchor().is_some()
    }
    /// The place on the artwork that lies on the path.
    pub(crate) fn anchor_section(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let t = self.theme();
        let at = self
            .editor
            .brush_anchor()
            .filter(|_| self.benched_brush())?;
        let boxes = self.editor.doc().items().filter(|i| !i.hidden);
        let r = boxes.map(|i| i.rect).reduce(|a, b| a.union(b))?;
        let mut grid = col().gap(px(3.)).w(px(76.)).flex_none();
        for y in [0., 0.5, 1.] {
            grid = grid.child(line().gap(px(3.)).children([0., 0.5, 1.].map(|x| {
                let p = Point::new(r.x0 + r.width() * x, r.y0 + r.height() * y);
                let on = p.distance(at) < 1e-6 * r.size().max_side().max(1.);
                self.button(
                    cx,
                    format!("anchor-{x}-{y}"),
                    send(OrnamentAction::Anchor(x, y)),
                )
                .px_0()
                .size(px(23.))
                .bg(rgb(t.field))
                .child(div().size(px(8.)).rounded(px(4.)).bg(rgb(if on {
                    self.linked_color()
                } else {
                    t.dot
                })))
            })))
        }
        Some(
            self.part("Anchor point").child(
                line().gap(px(12.)).child(grid).child(
                    self.hint("パスに乗せる位置です。キャンバスの十字でも動かせます。")
                        .flex_1()
                        .min_w_0()
                        .text_size(px(11.)),
                ),
            ),
        )
    }
    /// A frame around everything that takes dropped files.
    pub(crate) fn drop_frame(w: &mut Window, area: Rect, accent: u32) {
        w.paint_quad(outline(
            paint::bounds(area),
            rgb(accent),
            BorderStyle::Dashed,
        ))
    }
}

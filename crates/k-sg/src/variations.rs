use super::*;
use gpui::{Div, canvas, div, rgb, rgba};
use std::rc::Rc;

pub(super) struct Workspace {
    original: Camera,
    bounds: Rect,
    started: Instant,
    progress: f64,
    grid: Rc<VariationGrid>,
    picked: [bool; 9],
}
impl Studio {
    pub(super) fn open_variations(&mut self) {
        match self.editor.variation_grid() {
            Ok(grid) => {
                self.glide = None;
                self.space = false;
                self.variations = Some(Workspace {
                    original: self.camera,
                    bounds: self
                        .editor
                        .artwork_bounds(true)
                        .expect("grid has one source"),
                    started: Instant::now(),
                    progress: 0.,
                    grid: Rc::new(grid),
                    picked: [false; 9],
                });
            }
            Err(msg) => self.note = msg.into(),
        }
    }
    pub(super) fn animate_variations(&mut self, now: Instant) -> bool {
        let Some(ws) = &mut self.variations else {
            return false;
        };
        let t = (now.duration_since(ws.started).as_secs_f64() / 0.36).min(1.);
        ws.progress = t * t * (3. - 2. * t);
        let goal = Camera::variation_view(ws.bounds, self.view.size().to_vec2());
        self.camera = ws.original.toward(goal, ws.progress);
        t < 1.
    }
    pub(super) fn variation_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(ws) = &mut self.variations else {
            return;
        };
        match key {
            "escape" => {
                self.camera = ws.original;
                self.variations = None;
            }
            "enter" if ws.picked.contains(&true) => {
                match self.editor.expand_variations(&ws.grid, ws.picked) {
                    Ok(()) => {
                        self.tool = Tool::Select;
                        self.leave_tools();
                        self.fit(true);
                        self.note = "選んだ候補を追加しました".into();
                    }
                    Err(e) => {
                        self.camera = ws.original;
                        self.note = e.into()
                    }
                }
                self.variations = None;
            }
            "x" | "y" | "left" | "right" | "up" | "down" => {
                let grid = Rc::make_mut(&mut ws.grid);
                match key {
                    "x" => grid.cycle(0),
                    "y" => grid.cycle(1),
                    "left" => grid.adjust(0, -1),
                    "right" => grid.adjust(0, 1),
                    "up" => grid.adjust(1, 1),
                    _ => grid.adjust(1, -1),
                }
                ws.picked.fill(false);
            }
            _ => {
                if let Ok(k @ 1..=9) = key.parse::<usize>() {
                    ws.picked[k - 1] ^= true
                }
            }
        }
        cx.notify()
    }
}
fn number(v: f64) -> String {
    format!("{v:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}
fn row() -> Div {
    div().flex().items_center()
}
impl Workspace {
    pub(super) fn render(&self, s: &Studio, cx: &mut Context<Studio>) -> Div {
        let t = s.theme();
        let control = |key: &'static str, label: String, ink: u32| {
            div()
                .id(key)
                .cursor_pointer()
                .px(px(6.))
                .py(px(5.))
                .text_color(rgb(ink))
                .hover(|b| b.text_color(rgb(t.accent)).underline())
                .on_click(cx.listener(move |s, _, _, cx| {
                    if !s.scripted() {
                        s.variation_key(key, cx)
                    }
                }))
                .child(label)
        };
        let count = self.picked.iter().filter(|&&v| v).count();
        let axis = |k: usize, key, less, more| {
            let (name, _) = self.grid.axis(k);
            row()
                .child(control(
                    key,
                    format!("{}    {name}  ›", if k == 0 { "X" } else { "Y" }),
                    t.ink,
                ))
                .child(control(less, "−".into(), t.muted))
                .child(control(more, "+".into(), t.muted))
        };
        let compact = s.view.width() < 660.;
        let controls = row()
            .flex_none()
            .h(px(36.))
            .px(px(10.))
            .justify_between()
            .child(control("escape", "‹  Esc".into(), t.muted))
            .child(axis(0, "x", "left", "right"))
            .child(axis(1, "y", "down", "up"))
            .child(control(
                "enter",
                format!("Expand  {count}  ↵"),
                if count > 0 { t.accent } else { t.muted },
            ));
        let mut space = div().flex().flex_col().flex_1().min_h_0().mx(px(10.));
        let label = |v| {
            row()
                .justify_center()
                .text_color(rgb(t.muted))
                .child(number(v))
        };
        space = space.child(
            row()
                .h(px(18.))
                .ml(px(46.))
                .children(self.grid.axis(0).1.map(|v| label(v).flex_1())),
        );
        let mut width = 1f64;
        let mut height = 1f64;
        for n in 0..9 {
            let r = self.grid.cell(n).1.extent();
            width = width.max(r.width());
            height = height.max(r.height());
        }
        for (j, value) in self.grid.axis(1).1.into_iter().enumerate() {
            let mut line = row().flex_1().min_h_0().child(label(value).w(px(46.)));
            for col in 0..3 {
                let n = j * 3 + col;
                let grid = self.grid.clone();
                let drawing = canvas(
                    |_, _, _| (),
                    move |b, _, w, _| {
                        let (i, e) = grid.cell(n);
                        let z = 0.85
                            * (f32::from(b.size.width) as f64 / width)
                                .min(f32::from(b.size.height) as f64 / height);
                        let center = pt(b.center());
                        let map = |p| center + (p - e.extent().center()) * z;
                        let mut draw = |path: &BezPath, color: u32, alpha: f64, stroke| {
                            if let Some(path) = paint::build(path, map, stroke) {
                                w.paint_path(
                                    path,
                                    rgba((color << 8) | (alpha * 255.).round() as u32),
                                )
                            }
                        };
                        let bare = i.decor().is_some_and(|d| d.bare);
                        if let Some(c) = i.fill.filter(|_| !bare) {
                            for side in e.sides() {
                                draw(&side.area, side.color(c), i.appearance.fill_alpha, None)
                            }
                            draw(e.outline(), c, i.appearance.fill_alpha, None)
                        }
                        if let Some(c) = i.stroke.filter(|_| !bare) {
                            let stroke = e.stroke_area.is_none().then_some(i.width * z);
                            draw(
                                e.stroke_area.as_ref().unwrap_or(e.outline()),
                                c,
                                i.appearance.stroke_alpha,
                                stroke,
                            )
                        }
                        for b in e.ornaments(i) {
                            draw(&b.path, b.color, b.alpha, b.line.map(|v| v * z))
                        }
                    },
                )
                .w_full()
                .flex_1();
                let selected = self.picked[n];
                let key = (n + 1).to_string();
                line = line.child(
                    div()
                        .id(("variation", n))
                        .flex()
                        .flex_col()
                        .items_center()
                        .flex_1()
                        .h_full()
                        .text_color(rgb(if selected { t.accent } else { t.surface }))
                        .cursor_pointer()
                        .hover(|b| b.text_color(rgb(if selected { t.accent } else { t.muted })))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if !s.scripted() {
                                s.variation_key(&key, cx)
                            }
                        }))
                        .child(drawing)
                        .child(div().h(px(12.)).line_height(px(10.)).child(if selected {
                            "━━"
                        } else {
                            "·"
                        })),
                );
            }
            space = space.child(line)
        }
        let h = s.view.height() * 0.5;
        let panel = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px((h * (self.progress - 1.)) as f32))
            .h(px(h as f32))
            .flex()
            .flex_col()
            .bg(rgb(t.surface))
            .border_t_1()
            .border_color(rgb(t.edge))
            .text_color(rgb(t.ink))
            .text_size(px(if compact { 11. } else { 13. }))
            .child(controls)
            .child(space);
        // Block underlying tools while the preview owns the selection.
        div().absolute().inset_0().occlude().child(
            div()
                .absolute()
                .left(px(LEFT as f32))
                .right(px(RIGHT as f32))
                .top(px(TOP as f32))
                .bottom(px(BOTTOM as f32))
                .overflow_hidden()
                .child(panel),
        )
    }
}

//! Panels beside the canvas. They show what only some shapes have, open once the
//! selection has something to show, and can be dragged to another place.
//!
//! They lie over the canvas. The artwork stays where it is when one opens, and
//! the view only counts as canvas where no panel covers it.
use super::*;
use crate::{icons::*, workspace::tip};
use gpui::{
    AnyElement, CursorStyle, Div, FontWeight, ScrollHandle, Stateful, canvas, div, rgb, rgba,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// Width of a panel. Inside there is as much room as in the inspector.
const WIDE: f64 = 256.;
/// Height of the line with the name.
const HEAD: f64 = 34.;
/// So close to a side of the canvas, a panel gets a column there.
const BAND: f64 = 48.;
/// The artwork keeps at least this much width, even if panels cover the rest.
const ROOM: f64 = 280.;
/// Places of closed panels are left empty only where so much width remains.
const AMPLE: f64 = 480.;

/// What a panel has to show for the selection.
#[derive(Clone, Copy, Default)]
pub(crate) struct Content {
    /// Effects or relations that are in use.
    pub used: usize,
    /// Whether the panel opens by itself.
    pub opens: bool,
}
/// A panel while its name is held.
struct Held {
    kind: PanelKind,
    from: Point,
    at: Point,
    /// From the corner of the panel to the pointer.
    grip: Vec2,
    /// Until then it is only a click.
    moved: bool,
    goal: PanelPlace,
}
#[derive(Default)]
pub(crate) struct Panels {
    pub layout: PanelLayout,
    /// None keeps the layout in memory, for tests and review scenes.
    file: Option<PathBuf>,
    shown: Vec<PanelKind>,
    /// The canvas between the columns.
    free: Rect,
    /// Something would open under the pointer, so it waits until that leaves.
    waiting: bool,
    /// The last selection, and what was in use there.
    known: (Vec<Id>, [usize; PanelKind::ALL.len()]),
    held: Option<Held>,
    /// Where panels were drawn last.
    areas: Rc<RefCell<HashMap<PanelKind, Rect>>>,
    scrolls: HashMap<PanelKind, ScrollHandle>,
}
struct Column {
    side: PanelSide,
    /// The first of its panels, also of those that are not shown.
    key: PanelKind,
    kinds: Vec<PanelKind>,
    area: Rect,
}
/// Columns with something to show, from the sides of the view to its middle.
fn columns(layout: &PanelLayout, shown: &[PanelKind], view: Rect) -> Vec<Column> {
    let mut out = vec![];
    for side in [PanelSide::Left, PanelSide::Right] {
        let mut x = match side {
            PanelSide::Left => view.x0,
            PanelSide::Right => view.x1 - WIDE,
        };
        for column in layout.columns(side) {
            let here = column.iter().copied().filter(|k| shown.contains(k));
            let kinds: Vec<_> = here.collect();
            if kinds.is_empty() {
                continue;
            }
            out.push(Column {
                side,
                key: column[0],
                kinds,
                area: Rect::new(x, view.y0, x + WIDE, view.y1),
            });
            x += match side {
                PanelSide::Left => WIDE,
                PanelSide::Right => -WIDE,
            }
        }
    }
    out
}
/// Where the artwork goes: beside all panels that may open, else beside those
/// that are open, else below them.
fn roomy(clear: Rect, free: Rect, view: Rect) -> Rect {
    if clear.width() >= AMPLE {
        clear
    } else if free.width() >= ROOM {
        free
    } else {
        view
    }
}
/// The view without columns on both sides.
fn between(view: Rect, columns: &[Column]) -> Rect {
    let mut r = view;
    for c in columns {
        match c.side {
            PanelSide::Left => r.x0 = r.x0.max(c.area.x1),
            PanelSide::Right => r.x1 = r.x1.min(c.area.x0),
        }
    }
    r.x1 = r.x1.max(r.x0);
    r
}
/// Where a panel goes when it is dropped at `p`.
fn landing(
    p: Point,
    corner: Point,
    view: Rect,
    columns: &[Column],
    areas: &HashMap<PanelKind, Rect>,
) -> PanelPlace {
    let here = columns
        .iter()
        .find(|c| (c.area.x0..c.area.x1).contains(&p.x));
    if let Some(c) = here {
        let above = c
            .kinds
            .iter()
            .find(|k| areas.get(k).is_some_and(|r| p.y < r.center().y));
        return match (above, c.kinds.last()) {
            (Some(&other), _) => PanelPlace::Beside {
                other,
                below: false,
            },
            (None, last) => PanelPlace::Beside {
                other: *last.unwrap_or(&c.key),
                below: true,
            },
        };
    }
    let free = between(view, columns);
    let place = |side, outside: bool| PanelPlace::Column {
        side,
        // Over the side of the window, it goes there, past all others.
        inner: !outside,
    };
    if p.x < free.x0 + BAND {
        place(PanelSide::Left, p.x < view.x0)
    } else if p.x >= free.x1 - BAND {
        place(PanelSide::Right, p.x >= view.x1)
    } else {
        PanelPlace::Float {
            x: corner.x - view.x0,
            y: corner.y - view.y0,
        }
    }
}
/// Keep the name of a panel within reach.
fn corner_of(x: f64, y: f64, view: Rect) -> Point {
    Point::new(
        view.x0 + x.min(view.width() - WIDE).max(0.),
        view.y0 + y.min(view.height() - HEAD - 8.).max(0.),
    )
}

impl Studio {
    /// Read where the user has put the panels. A file that cannot be read stays as
    /// it is, and nothing is written to it.
    pub(crate) fn open_panels(&mut self) {
        let Some(file) = library::home("panels.json") else {
            return;
        };
        match std::fs::read_to_string(&file) {
            Ok(data) => match PanelLayout::decode(&data) {
                Ok(layout) => self.panels.layout = layout,
                Err(e) => {
                    self.note = format!("パネルの配置を読めませんでした   ·   {e}");
                    return;
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => {
                self.note = format!("パネルの配置を読めませんでした   ·   {e}");
                return;
            }
        }
        self.panels.file = Some(file)
    }
    fn save_panels(&mut self) {
        let Some(file) = &self.panels.file else {
            return;
        };
        let done = self.panels.layout.encode().and_then(|data| {
            if let Some(folder) = file.parent() {
                std::fs::create_dir_all(folder).map_err(|e| e.to_string())?
            }
            save_atomic(file, &data)
        });
        if let Err(e) = done {
            self.note = format!("パネルの配置を保存できませんでした   ·   {e}")
        }
    }

    // What is shown.

    /// The panel that is being dragged is over the canvas, not in its column.
    fn docked(&self) -> Vec<PanelKind> {
        let held = self.panels.held.as_ref().filter(|h| h.moved);
        let held = held.map(|h| h.kind);
        let shown = self.panels.shown.iter().copied();
        shown.filter(|&k| Some(k) != held).collect()
    }
    /// The part of the view that no column covers.
    pub(crate) fn free(&self) -> Rect {
        self.panels.free
    }
    /// The part of the view where artwork stays visible once panels open.
    pub(crate) fn room(&self) -> Rect {
        let opens: Vec<_> = PanelKind::ALL
            .into_iter()
            .filter(|&k| self.panels.layout.show(k) != PanelShow::Closed)
            .collect();
        let all = columns(&self.panels.layout, &opens, self.view);
        roomy(between(self.view, &all), self.free(), self.view)
    }
    /// Whether the pointer reaches the canvas there.
    pub(crate) fn on_canvas(&self, p: Point) -> bool {
        self.view.contains(p) && self.panels.free.contains(p) && !self.over_floating(p)
    }
    fn over_floating(&self, p: Point) -> bool {
        let areas = self.panels.areas.borrow();
        let mut all = self.panels.layout.floating().iter();
        all.any(|f| {
            self.panels.shown.contains(&f.panel)
                && areas.get(&f.panel).is_some_and(|r| r.contains(p))
        })
    }
    /// Choose the panels for this frame. `mouse` is None while a script plays.
    pub(crate) fn sync_panels(&mut self, mouse: Option<Point>) {
        let mut used = [0; PanelKind::ALL.len()];
        let mut wanted = vec![];
        let same = self.panels.known.0 == self.editor.selected();
        let mut opened = false;
        for (k, kind) in PanelKind::ALL.into_iter().enumerate() {
            let Some(content) = self
                .panel_content(kind)
                .filter(|_| self.variations.is_none())
            else {
                continue;
            };
            used[k] = content.used;
            let layout = &mut self.panels.layout;
            // A new effect is worth showing, even in a closed panel.
            if same
                && content.used > self.panels.known.1[k]
                && layout.show(kind) == PanelShow::Closed
            {
                layout.set_show(kind, PanelShow::Auto);
                opened = true
            }
            let on = match layout.show(kind) {
                PanelShow::Auto => content.opens,
                PanelShow::Open => true,
                PanelShow::Closed => false,
            };
            // Nothing disappears while one of its numbers is dragged.
            if on || self.busy() && self.panels.shown.contains(&kind) {
                wanted.push(kind)
            }
        }
        if self.variations.is_none() {
            self.panels.known = (self.editor.selected().to_vec(), used)
        }
        if opened {
            self.save_panels()
        }
        let shown = &self.panels.shown;
        self.panels.waiting = wanted.iter().any(|k| !shown.contains(k))
            && (self.busy() || mouse.is_some_and(|p| self.would_cover(p, &wanted)));
        if self.panels.waiting {
            wanted.retain(|k| shown.contains(k))
        }
        self.panels.shown = wanted;
        self.panels.free = between(
            self.view,
            &columns(&self.panels.layout, &self.docked(), self.view),
        )
    }
    /// Panels must not come and go below a drag.
    fn busy(&self) -> bool {
        self.editor.dragging()
            || self.pan.is_some()
            || self.scrub.is_some()
            || !self.ornaments.stroke.is_empty()
    }
    /// Whether these panels would take the canvas away from under the pointer. The
    /// second click of a double click must reach what the first one selected.
    fn would_cover(&self, p: Point, wanted: &[PanelKind]) -> bool {
        if !self.on_canvas(p) {
            return false;
        }
        let layout = &self.panels.layout;
        !between(self.view, &columns(layout, wanted, self.view)).contains(p)
            || layout.floating().iter().any(|f| {
                let size = (WIDE, self.view.height() * 0.5);
                wanted.contains(&f.panel)
                    && !self.panels.shown.contains(&f.panel)
                    && Rect::from_origin_size(corner_of(f.x, f.y, self.view), size).contains(p)
            })
    }
    /// A panel waits for the pointer to leave.
    pub(crate) fn panels_wait(&self) -> bool {
        self.panels.waiting
    }
    /// Where a panel was drawn last.
    pub(crate) fn panel_area(&self, kind: PanelKind) -> Option<Rect> {
        self.panels.areas.borrow().get(&kind).copied()
    }
    pub(crate) fn scroll_panels(&self, y: f64) {
        let at = gpui::point(px(0.), px(-y as f32));
        for handle in self.panels.scrolls.values() {
            handle.set_offset(at)
        }
    }
    /// Open the effects to choose from, or close them again. Scripts have no
    /// buttons to press.
    pub(crate) fn show_effects(&mut self) {
        let kind = PanelKind::Effects;
        let used = self.panel_content(kind).is_some_and(|c| c.used > 0);
        let open = self.panel_shown(kind) && self.adding == used;
        let show = if open {
            PanelShow::Auto
        } else {
            PanelShow::Open
        };
        self.adding = used && !open;
        self.panels.layout.set_show(kind, show)
    }
    /// Bring all panels back to their first place.
    pub(crate) fn reset_panels(&mut self) {
        self.panels.layout.reset();
        self.save_panels()
    }
    pub(crate) fn panel_shown(&self, kind: PanelKind) -> bool {
        self.panels.shown.contains(&kind)
    }
    /// Where the pointer has a held panel.
    pub(crate) fn panel_pointer(&self) -> Option<Point> {
        self.panels.held.as_ref().map(|h| h.at)
    }
    /// Open or close a panel from the inspector.
    pub(crate) fn toggle_panel(&mut self, kind: PanelKind) {
        let Some(content) = self.panel_content(kind) else {
            return;
        };
        let show = match (self.panels.shown.contains(&kind), content.opens) {
            (true, true) => PanelShow::Closed,
            (true, false) | (false, true) => PanelShow::Auto,
            (false, false) => PanelShow::Open,
        };
        self.panels.layout.set_show(kind, show);
        self.leave_fields();
        self.save_panels()
    }
    pub(crate) fn fold_panel(&mut self, kind: PanelKind) {
        self.leave_fields();
        let folded = self.panels.layout.folded(kind);
        self.panels.layout.fold(kind, !folded);
        self.save_panels()
    }

    // Moving panels.

    pub(crate) fn take_panel(&mut self, kind: PanelKind, p: Point) {
        let Some(area) = self.panel_area(kind) else {
            return;
        };
        let grip = p - area.origin();
        self.panels.held = Some(Held {
            kind,
            from: p,
            at: p,
            grip,
            moved: false,
            goal: PanelPlace::Float { x: 0., y: 0. },
        })
    }
    /// Follow the pointer. False if no panel is held.
    pub(crate) fn carry_panel(&mut self, p: Point) -> bool {
        let Some(h) = &mut self.panels.held else {
            return false;
        };
        h.at = p;
        h.moved |= p.distance(h.from) >= 4.;
        let corner = p - h.grip;
        let all = columns(&self.panels.layout, &self.docked(), self.view);
        let goal = landing(p, corner, self.view, &all, &self.panels.areas.borrow());
        if let Some(h) = &mut self.panels.held {
            h.goal = goal
        }
        true
    }
    pub(crate) fn drop_panel(&mut self) -> bool {
        let Some(h) = self.panels.held.take() else {
            return false;
        };
        if h.moved {
            self.panels.layout.place(h.kind, h.goal);
            self.save_panels()
        }
        true
    }
    /// Let go of a panel, which goes back to its place.
    pub(crate) fn leave_panel(&mut self) -> bool {
        self.panels.held.take().is_some()
    }
    pub(crate) fn panel_hint(&self) -> Option<&'static str> {
        let h = self.panels.held.as_ref().filter(|h| h.moved)?;
        Some(match h.goal {
            PanelPlace::Column { .. } => "離すと、ここに列を作ってドッキング   ·   Esc で取り消し",
            PanelPlace::Beside { .. } => "離すと、線の位置にドッキング   ·   Esc で取り消し",
            PanelPlace::Float { .. } => {
                "離すと、ここに浮かべます   ·   左右の端かパネルの上でドッキング   ·   Esc で取り消し"
            }
        })
    }

    // Drawing.

    /// A small button in the name of a panel. A press on it moves nothing.
    fn head_button(
        &self,
        cx: &mut Context<Self>,
        key: (&'static str, PanelKind),
        glyph: &'static str,
        text: &'static str,
        run: impl Fn(&mut Self) + 'static,
    ) -> Stateful<Div> {
        let t = self.theme();
        div()
            .id((key.0, key.1 as usize))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(24.))
            .rounded(px(5.))
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(t.selected)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |s, _, w, cx| {
                run(s);
                s.focus.focus(w);
                cx.notify()
            }))
            .child(icon(glyph, t.muted, 13.))
            .tooltip(tip(text))
    }
    fn panel_head(&self, kind: PanelKind, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme();
        let folded = self.panels.layout.folded(kind);
        let held = self.panels.held.as_ref().is_some_and(|h| h.kind == kind);
        let used = self.panel_content(kind).map_or(0, |c| c.used);
        div()
            .id(("panel", kind as usize))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(3.))
            .h(px(HEAD as f32))
            .px(px(6.))
            .bg(rgb(t.field))
            .border_b_1()
            .border_color(rgb(t.edge))
            .cursor(if held {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                    if s.scripted() || s.editor.dragging() {
                        return;
                    }
                    if e.click_count >= 2 {
                        s.fold_panel(kind)
                    } else {
                        s.take_panel(kind, pt(e.position))
                    }
                    cx.notify()
                }),
            )
            .child(self.head_button(
                cx,
                ("fold-panel", kind),
                if folded { NEXT } else { DOWN },
                if folded { "開く" } else { "たたむ" },
                move |s| s.fold_panel(kind),
            ))
            .child(
                div()
                    .id(("panel-name", kind as usize))
                    .flex_1()
                    .truncate()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.panel_title(kind))
                    .tooltip(tip(
                        "ドラッグで、左右の列や好きな位置に移動\nダブルクリックでたたむ",
                    )),
            )
            .when(used > 0, |b| {
                b.child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(t.muted))
                        .child(used.to_string()),
                )
            })
            .child(self.head_button(
                cx,
                ("close-panel", kind),
                REMOVE,
                "閉じる\n右の Panels で開き直せます",
                move |s| {
                    let show = match s.panel_content(kind) {
                        Some(c) if !c.opens => PanelShow::Auto,
                        _ => PanelShow::Closed,
                    };
                    s.panels.layout.set_show(kind, show);
                    s.leave_fields();
                    s.save_panels()
                },
            ))
    }
    fn panel_frame(&self, kind: PanelKind, height: Option<f64>, cx: &mut Context<Self>) -> Div {
        let areas = self.panels.areas.clone();
        let measure = canvas(
            move |b, _, _| {
                let size = (
                    f64::from(f32::from(b.size.width)),
                    f64::from(f32::from(b.size.height)),
                );
                let area = Rect::from_origin_size(pt(b.origin), size);
                areas.borrow_mut().insert(kind, area);
            },
            |_, _, _, _| (),
        );
        let mut frame = div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .child(measure.absolute().top_0().left_0().size_full())
            .child(self.panel_head(kind, cx));
        if !self.panels.layout.folded(kind) {
            let mut body = self.panel_body(kind, cx);
            if body.is_empty() {
                let text = self.hint("この選択で使える項目はありません。");
                body.push(div().id("nothing").p(px(12.)).child(text))
            }
            let body = div()
                .id(("panel-body", kind as usize))
                .flex()
                .flex_col()
                .children(body);
            frame = frame.child(match height {
                Some(h) => body.max_h(px((h - HEAD) as f32)).overflow_y_scroll(),
                None => body,
            })
        }
        frame
    }
    /// Panels over the view, and where a held one would go.
    pub(crate) fn panel_layer(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let t = self.theme();
        let (view, docked) = (self.view, self.docked());
        let all = columns(&self.panels.layout, &docked, view);
        for c in &all {
            self.panels.scrolls.entry(c.key).or_default();
        }
        let mut out = vec![];
        for c in &all {
            let frames = c.kinds.iter().map(|&k| self.panel_frame(k, None, cx));
            let frames: Vec<_> = frames.collect();
            out.push(
                div()
                    .absolute()
                    .occlude()
                    .top_0()
                    .bottom_0()
                    .left(px((c.area.x0 - view.x0) as f32))
                    .w(px(WIDE as f32))
                    .bg(rgb(t.panel))
                    .border_color(rgb(t.edge))
                    .map(|b| match c.side {
                        PanelSide::Left => b.border_r_1(),
                        PanelSide::Right => b.border_l_1(),
                    })
                    .child(
                        div()
                            .id(("panel-column", c.key as usize))
                            .size_full()
                            .flex()
                            .flex_col()
                            .overflow_y_scroll()
                            .track_scroll(&self.panels.scrolls[&c.key])
                            .children(frames),
                    )
                    .into_any_element(),
            )
        }
        for f in self.panels.layout.floating() {
            if docked.contains(&f.panel) {
                let at = corner_of(f.x, f.y, view);
                let corner = (at - view.origin()).to_point();
                let panel = self.floating_panel(f.panel, corner, view.y1 - at.y, cx);
                out.push(panel.border_color(rgb(t.edge)).into_any_element())
            }
        }
        if let Some(h) = self.panels.held.as_ref().filter(|h| h.moved) {
            out.extend(self.landing_mark(h.kind, h.goal, &docked))
        }
        out
    }
    fn floating_panel(
        &self,
        kind: PanelKind,
        at: Point,
        below: f64,
        cx: &mut Context<Self>,
    ) -> Div {
        let room = (below - 8.).clamp(HEAD * 3., self.view.height());
        div()
            .absolute()
            .occlude()
            .left(px(at.x as f32))
            .top(px(at.y as f32))
            .w(px(WIDE as f32))
            .rounded(px(8.))
            .overflow_hidden()
            .border_1()
            .bg(rgb(self.theme().panel))
            .shadow_md()
            .child(self.panel_frame(kind, Some(room), cx))
    }
    /// The panel at the pointer, over the whole window.
    pub(crate) fn held_panel(&self, cx: &mut Context<Self>) -> Option<Div> {
        let h = self.panels.held.as_ref().filter(|h| h.moved)?;
        let at = h.at - h.grip;
        let below = self.view.y1 - at.y.max(self.view.y0);
        let panel = self.floating_panel(h.kind, at, below, cx);
        Some(panel.border_color(rgb(self.theme().accent)).opacity(0.92))
    }
    fn landing_mark(
        &self,
        kind: PanelKind,
        goal: PanelPlace,
        docked: &[PanelKind],
    ) -> Option<AnyElement> {
        let (t, view) = (self.theme(), self.view);
        let mark = |r: Rect| {
            div()
                .absolute()
                .left(px((r.x0 - view.x0) as f32))
                .top(px((r.y0 - view.y0) as f32))
                .w(px(r.width() as f32))
                .h(px(r.height() as f32))
        };
        match goal {
            PanelPlace::Float { .. } => None,
            PanelPlace::Column { .. } => {
                let mut after = self.panels.layout.clone();
                after.place(kind, goal);
                let shown: Vec<_> = docked.iter().copied().chain([kind]).collect();
                let all = columns(&after, &shown, view);
                let area = all.iter().find(|c| c.kinds.contains(&kind))?.area;
                Some(
                    mark(area)
                        .bg(rgba((t.accent << 8) | 0x30))
                        .border_2()
                        .border_color(rgb(t.accent))
                        .into_any_element(),
                )
            }
            PanelPlace::Beside { other, below } => {
                let r = self.panel_area(other)?;
                let y = if below { r.y1 } else { r.y0 };
                let y = y.clamp(view.y0 + 2., view.y1 - 2.);
                let line = Rect::new(r.x0, y - 2., r.x1, y + 2.);
                Some(mark(line).bg(rgb(t.accent)).into_any_element())
            }
        }
    }
    /// Buttons in the inspector that open and close panels. They also tell what the
    /// selection uses while its panel is closed. None while no panel is of use.
    pub(crate) fn panel_switches(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let t = self.theme();
        let usual = self.panels.layout.is_usual();
        let mut any = PanelKind::ALL.into_iter();
        if usual && !any.any(|k| self.panel_content(k).is_some()) {
            return None;
        }
        let lines = PanelKind::ALL.chunks(3).map(|kinds| {
            let switches = kinds.iter().map(|&kind| self.panel_switch(kind, cx));
            let switches: Vec<_> = switches.collect();
            div().flex().gap(px(4.)).children(switches)
        });
        let lines: Vec<_> = lines.collect();
        let reset = (!usual).then(|| {
            div()
                .id("reset-panels")
                .absolute()
                .top(px(12.))
                .right(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .size(px(24.))
                .rounded(px(5.))
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(t.selected)))
                .on_click(cx.listener(|s, _, w, cx| {
                    s.reset_panels();
                    s.focus.focus(w);
                    cx.notify()
                }))
                .child(icon(RESET, t.muted, 13.))
                .tooltip(tip("Reset layout\nパネルを最初の位置に戻します"))
        });
        let section = self.section("Panels").relative();
        Some(section.children(lines).children(reset))
    }
    fn panel_switch(&self, kind: PanelKind, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme();
        let (glyph, about) = match kind {
            PanelKind::Tool => (POINTER, "使用中のツールの設定"),
            PanelKind::Shape => (RADIAL, "角や頂点の数、文字など、この図形だけの数値"),
            PanelKind::Effects => (FX_MENU, "エフェクトの追加と調整"),
            PanelKind::Pathfinder => (BOOL_UNION, "重なった図形の合体や切り抜き"),
            PanelKind::Relations => (RELATIONS, "図形どうしでそろえる位置や大きさ"),
            PanelKind::Symmetry => (SYM_MIRROR, "図形を対称に保つ軸"),
        };
        let content = self.panel_content(kind);
        let (ready, used) = (content.is_some(), content.map_or(0, |c| c.used));
        let on = ready && self.panel_shown(kind);
        let ink = match (on, ready) {
            (true, _) if self.dark => 0xc9ccff,
            (true, _) => t.accent,
            (_, true) => t.ink,
            _ => t.muted,
        };
        let about = if ready { about } else { self.panel_lacks(kind) };
        div()
            .id(("panel-switch", kind as usize))
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_center()
            .gap(px(3.))
            .h(px(44.))
            .rounded(px(5.))
            .bg(rgb(if on { t.selected } else { t.field }))
            .text_size(px(10.5))
            .text_color(rgb(ink))
            .child(icon(glyph, ink, 16.))
            .child(kind.name())
            .when(used > 0, |b| {
                b.child(
                    div()
                        .absolute()
                        .top(px(3.))
                        .right(px(3.))
                        .min_w(px(15.))
                        .px(px(4.))
                        .rounded(px(7.5))
                        .text_size(px(9.5))
                        .text_center()
                        .bg(rgb(t.accent))
                        .text_color(rgb(0xffffff))
                        .child(used.to_string()),
                )
            })
            .tooltip(tip(format!("{}\n{about}", kind.name())))
            .when(!ready, |b| b.opacity(0.45))
            .when(ready, |b| {
                b.cursor_pointer()
                    .hover(move |s| s.bg(rgb(t.selected)))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.toggle_panel(kind);
                        s.focus.focus(w);
                        cx.notify()
                    }))
            })
    }
    /// How far the tools at the bottom stay away from the sides of the view. They
    /// keep their place when a panel opens, as long as it does not cover them.
    pub(crate) fn dock_margins(&self, width: f64) -> (f64, f64) {
        let (view, free) = (self.view, self.free());
        let half = (width / 2. + 8.).min(free.width() / 2.);
        let middle = view.center().x.clamp(free.x0 + half, free.x1 - half);
        let reach = (middle - free.x0).min(free.x1 - middle);
        (middle - reach - view.x0, view.x1 - middle - reach)
    }
}

#[cfg(test)]
pub(super) fn test_panels(s: &mut Studio) {
    let kinds = |s: &Studio| s.panels.shown.clone();
    // The sample starts with a flower, which has numbers but no effects.
    s.sync_panels(None);
    assert_eq!(kinds(s), [PanelKind::Shape]);
    let view = s.view;
    let (free, camera) = (s.free(), s.camera);
    assert_eq!((free.x0, free.x1), (view.x0, view.x1 - WIDE));
    assert_eq!(s.room(), free, "the artwork fits beside the panel");

    let add = || EffectEdit::Add(Effect::all()[1]);
    s.editor.edit_effects(add()).unwrap();
    s.sync_panels(None);
    assert_eq!(kinds(s), [PanelKind::Shape, PanelKind::Effects]);
    assert_eq!(s.camera, camera, "the artwork stays where it is");
    s.toggle_panel(PanelKind::Effects);
    s.sync_panels(None);
    assert_eq!(kinds(s), [PanelKind::Shape]);
    s.editor.edit_effects(add()).unwrap();
    s.sync_panels(None);
    assert!(
        kinds(s).contains(&PanelKind::Effects),
        "a new effect opens it"
    );

    // Numbers may reach zero during a drag without closing their panel.
    s.editor.undo();
    s.editor.undo();
    s.editor.command(Command::Set(Field::MinWidth, 4.));
    s.sync_panels(None);
    assert!(kinds(s).contains(&PanelKind::Effects));
    s.editor.begin_scrub(Field::MinWidth, 4.);
    s.editor.drag_to(Point::new(-4., 0.), false, 0.);
    s.sync_panels(None);
    assert!(kinds(s).contains(&PanelKind::Effects));
    s.editor.finish();
    s.sync_panels(None);
    assert_eq!(kinds(s), [PanelKind::Shape]);
    s.editor.undo();
    s.editor.undo();

    // A panel waits while the pointer is where it would open.
    let flower = s.editor.primary();
    s.editor.select(None, false);
    let there = Point::new(view.x1 - 20., view.center().y);
    s.sync_panels(Some(there));
    assert!(kinds(s).is_empty() && s.on_canvas(there));
    s.editor.select(flower, false);
    s.sync_panels(Some(there));
    assert!(kinds(s).is_empty() && s.panels_wait() && s.on_canvas(there));
    s.sync_panels(Some(view.center()));
    assert_eq!(kinds(s), [PanelKind::Shape]);
    assert!(!s.panels_wait() && !s.on_canvas(there));

    // Escape puts a dragged panel back, and a click leaves it.
    let head = Rect::new(free.x1, view.y0, view.x1, view.y0 + 400.);
    s.panels.areas.borrow_mut().insert(PanelKind::Shape, head);
    let usual = s.panels.layout.clone();
    let from = Point::new(free.x1 + 60., view.y0 + 12.);
    s.take_panel(PanelKind::Shape, from);
    assert!(s.carry_panel(view.center()));
    s.sync_panels(None);
    assert_eq!(s.free(), view, "its column is gone during the drag");
    assert!(s.leave_panel() && !s.drop_panel());
    assert_eq!(s.panels.layout, usual);
    s.take_panel(PanelKind::Shape, from);
    assert!(s.drop_panel());
    assert_eq!(s.panels.layout, usual);

    s.take_panel(PanelKind::Shape, from);
    s.carry_panel(Point::new(view.x0 + 20., view.center().y));
    assert!(s.drop_panel());
    s.sync_panels(None);
    assert_eq!((s.free().x0, s.free().x1), (view.x0 + WIDE, view.x1));
    s.panels.layout.reset();
    s.sync_panels(None);
    assert_eq!(s.free(), free);
}

#[cfg(test)]
mod tests {
    use super::*;
    use PanelKind::*;

    const VIEW: Rect = Rect::new(218., 54., 1016., 790.);

    #[test]
    fn columns_take_room_from_both_sides() {
        let mut l = PanelLayout::default();
        assert!(columns(&l, &[], VIEW).is_empty());
        assert_eq!(between(VIEW, &[]), VIEW);
        l.place(
            Tool,
            PanelPlace::Column {
                side: PanelSide::Left,
                inner: true,
            },
        );
        l.place(
            Effects,
            PanelPlace::Column {
                side: PanelSide::Right,
                inner: true,
            },
        );
        let all = columns(&l, &[Tool, Shape, Effects, Relations], VIEW);
        assert_eq!(all.len(), 3);
        // Next to the inspector is the outer column.
        assert_eq!(all[1].kinds, [Shape, Relations]);
        assert_eq!(all[1].area.x1, VIEW.x1);
        assert_eq!(all[2].area.x1, VIEW.x1 - WIDE);
        let free = between(VIEW, &all);
        assert_eq!((free.x0, free.x1), (VIEW.x0 + WIDE, VIEW.x1 - 2. * WIDE));
        // An empty outer column leaves no hole.
        let all = columns(&l, &[Effects], VIEW);
        assert_eq!(all[0].area.x1, VIEW.x1);
        assert_eq!(all[0].key, Effects);
    }
    #[test]
    fn a_dropped_panel_docks_at_sides_and_beside_others() {
        let l = PanelLayout::default();
        let all = columns(&l, &[Shape, Relations], VIEW);
        let x = VIEW.x1 - WIDE;
        let areas = HashMap::from([
            (Shape, Rect::new(x, 54., VIEW.x1, 254.)),
            (Relations, Rect::new(x, 254., VIEW.x1, 454.)),
        ]);
        let at = |x: f64, y: f64| landing(Point::new(x, y), Point::new(x, y), VIEW, &all, &areas);
        let beside = |other, below| PanelPlace::Beside { other, below };
        assert_eq!(at(x + 9., 60.), beside(Shape, false));
        assert_eq!(at(x + 9., 200.), beside(Relations, false));
        assert_eq!(at(x + 9., 400.), beside(Relations, true));
        assert_eq!(at(x + 9., 780.), beside(Relations, true));
        let column = |side, inner| PanelPlace::Column { side, inner };
        assert_eq!(at(x - 10., 300.), column(PanelSide::Right, true));
        assert_eq!(at(VIEW.x1 + 30., 300.), column(PanelSide::Right, false));
        assert_eq!(at(VIEW.x0 + 10., 300.), column(PanelSide::Left, true));
        assert_eq!(at(20., 300.), column(PanelSide::Left, false));
        assert_eq!(at(500., 300.), PanelPlace::Float { x: 282., y: 246. });
    }
    #[test]
    fn artwork_keeps_a_useful_size_beside_panels() {
        let wide = |x: f64| Rect::new(VIEW.x0, VIEW.y0, VIEW.x0 + x, VIEW.y1);
        assert_eq!(roomy(wide(543.), wide(799.), VIEW), wide(543.));
        // Panels that may open on both sides would leave too little.
        assert_eq!(roomy(wide(287.), wide(543.), VIEW), wide(543.));
        assert_eq!(roomy(wide(160.), wide(160.), VIEW), VIEW);
    }
    #[test]
    fn floating_panels_stay_within_reach() {
        assert_eq!(
            corner_of(9000., -50., VIEW),
            Point::new(VIEW.x1 - WIDE, 54.)
        );
        assert!(corner_of(0., 9000., VIEW).y < VIEW.y1 - HEAD);
    }
}

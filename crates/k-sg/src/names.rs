//! Names of frames on the canvas: to select, move, copy and rename them.
use super::*;
use crate::paint;
use gpui::{BorderStyle, ShapedLine, TextRun, fill, font, outline, rgb, rgba};
use letters::Entry;

/// Text size of a name, and how far its line begins above the frame.
const SIZE: f32 = 12.;
const RISE: f64 = 24.;
const LINE: f64 = 18.;

#[derive(Default)]
pub struct Names {
    /// The name under the pointer.
    pub hot: Option<Id>,
    /// A drag selects letters of the typed name.
    pub selecting: bool,
}
fn shape(text: &str, ink: u32, w: &Window) -> ShapedLine {
    let text = text.replace(['\n', '\r'], " ");
    let run = TextRun {
        len: text.len(),
        font: font("Segoe UI"),
        color: rgb(ink).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    w.text_system()
        .shape_line(text.into(), px(SIZE), &[run], None)
}
impl Studio {
    /// Where the line of a name lies in the window.
    fn name_area(&self, id: Id, text: &str, w: &Window) -> Rect {
        let at = self.on_window(self.editor.eval(id).rect.origin()) - Vec2::new(0., RISE);
        let width = f64::from(f32::from(shape(text, 0, w).width));
        Rect::from_origin_size(at, (width, LINE))
    }
    /// The frame whose name is being typed right on the canvas.
    pub(crate) fn typed_frame(&self) -> Option<Id> {
        let one = self.editor.selected().len() == 1 && self.ornaments.naming.is_none();
        self.rename.as_ref().filter(|_| one)?;
        self.editor
            .primary()
            .filter(|&id| self.editor.item(id).kind.frame() && !self.editor.hidden(id))
    }
    fn name_field(&self, w: &Window) -> Option<Rect> {
        let text = &self.rename.as_ref()?.text;
        Some(self.name_area(self.typed_frame()?, text, w).inflate(5., 2.))
    }
    pub(crate) fn over_name_field(&self, w: &Window) -> bool {
        let at = self.on_window(self.cursor);
        self.names.selecting || self.name_field(w).is_some_and(|r| r.contains(at))
    }
    /// The frame whose name is there. Handles and artwork on top come first.
    fn name_at(&self, p: Point, m: Modifiers, w: &Window) -> Option<Id> {
        let (ed, q, z) = (&self.editor, self.world(p), self.camera.zoom);
        if self.tool != Tool::Select
            || ed.selection_mode != SelectionMode::Auto
            || self.shaping.is_some()
            || !self.on_canvas(p)
        {
            return None;
        }
        // Names of frames just below the view still show.
        let reach = 2. * RISE / z;
        let pad = 4. / z;
        // A long name goes beyond the right side of a small frame.
        let left = self.world(self.view.origin()).x.min(q.x - pad);
        let near = Rect::new(left, q.y - pad, q.x + pad, q.y + reach);
        let top = ed.hit(q, z);
        let found = ed
            .visible(near)
            .into_iter()
            .rev()
            .filter(|&id| Some(id) == top || ed.item(id).kind.frame())
            .find_map(|id| {
                let frame = ed.item(id).kind.frame();
                let area = frame.then(|| self.name_area(id, &ed.item(id).name, w));
                if area.is_some_and(|r| r.inflate(3., 1.).contains(p)) {
                    Some(Some(id))
                } else {
                    (Some(id) == top).then_some(None)
                }
            })
            .flatten()?;
        let taken = ed.handle_at(q, z).is_some()
            || !m.alt && self.over_round()
            || !(m.alt || m.shift) && ed.turn_at(q, z);
        (!taken).then_some(found)
    }
    /// Select the frame whose name is there, for its menu.
    pub(crate) fn choose_named(&mut self, p: Point, w: &Window) -> bool {
        let Some(id) = self.name_at(p, Modifiers::default(), w) else {
            return false;
        };
        self.editor.select(Some(id), false);
        true
    }
    /// Remember what is under the pointer after each movement.
    pub(crate) fn hover_name(&mut self, p: Point, m: Modifiers, w: &Window) {
        let free = !self.editor.dragging() && self.pan.is_none();
        self.names.hot = free.then(|| self.name_at(p, m, w)).flatten()
    }
    /// A press on a name, or into the one that is being typed.
    pub(crate) fn press_name(&mut self, e: &MouseDownEvent, w: &mut Window) -> bool {
        let p = pt(e.position);
        let Some(id) = self.name_at(p, e.modifiers, w) else {
            return false;
        };
        self.hover = None;
        self.hot = None;
        self.curve_hover = None;
        self.names.hot = None;
        if e.modifiers.shift {
            self.editor.select(Some(id), true)
        } else if e.click_count >= 2 && !e.modifiers.alt {
            self.editor.select(Some(id), false);
            self.begin_rename()
        } else {
            self.editor.press_frame(id, self.cursor, self.camera.zoom)
        }
        self.layers.refollow();
        true
    }
    /// Put the caret where the pointer is. False outside of the field.
    pub(crate) fn press_name_field(&mut self, e: &MouseDownEvent, w: &Window) -> bool {
        let p = pt(e.position);
        if e.button != MouseButton::Left || !self.name_field(w).is_some_and(|r| r.contains(p)) {
            return false;
        }
        if e.click_count >= 2 {
            self.rename.as_mut().unwrap().choose_all()
        } else {
            self.names.selecting = true;
            self.pull_name(p, e.modifiers.shift, w)
        }
        true
    }
    pub(crate) fn pull_name(&mut self, p: Point, extend: bool, w: &Window) {
        let (Some(id), Some(e)) = (self.typed_frame(), &self.rename) else {
            return;
        };
        let x = p.x - self.name_area(id, &e.text, w).x0;
        let at = shape(&e.text, 0, w).closest_index_for_x(px(x as f32));
        if let Some(e) = &mut self.rename {
            e.go(at, extend)
        }
    }
    /// Offer the present name, so that typing replaces it and arrows edit it.
    pub(crate) fn begin_rename(&mut self) {
        let ed = &self.editor;
        let Some(id) = ed.primary() else { return };
        let name = if let Some(copy) = ed.selected_copy().filter(|c| !c.entered) {
            ed.doc().parts()[&copy.part].name.clone()
        } else if let Some(g) = ed.selected_group() {
            ed.doc().groups()[&g].name.clone()
        } else {
            ed.item(id).name.clone()
        };
        let mut entry = Entry::from(name);
        entry.choose_all();
        self.ornaments.naming = None;
        self.rename = Some(entry)
    }
    /// Keep the typed name when something else is clicked.
    pub(crate) fn settle_rename(&mut self) {
        if self.ornaments.naming.is_none()
            && let Some(e) = self.rename.take()
        {
            self.names.selecting = false;
            self.editor.command(Command::Rename(e.text))
        }
    }
    /// Where the input method shows its candidates.
    pub(crate) fn name_caret(&self, w: &Window) -> Option<Rect> {
        let e = self.rename.as_ref()?;
        let r = self.name_area(self.typed_frame()?, &e.text, w);
        let x = f64::from(f32::from(shape(&e.text, 0, w).x_for_index(e.caret())));
        let r = Rect::from_origin_size((r.x0 + x, r.y0), (2., LINE));
        self.view.contains(r.origin()).then_some(r)
    }
    pub(crate) fn draw_name(&self, w: &mut Window, cx: &mut App, id: Id, at: Point) {
        if self.typed_frame() == Some(id) {
            return;
        }
        let t = self.ground();
        let on = self.editor.selected().contains(&id) || self.names.hot == Some(id);
        let ink = if on { t.accent } else { t.muted };
        let line = shape(&self.editor.item(id).name, ink, w);
        let _ = line.paint(paint::pos(at - Vec2::new(0., RISE)), px(LINE as f32), w, cx);
    }
    pub(crate) fn draw_name_field(&self, w: &mut Window, cx: &mut App) {
        let (Some(id), Some(e)) = (self.typed_frame(), &self.rename) else {
            return;
        };
        let t = self.ground();
        let text = self.name_area(id, &e.text, w);
        let line = shape(&e.text, t.ink, w);
        let x = |k: usize| text.x0 + f64::from(f32::from(line.x_for_index(k)));
        let box_ = paint::bounds(text.inflate(5., 2.));
        w.paint_quad(fill(box_, rgb(t.panel)).corner_radii(px(4.)));
        w.paint_quad(outline(box_, rgb(t.accent), BorderStyle::Solid).corner_radii(px(4.)));
        let chosen = e.chosen();
        let part = |from: f64, to: f64| Rect::new(from, text.y0 + 1., to, text.y1 - 1.);
        let area = part(x(chosen.start), x(chosen.end));
        w.paint_quad(fill(paint::bounds(area), rgba((t.accent << 8) | 0x48)));
        // Letters that the input method may still change.
        let open = e.marked();
        let y = text.y1 - 1.5;
        let under = Rect::new(x(open.start), y, x(open.end), y + 1.);
        w.paint_quad(fill(paint::bounds(under), rgb(t.accent)));
        let _ = line.paint(paint::pos(text.origin()), px(LINE as f32), w, cx);
        let caret = x(e.caret());
        w.paint_quad(fill(paint::bounds(part(caret, caret + 1.5)), rgb(t.accent)))
    }
}

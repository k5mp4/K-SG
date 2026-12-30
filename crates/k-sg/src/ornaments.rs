//! Ornaments on the canvas: the tool, its buttons, and the bench where the
//! artwork of a brush is edited with all ordinary tools.
use super::*;
use crate::paint;
use gpui::{BorderStyle, ContentMask, Div, FontWeight, div, fill, outline, rgb, rgba};
use std::sync::Arc;

/// Everything that is linked, as with parts.
pub const LINKED: [u32; 2] = [0x8b35d6, 0xc79bff];
/// One copy that differs from the others.
const SINGLE: u32 = 0xe07a00;

/// Ornaments with a button of their own. Brushes come from the library.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NewOrnament {
    Width,
    Offset,
    Spiral,
    Branch,
    Symmetry,
}
impl NewOrnament {
    pub const ALL: [Self; 5] = [
        Self::Width,
        Self::Offset,
        Self::Spiral,
        Self::Branch,
        Self::Symmetry,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Width => "+ Width profile",
            Self::Offset => "+ Offset curve",
            Self::Spiral => "+ Spiral",
            Self::Branch => "+ Branch",
            Self::Symmetry => "+ Live symmetry",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            Self::Width => "場所ごとに太さを変えられる線にします",
            Self::Offset => "パスに沿って、間隔をあけた線を並べます",
            Self::Spiral => "パスの端から、向きを保って渦を巻きます",
            Self::Branch => "パスの途中から、別のパスを枝として伸ばします",
            Self::Symmetry => "パスと装飾を、対称の位置にも表示します",
        }
    }
    pub fn make(self) -> Make {
        match self {
            Self::Width => Make::Width(Default::default()),
            Self::Offset => Make::Offset(Default::default()),
            Self::Spiral => Make::Spiral(Default::default()),
            Self::Branch => Make::Branch(Default::default()),
            Self::Symmetry => Make::Symmetry(Default::default()),
        }
    }
}
/// What an edit of the artwork changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    /// All linked copies of the chosen brush.
    Brush,
    /// Only the chosen copy.
    Copy,
    Branch,
}
#[derive(Clone, Debug, PartialEq)]
pub enum OrnamentAction {
    Add(NewOrnament),
    Choose(Option<usize>),
    Edit(DecorEdit),
    Spot(SpotEdit),
    /// Give the artwork of the chosen copy to the brush.
    Push,
    Open(Reach),
    /// Edit a brush of the document, wherever it is used.
    OpenBrush(Id),
    /// End the edit of the artwork. False takes it back.
    Close(bool),
    Anchor(f64, f64),
    Expand,
    Release,
    /// Show or hide the path and its grips.
    Guide,
    Curve(RampKind),
    Shelf(library::Shelf),
    /// Work with this brush, without placing it.
    Pick(library::BrushKey),
    /// Place it along the path, or use it for the chosen ornament.
    Apply(library::BrushKey),
    /// The next brush replaces the one of the chosen ornament.
    Swap,
    Library(library::LibraryAction),
}

/// An open edit of artwork. Its editor takes the place of the one below it.
struct Bench {
    target: BenchTarget,
    below: Editor,
    /// From the artwork to the canvas below.
    to: Affine,
    camera: Camera,
    tool: Tool,
    layers: workspace::Layers,
    /// The artwork that the document shows now.
    shown: Document,
    name: String,
    problem: Option<&'static str>,
    /// The canvas below, seen from the artwork.
    backdrop: Vec<Arc<Batch>>,
}
/// Where the curve editor is on the screen while a stop is pulled.
#[derive(Clone, Copy)]
pub struct CurveBox {
    pub area: Rect,
    pub top: f64,
}
impl CurveBox {
    pub fn place(&self, p: Point) -> Point {
        let r = self.area;
        Point::new(
            (p.x - r.x0) / r.width().max(1.),
            (r.y1 - p.y) / r.height().max(1.) * self.top,
        )
    }
}
pub struct Ornaments {
    pub guide: bool,
    /// The curve that the inspector shows.
    pub curve: Option<RampKind>,
    pub pull: Option<CurveBox>,
    /// The next brush replaces the one of the chosen ornament.
    pub swapping: bool,
    pub shelf: library::Shelf,
    pub picked: Option<library::BrushKey>,
    pub naming: Option<library::Naming>,
    pub library: library::Shelves,
    /// A freehand stroke in progress.
    pub stroke: Vec<Point>,
    benches: Vec<Bench>,
    /// The canvas at the bottom, for the small picture.
    whole: Vec<Arc<Batch>>,
}
impl Default for Ornaments {
    fn default() -> Self {
        Self {
            guide: true,
            curve: None,
            pull: None,
            swapping: false,
            shelf: Default::default(),
            picked: None,
            naming: None,
            library: Default::default(),
            stroke: vec![],
            benches: vec![],
            whole: vec![],
        }
    }
}

impl Studio {
    pub(crate) fn linked_color(&self) -> u32 {
        LINKED[usize::from(self.night())]
    }
    pub(crate) fn single_color(&self) -> u32 {
        SINGLE
    }
    pub(crate) fn ornament_action(&mut self, a: OrnamentAction, cx: &mut Context<Self>) {
        if let OrnamentAction::Library(a) = &a
            && self.brush_dialog(a, cx)
        {
            return;
        }
        self.note = self.run_ornament(a).unwrap_or_else(|e| e)
    }
    /// What to tell when it worked, or why it did not.
    pub(crate) fn run_ornament(&mut self, a: OrnamentAction) -> Result<String, String> {
        use OrnamentAction as A;
        let done = match a {
            A::Add(new) => self.editor.add_decor(new.make()).map(|()| {
                self.tool = Tool::Ornament;
                self.ornaments.swapping = false;
                String::new()
            }),
            A::Choose(layer) => {
                self.editor.choose_decor(layer);
                self.ornaments.swapping = false;
                Ok(String::new())
            }
            A::Edit(edit) => {
                let removes = matches!(edit, DecorEdit::Remove(_));
                self.editor.edit_decor(edit).map(|()| {
                    self.ornaments.swapping &= !removes;
                    String::new()
                })
            }
            A::Spot(edit) => self.editor.edit_spot(edit).map(|()| match edit {
                SpotEdit::Relink => "ブラシと同じ形に戻しました".into(),
                SpotEdit::Reset => "このコピーの変更をすべて取り消しました".into(),
                _ => String::new(),
            }),
            A::Push => self.editor.push_spot().map(|()| {
                "この形をブラシに反映しました   ·   リンクしたコピーも変わりました".into()
            }),
            A::Open(reach) => self.open_bench(reach).map(|()| String::new()),
            A::OpenBrush(id) => self
                .open_target(BenchTarget::Brush(id))
                .map(|()| String::new()),
            A::Close(keep) => {
                self.close_bench(keep);
                Ok(String::new())
            }
            A::Anchor(x, y) => {
                self.editor.place_anchor(x, y);
                Ok(String::new())
            }
            A::Expand => self.editor.expand_decor().map(|n| {
                self.tool = Tool::Select;
                format!("装飾を {n}個の図形に変換しました   ·   元のパスは残っています")
            }),
            A::Release => self
                .editor
                .release_twins()
                .map(|()| "対称の部分を、別々に編集できるパスに分けました".into()),
            A::Guide => {
                self.ornaments.guide = !self.ornaments.guide;
                Ok(String::new())
            }
            A::Curve(kind) => {
                self.ornaments.curve = Some(kind);
                Ok(String::new())
            }
            A::Shelf(shelf) => {
                self.ornaments.shelf = shelf;
                self.ornaments.picked = None;
                Ok(String::new())
            }
            A::Pick(key) => {
                self.ornaments.picked = Some(key);
                Ok(String::new())
            }
            A::Apply(key) => self.apply_brush(key).map(|()| String::new()),
            A::Swap => {
                self.ornaments.swapping = !self.ornaments.swapping;
                Ok(String::new())
            }
            A::Library(a) => return self.change_library(a),
        };
        done.map_err(String::from)
    }
    fn apply_brush(&mut self, key: library::BrushKey) -> Result<(), &'static str> {
        self.ornaments.picked = Some(key);
        let brush = self.brush(key).ok_or("このブラシはもうありません")?;
        self.tool = Tool::Ornament;
        let layer = self.editor.decor_layer();
        match layer.filter(|_| self.ornaments.swapping) {
            Some(k) => self.editor.swap_brush(k, &brush)?,
            None => self.editor.add_brush(&brush)?,
        }
        self.ornaments.swapping = false;
        Ok(())
    }

    // The tool.

    /// Open the tool with the front ornament, so that its grips are there.
    pub(crate) fn enter_ornaments(&mut self) {
        if self.tool == Tool::Ornament && self.editor.decor_layer().is_none() {
            let id = self.editor.decor_id();
            let layers = id.and_then(|id| Some(&self.editor.item(id).decor()?.layers));
            if let Some(k) = layers.and_then(|l| l.iter().rposition(|l| !l.hidden)) {
                self.editor.choose_decor(Some(k))
            }
        }
    }
    /// Grips and copies that a press would take.
    fn over_ornament(&self) -> bool {
        let (q, z) = (self.cursor, self.camera.zoom);
        self.editor.decor_grip_at(q, z).is_some()
            || self.editor.spot_at(q, z).is_some()
            || self.editor.decor_at(q, z).is_some()
    }
    pub(crate) fn press_ornament(&mut self, q: Point, e: &MouseDownEvent) {
        let z = self.camera.zoom;
        let m = e.modifiers;
        self.hover = None;
        if m.shift {
            if let Some(id) = self.shape_at(q) {
                self.editor.select(Some(id), true)
            }
            return;
        }
        if e.click_count >= 2 {
            if let Some(spot) = self.editor.spot_at(q, z) {
                self.editor.choose_spot(Some(spot));
                let reach = if m.alt { Reach::Copy } else { Reach::Brush };
                self.try_bench(reach);
                return;
            }
            if let Some(k) = self.editor.decor_at(q, z) {
                let id = self.editor.decor_id();
                let decor = id.and_then(|id| self.editor.item(id).decor());
                if decor.is_some_and(|d| matches!(d.layers[k].make, Make::Branch(_))) {
                    self.editor.choose_decor(Some(k));
                    self.try_bench(Reach::Branch);
                    return;
                }
            }
        }
        if self.editor.press_decor(q, z).is_some() {
            return;
        }
        let wide = self
            .chosen_layer()
            .is_some_and(|l| matches!(l.make, Make::Width(_)));
        if (wide && self.editor.press_rail(q, z))
            || self.editor.press_spot(q, z)
            || self.editor.press_rail(q, z)
        {
            return;
        }
        if let Some(k) = self.editor.decor_at(q, z) {
            self.editor.choose_decor(Some(k));
            return;
        }
        match self.shape_at(q) {
            Some(id) if !self.editor.selected().contains(&id) => {
                self.editor.select(Some(id), false);
                self.ornaments.swapping = false;
                match self.editor.decor_at(q, z) {
                    Some(k) => self.editor.choose_decor(Some(k)),
                    None => self.enter_ornaments(),
                }
            }
            Some(_) => self.editor.choose_spot(None),
            None if self.editor.spot().is_some() => self.editor.choose_spot(None),
            None => self.editor.select(None, false),
        }
    }
    fn try_bench(&mut self, reach: Reach) {
        if let Err(msg) = self.open_bench(reach) {
            self.note = msg.into()
        }
    }
    pub(crate) fn hover_ornament(&mut self) {
        let q = self.cursor;
        self.hover = if self.over_ornament() {
            None
        } else {
            self.shape_at(q)
        }
    }
    pub(crate) fn chosen_layer(&self) -> Option<&DecorLayer> {
        let k = self.editor.decor_layer()?;
        self.editor
            .item(self.editor.decor_id()?)
            .decor()?
            .layers
            .get(k)
    }
    /// Escape gives up the copy first, then the ornament. False leaves the tool.
    pub(crate) fn leave_ornament(&mut self) -> bool {
        if self.editor.spot().is_some() {
            self.editor.choose_spot(None);
            return true;
        }
        if self.ornaments.swapping {
            self.ornaments.swapping = false;
            return true;
        }
        if self.editor.decor_layer().is_some() {
            self.editor.choose_decor(None);
            return true;
        }
        false
    }
    /// Never the whole path while its ornaments are edited.
    pub(crate) fn delete_ornament(&mut self) {
        if self.editor.remove_spot() {
            return;
        }
        match self.editor.decor_layer() {
            Some(k) => {
                if let Err(msg) = self.editor.edit_decor(DecorEdit::Remove(k)) {
                    self.note = msg.into()
                }
            }
            None => self.note = "消す装飾を選択してください。図形ごと消すには V を押します".into(),
        }
    }
    pub(crate) fn ornament_cursor(&self) -> gpui::CursorStyle {
        use gpui::CursorStyle as C;
        let (q, z) = (self.cursor, self.camera.zoom);
        if self.editor.dragging() {
            return C::ClosedHand;
        }
        if self.editor.decor_grip_at(q, z).is_some() {
            return C::PointingHand;
        }
        if self.editor.spot_at(q, z).is_some() {
            return C::OpenHand;
        }
        if self.adds_here().is_some() {
            return C::Crosshair;
        }
        C::Arrow
    }
    /// Where a press on the path would add a copy or a stop.
    fn adds_here(&self) -> Option<Point> {
        let place = match &self.chosen_layer()?.make {
            Make::Brush(b) => b.mode == BrushMode::Attach,
            Make::Width(_) => true,
            _ => false,
        };
        let id = self.editor.decor_id().filter(|_| place)?;
        let rails = Rail::all(self.editor.eval(id).outline(), false);
        let near = rails.iter().map(|r| {
            let (s, away) = r.nearest(self.cursor);
            (r.sample(s).position, away)
        });
        let (at, away) = near.min_by(|a, b| a.1.total_cmp(&b.1))?;
        (away * self.camera.zoom <= 8.).then_some(at)
    }
    pub(crate) fn ornament_hint(&self) -> &'static str {
        use DecorHandle as H;
        if let Some(h) = self.editor.pulling_decor() {
            return match h {
                H::Start | H::End => "パスに沿って範囲の端を移動   ·   Esc で取り消し",
                H::Size => "離すほど大きくなります   ·   Esc で取り消し",
                H::Turn | H::Angle => "Shift で15°単位   ·   Esc で取り消し",
                H::Offset => "パスからの距離を変更   ·   Esc で取り消し",
                H::Spacing => "コピーの間隔を変更   ·   Esc で取り消し",
                H::Width(..) => {
                    "パスから離すと太くなり、パスに沿って動かすと位置が変わります   ·   Shift で10%単位   ·   Esc で取り消し"
                }
                H::Distance => "平行線の間隔を変更   ·   Esc で取り消し",
                H::Curl(_) => {
                    "渦の大きさと向きを変更   ·   Shift で向きを固定   ·   Esc で取り消し"
                }
                H::Center => "対称の中心を移動   ·   Ctrl で吸着を解除   ·   Esc で取り消し",
                H::Position => "枝の生える位置を変更   ·   Esc で取り消し",
                H::Tip => "枝の大きさと角度を変更   ·   Shift で15°単位   ·   Esc で取り消し",
                H::Spot
                    if self
                        .chosen_layer()
                        .and_then(|l| l.brush())
                        .is_some_and(|b| b.mode == BrushMode::Attach) =>
                {
                    "パスに沿って移動   ·   Shift でパスから離す   ·   Esc で取り消し"
                }
                H::Spot => "このコピーだけを移動   ·   Shift で縦か横に固定   ·   Esc で取り消し",
            };
        }
        if self.editor.selected().is_empty() {
            return "装飾するパスをクリック   ·   Shift＋クリックで追加   ·   Esc で終了";
        }
        if self.ornaments.swapping {
            return "Brushes からクリックで差し替え   ·   Esc で取り消し";
        }
        if self.editor.spot().is_some() {
            return "ドラッグでこのコピーだけを移動   ·   Alt＋ダブルクリックで形を編集   ·   Delete で消す   ·   Esc で選択を外す";
        }
        match self.chosen_layer().map(|l| &l.make) {
            Some(Make::Brush(b)) if b.mode == BrushMode::Attach => {
                "パスをクリックでコピーを追加   ·   ドラッグで移動   ·   ダブルクリックでブラシを編集"
            }
            Some(Make::Brush(_)) => {
                "コピーをクリックで個別に調整   ·   ダブルクリックでブラシを編集   ·   Alt＋ダブルクリックでこのコピーだけ編集"
            }
            Some(Make::Width(_)) => {
                "線をクリックで太さの点を追加   ·   丸をドラッグで太さと位置を変更"
            }
            Some(Make::Branch(_)) => {
                "先端をドラッグで大きさと角度を変更   ·   ダブルクリックで枝を編集"
            }
            Some(Make::Symmetry(_)) => "中心をドラッグで軸を移動   ·   丸をドラッグで角度を変更",
            Some(_) => {
                "丸や四角のハンドルをドラッグで調整   ·   Delete で外す   ·   Esc で選択を外す"
            }
            None => "Ornament か Brushes から装飾を追加   ·   装飾をクリックで選択",
        }
    }

    // The bench.

    pub(crate) fn benched(&self) -> bool {
        !self.ornaments.benches.is_empty()
    }
    /// Changes that are not in the file yet, also below an open bench.
    pub(crate) fn unsaved(&self) -> bool {
        let below = &self.ornaments.benches;
        self.editor.dirty() || below.iter().any(|b| b.below.dirty())
    }
    pub(crate) fn drop_benches(&mut self) {
        self.ornaments.benches.clear();
        self.ornaments.whole.clear()
    }
    pub(crate) fn open_bench(&mut self, reach: Reach) -> Result<(), &'static str> {
        const NONE: &str = "先に、編集する装飾を選択してください";
        let item = self.editor.decor_id().ok_or(NONE)?;
        let layer = self.editor.decor_layer().ok_or(NONE)?;
        let target = match reach {
            Reach::Brush => BenchTarget::Brush(
                self.chosen_layer()
                    .and_then(|l| l.brush())
                    .ok_or(NONE)?
                    .brush,
            ),
            Reach::Copy => {
                let spot = self.editor.spot();
                let spot = spot.ok_or("先に、ブラシのコピーを1つクリックしてください")?;
                BenchTarget::Spot {
                    item,
                    layer,
                    slot: spot.slot,
                }
            }
            Reach::Branch => BenchTarget::Branch { item, layer },
        };
        self.open_target(target)
    }
    fn open_target(&mut self, target: BenchTarget) -> Result<(), &'static str> {
        let name = match target {
            BenchTarget::Brush(id) => self.editor.doc().brushes().get(&id).map(|b| b.name.clone()),
            BenchTarget::Spot { .. } => self
                .chosen_layer()
                .and_then(|l| l.brush())
                .and_then(|b| self.editor.doc().brushes().get(&b.brush))
                .map(|b| b.name.clone()),
            BenchTarget::Branch { .. } => Some("Branch".into()),
        };
        let (child, to) = self.editor.open_bench(target)?;
        let below = std::mem::replace(&mut self.editor, child);
        self.ornaments.benches.push(Bench {
            target,
            to,
            camera: self.goal(),
            tool: self.tool,
            layers: std::mem::take(&mut self.layers),
            shown: self.editor.doc().clone(),
            name: name.unwrap_or_default(),
            problem: None,
            backdrop: vec![],
            below,
        });
        self.clear_view();
        let one = {
            let mut all = self.editor.doc().items().map(|i| i.id);
            all.next().filter(|_| all.next().is_none())
        };
        // One path is ready for its points at once.
        self.tool = match one {
            Some(id) => {
                self.editor.select(Some(id), false);
                Tool::Direct
            }
            None => Tool::Select,
        };
        self.fit(false);
        self.look_below();
        Ok(())
    }
    pub(crate) fn close_bench(&mut self, keep: bool) {
        self.abort();
        self.sync_bench();
        let Some(mut b) = self.ornaments.benches.pop() else {
            return;
        };
        b.below.close_bench(keep);
        self.editor = b.below;
        self.camera = b.camera;
        self.layers = b.layers;
        self.tool = b.tool;
        self.clear_view();
        self.look_below()
    }
    /// Save and export see the document, not the artwork on the bench.
    pub(crate) fn close_benches(&mut self) {
        while self.benched() {
            self.close_bench(true)
        }
    }
    fn clear_view(&mut self) {
        self.glide = None;
        self.target = None;
        self.curve_hover = None;
        self.tension = None;
        self.hover = None;
        self.hot = None;
        self.center = None;
        self.problem = None;
        self.pen = Pen::default();
        self.cache = Default::default()
    }
    /// Show the artwork of this moment in the document, through all benches.
    pub(crate) fn sync_bench(&mut self) {
        let benches = &mut self.ornaments.benches;
        let Some(top) = benches.last() else { return };
        if top.shown == *self.editor.doc() {
            return;
        }
        for k in (0..benches.len()).rev() {
            let (lower, upper) = benches.split_at_mut(k + 1);
            let b = &mut lower[k];
            let child = upper.first().map_or(&self.editor, |u| &u.below);
            b.problem = b.below.show_bench(b.target, child).err();
            b.shown = child.doc().clone()
        }
        self.look_below()
    }
    fn look_below(&mut self) {
        let benches = &mut self.ornaments.benches;
        self.ornaments.whole = benches
            .first()
            .map(|b| b.below.backdrop(Affine::IDENTITY))
            .unwrap_or_default();
        if let Some(b) = benches.last_mut()
            && !matches!(b.target, BenchTarget::Brush(_))
            && b.to.determinant().abs() > 1e-12
        {
            b.backdrop = b.below.backdrop(b.to.inverse())
        }
    }
    /// What is being edited, and the way out.
    pub(crate) fn bench_banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let b = self.ornaments.benches.last()?;
        let (color, title, text) = match b.target {
            BenchTarget::Brush(_) => (
                self.linked_color(),
                format!("Brush: {}", b.name),
                "リンクしたコピーがすべて変わります",
            ),
            BenchTarget::Spot { .. } => (
                self.single_color(),
                format!("This copy: {}", b.name),
                "このコピーだけが変わります",
            ),
            BenchTarget::Branch { .. } => (
                self.ground().accent,
                "Branch".to_string(),
                "この枝だけが変わります",
            ),
        };
        let button = |cx: &mut Context<Self>, name, keep, tip: &'static str| {
            self.text_button(cx, name, Action::Ornament(OrnamentAction::Close(keep)))
                .h(px(26.))
                .bg(rgba(if keep { 0xffffffff } else { 0xffffff30 }))
                .text_color(rgb(if keep { 0x21232a } else { 0xffffff }))
                .tooltip(workspace::tip(tip))
        };
        let (left, right) = self.dock_margins(440.);
        Some(
            div()
                .absolute()
                .top(px(14.))
                .left(px(left as f32))
                .right(px(right as f32))
                .flex()
                .justify_center()
                .child(
                    div()
                        .occlude()
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .pl(px(14.))
                        .pr(px(7.))
                        .h(px(40.))
                        .rounded(px(9.))
                        .shadow_md()
                        .bg(rgb(if color == LINKED[1] { LINKED[0] } else { color }))
                        .text_color(rgb(0xffffff))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(div().text_size(px(12.)).child(b.problem.unwrap_or(text)))
                        .child(button(cx, "Cancel", false, "編集前の形に戻します"))
                        .child(button(cx, "Done", true, "編集を終えて戻ります\nCtrl Enter")),
                ),
        )
    }
    /// The brush whose anchor point can be moved now.
    pub(crate) fn benched_brush(&self) -> bool {
        let top = self.ornaments.benches.last();
        top.is_some_and(|b| matches!(b.target, BenchTarget::Brush(_)))
    }
    pub(crate) fn over_anchor(&self) -> bool {
        self.benched_brush()
            && matches!(self.tool, Tool::Select | Tool::Direct)
            && !self.editor.dragging()
            && self.pointing()
            && self
                .editor
                .brush_anchor()
                .is_some_and(|a| a.distance(self.cursor) * self.camera.zoom <= 9.)
    }
    pub(crate) fn press_brush_anchor(&mut self, q: Point) -> bool {
        self.benched_brush()
            && matches!(self.tool, Tool::Select | Tool::Direct)
            && self.editor.press_anchor(q, self.camera.zoom)
    }

    // Drawing.

    /// The document around the artwork, behind everything else.
    pub(crate) fn draw_backdrop(&self, w: &mut Window, map: impl Fn(Point) -> Point + Copy) {
        let Some(b) = self.ornaments.benches.last() else {
            return;
        };
        for a in &b.backdrop {
            if let Some(area) = paint::build(&a.path, map, None) {
                w.paint_path(area, rgba((a.color << 8) | (a.alpha * 46.) as u32))
            }
        }
        if let Some(at) = self.editor.brush_anchor().filter(|_| self.benched_brush()) {
            // The path runs through the anchor point to the right.
            let p = map(at);
            let (y, a, b) = (p.y, self.view.x0, self.view.x1);
            let mut line = BezPath::new();
            let mut x = a;
            while x < b {
                line.move_to((x, y));
                line.line_to(((x + 7.).min(b), y));
                x += 13.
            }
            paint::path(w, &line, |p| p, Some(1.2), self.linked_color())
        }
    }
    /// Where the whole canvas is shown small while artwork is on the bench.
    pub(crate) fn inset(&self) -> Option<Rect> {
        let free = self.free();
        // Smaller where panels leave less room, and below the name of the bench.
        let (width, height, top) = if free.width() < 760. {
            (150., 104., 64.)
        } else {
            (230., 160., 14.)
        };
        let room = free.width() >= width * 2.6 && free.height() >= height * 2.4 + top;
        let at = (free.x1 - width - 14., free.y0 + top);
        (self.benched() && room).then(|| Rect::from_origin_size(at, (width, height)))
    }
    /// The anchor point of the brush, and a small picture of the whole canvas.
    pub(crate) fn draw_bench(&self, w: &mut Window, cx: &mut App) {
        if !self.benched() || self.variations.is_some() {
            return;
        }
        let map = |p| self.view.center() + self.camera.screen(p).to_vec2();
        if let Some(at) = self.editor.brush_anchor().filter(|_| self.benched_brush()) {
            let p = map(at);
            let near = self.editor.dragging_anchor() || self.over_anchor();
            let color = self.linked_color();
            let r = if near { 13. } else { 11. };
            let mut cross = BezPath::new();
            for v in [Vec2::new(r, 0.), Vec2::new(0., r)] {
                cross.move_to(p - v);
                cross.line_to(p + v)
            }
            paint::path(w, &cross, |p| p, Some(4.5), 0xffffff);
            paint::path(w, &cross, |p| p, Some(2.), color);
            paint::marker_sized(w, p, if near { 13. } else { 10. }, near, color);
            if near {
                let text = "Anchor point".to_string();
                paint::flag(w, cx, p + Vec2::new(14., 12.), text, color)
            }
        }
        let first = &self.ornaments.benches[0].below;
        let Some(r) = first.curve_id().map(|id| first.eval(id).extent()) else {
            return;
        };
        let Some(area) = self.inset() else { return };
        let t = self.ground();
        let b = paint::bounds(area);
        w.paint_quad(fill(b, rgb(0xffffff)).corner_radii(px(8.)));
        let zoom = ((area.width() - 24.) / r.width().max(1e-6))
            .min((area.height() - 24.) / r.height().max(1e-6));
        let small = |p: Point| area.center() + (p - r.center()) * zoom;
        w.with_content_mask(Some(ContentMask { bounds: b }), |w| {
            for a in &self.ornaments.whole {
                if a.bounds.overlaps(r.inflate(20. / zoom, 20. / zoom))
                    && let Some(mesh) = paint::build(&a.path, small, None)
                {
                    w.paint_path(mesh, rgba((a.color << 8) | (a.alpha * 255.) as u32))
                }
            }
        });
        w.paint_quad(outline(b, rgb(t.edge), BorderStyle::Solid).corner_radii(px(8.)));
    }
    /// Grips of the chosen ornament, and what the pointer would take.
    pub(crate) fn draw_ornament(
        &self,
        w: &mut Window,
        cx: &mut App,
        map: impl Fn(Point) -> Point + Copy,
    ) {
        let (ed, z, theme) = (&self.editor, self.camera.zoom, self.ground());
        if !self.ornaments.guide && !ed.dragging() {
            return;
        }
        for &id in ed.selected() {
            if !ed.item(id).kind.frame() {
                paint::path(w, ed.eval(id).outline(), map, Some(1.35), theme.accent)
            }
        }
        let Some(id) = ed.decor_id() else { return };
        let idle = !ed.dragging() && self.pointing();
        let layer = ed.decor_layer();
        // Axes of all symmetries, the chosen one stronger.
        for (k, at, ways) in ed.decor_axes() {
            let on = layer == Some(k);
            let long = self.view.width() + self.view.height();
            let p = map(at);
            for v in ways {
                let mut line = BezPath::new();
                line.move_to(p - v * long);
                line.line_to(p + v * long);
                let color = if on { 0xef408c } else { theme.muted };
                paint::path(w, &line, |p| p, Some(if on { 1.5 } else { 1. }), color)
            }
        }
        let shown = ed.eval(id).decorated();
        if let Some(d) = shown {
            let chosen = ed.spot();
            // Each linked copy has a dot at its anchor point, changed ones stand out.
            let brush = layer.filter(|_| self.chosen_layer().is_some_and(|l| l.brush().is_some()));
            let own = d.spots.iter().filter(|s| Some(s.layer) == brush);
            for s in own.take(600) {
                let p = map(s.anchor);
                if !self.view.contains(p) {
                    continue;
                }
                let color = if s.edited {
                    self.single_color()
                } else {
                    self.linked_color()
                };
                let size = if s.edited { 8. } else { 6. };
                let area = paint::bounds(Rect::from_center_size(p, (size, size)));
                if s.hidden {
                    w.paint_quad(outline(area, rgb(color), BorderStyle::Solid).corner_radii(px(5.)))
                } else {
                    w.paint_quad(fill(area, rgb(color)).corner_radii(px(5.)))
                }
            }
            let mut trace = |spot: (usize, u32, usize), color, width| {
                for p in &d.pieces {
                    if (p.layer, p.twin) == (spot.0, spot.2) && p.slot == Some(spot.1) {
                        paint::path(w, &p.path, map, Some(width + 2.), 0xffffff);
                        paint::path(w, &p.path, map, Some(width), color)
                    }
                }
            };
            if let Some(s) = chosen {
                trace((s.layer, s.slot, s.twin), self.single_color(), 2.)
            }
            if idle
                && ed.decor_grip_at(self.cursor, z).is_none()
                && let Some(spot) = ed.spot_at(self.cursor, z)
                && chosen.is_none_or(|s| (s.layer, s.slot, s.twin) != spot)
            {
                trace(spot, theme.accent, 1.5)
            }
        }
        if idle
            && ed.decor_grip_at(self.cursor, z).is_none()
            && ed.spot_at(self.cursor, z).is_none()
            && let Some(p) = self.adds_here()
        {
            paint::marker_sized(w, map(p), 11., false, 0xef408c)
        }
        let hot = if ed.dragging() {
            ed.pulling_decor()
        } else {
            let grip = idle.then(|| ed.decor_grip_at(self.cursor, z)).flatten();
            grip.map(|g| g.handle)
        };
        let color = if ed.spot().is_some() {
            self.single_color()
        } else {
            theme.accent
        };
        for g in ed.decor_grips(z) {
            use DecorHandle as H;
            let p = map(g.at);
            let on = hot == Some(g.handle);
            let mut line = BezPath::new();
            line.move_to(map(g.from));
            line.line_to(p);
            if g.from != g.at {
                paint::path(w, &line, |p| p, Some(if on { 1.8 } else { 1.1 }), color)
            }
            match g.handle {
                H::Start | H::End => paint::marker(w, p, false, on, 0xef408c),
                H::Center | H::Angle => {
                    paint::marker_sized(w, p, if on { 15. } else { 12. }, on, 0xef408c)
                }
                H::Size | H::Tip | H::Distance | H::Position => {
                    paint::marker(w, p, false, on, color)
                }
                H::Offset | H::Spacing => paint::ring(w, p, if on { 14. } else { 9.5 }),
                H::Turn | H::Width(..) | H::Curl(_) | H::Spot => {
                    paint::marker_sized(w, p, if on { 14. } else { 11. }, on, color)
                }
            }
            if on && let Some(text) = self.grip_text(g.handle) {
                if ed.dragging() {
                    paint::tag(w, cx, p + Vec2::new(14., -32.), text)
                } else {
                    let name = text.split("  ").next().unwrap_or_default().to_string();
                    paint::flag(w, cx, p + Vec2::new(12., -30.), name, color)
                }
            }
        }
    }
    /// The name of a grip and its number.
    fn grip_text(&self, h: DecorHandle) -> Option<String> {
        use DecorHandle as H;
        let l = self.chosen_layer()?;
        let number = |p: DecorParam| {
            let v = l.get(p)?;
            Some(format!(
                "{}  {}",
                p.name(),
                shown(v, p.relative(), p.degrees())
            ))
        };
        if let Some(e) = self.editor.spot_edit()
            && self.editor.spot().is_some()
        {
            let p = match h {
                H::Size => SpotParam::ScaleX,
                H::Turn => SpotParam::Turn,
                _ => return None,
            };
            let v = e.get(p);
            return Some(format!(
                "{}  {}",
                p.name(),
                shown(v, p.relative(), !p.relative())
            ));
        }
        match h {
            H::Start => number(DecorParam::Start).or_else(|| number(DecorParam::Position)),
            H::End => number(DecorParam::End),
            H::Size => number(DecorParam::Size),
            H::Turn => number(DecorParam::Rotation),
            H::Offset => number(DecorParam::Offset),
            H::Spacing => number(DecorParam::Spacing),
            H::Distance => number(DecorParam::Distance),
            H::Curl(k) => number(DecorParam::Radius(k)),
            H::Angle => number(DecorParam::Angle),
            H::Position => number(DecorParam::Position),
            H::Tip => number(DecorParam::Angle),
            H::Width(j, right) => {
                let kind = if right {
                    RampKind::Right
                } else {
                    RampKind::Left
                };
                let v = l.ramp(kind)?.stops.get(j)?.v * l.get(DecorParam::Width)?;
                Some(format!("Width  {}", shown(v, false, false)))
            }
            H::Center => Some("Center".into()),
            H::Spot => None,
        }
    }

    // Freehand.

    pub(crate) fn finish_stroke(&mut self) {
        let stroke = std::mem::take(&mut self.ornaments.stroke);
        let short = stroke.len() < 3;
        if self
            .editor
            .add_freehand(&stroke, self.camera.zoom)
            .is_none()
            && !short
        {
            self.note = "線が短すぎます   ·   もう少し長くドラッグしてください".into()
        }
    }
    pub(crate) fn draw_stroke(&self, w: &mut Window, map: impl Fn(Point) -> Point + Copy) {
        let mut line = BezPath::new();
        for (k, &p) in self.ornaments.stroke.iter().enumerate() {
            if k == 0 {
                line.move_to(p)
            } else {
                line.line_to(p)
            }
        }
        if line.elements().len() > 1 {
            paint::path(w, &line, map, Some(2.), self.ground().accent)
        }
        // The last stroke as the curves it became.
        for &id in self.editor.selected() {
            if self.ornaments.stroke.is_empty() && !self.editor.item(id).kind.frame() {
                let data = &self.editor.eval(id).path;
                paint::path(w, data, map, Some(1.35), self.ground().accent);
                for h in curve_handles(data).iter().filter(|h| h.origin.is_none()) {
                    paint::marker(w, map(h.at), false, false, self.ground().accent)
                }
            }
        }
    }
}
/// A number with its unit, as short as possible.
pub(crate) fn shown(v: f64, relative: bool, degrees: bool) -> String {
    let v = if degrees && v > 180. { v - 360. } else { v };
    let (v, unit) = match (relative, degrees) {
        (true, _) => (v * 100., "%"),
        (_, true) => (v, "°"),
        _ => (v, ""),
    };
    let text = if v.abs() >= 100. || relative {
        format!("{v:.0}")
    } else {
        let text = format!("{v:.1}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    let text = if text == "-0" { "0".into() } else { text };
    format!("{text}{unit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short_and_have_a_unit() {
        assert_eq!(shown(0.25, true, false), "25%");
        assert_eq!(shown(-0.001, false, false), "0");
        assert_eq!(shown(12.5, false, false), "12.5");
        assert_eq!(shown(270., false, true), "-90°");
        assert_eq!(shown(1234.4, false, false), "1234");
    }
    #[test]
    fn the_curve_box_turns_places_into_values() {
        let b = CurveBox {
            area: Rect::new(10., 10., 110., 60.),
            top: 2.,
        };
        assert_eq!(b.place(Point::new(10., 60.)), Point::ZERO);
        assert_eq!(b.place(Point::new(60., 35.)), Point::new(0.5, 1.));
        assert_eq!(b.place(Point::new(110., 10.)), Point::new(1., 2.));
    }
}

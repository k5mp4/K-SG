#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod cursors;
mod files;
mod icons;
#[cfg(windows)]
mod ime;
#[cfg(not(windows))]
mod ime {
    pub fn cancel() {}
}
#[cfg(test)]
mod interaction_tests;
mod letters;
mod library;
mod lift;
mod measure;
mod menus;
mod names;
mod ornament_panel;
mod ornaments;
mod paint;
mod panels;
mod parts;
mod relations;
mod review;
mod ui;
mod variations;
mod workspace;

use gpui::{
    App, Application, Bounds, Context, FocusHandle, KeyDownEvent, Modifiers, ModifiersChangedEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, ScrollWheelEvent,
    TitlebarOptions, Window, WindowBounds, WindowOptions, prelude::*, px, size,
};
use k_sg_core::*;
use std::{path::PathBuf, time::Instant};

const LEFT: f64 = 218.;
const RIGHT: f64 = 264.;
const TOP: f64 = 54.;
const BOTTOM: f64 = 30.;
/// Seconds in which the view covers most of the way to its goal.
const GLIDE: f64 = 0.055;
/// One step of the range of proportional editing.
const RANGE: f64 = 1.15;
const PINNING: &str = "4つの点をドラッグして変形   ·   Shift で対称な台形   ·   Esc で終了";
fn pt(p: gpui::Point<Pixels>) -> Point {
    Point::new(f32::from(p.x) as f64, f32::from(p.y) as f64)
}
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Direct,
    Pen,
    Star,
    Flower,
    Burst,
    Pinwheel,
    Frame,
    Rect,
    Ellipse,
    Radial,
    Super,
    Pan,
    Build,
    Pivot,
    Serif,
    Width,
    Text,
    Ornament,
    Pencil,
}
/// What a typed color is for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Paint {
    Item(Channel),
    /// An ornament of the selected path.
    Layer(usize),
    /// The chosen copy of a brush.
    Copy,
}
impl Tool {
    fn name(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Direct => "Direct selection",
            Self::Pen => "Pen",
            Self::Star => "Star",
            Self::Flower => "Flower",
            Self::Burst => "Burst",
            Self::Pinwheel => "Pinwheel",
            Self::Frame => "Frame",
            Self::Rect => "Rectangle",
            Self::Ellipse => "Ellipse",
            Self::Radial => "Radial",
            Self::Super => "Superellipse",
            Self::Pan => "Hand",
            Self::Build => "Shape builder",
            Self::Pivot => "Pivot rotate",
            Self::Serif => "Serif",
            Self::Width => "Width",
            Self::Text => "Text",
            Self::Ornament => "Ornament",
            Self::Pencil => "Pencil",
        }
    }
    fn shape(self) -> Option<Kind> {
        match self {
            Self::Frame => Some(Kind::Frame { clip: true }),
            Self::Rect => Some(Kind::Rectangle { radius: 0. }),
            Self::Ellipse => Some(Kind::Ellipse),
            Self::Radial => Some(Kind::Radial(Radial::default())),
            Self::Star | Self::Flower | Self::Burst | Self::Pinwheel => {
                let (count, inner, roundness, twist, outer_tension, inner_tension) = match self {
                    Self::Star => (5, 0.42, 0., 0., 0.8, 0.4),
                    Self::Flower => (7, 0.51, 1., 0., 0.54, 0.99),
                    Self::Burst => (21, 0.62, 0., 0., 0.9, 0.2),
                    _ => (12, 0.32, 0.63, 0.84, 0.95, 0.28),
                };
                Some(Kind::Radial(Radial {
                    count,
                    inner,
                    roundness,
                    twist,
                    outer_tension,
                    inner_tension,
                    ..Radial::default()
                }))
            }
            Self::Super => Some(Kind::Superellipse(4.)),
            _ => None,
        }
    }
}
#[derive(Clone)]
enum Action {
    Tool(Tool),
    Mode(SelectionMode),
    Edit(Command),
    Collapse(Id),
    Corners(Option<u32>),
    Visibility(Id),
    Palette,
    EndPen(bool),
    New,
    Open,
    Save(bool),
    Export(bool),
    ExportAll,
    CopySvg,
    Undo,
    Redo,
    Copy,
    Paste,
    Grid,
    Variations,
    Snap,
    Theme,
    Zoom(f64),
    Fit(bool),
    Rename,
    JoinPaths,
    Smart,
    Curvature,
    Continuity,
    LockG2,
    Symmetry,
    NextSymmetry,
    /// Mirror the selection, upside down if true.
    Flip(bool),
    Arrange(Arrange),
    Group,
    Ungroup,
    Mask,
    ReleaseMask,
    Metaball,
    ReleaseMetaball,
    ExpandMetaball,
    /// Circular joins of a metaball, or those of a squircle.
    Squircle(bool),
    Blend,
    ReleaseBlend,
    ExpandBlend,
    SpreadBlend,
    GroupVisibility(Id),
    Part(parts::PartAction),
    Effect(EffectEdit),
    /// Show or hide the effects to choose from.
    AddEffect,
    /// Pull the pins of one effect on the canvas, or stop.
    Pins(Option<usize>),
    /// The same for the last pins, which are added if there are none.
    CornerPin,
    /// Give the chosen sides this ending, and those chosen next.
    SerifStyle(SerifStyle),
    CurlMode(CurlMode),
    SwapSerif,
    FlipSerif,
    RemoveSerif,
    AddWidthStop,
    RemoveWidthStop,
    RemoveWidthRegion,
    ResetWidthRegion,
    Proportional,
    ProportionalMode(ProportionalMode),
    /// Multiply the range of proportional editing, or go back to automatic.
    Range(Option<f64>),
    /// Add anchors at tips, preferably on the segment under the pointer.
    Tips(Option<usize>),
    /// Turn the handle under the pointer, or the paired one, to match the base.
    Align(Relation, Option<CurveTarget>),
    Divide,
    Outline,
    Simplify,
    Hex(Paint),
    Boolean(Channel, Option<Operation>),
    /// What the selected anchors keep.
    Anchor(AnchorKind),
    Balance,
    Harmonize,
    /// Cut the contour at the selected anchor.
    OpenPath,
    Inspect,
    CloseReport,
    /// Show or hide extremes and inflections of the last inspection.
    Guides,
    Problem(ProblemStep),
    Edits(EditsStep),
    /// Keep turned crossings smooth, or let them bend.
    SmoothTurn(bool),
    /// Make the shape symmetric. The canvas asks for the side to keep.
    Shape(SymmetryKind),
    ReleaseSymmetry,
    /// Relate the selection, or take the relation away again.
    Relate(RelationKind),
    Strength(Id, Strength),
    Unrelate(Id),
    /// Let the selection join a relation, or leave it.
    Join(Id),
    /// Let one shape leave a relation.
    TakeOut(Id, Id),
    /// Select what a relation connects.
    RelationShapes(Id),
    Letters(letters::LetterStep),
    Ornament(ornaments::OrnamentAction),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum ProblemStep {
    Show(usize),
    Next,
    Fix(usize),
    Keep(usize),
}
/// What to do with the edits of points on a shape that has numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
enum EditsStep {
    Reset,
    Discard,
    MakePath,
}
struct NumberInput {
    field: Field,
    percent: bool,
    text: String,
}
impl NumberInput {
    fn value(&self) -> Option<f64> {
        let value = self.text.parse::<f64>().ok()?;
        value
            .is_finite()
            .then_some(if self.percent { value / 100. } else { value })
    }
}

/// Coordinates remain relative to the window during native pointer capture,
/// including negative x and values beyond the right edge.
struct Scrub {
    last_x: f64,
    step: f64,
    delta: f64,
}
impl Scrub {
    fn new(x: f64, step: f64) -> Self {
        Self {
            last_x: x,
            step,
            delta: 0.,
        }
    }
    fn advance(&mut self, x: f64, fast: bool) -> Point {
        self.delta += (x - self.last_x) * self.step * if fast { 5. } else { 1. };
        self.last_x = x;
        Point::new(self.delta, 0.)
    }
}

struct Studio {
    probe: Option<measure::Probe>,
    review: Option<review::Review>,
    editor: Editor,
    camera: Camera,
    /// Where the view is heading, and the time of the last step.
    glide: Option<(Camera, Instant)>,
    tool: Tool,
    focus: FocusHandle,
    space: bool,
    grid: bool,
    variations: Option<variations::Workspace>,
    dark: bool,
    view: Rect,
    pan: Option<(Point, Camera)>,
    scrub: Option<Scrub>,
    /// Press on a numeric relation badge, until it turns into a scrub drag or click-to-type.
    badge_scrub: Option<(Id, f64, f64)>,
    cursor: Point,
    /// The system pointer shows what a press on the canvas would do.
    steering: bool,
    names: names::Names,
    hover: Option<Id>,
    hot: Option<Handle>,
    note: String,
    file: Option<PathBuf>,
    title: String,
    rename: Option<letters::Entry>,
    number: Option<NumberInput>,
    hex: Option<(Paint, String)>,
    comb: bool,
    diagnostics: bool,
    /// Whether the effects to choose from are shown, or hidden where nothing is
    /// in use yet.
    adding: bool,
    layers: workspace::Layers,
    pictures: parts::Pictures,
    carried: Option<parts::Carried>,
    lift: Option<lift::Lift>,
    palette: bool,
    pen: Pen,
    target: Option<CurveTarget>,
    curve_hover: Option<CurveTarget>,
    /// The curve that shows the line between its handles.
    tension: Option<usize>,
    /// The chosen line in the list of problems.
    problem: Option<usize>,
    /// Marks of an inspection that are not problems.
    guides: bool,
    /// A Shift press on a handle, until it turns into a drag.
    pairing: Option<(CurveTarget, Point)>,
    /// The next click on the canvas makes the shape symmetric like this.
    shaping: Option<SymmetryKind>,
    /// Crossing that the pivot tool turns artwork around.
    center: Option<Point>,
    letters: letters::Letters,
    ornaments: ornaments::Ornaments,
    menus: menus::Menus,
    panels: panels::Panels,
    inspector: gpui::ScrollHandle,
    cache: paint::Cache,
    close_ok: bool,
    initial: bool,
}
/// Keys that start a transform in the Direct and Serif tools.
fn transform_key(key: &str) -> Option<Transform> {
    match key {
        "g" => Some(Transform::Grab),
        "s" => Some(Transform::Stretch),
        "r" => Some(Transform::Rotate),
        _ => None,
    }
}
impl Studio {
    fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(w);
        let mut editor = Editor::new(Document::sample());
        editor.smart = true;
        editor.mirror = true;
        editor.select(Some(3), false);
        #[cfg(windows)]
        if w.is_window_active() {
            ime::install();
            cursors::install();
        }
        cx.observe_window_activation(w, |s, w, cx| {
            #[cfg(windows)]
            if w.is_window_active() {
                ime::install();
                cursors::install();
            }
            if !w.is_window_active() && !s.scripted() {
                s.space = false;
                s.letters.selecting = false;
                // Come back to the same place, for example with a copied text.
                if s.editor.typing().is_some() {
                    return;
                }
                s.pen.release();
                s.abort();
                cx.notify()
            }
        })
        .detach();
        Self {
            probe: measure::Probe::from_args(),
            review: None,
            editor,
            camera: Camera::default(),
            glide: None,
            tool: Tool::Select,
            focus,
            space: false,
            grid: true,
            variations: None,
            dark: false,
            view: Rect::ZERO,
            pan: None,
            scrub: None,
            badge_scrub: None,
            cursor: Point::ZERO,
            steering: false,
            names: Default::default(),
            hover: None,
            hot: None,
            note: String::new(),
            file: None,
            title: "Symbol studies".into(),
            rename: None,
            number: None,
            hex: None,
            comb: false,
            diagnostics: true,
            adding: false,
            layers: Default::default(),
            pictures: Default::default(),
            carried: None,
            lift: None,
            palette: true,
            pen: Pen::default(),
            target: None,
            curve_hover: None,
            tension: None,
            problem: None,
            guides: true,
            pairing: None,
            shaping: None,
            center: None,
            letters: Default::default(),
            ornaments: Default::default(),
            menus: Default::default(),
            panels: Default::default(),
            inspector: Default::default(),
            cache: Default::default(),
            close_ok: false,
            initial: true,
        }
    }
    fn abort(&mut self) {
        self.menus.close();
        self.letters.selecting = false;
        self.names = Default::default();
        self.editor.cancel();
        self.ornaments.pull = None;
        self.ornaments.stroke.clear();
        self.ornaments.naming = None;
        self.carried = None;
        self.lift = None;
        self.leave_panel();
        self.pairing = None;
        self.shaping = None;
        if let Some((_, camera)) = self.pan.take() {
            self.camera = camera
        }
        self.scrub = None;
        self.badge_scrub = None;
        self.hex = None;
        self.number = None;
        self.rename = None;
        self.hot = None;
        self.curve_hover = None;
        self.tension = None;
        self.hover = None;
    }
    /// The view after any motion in progress.
    fn goal(&self) -> Camera {
        self.glide.map_or(self.camera, |g| g.0)
    }
    fn glide_to(&mut self, goal: Camera) {
        let last = self.glide.map_or_else(Instant::now, |g| g.1);
        self.glide = Some((goal, last))
    }
    fn fit_smoothly(&mut self, selection: bool) {
        let now = self.camera;
        self.fit(selection);
        let goal = std::mem::replace(&mut self.camera, now);
        self.glide_to(goal)
    }
    /// Follow elapsed time, so the motion is equally fast at any frame rate.
    fn step_glide(&mut self) {
        let Some((goal, last)) = self.glide else {
            return;
        };
        let now = Instant::now();
        let dt = (now - last).as_secs_f64().min(0.05);
        let pointer = self.camera.screen(self.cursor);
        self.camera = self.camera.toward(goal, 1. - (-dt / GLIDE).exp());
        self.glide = Some((goal, now));
        if self.camera.reached(goal) {
            self.camera = goal;
            self.glide = None
        }
        self.cursor = self.camera.world(pointer)
    }
    /// The base handle, and those that would turn to match it.
    fn handle_pair(&self, hover: Option<CurveTarget>) -> Option<(CurveTarget, Vec<CurveTarget>)> {
        let selected = self.editor.selected_handles();
        let base = *selected.first().filter(|_| self.tool == Tool::Direct)?;
        let hover =
            hover.filter(|t| matches!(t, CurveTarget::Control(..)) && !selected.contains(t));
        Some((base, hover.map_or(selected[1..].to_vec(), |t| vec![t])))
    }
    /// Move, stretch or rotate the selection, or else the handle under the pointer.
    fn begin_transform(&mut self, kind: Transform) {
        let hover = self.curve_hover;
        self.abort();
        self.target = None;
        if self.editor.selected_handles().is_empty()
            && self.editor.anchors().is_empty()
            && let Some(t @ CurveTarget::Control(..)) = hover
        {
            self.editor.select_handles(vec![t])
        }
        self.note.clear();
        let (at, z) = (self.cursor, self.camera.zoom);
        let started = if self.tool == Tool::Serif {
            self.editor.begin_serif_transform(kind, at, z)
        } else {
            self.editor.begin_transform(kind, at, z)
        };
        if let Err(msg) = started {
            self.note = msg.into()
        }
    }
    /// Slant the chosen sides in the Serif tool, whatever R would turn.
    fn begin_tilt(&mut self) {
        self.note.clear();
        let (at, z) = (self.cursor, self.camera.zoom);
        if let Err(msg) = self.editor.begin_serif_tilt(at, z) {
            self.note = msg.into()
        }
    }
    fn cancel_transform(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.shaping.is_some() && !self.scripted() {
            self.shaping = None;
            cx.notify()
        }
        if self.editor.transforming().is_some() && !self.scripted() {
            self.editor.cancel();
            cx.notify()
        }
    }
    fn fit(&mut self, selection: bool) {
        self.glide = None;
        if let Some(r) = self.editor.artwork_bounds(selection) {
            let mut room = self.room();
            room.y1 -= if self.palette { 102. } else { 58. };
            // The small picture of the canvas stays beside the artwork.
            if let Some(b) = self.inset() {
                room.x1 = room.x1.min(b.x0)
            }
            self.camera
                .fit(r, Vec2::new(room.width() + 36., room.height() + 24.));
            if self.benched() {
                // Room for handles, and for the surroundings of the artwork.
                self.camera.zoom *= 0.62
            }
            self.camera.center -= (room.center() - self.view.center()) / self.camera.zoom;
        }
    }
    /// Bring one place of the last inspection into view.
    fn show_problem(&mut self, k: usize) {
        let Some(at) = self.editor.report().flatten().and_then(|r| {
            let p = r.problems.get(k)?;
            Some(p.at)
        }) else {
            return;
        };
        self.problem = Some(k);
        let Some(r) = self.editor.curve_id().map(|id| self.editor.eval(id).rect) else {
            return;
        };
        // Close enough to see the place, but with its surroundings.
        let size = r.width().max(r.height()).max(1e-6) * 0.4;
        let free = self.free();
        let close = free.width().min(free.height()) / size;
        let mut goal = self.goal();
        goal.zoom = goal.zoom.max(close).clamp(0.01, 256.);
        goal.center = at - (free.center() - self.view.center()) / goal.zoom;
        self.glide_to(goal)
    }
    fn problem_step(&mut self, step: ProblemStep) -> Result<(), &'static str> {
        let k = match step {
            ProblemStep::Show(k) => k,
            ProblemStep::Next => {
                let report = self.editor.report().flatten();
                let open: Vec<_> = report
                    .map(|r| (0..r.problems.len()).filter(|&k| !r.problems[k].kept))
                    .into_iter()
                    .flatten()
                    .collect();
                let after = |k: &&usize| self.problem.is_none_or(|now| **k > now);
                *open
                    .iter()
                    .find(after)
                    .or(open.first())
                    .ok_or("残っている問題はありません")?
            }
            ProblemStep::Fix(k) => {
                self.editor.fix_problem(k)?;
                self.problem = None;
                self.note = "この場所を直しました".into();
                return Ok(());
            }
            ProblemStep::Keep(k) => {
                self.editor.keep_problem(k)?;
                self.problem = Some(k);
                return Ok(());
            }
        };
        self.show_problem(k);
        Ok(())
    }
    /// The curve whose line lies under the pointer.
    fn tunni_at(&self, q: Point) -> Option<usize> {
        let t = self.shown_tunni()?;
        let z = self.camera.zoom;
        let grip = matches!(
            self.editor.curve_at(q, z),
            Some(CurveTarget::Anchor(_) | CurveTarget::Control(..))
        );
        (!grip && t.distance(q) * z <= 5.).then_some(t.index)
    }
    /// The line to draw. None on flat curves, where it would cover the outline.
    fn shown_tunni(&self) -> Option<Tunni> {
        let t = self.editor.tunni(self.tension?)?;
        let [a, b] = [0, 1].map(|k| t.tips[k] - t.ends[k]);
        let gap = (a + b).hypot() / 8. * self.camera.zoom;
        let length = t.tips[0].distance(t.tips[1]) * self.camera.zoom;
        let pulled = self.editor.pulling_tunni() == Some(t.index);
        (pulled || (gap >= 9. && length >= 20.)).then_some(t)
    }
    /// Keep showing the line while the pointer moves from the curve to it.
    fn follow_tension(&mut self, alt: bool) {
        let (q, z) = (self.cursor, self.camera.zoom);
        self.tension = match self.curve_hover {
            _ if alt => None,
            Some(CurveTarget::Segment(i, _)) => Some(i),
            _ => self
                .tension
                .filter(|&i| self.editor.tunni(i).is_some_and(|t| t.near(q, 12. / z))),
        };
        // The line lies above the curve and the fill, but below the handles.
        if self.tunni_at(q).is_some() {
            self.curve_hover = None
        }
    }
    fn finish_pen(&mut self, closed: bool) -> bool {
        if self.pen.nodes().len() < 2 {
            self.note = "点を2つ以上置いてください".into();
            return false;
        }
        if closed && !self.pen.can_close() {
            self.note =
                "閉じるには3つ目の点を追加してください。線にするなら Enter を押します".into();
            return false;
        }
        if self.editor.add_path(&self.pen, closed).is_none() {
            self.note = "パスを作れません   ·   最後の点を動かすか、Esc を押してください".into();
            return false;
        }
        self.pen = Pen::default();
        self.tool = Tool::Direct;
        self.target = None;
        self.curve_hover = None;
        self.note.clear();
        true
    }
    fn act(&mut self, a: Action, w: &mut Window, cx: &mut Context<Self>) {
        self.settle_rename();
        // Files contain the document, never only the artwork of a brush.
        if matches!(
            a,
            Action::New
                | Action::Open
                | Action::Save(_)
                | Action::Export(_)
                | Action::ExportAll
                | Action::Variations
        ) {
            self.close_benches()
        }
        if self.tool == Tool::Pen {
            let handled = match a {
                Action::Undo => self.pen.undo(),
                Action::Redo => self.pen.redo(),
                Action::EndPen(close) => {
                    self.finish_pen(close);
                    true
                }
                _ => false,
            };
            if handled {
                cx.notify();
                return;
            }
            if matches!(
                a,
                Action::Tool(_)
                    | Action::Mode(_)
                    | Action::Save(_)
                    | Action::Export(_)
                    | Action::ExportAll
                    | Action::CopySvg
                    | Action::New
                    | Action::Open
                    | Action::Edit(_)
                    | Action::Outline
                    | Action::Flip(_)
                    | Action::Arrange(_)
                    | Action::Group
                    | Action::Ungroup
                    | Action::Mask
                    | Action::ReleaseMask
                    | Action::Metaball
                    | Action::ReleaseMetaball
                    | Action::ExpandMetaball
                    | Action::Blend
                    | Action::ReleaseBlend
                    | Action::ExpandBlend
                    | Action::SpreadBlend
                    | Action::GroupVisibility(_)
                    | Action::Part(_)
                    | Action::Effect(_)
                    | Action::CornerPin
                    | Action::SerifStyle(_)
                    | Action::CurlMode(_)
                    | Action::SwapSerif
                    | Action::FlipSerif
                    | Action::RemoveSerif
                    | Action::AddWidthStop
                    | Action::RemoveWidthStop
                    | Action::RemoveWidthRegion
                    | Action::ResetWidthRegion
                    | Action::Paste
                    | Action::Visibility(_)
                    | Action::Shape(_)
                    | Action::ReleaseSymmetry
                    | Action::Relate(_)
                    | Action::Strength(..)
                    | Action::Unrelate(_)
                    | Action::Join(_)
                    | Action::TakeOut(..)
                    | Action::RelationShapes(_)
                    | Action::Letters(_)
                    | Action::Ornament(_)
            ) {
                if self.pen.nodes().len() >= 2 && !self.finish_pen(false) {
                    cx.notify();
                    return;
                }
                self.pen = Pen::default()
            }
        }
        if self.typing_undo(&a) {
            cx.notify();
            return;
        }
        let shaping = self.shaping;
        if !self.goes_on_typing(&a) {
            self.abort()
        }
        if !matches!(
            a,
            Action::Zoom(_)
                | Action::Fit(_)
                | Action::Palette
                | Action::Grid
                | Action::Snap
                | Action::Smart
                | Action::Curvature
                | Action::Continuity
                | Action::LockG2
                | Action::Symmetry
                | Action::NextSymmetry
                | Action::Proportional
                | Action::ProportionalMode(_)
                | Action::Range(_)
                | Action::Align(..)
                | Action::Theme
                | Action::Anchor(_)
                | Action::Balance
                | Action::Harmonize
                | Action::Inspect
                | Action::CloseReport
                | Action::Guides
                | Action::Problem(_)
        ) {
            self.target = None
        }
        self.note.clear();
        match a {
            Action::Hex(channel) => self.hex = Some((channel, String::new())),
            Action::Smart => self.editor.smart = !self.editor.smart,
            Action::Symmetry => self.editor.mirror = !self.editor.mirror,
            Action::NextSymmetry => self.editor.next_symmetry(),
            Action::Flip(vertical) => {
                self.note = match self.editor.flip(vertical) {
                    Ok(()) if vertical => "上下に反転しました".into(),
                    Ok(()) => "左右に反転しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::Arrange(how) => {
                if let Err(msg) = self.editor.arrange(how) {
                    self.note = msg.into()
                }
            }
            Action::Group => {
                self.note = match self.editor.group() {
                    Ok(()) => "グループにしました   ·   ダブルクリックで中の図形を選択".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::Ungroup => {
                self.note = match self.editor.ungroup() {
                    Ok(()) => "グループを1段解除しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::Mask => {
                self.note = match self.editor.mask() {
                    Ok(()) => {
                        "一番手前の図形で切り抜きました   ·   ダブルクリックで中の図形を選択".into()
                    }
                    Err(msg) => msg.into(),
                }
            }
            Action::ReleaseMask => {
                self.note = match self.editor.release_mask() {
                    Ok(()) => "マスクを外しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::Metaball => {
                self.note = match self.editor.metaball() {
                    Ok(()) => {
                        "メタボールにしました   ·   右の丸いハンドルをドラッグしてつながり方を調整"
                            .into()
                    }
                    Err(msg) => msg.into(),
                }
            }
            Action::ReleaseMetaball => {
                self.note = match self.editor.release_metaball() {
                    Ok(()) => "メタボールを外しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::Squircle(on) => {
                let amount = if on { 1. } else { 0. };
                self.editor.command(Command::Set(Field::Smooth, amount))
            }
            Action::ExpandMetaball => {
                self.note = match self.editor.expand_metaball() {
                    Ok(()) => "1つのパスに変換しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::Blend => {
                self.note = match self.editor.morph() {
                    Ok(()) => {
                        "2つの図形を Blend でつなぎました   ·   Effects の Weight で補間できます".into()
                    }
                    Err(msg) => msg,
                }
            }
            Action::ReleaseBlend => {
                self.note = match self.editor.release_morph() {
                    Ok(()) => "Blend を解除しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::ExpandBlend => {
                self.note = match self.editor.expand_morph() {
                    Ok(()) => "現在の形を1つのパスに変換しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::SpreadBlend => {
                self.note = match self.editor.spread_morph(5) {
                    Ok(()) => "5段階のパスに展開しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::GroupVisibility(g) => self.editor.toggle_group_visible(g),
            Action::AddEffect => self.adding = !self.adding,
            Action::Effect(edit) => {
                self.adding &= !matches!(edit, EffectEdit::Add(_));
                self.note = match self.editor.edit_effects(edit) {
                    Ok(()) => {
                        if self.editor.pinned().is_some() {
                            self.tool = Tool::Select
                        }
                        match edit {
                            EffectEdit::Add(Effect::CornerPin { .. }) => PINNING.into(),
                            EffectEdit::Expand => {
                                "見た目のままパスに変換しました".into()
                            }
                            _ => String::new(),
                        }
                    }
                    Err(msg) => msg.into(),
                }
            }
            Action::Pins(effect) => {
                self.tool = Tool::Select;
                self.editor.show_pins(effect);
                if effect.is_some() {
                    self.note = PINNING.into()
                }
            }
            Action::CornerPin => {
                self.note = match self.editor.toggle_pins() {
                    Ok(shown) => {
                        self.tool = Tool::Select;
                        if shown { PINNING.into() } else { String::new() }
                    }
                    Err(msg) => msg.into(),
                }
            }
            Action::SerifStyle(style) => {
                self.tool = Tool::Serif;
                if let Err(msg) = self.editor.set_serif_style(style) {
                    self.note = msg.into()
                }
            }
            Action::CurlMode(mode) => {
                if let Err(msg) = self.editor.set_curl_mode(mode) {
                    self.note = msg.into()
                }
            }
            Action::SwapSerif => {
                if let Err(msg) = self.editor.swap_serifs() {
                    self.note = msg.into()
                }
            }
            Action::FlipSerif => {
                self.note = match self.editor.flip_serifs() {
                    Ok(true) => "Serif の向きを反転しました".into(),
                    Ok(false) => "左右対称な形なので、反転しても変わりません".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::RemoveSerif => {
                self.note = match self.editor.remove_serifs() {
                    Ok(()) => "Serif を外しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::AddWidthStop => {
                self.note = match self.editor.add_width_stop() {
                    Ok(()) => "幅ポイントを追加しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::RemoveWidthStop => {
                self.note = match self.editor.remove_width_stop() {
                    Ok(()) => "幅ポイントを外しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::RemoveWidthRegion => {
                self.note = match self.editor.remove_width_region() {
                    Ok(()) => "幅領域を外しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::ResetWidthRegion => {
                self.note = match self.editor.reset_width_region() {
                    Ok(()) => "幅を 100% に戻しました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::Proportional => {
                self.editor.proportional = !self.editor.proportional;
                self.note = if self.editor.proportional {
                    match self.editor.proportional_mode {
                        ProportionalMode::Distance => {
                            "絶対距離で周囲の点も連動します   ·   Shift+D で輪郭沿いに切替   ·   [ と ] で範囲を変更"
                        }
                        ProportionalMode::Connected => {
                            "輪郭に沿って隣の点も連動します   ·   Shift+D で絶対距離に切替   ·   [ と ] で範囲を変更"
                        }
                    }
                } else {
                    "選択した点だけを動かします   ·   D で周囲の点も連動"
                }
                .into()
            }
            Action::ProportionalMode(mode) => {
                self.editor.proportional_mode = mode;
                self.note = match mode {
                    ProportionalMode::Distance => {
                        "選択した点からの絶対距離（空間距離）で連動します"
                    }
                    ProportionalMode::Connected => "輪郭に沿った距離で連動します",
                }
                .into()
            }
            Action::Range(factor) => match factor {
                Some(f) => self.editor.scale_range(f),
                None => self.editor.range = None,
            },
            Action::Continuity => self.diagnostics = !self.diagnostics,
            Action::LockG2 => {
                if let Err(msg) = self.editor.toggle_g2() {
                    self.note = msg.into()
                } else if let Some(id) = self.editor.curve_id() {
                    self.diagnostics = true;
                    let locks = &self.editor.item(id).g2_locks;
                    if junctions(&self.editor.eval(id).path)
                        .iter()
                        .any(|j| locks.contains(&j.index) && j.continuity != Continuity::Smooth)
                    {
                        self.note =
                            "G2 が競合しています   ·   隣の点を動かすか、固定を外してください"
                                .into()
                    }
                }
            }
            Action::Tips(hover) => match self.editor.add_tips(hover) {
                Ok(n) => {
                    if let [k] = *self.editor.anchors() {
                        self.target = Some(CurveTarget::Anchor(k))
                    }
                    self.note = format!(
                        "先端に点を {n}個追加しました   ·   ドラッグで変形   ·   L で G2 を固定"
                    )
                }
                Err(msg) => self.note = msg.into(),
            },
            Action::Align(relation, hover) => {
                self.note = match self.handle_pair(hover) {
                    None => "先に、基準にするハンドルをクリックしてください".into(),
                    Some((_, others)) if others.is_empty() => {
                        "別のハンドルにポインターを重ねるか、Shift＋クリックしてください".into()
                    }
                    Some((base, others)) => {
                        let mut both = vec![base];
                        both.extend(&others);
                        self.editor.select_handles(both);
                        match self.editor.align_handles(base, &others, relation) {
                            Ok(()) if relation == Relation::Parallel => {
                                "ハンドルを平行にしました   ·   T で直角".into()
                            }
                            Ok(()) => "ハンドルを直角にしました   ·   I で平行".into(),
                            Err(msg) => msg.into(),
                        }
                    }
                }
            }
            Action::Divide => {
                self.note = match self.editor.divide() {
                    Ok(n) => format!("{n}個の図形に分割しました"),
                    Err(msg) => msg.into(),
                }
            }
            Action::Outline => {
                self.note = match self.editor.outline_stroke() {
                    Ok(1) => "線をシェイプに変換しました".into(),
                    Ok(n) => format!("{n}本の線をシェイプに変換しました"),
                    Err(msg) => msg.into(),
                }
            }
            Action::Simplify => {
                self.note = match self.editor.simplify() {
                    Ok((old, new)) => {
                        format!("点を {old}個から {new}個に減らしました")
                    }
                    Err(msg) => msg.into(),
                }
            }
            Action::Curvature => {
                self.comb = !self.comb;
                if self.comb {
                    self.tool = Tool::Direct
                }
            }
            Action::Boolean(channel, op) => {
                if let Err(msg) = self.editor.pathfinder(channel, op) {
                    self.note = msg.into()
                }
            }
            Action::Anchor(kind) => {
                self.note = match self.editor.set_anchor_kind(kind) {
                    Ok(()) => match kind {
                        AnchorKind::Corner => "左右のハンドルが別々に動きます",
                        AnchorKind::Smooth => "左右のハンドルが一直線を保ちます",
                        AnchorKind::Symmetric => "左右のハンドルが同じ長さで一直線を保ちます",
                        AnchorKind::Auto => {
                            "隣の点に合わせてハンドルを自動で決めます   ·   ハンドルを動かすと Smooth に変わります"
                        }
                    },
                    Err(msg) => msg,
                }
                .into()
            }
            Action::Balance => {
                self.note = match self.editor.balance(None) {
                    Ok(()) => "左右の張りをそろえました".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::Harmonize => {
                self.note = match self.editor.harmonize() {
                    Ok(n) => {
                        format!("{n}個の点を動かして G2 にしました   ·   固定するには L を押します")
                    }
                    Err(msg) => msg.into(),
                }
            }
            Action::OpenPath => {
                self.note = match self.editor.open_path() {
                    Ok(()) => "この点でパスを開きました   ·   ドラッグで端を離せます   ·   Ctrl J で閉じる".into(),
                    Err(msg) => msg.into(),
                }
            }
            Action::Inspect => {
                self.problem = None;
                self.note = match self.editor.inspect() {
                    Ok(report) => match report.problems.iter().filter(|p| !p.kept).count() {
                        0 => "問題は見つかりませんでした".into(),
                        n => format!("確認したい場所が {n}か所あります   ·   一覧をクリックで表示"),
                    },
                    Err(msg) => msg.into(),
                }
            }
            Action::CloseReport => {
                self.problem = None;
                self.editor.close_report()
            }
            Action::Guides => self.guides = !self.guides,
            Action::Problem(step) => {
                if let Err(msg) = self.problem_step(step) {
                    self.note = msg.into()
                }
            }
            Action::Edits(step) => {
                let done = match step {
                    EditsStep::Reset => self.editor.reset_edits(),
                    EditsStep::Discard => self.editor.discard_edits(),
                    EditsStep::MakePath => self.editor.make_path(),
                };
                self.note = match done {
                    Ok(()) => match step {
                        EditsStep::Reset => "点の編集を取り消しました",
                        EditsStep::Discard => "保留中の編集を破棄しました",
                        EditsStep::MakePath => "通常のパスに変換しました",
                    },
                    Err(msg) => msg,
                }
                .into()
            }
            Action::SmoothTurn(on) => self.editor.set_smooth_turn(on),
            Action::Shape(kind) => {
                // The same button again puts it away.
                self.shaping = (shaping != Some(kind)).then_some(kind)
            }
            Action::ReleaseSymmetry => {
                self.editor.release_symmetry();
                self.note = "対称の連動をやめました   ·   形はそのままです".into()
            }
            Action::Relate(kind) => {
                let known = self.editor.related(kind).is_some();
                self.note = match self.editor.relate(kind) {
                    Ok(()) if known => format!("{} を外しました", kind.name()),
                    Ok(()) => format!(
                        "{} を付けました   ·   キャンバスの記号を押すと外せます",
                        kind.name()
                    ),
                    Err(msg) => msg.into(),
                }
            }
            Action::Strength(id, strength) => {
                if let Err(msg) = self.editor.set_strength(id, strength) {
                    self.note = msg.into()
                }
            }
            Action::Unrelate(id) => self.editor.remove_relation(id),
            Action::TakeOut(tie, item) => {
                self.note = self.take_out(tie, item).unwrap_or_else(str::to_owned)
            }
            Action::Join(id) => {
                let name = self.tie_name(id);
                self.note = match self.editor.join_or_leave(id) {
                    Ok(Joining::Add(n)) => format!("{name} に {n}つ加えました"),
                    Ok(Joining::TakeOut(n)) => format!("{name} から {n}つ外しました"),
                    Err(msg) => msg.into(),
                }
            }
            Action::RelationShapes(id) => {
                self.editor.select_related(id);
                self.tool = Tool::Select
            }
            Action::JoinPaths => match self.editor.join_paths() {
                Ok(()) => {
                    self.tool = Tool::Direct;
                    self.note = "パスを結合しました".into()
                }
                Err(msg) => self.note = msg.into(),
            },
            Action::Corners(index) => {
                self.tool = Tool::Select;
                self.editor.edit_radial_corner(index);
            }
            Action::Mode(mode) => {
                if self.editor.selection_mode != mode {
                    self.editor.clear_anchors();
                }
                self.editor.edit_radial_corner(None);
                self.tool = if mode == SelectionMode::Face {
                    Tool::Select
                } else {
                    Tool::Direct
                };
                self.editor.selection_mode = mode;
                self.curve_hover = None;
                self.hot = None;
            }
            Action::Tool(t) => self.pick_tool(t),
            Action::Edit(cmd) => {
                self.editor.command(cmd);
                if self.editor.primary().is_some_and(|id| {
                    self.editor.item(id).kind.frame()
                        && !self.free().contains(
                            self.view.center()
                                + self
                                    .camera
                                    .screen(self.editor.eval(id).rect.center())
                                    .to_vec2(),
                        )
                }) {
                    self.fit_smoothly(false)
                }
            }
            Action::Part(a) => self.part_action(a),
            Action::Letters(step) => {
                if let Err(msg) = self.letter_step(step) {
                    self.note = msg.into()
                }
            }
            Action::Ornament(a) => self.ornament_action(a, cx),
            Action::Collapse(id) => self.layers.toggle(id),
            Action::Visibility(id) => self.editor.toggle_visible(id),
            Action::Palette => self.palette = !self.palette,
            Action::EndPen(_) => (),
            Action::New => self.open(true, w, cx),
            Action::Open => self.open(false, w, cx),
            Action::Save(new) => self.save(new, false, false, cx),
            Action::Export(selection) => self.save(true, true, selection, cx),
            Action::ExportAll => self.batch_export(cx),
            Action::CopySvg => self.copy_svg(cx),
            Action::Undo => self.editor.undo(),
            Action::Redo => self.editor.redo(),
            Action::Copy => {
                self.editor.copy();
                self.note = "選択した図形をコピーしました".into()
            }
            Action::Paste => self.editor.paste(),
            Action::Variations => self.open_variations(),
            Action::Grid => self.grid = !self.grid,
            Action::Snap => self.editor.snap = !self.editor.snap,
            Action::Theme => self.dark = !self.dark,
            Action::Zoom(f) => {
                let mut goal = self.goal();
                let middle = (self.free().center() - self.view.center()).to_point();
                goal.zoom_at(middle, if f == 0. { 1. / goal.zoom } else { f });
                self.glide_to(goal)
            }
            Action::Fit(selection) => self.fit_smoothly(selection),

            Action::Rename => self.begin_rename(),
        }
        // Some actions renumber the anchors.
        if matches!(self.target, Some(CurveTarget::Anchor(k)) if !self.editor.anchors().contains(&k))
        {
            self.target = None
        }
        self.leave_tools();
        self.focus.focus(w);
        cx.notify()
    }
    fn pick_tool(&mut self, t: Tool) {
        self.editor.selection_mode = SelectionMode::Auto;
        self.editor.edit_radial_corner(None);
        self.editor.clear_anchors();
        self.tool = t;
        if t == Tool::Pen {
            self.editor.clear_selection()
        }
        self.enter_ornaments()
    }
    /// Drop the state of the crossing tools once another tool is active.
    fn leave_tools(&mut self) {
        if !matches!(
            (self.tool, self.editor.selection_mode),
            (Tool::Direct, SelectionMode::Vertex | SelectionMode::Edge)
                | (Tool::Select, SelectionMode::Face)
        ) {
            self.editor.selection_mode = SelectionMode::Auto;
        }
        if self.tool != Tool::Direct {
            self.editor.close_report();
            self.problem = None
        }
        if self.tool != Tool::Build {
            self.editor.leave_builder()
        }
        if self.tool != Tool::Pivot {
            self.center = None
        }
        if self.tool != Tool::Serif {
            self.editor.clear_serif_edges();
        }
        if self.tool != Tool::Width {
            self.editor.clear_width_selection();
        }
        if self.tool == Tool::Text {
            self.prepare_letters()
        } else if self.editor.typing().is_some() {
            self.editor.finish_typing();
        }
    }
    /// Recompute crossings when needed, and keep one of them as the center.
    fn sync_crossings(&mut self) {
        if !matches!(self.tool, Tool::Build | Tool::Pivot) {
            return;
        }
        self.editor.refresh_regions();
        if self.tool == Tool::Pivot && !self.editor.dragging() {
            // Stays put while the pointer moves. At first, the one next to it.
            let old = self.center.unwrap_or(self.cursor);
            // After a rotation, both sides may only touch at the center.
            let turned = self.editor.turn_center();
            let turned = turned.filter(|c| c.distance(old) < 1e-3);
            self.center = self
                .editor
                .pivots()
                .into_iter()
                .chain(turned)
                .min_by(|a, b| a.distance(old).total_cmp(&b.distance(old)))
        }
    }
    /// The crossing marker under the pointer.
    fn pivot_marker(&self) -> Option<Point> {
        let distance = |p: &Point| p.distance(self.cursor) * self.camera.zoom;
        let nearest = self
            .editor
            .pivots()
            .into_iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))?;
        (distance(&nearest) <= 8.).then_some(nearest)
    }
    fn press_pivot(&mut self, q: Point, shift: bool) {
        self.sync_crossings();
        self.hover = None;
        if let Some(p) = self.pivot_marker() {
            self.center = Some(p)
        }
        let z = self.camera.zoom;
        let started = self
            .center
            .is_some_and(|at| self.editor.press_pivot(q, z, at));
        if !started && self.pivot_marker().is_none() {
            self.click_pivot(q, shift)
        }
    }
    /// Choose artwork without leaving the pivot tool.
    fn click_pivot(&mut self, q: Point, shift: bool) {
        let Some(id) = self.shape_at(q) else { return };
        if shift || !self.editor.selected().contains(&id) {
            self.editor.select(Some(id), shift)
        } else {
            self.editor.turn_instead(id)
        }
        // Another pair of shapes has other crossings.
        self.center = None;
        self.sync_crossings();
    }
    fn press_serif(&mut self, q: Point, m: Modifiers) {
        self.hover = None;
        match self.editor.press_serif(q, self.camera.zoom, m.shift, m.alt) {
            Ok(true) => (),
            Ok(false) => {
                let hit = self.shape_at(q);
                self.editor
                    .press_serif_marquee(q, self.camera.zoom, m.shift, hit)
            }
            Err(msg) => self.note = msg.into(),
        }
    }
    /// Artwork that a click selects while a crossing tool is active.
    fn shape_at(&self, q: Point) -> Option<Id> {
        self.editor
            .hit(q, self.camera.zoom)
            .filter(|&id| !self.editor.item(id).kind.frame())
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        // On Windows GPUI translates unhandled keys into IME input. Keep
        // shortcuts out of the composition without disabling the IME toggle.
        if cfg!(windows) && !self.accepts_text() && e.keystroke.key.len() == 1 {
            cx.stop_propagation();
        }
        let key = e.keystroke.key.as_str();
        if self.scripted()
            && (matches!(key, "tab" | "shift" | "control" | "alt" | "meta")
                || !self.interrupt_review(w, cx)
                || key == "escape")
        {
            return;
        }
        if self.variations.is_some() {
            self.variation_key(key, cx);
            return;
        }
        let m = e.keystroke.modifiers;
        let ctrl = m.control || m.platform;
        if let Some((channel, text)) = &mut self.hex {
            self.note.clear();
            match key {
                "escape" => self.hex = None,
                "backspace" => {
                    text.pop();
                }
                "enter" if text.len() == 6 => {
                    if let Ok(c) = u32::from_str_radix(text, 16) {
                        let done = match *channel {
                            Paint::Item(Channel::Fill) => {
                                self.editor.command(Command::Fill(Some(c)));
                                Ok(())
                            }
                            Paint::Item(Channel::Stroke) => {
                                self.editor.command(Command::Stroke(Some(c)));
                                Ok(())
                            }
                            Paint::Layer(k) => self.editor.edit_decor(DecorEdit::Color(k, Some(c))),
                            Paint::Copy => self.editor.edit_spot(SpotEdit::Color(Some(c))),
                        };
                        if let Err(msg) = done {
                            self.note = msg.into()
                        }
                    }
                    self.hex = None;
                }
                "enter" => self.note = "16進数を6桁で入力してください。例: FF572E".into(),
                _ if !ctrl && text.len() < 6 => {
                    let ch = e.keystroke.key_char.as_deref().unwrap_or(key);
                    if ch.len() == 1 && ch.as_bytes()[0].is_ascii_hexdigit() {
                        text.push_str(&ch.to_ascii_uppercase())
                    }
                }
                _ => (),
            }
            cx.notify();
            return;
        }
        if let Some(input) = &mut self.number {
            self.note.clear();
            match key {
                "enter" => {
                    if let Some(v) = input.value() {
                        self.editor.command(Command::Set(input.field, v));
                        self.number = None;
                        self.target = None;
                    } else {
                        self.note = "数値を入力するか、Esc で取り消してください".into()
                    }
                }
                "escape" => self.number = None,
                "backspace" => {
                    input.text.pop();
                }
                _ if !ctrl && input.text.len() < 12 => {
                    let ch = e.keystroke.key_char.as_deref().unwrap_or(key);
                    if ch.len() == 1 && "0123456789.-+".contains(ch) {
                        input.text.push_str(ch)
                    }
                }
                _ => (),
            }
            cx.notify();
            return;
        }
        if let Some(name) = &mut self.rename {
            match key {
                "enter" => {
                    let text = std::mem::take(&mut name.text);
                    self.rename = None;
                    match self.ornaments.naming.take() {
                        Some(what) => self.give_name(what, &text),
                        None => self.editor.command(Command::Rename(text)),
                    }
                }
                "escape" => {
                    self.rename = None;
                    self.ornaments.naming = None
                }
                "backspace" => {
                    name.pop();
                }
                _ if !ctrl && name.key(key, e.keystroke.modifiers.shift) => (),
                "a" if ctrl => name.choose_all(),
                "c" | "x" if ctrl && !name.chosen().is_empty() => {
                    let text = name.text[name.chosen()].to_owned();
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                    if key == "x" {
                        name.pop()
                    }
                }
                "v" if ctrl => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                        name.put(&text, false);
                        name.shorten(120)
                    }
                }
                // Characters go on to the input method.
                _ if !ctrl => return,
                _ => (),
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.letter_key(e, w, cx) {
            return;
        }
        if self.lift.is_some() {
            if key == "escape" {
                self.lift = None
            }
            cx.notify();
            return;
        }
        if key == "escape" && self.leave_panel() {
            cx.notify();
            return;
        }
        if key == "escape" {
            if self.close_menus() {
                cx.notify();
                return;
            }
            if self.editor.radial_corner().is_some()
                && !self.editor.dragging()
                && self.pan.is_none()
            {
                self.act(Action::Corners(None), w, cx);
                return;
            }
            if self.editor.pinned().is_some()
                && !self.editor.dragging()
                && self.pan.is_none()
                && self.tool == Tool::Select
            {
                self.act(Action::Pins(None), w, cx);
                return;
            }
            if self.tool == Tool::Serif
                && !self.editor.dragging()
                && self.pan.is_none()
                && (self.editor.clear_serif_handles() || self.editor.clear_serif_edges())
            {
                // The next Escape leaves the tool.
                self.abort();
                self.note.clear();
                cx.notify();
                return;
            }
            if self.tool == Tool::Width
                && !self.editor.dragging()
                && self.pan.is_none()
                && self.editor.selected_width_region().is_some()
            {
                self.editor.clear_width_selection();
                self.abort();
                self.note.clear();
                cx.notify();
                return;
            }
            if self.tool == Tool::Ornament
                && !self.editor.dragging()
                && self.pan.is_none()
                && self.leave_ornament()
            {
                // The next Escape leaves the tool.
                self.abort();
                self.note.clear();
                cx.notify();
                return;
            }
            if self.tool == Tool::Direct
                && !self.editor.dragging()
                && self.pan.is_none()
                && self.editor.report().is_some()
            {
                // The next Escape leaves the tool.
                self.abort();
                self.act(Action::CloseReport, w, cx);
                return;
            }
            let idle = !self.editor.dragging()
                && self.pan.is_none()
                && self.shaping.is_none()
                && self.tool == Tool::Select;
            let canceled = self.editor.dragging()
                || self.pan.is_some()
                || self.shaping.is_some()
                || !self.ornaments.stroke.is_empty();
            self.abort();
            self.target = None;
            if !canceled {
                self.pen = Pen::default();
                self.editor.clear_anchors();
                self.editor.selection_mode = SelectionMode::Auto;
                self.tool = Tool::Select;
                self.target = None;
                self.leave_tools();
            }
            self.note.clear();
            if idle && !self.editor.leave_group() {
                // Like a group, the bench is left once nothing is selected.
                if self.benched() && self.editor.selected().is_empty() {
                    self.close_bench(true)
                } else {
                    self.editor.select(None, false)
                }
            }
            cx.notify();
            return;
        }
        if key == "space" {
            self.space = true;
            cx.notify();
            return;
        }
        if key == "tab"
            && !(ctrl || m.alt || m.shift)
            && !self.editor.dragging()
            && self.pan.is_none()
            && self.editor.transforming().is_none()
            && self.ornaments.stroke.is_empty()
            && !self.pen.active()
        {
            if !e.is_held {
                if self.menus.radial.is_some() {
                    self.menus.close();
                } else {
                    let p = self.view.center() + self.camera.screen(self.cursor).to_vec2();
                    let at = if self.on_canvas(p) {
                        p
                    } else {
                        self.free().center()
                    };
                    self.open_radial(at);
                }
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if self.menus.open() {
            self.menus.close();
        }
        if self.editor.proportional_drag() && !ctrl && matches!(key, "[" | "]") {
            self.change_range(if key == "]" { RANGE } else { 1. / RANGE }, m, cx);
            return;
        }
        if let Some(now) = self.editor.transforming() {
            match key {
                _ if e.is_held || ctrl => (),
                "x" => self.editor.toggle_axis(0),
                "y" => self.editor.toggle_axis(1),
                "enter" => self.editor.finish(),
                "t" if self.tool == Tool::Serif => self.begin_tilt(),
                _ => {
                    if let Some(kind) = transform_key(key) {
                        if kind != now.kind {
                            self.begin_transform(kind)
                        } else {
                            self.note.clear();
                            if let Err(msg) = self.editor.toggle_sliding() {
                                self.note = msg.into()
                            }
                        }
                    }
                }
            }
            cx.notify();
            return;
        }
        if self.editor.dragging() || self.pan.is_some() || !self.ornaments.stroke.is_empty() {
            return;
        }
        if key == "enter" && ctrl && self.benched() {
            self.act(
                Action::Ornament(ornaments::OrnamentAction::Close(true)),
                w,
                cx,
            );
            return;
        }
        if let Some(kind) = transform_key(key)
            && matches!(self.tool, Tool::Direct | Tool::Serif)
            && !(ctrl || m.alt || m.shift)
        {
            // The key may still be down after a drag has ended.
            if !e.is_held {
                self.begin_transform(kind);
                cx.notify()
            }
            return;
        }
        if key == "t" && self.tool == Tool::Serif && !(ctrl || m.alt || m.shift) {
            if !e.is_held {
                self.begin_tilt();
                cx.notify()
            }
            return;
        }
        if !ctrl && self.tool == Tool::Pen {
            match key {
                "enter" => {
                    self.act(Action::EndPen(false), w, cx);
                    return;
                }
                "backspace" | "delete" => {
                    self.pen.undo();
                    cx.notify();
                    return;
                }
                _ => (),
            }
        }
        let points = self.tool == Tool::Direct
            && !(self.editor.anchors().is_empty() && self.editor.selected_handles().is_empty());
        let objects = self.tool == Tool::Select && self.editor.primary().is_some();
        if !ctrl && !m.alt && (points || objects) {
            let step = if m.shift { 10. } else { 1. };
            let arrow = match key {
                "left" => Some(Vec2::new(-step, 0.)),
                "right" => Some(Vec2::new(step, 0.)),
                "up" => Some(Vec2::new(0., -step)),
                "down" => Some(Vec2::new(0., step)),
                _ => None,
            };
            if let Some(d) = arrow {
                if points {
                    self.editor.nudge_points(d, e.is_held);
                } else {
                    self.editor.nudge(d, e.is_held);
                }
                self.note.clear();
                self.curve_hover = None;
                cx.notify();
                return;
            }
        }
        if !ctrl && self.tool == Tool::Ornament && matches!(key, "backspace" | "delete") {
            self.note.clear();
            self.delete_ornament();
            cx.notify();
            return;
        }
        if !ctrl && self.tool == Tool::Direct && matches!(key, "backspace" | "delete") {
            if !self.editor.anchors().is_empty() {
                if self.editor.join_target().is_some() {
                    self.note =
                        "Ctrl J で端点を結合するか、パスを1つだけクリックしてください".into()
                } else if self.editor.delete_points() {
                    self.target = None;
                    self.curve_hover = None
                } else {
                    self.note = "開いたパスは2点、閉じたパスは3点が必要です".into()
                }
            } else {
                self.note = "消す点を選択してください。図形ごと消すには V を押します".into()
            }
            cx.notify();
            return;
        }
        if ctrl && key == "a" && self.tool == Tool::Select && !m.alt && !m.shift {
            self.editor.select_all_shapes();
            cx.notify();
            return;
        }
        if (ctrl || self.editor.selection_mode == SelectionMode::Auto)
            && key == "a"
            && !m.alt
            && !m.shift
            && self.tool == Tool::Direct
        {
            // A held key first switches the tool and must not go on to select.
            if !e.is_held {
                self.editor.select_all_anchors();
                self.target = None;
                self.note.clear();
                if self.editor.anchors().is_empty() {
                    self.note = "先にパスをクリックしてください".into()
                }
            }
            cx.notify();
            return;
        }
        let action = if ctrl {
            match key {
                "j" if self.tool != Tool::Pen => Action::JoinPaths,
                "n" => Action::New,
                "o" if m.shift => Action::Outline,
                "o" => Action::Open,
                "s" => Action::Save(m.shift),
                "e" if m.alt => Action::ExportAll,
                "e" => Action::Export(m.shift),
                "z" if !m.shift => Action::Undo,
                "y" | "z" => Action::Redo,
                "d" => Action::Edit(Command::Duplicate),
                "c" if m.shift => Action::CopySvg,
                "c" => Action::Copy,
                "v" => Action::Paste,
                "g" if m.shift => Action::Ungroup,
                "g" => Action::Group,
                "k" if m.shift => Action::Part(parts::PartAction::Detach),
                "k" => Action::Part(parts::PartAction::Make),
                "m" if m.shift => Action::ReleaseMask,
                "m" => Action::Mask,
                "b" if m.alt => Action::Blend,
                "b" if m.shift => Action::ReleaseMetaball,
                "b" => Action::Metaball,
                "]" => Action::Edit(Command::Raise),
                "[" => Action::Edit(Command::Lower),
                _ => return,
            }
        } else {
            match key {
                "k" if self.tool != Tool::Pen => Action::Curvature,
                "j" if self.tool == Tool::Direct => Action::Continuity,
                "l" if self.tool == Tool::Direct => Action::LockG2,
                "c" if self.tool == Tool::Direct => Action::OpenPath,
                "n" if self.tool == Tool::Direct && !m.shift => Action::Inspect,
                "y" if self.tool == Tool::Direct => Action::Harmonize,
                "b" if self.tool == Tool::Direct && m.shift => Action::NextSymmetry,
                "b" if self.tool == Tool::Direct => Action::Symmetry,
                "e" if self.tool == Tool::Direct => Action::Tips(match self.curve_hover {
                    Some(CurveTarget::Segment(k, _)) => Some(k),
                    _ => None,
                }),
                "i" if self.tool == Tool::Direct => {
                    Action::Align(Relation::Parallel, self.curve_hover)
                }
                "t" if self.tool == Tool::Direct => {
                    Action::Align(Relation::Perpendicular, self.curve_hover)
                }
                // A held key must not switch back and forth.
                "o" | "d" | "q" if e.is_held => return,
                "q" if self.tool != Tool::Pen => Action::CornerPin,
                "o" if self.tool == Tool::Serif && !self.editor.serif_edges().is_empty() => {
                    if m.shift {
                        Action::SwapSerif
                    } else {
                        Action::FlipSerif
                    }
                }
                "o" if self.tool != Tool::Pen => Action::Flip(self.flips_vertically() != m.shift),
                "d" if self.tool == Tool::Direct && m.shift => {
                    let next = match self.editor.proportional_mode {
                        ProportionalMode::Distance => ProportionalMode::Connected,
                        ProportionalMode::Connected => ProportionalMode::Distance,
                    };
                    Action::ProportionalMode(next)
                }
                "d" if self.tool == Tool::Direct => Action::Proportional,
                "[" | "]" if self.tool == Tool::Direct && self.editor.proportional => {
                    Action::Range(Some(if key == "]" { RANGE } else { 1. / RANGE }))
                }
                "enter" if self.tool == Tool::Build => Action::Divide,
                "enter" if self.tool == Tool::Select => {
                    let Some(id) = self.editor.curve_id() else {
                        return;
                    };
                    if self.editor.item(id).text().is_none() {
                        return;
                    }
                    self.type_in(id, None);
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                "m" if m.shift => Action::Tool(Tool::Build),
                "r" if m.shift => Action::Tool(Tool::Pivot),
                "s" if m.shift => Action::Tool(Tool::Serif),
                "f" if m.shift => Action::Tool(Tool::Frame),
                "n" => Action::Tool(Tool::Pencil),
                "w" => Action::Tool(Tool::Width),
                // Never the whole shape while its endings or width profiles are edited.
                "delete" | "backspace" if self.tool == Tool::Serif => Action::RemoveSerif,
                "delete" | "backspace" if self.tool == Tool::Width => Action::RemoveWidthStop,
                "m" => Action::Smart,
                "v" => Action::Tool(Tool::Select),
                "a" => Action::Tool(Tool::Direct),
                "p" => Action::Tool(Tool::Pen),
                "t" => Action::Tool(Tool::Text),
                "f" => Action::Fit(!self.editor.selected().is_empty()),
                "r" => Action::Tool(Tool::Rect),
                "e" => Action::Tool(Tool::Ellipse),
                "s" => Action::Tool(Tool::Radial),
                "u" => Action::Tool(Tool::Super),
                "h" => Action::Tool(Tool::Pan),
                "delete" | "backspace" => Action::Edit(Command::Delete),
                "g" if m.shift && self.tool != Tool::Pen => Action::Variations,
                "g" => Action::Grid,
                "x" => Action::Snap,
                "0" => Action::Zoom(0.),
                "home" => Action::Fit(false),
                "1" => Action::Mode(SelectionMode::Vertex),
                "2" => Action::Mode(SelectionMode::Edge),
                "3" => Action::Mode(SelectionMode::Face),
                "=" | "+" => Action::Zoom(1.2),
                "-" => Action::Zoom(1. / 1.2),
                "f2" => Action::Rename,
                _ => return,
            }
        };
        self.act(action, w, cx)
    }
    /// The direction of O: upside down with the pointer above or below the
    /// selection, left to right beside it or outside of the canvas.
    fn flips_vertically(&self) -> bool {
        self.pointing() && self.editor.flips_vertically(self.cursor)
    }
    fn world(&self, p: Point) -> Point {
        self.camera.world((p - self.view.center()).to_point())
    }
    fn down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.variations.is_some() {
            return;
        }
        let p = pt(e.position);
        if !self.on_canvas(p) || self.editor.dragging() || self.scripted() {
            return;
        }
        self.menus.close();
        self.focus.focus(w);
        self.note.clear();
        self.hex = None;
        self.number = None;
        if self.press_name_field(e, w) {
            cx.notify();
            return;
        }
        if self.rename.as_ref().is_some_and(|n| !n.marked().is_empty()) {
            // The letters stay, and must not come again.
            cx.spawn(async |_, _| ime::cancel()).detach()
        }
        self.settle_rename();
        self.rename = None;
        let free = self.free();
        self.editor.guide_view = Some(Rect::from_points(
            self.world(free.origin()),
            self.world(Point::new(free.x1, free.y1)),
        ));
        let q = self.world(p);
        self.cursor = q;
        if self.space || self.tool == Tool::Pan || e.button == MouseButton::Middle {
            self.glide = None;
            self.pan = Some((p, self.camera))
        } else if self.shaping.is_some() {
            self.apply_plan(q)
        } else if self.press_brush_anchor(q) {
            self.hover = None;
            self.curve_hover = None
        } else if self.editor.selection_mode == SelectionMode::Face && self.tool == Tool::Select {
            self.editor.press(q, self.camera.zoom, e.modifiers.shift)
        } else if self.editor.selection_mode == SelectionMode::Auto
            && let Some((id, sign)) = self.badge_at(q)
        {
            if let Some(val) = self
                .editor
                .relation(id)
                .filter(|t| t.kind.measure().is_some())
                .and_then(|_| self.editor.relation_value(id))
            {
                let text = format!("{val:.1}");
                let text = text.strip_suffix(".0").unwrap_or(&text).to_string();
                if e.click_count >= 2 {
                    self.number = Some(NumberInput {
                        field: Field::Relation(id),
                        percent: false,
                        text,
                    });
                } else {
                    self.editor.begin_scrub(Field::Relation(id), val);
                    self.scrub = Some(Scrub::new(p.x, 1.));
                    self.badge_scrub = Some((id, p.x, val));
                }
            } else if let Err(msg) = self.editor.press_mark(id, sign) {
                self.note = msg.into()
            }
        } else if self.tool == Tool::Text {
            self.press_letters(q, e, cx)
        } else if matches!(self.tool, Tool::Select | Tool::Direct)
            && !(e.modifiers.alt || e.modifiers.shift)
            && self.editor.selection_mode == SelectionMode::Auto
            && self.editor.press_axis(q, self.camera.zoom)
        {
            self.hover = None;
            self.curve_hover = None
        } else if self.press_name(e, w) {
            // The frame follows, or its name is typed.
        } else if self.tool == Tool::Build {
            let started = !e.modifiers.shift
                && match self
                    .editor
                    .press_region(q, self.camera.zoom, e.modifiers.alt)
                {
                    Ok(started) => started,
                    Err(msg) => {
                        self.note = msg.into();
                        true
                    }
                };
            self.hover = None;
            if !started && let Some(id) = self.shape_at(q) {
                self.editor.select(Some(id), e.modifiers.shift)
            }
        } else if self.tool == Tool::Pivot {
            self.press_pivot(q, e.modifiers.shift)
        } else if self.tool == Tool::Serif {
            self.press_serif(q, e.modifiers)
        } else if self.tool == Tool::Ornament {
            self.press_ornament(q, e)
        } else if self.tool == Tool::Pencil {
            self.ornaments.stroke = vec![q]
        } else if self.tool == Tool::Width {
            self.hover = None;
            let radius = 11. / self.camera.zoom;
            if !self.editor.press_width(q, radius, e.modifiers.alt) {
                self.note = "閉じた図形の上でドラッグするかクリックしてください".into();
            }
        } else if self.tool == Tool::Pen {
            if self.pen.closes(q, self.camera.zoom) {
                self.finish_pen(true);
            } else if e.click_count >= 2 && self.pen.nodes().len() >= 2 {
                self.finish_pen(false);
            } else {
                let step = self.camera.grid();
                let anchor = if self.editor.snap {
                    Point::new((q.x / step).round() * step, (q.y / step).round() * step)
                } else {
                    q
                };
                self.pen.push(anchor);
            }
        } else if self.tool == Tool::Select
            && e.click_count >= 2
            && !(e.modifiers.alt || e.modifiers.shift)
            && self.editor.enter_group(q, self.camera.zoom)
        {
            // Each double click goes one group deeper, and then to the points.
            self.hover = None
        } else if self.tool == Tool::Select
            && e.click_count >= 2
            && !(e.modifiers.alt || e.modifiers.shift)
            && let Some(id) = self.editor.text_at(q, self.camera.zoom)
        {
            self.type_in(id, Some(q))
        } else if self.tool == Tool::Direct
            || (self.tool == Tool::Select
                && e.modifiers.alt
                && self.editor.frame_handle_at(q, self.camera.zoom).is_none()
                && matches!(
                    self.editor.curve_at(q, self.camera.zoom),
                    Some(CurveTarget::Anchor(_) | CurveTarget::Control(..))
                ))
            || (self.tool == Tool::Select
                && e.click_count >= 2
                && self
                    .editor
                    .hit(q, self.camera.zoom)
                    .is_some_and(|id| !self.editor.item(id).kind.frame()))
        {
            self.editor.edit_radial_corner(None);
            if self.tool == Tool::Direct && self.editor.selection_mode == SelectionMode::Auto {
                if self
                    .joint_badge()
                    .is_some_and(|(rect, _, _)| rect.contains(p))
                {
                    self.act(Action::LockG2, w, cx);
                    return;
                }
                if !e.modifiers.alt && self.editor.press_round(q, self.camera.zoom) {
                    self.curve_hover = None;
                    self.target = None;
                    cx.notify();
                    return;
                }
                if !(e.modifiers.alt || e.modifiers.shift)
                    && let Some(i) = self.tunni_at(q)
                {
                    self.curve_hover = None;
                    self.target = None;
                    if e.click_count >= 2 {
                        self.note = match self.editor.balance(Some(i)) {
                            Ok(()) => "左右の張りをそろえました".into(),
                            Err(msg) => msg.into(),
                        }
                    } else {
                        self.editor.press_tunni(q, i);
                    }
                    cx.notify();
                    return;
                }
            }
            self.pairing = self
                .editor
                .curve_at(q, self.camera.zoom)
                .filter(|t| matches!(t, CurveTarget::Control(..)))
                .filter(|_| self.tool == Tool::Direct && e.modifiers.shift && !e.modifiers.alt)
                .map(|t| (t, p));
            let split = self.tool == Tool::Direct && !e.modifiers.alt && e.click_count >= 2;
            self.hot = None;
            self.hover = None;
            self.curve_hover = None;
            self.tool = Tool::Direct;
            self.target = self.editor.press_points(
                q,
                self.camera.zoom,
                split,
                e.modifiers.alt,
                e.modifiers.shift,
            );
        } else if let Some(kind) = self.tool.shape() {
            let color = if kind.frame() { 0xffffff } else { BLUE };
            self.editor.create_at(q, kind, color, self.camera.zoom)
        } else if e.modifiers.alt {
            self.editor.press_copy(q, self.camera.zoom)
        } else if self.editor.press_grip(q, self.camera.zoom, false) {
            self.hover = None
        } else if e.modifiers.shift || !self.editor.press_turn(q, self.camera.zoom) {
            self.editor.press(q, self.camera.zoom, e.modifiers.shift);
            self.layers.refollow()
        }

        cx.notify()
    }
    fn motion(&mut self, e: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.variations.is_some() {
            return;
        }
        if self.scripted() {
            return;
        }
        let p = pt(e.position);
        if self.radial_motion(p) {
            cx.notify();
            return;
        }
        if e.pressed_button.is_none() && !self.scripted() {
            self.lift = None;
            self.leave_panel();
        }
        if self.panels_wait() {
            cx.notify()
        }
        if self.carry_panel(p) || self.lift_to(p) || self.carry(p) {
            cx.notify();
            return;
        }
        if self.letters.selecting {
            self.cursor = self.world(p);
            self.editor.type_press(self.cursor, true);
            cx.notify();
            return;
        }
        if self.names.selecting {
            self.cursor = self.world(p);
            self.pull_name(p, true, w);
            cx.notify();
            return;
        }
        if !self.on_canvas(p)
            && self.pan.is_none()
            && !self.editor.dragging()
            && self.ornaments.stroke.is_empty()
        {
            let crossings = matches!(self.tool, Tool::Build | Tool::Pivot | Tool::Serif);
            // The highlighted part and the direction of O follow the pointer, so
            // let it leave. A transform may also start while it is outside.
            self.cursor = self.world(p);
            let named = self.names.hot.take().is_some();
            if self.hover.take().is_some() || self.hot.take().is_some() || crossings || named {
                cx.notify()
            }
            return;
        }
        self.cursor = self.world(p);
        self.hover_name(p, e.modifiers, w);
        if let Some((start, cam)) = self.pan {
            self.camera.center = cam.center - (p - start) / cam.zoom
        } else if self.pen.pressing() {
            self.pen
                .drag(self.cursor, self.camera.zoom, e.modifiers.shift)
        } else if !self.ornaments.stroke.is_empty() {
            self.ornaments.stroke.push(self.cursor)
        } else if let Some(pull) = self.ornaments.pull {
            self.editor.drag_to(pull.place(p), false, 0.)
        } else if let Some(scrub) = &mut self.scrub {
            self.editor
                .drag_to(scrub.advance(p.x, e.modifiers.shift), false, 0.);
        } else if self
            .pairing
            .is_some_and(|(_, start)| start.distance(p) < 3.)
        {
            // Still a Shift click.
        } else if e.modifiers.alt
            && self.tool == Tool::Select
            && self.editor.drag_copy(self.cursor, self.camera.zoom)
        {
            // Still an Alt click.
        } else if self.shaping.is_some() {
            self.hover = None;
            self.hot = None;
            self.curve_hover = None
        } else if self.editor.dragging() {
            self.pairing = None;
            self.editor.from_center(e.modifiers.alt);
            self.editor.drag_with_modifiers(
                self.cursor,
                e.modifiers.shift,
                self.camera.grid(),
                e.modifiers.control,
            )
        } else if self.tool == Tool::Select && e.modifiers.alt {
            self.hover = None;
            // The box goes first, so that Alt can scale it around its center.
            self.hot = self.editor.frame_handle_at(self.cursor, self.camera.zoom);
            self.curve_hover = self
                .editor
                .curve_at(self.cursor, self.camera.zoom)
                .filter(|target| !matches!(target, CurveTarget::Segment(..)))
                .filter(|_| self.hot.is_none());
        } else if let Some(id) = self.names.hot {
            self.hot = None;
            self.hover = Some(id)
        } else if self.tool == Tool::Direct {
            self.curve_hover = if self.editor.selection_mode != SelectionMode::Auto {
                self.editor.curve_at(self.cursor, self.camera.zoom)
            } else if (!e.modifiers.alt && self.over_round())
                || self
                    .joint_badge()
                    .is_some_and(|(rect, _, _)| rect.contains(p))
            {
                None
            } else {
                self.editor.curve_at(self.cursor, self.camera.zoom)
            };
            self.follow_tension(
                e.modifiers.alt || self.editor.selection_mode != SelectionMode::Auto,
            )
        } else if matches!(self.tool, Tool::Build | Tool::Pivot) {
            let q = self.cursor;
            let busy = if self.tool == Tool::Build {
                let line = e.modifiers.alt && self.editor.strand_at(q, self.camera.zoom).is_some();
                !e.modifiers.shift && (line || self.editor.region_at(q).is_some())
            } else {
                self.pivot_marker().is_some()
            };
            self.hover = if busy { None } else { self.shape_at(q) };
        } else if self.tool == Tool::Serif {
            let (q, z) = (self.cursor, self.camera.zoom);
            let busy = self.editor.serif_handle_at(q, z).is_some()
                || self.editor.serif_edge_at(q, z).is_some();
            self.hover = if busy { None } else { self.shape_at(q) };
        } else if self.tool == Tool::Ornament {
            self.hover_ornament()
        } else if self.tool == Tool::Width {
            let (q, z) = (self.cursor, self.camera.zoom);
            let radius = 11. / z;
            let busy = self.editor.width_handle_at(q, radius).is_some()
                || self.editor.width_spine_at(q, radius).is_some();
            self.hover = if busy { None } else { self.shape_at(q) };
        } else if self.tool == Tool::Text {
            self.hover = self
                .editor
                .text_at(self.cursor, self.camera.zoom)
                .filter(|_| self.editor.typing().is_none());
        } else if self.tool == Tool::Select {
            self.hot = self
                .editor
                .handle_at(self.cursor, self.camera.zoom)
                .filter(|_| !self.over_round());
            self.hover = if self.hot.is_none()
                && !self.over_round()
                && (e.modifiers.shift || !self.editor.turn_at(self.cursor, self.camera.zoom))
            {
                self.editor.hit(self.cursor, self.camera.zoom)
            } else {
                None
            };
        }
        cx.notify()
    }
    fn up(&mut self, e: &MouseUpEvent, w: &mut Window, cx: &mut Context<Self>) {
        self.let_go(e, cx);
        if self.editor.dragging() || self.pan.is_some() {
            return;
        }
        // The press forgot what lies under the pointer. Without this, the
        // pointer would not tell it until the mouse moves again.
        let rest = MouseMoveEvent {
            position: e.position,
            pressed_button: None,
            modifiers: e.modifiers,
        };
        self.motion(&rest, w, cx)
    }
    fn let_go(&mut self, e: &MouseUpEvent, cx: &mut Context<Self>) {
        if self.variations.is_some() {
            return;
        }
        if self.scripted() || (e.button == MouseButton::Middle && self.pan.is_none()) {
            return;
        }
        if self.drop_panel() || self.drop_lift() || self.drop_carried() {
            cx.notify();
            return;
        }
        if let Some((id, start_x, val)) = self.badge_scrub.take()
            && (pt(e.position).x - start_x).abs() < 3.
        {
            self.editor.cancel();
            self.scrub = None;
            let text = format!("{val:.1}");
            let text = text.strip_suffix(".0").unwrap_or(&text).to_string();
            self.number = Some(NumberInput {
                field: Field::Relation(id),
                percent: false,
                text,
            });
            cx.notify();
            return;
        }
        if let Some(scrub) = &mut self.scrub {
            self.editor.drag_to(
                scrub.advance(pt(e.position).x, e.modifiers.shift),
                false,
                0.,
            );
        }
        if let Some(pull) = self.ornaments.pull.take() {
            self.editor.drag_to(pull.place(pt(e.position)), false, 0.)
        }
        if !self.ornaments.stroke.is_empty() {
            self.finish_stroke();
            cx.notify();
            return;
        }
        self.letters.selecting = false;
        self.names.selecting = false;
        self.pen.release();
        if let Some((handle, _)) = self.pairing.take() {
            // Canceling the press brings the previous selection back.
            self.editor.cancel();
            self.editor.toggle_handle(handle);
            self.target = None;
            cx.notify();
            return;
        }
        if self.pan.take().is_none() && self.editor.dragging() {
            if self.scrub.is_some()
                && matches!(self.target,Some(CurveTarget::Anchor(k)) if self.editor.fillet_value(k).is_some_and(|v| v > 0.))
            {
                self.target = None;
            }
            let round = self.editor.rounding();
            let click = self.editor.pivoting().is_some() && !self.editor.pivot_moved();
            if click && self.tool == Tool::Select {
                // Near a corner, a click still selects what lies there.
                self.editor.press(self.cursor, self.camera.zoom, false)
            }
            self.editor.finish();
            if round {
                self.target = self
                    .editor
                    .anchors()
                    .first()
                    .copied()
                    .map(CurveTarget::Anchor)
            }
            if matches!(self.target,Some(CurveTarget::Anchor(k)) if !self.editor.anchors().contains(&k))
            {
                self.target = None
            }
            self.scrub = None;
            if !matches!(
                self.tool,
                Tool::Direct
                    | Tool::Build
                    | Tool::Pivot
                    | Tool::Serif
                    | Tool::Width
                    | Tool::Text
                    | Tool::Ornament
                    | Tool::Pencil
            ) {
                self.tool = Tool::Select;
            }
            self.hover = None;
            self.hot = None;
            if click && self.tool == Tool::Pivot && self.pivot_marker().is_none() {
                self.click_pivot(self.world(pt(e.position)), e.modifiers.shift)
            }
        }
        cx.notify()
    }
    /// Follow Alt and Shift while a shape is drawn or scaled, even if the pointer rests.
    fn modifiers(&mut self, e: &ModifiersChangedEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.variations.is_some() {
            return;
        }
        if (self.editor.creating() || self.editor.scaling()) && !self.scripted() {
            self.editor.from_center(e.modifiers.alt);
            self.editor.drag_with_modifiers(
                self.cursor,
                e.modifiers.shift,
                self.camera.grid(),
                e.modifiers.control,
            );
            cx.notify()
        } else if self.tool == Tool::Select && !self.editor.dragging() {
            self.curve_hover = None;
            cx.notify()
        } else if matches!(
            self.tool,
            Tool::Direct | Tool::Build | Tool::Pivot | Tool::Serif | Tool::Width
        ) {
            cx.notify()
        }
    }
    /// Direction from the center to the pointer while a drag turns the selection,
    /// or would turn it.
    fn turn_cursor(&self, w: &Window) -> Option<Vec2> {
        if self.tool != Tool::Select {
            return None;
        }
        if let Some((at, _)) = self.editor.pivoting() {
            return Some(self.cursor - at);
        }
        let m = self.held(w);
        let near = !self.editor.dragging()
            && self.pan.is_none()
            && !(self.space || m.alt || m.shift)
            && self.pointing()
            && !self.over_round()
            && self.editor.turn_at(self.cursor, self.camera.zoom);
        let r = self.editor.bounds(true).filter(|_| near)?;
        Some(self.cursor - r.center())
    }
    /// Change the range during a drag and repeat the movement with it.
    fn change_range(&mut self, factor: f64, m: Modifiers, cx: &mut Context<Self>) {
        self.editor.scale_range(factor);
        self.editor
            .drag_with_modifiers(self.cursor, m.shift, self.camera.grid(), m.control);
        cx.notify()
    }
    fn wheel(&mut self, e: &ScrollWheelEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.on_canvas(pt(e.position)) {
            self.interrupt_review(w, cx);
        }
        if self.variations.is_some() {
            return;
        }
        if self.menus.close() {
            cx.notify();
            return;
        }
        let p = pt(e.position);
        let dy = f32::from(e.delta.pixel_delta(px(32.)).y) as f64;
        if self.editor.proportional_drag() && !self.scripted() {
            self.change_range((dy * 0.0015).clamp(-1., 1.).exp(), e.modifiers, cx);
            return;
        }
        if !self.on_canvas(p) || self.editor.dragging() || self.pan.is_some() || self.scripted() {
            return;
        }
        // Hold what the pointer shows now, even while the view still moves.
        let at = (p - self.view.center()).to_point();
        let zoom = self.goal().zoom / self.camera.zoom;
        let mut goal = self.camera;
        goal.zoom_at(at, zoom * (dy * 0.004).clamp(-1., 1.).exp());
        self.glide_to(goal);
        cx.notify()
    }
}
fn main() {
    let review = review::Review::from_args().unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2)
    });
    letters::read_ahead();
    // Taking pictures must not interrupt typing in another window.
    let quiet = review.as_ref().is_some_and(|r| r.capture);
    Application::new()
        .with_assets(icons::Icons)
        .run(move |cx: &mut App| {
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
            cx.open_window(
                WindowOptions {
                    focus: !quiet,
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("K-SG".into()),
                        ..Default::default()
                    }),
                    window_min_size: Some(size(px(900.), px(540.))),
                    ..Default::default()
                },
                move |w, cx| {
                    let view = cx.new(|cx| Studio::new(w, cx));
                    if review.is_none() {
                        view.update(cx, |s, _| {
                            s.open_library();
                            s.open_panels()
                        })
                    }
                    if review.is_some() {
                        view.update(cx, |s, _| {
                            s.review = review;
                            s.close_ok = true
                        });
                        let view = view.clone();
                        // The canvas size is known after the first frame.
                        w.on_next_frame(move |w, _| {
                            w.on_next_frame(move |w, cx| {
                                view.update(cx, |s, cx| s.start_review(w, cx))
                            })
                        });
                    }
                    let weak = view.downgrade();
                    w.on_window_should_close(cx, move |w, cx| {
                        let Some(view) = weak.upgrade() else {
                            return true;
                        };
                        let s = view.read(cx);
                        let typed = s.editor.typing().is_some_and(|t| t.count() > 0);
                        if (!s.unsaved() && !s.pen.active() && !typed) || s.close_ok {
                            return true;
                        }
                        let answer = w.prompt(
                            gpui::PromptLevel::Warning,
                            "保存していない変更を破棄しますか？",
                            Some("先に保存する場合は Cancel を押してください。"),
                            &["Cancel", "Discard"],
                            cx,
                        );
                        w.spawn(cx, async move |cx| {
                            if matches!(answer.await, Ok(1)) {
                                let _ = cx.update(|w, cx| {
                                    view.update(cx, |s, _| s.close_ok = true);
                                    w.remove_window()
                                });
                            }
                        })
                        .detach();
                        false
                    });
                    view
                },
            )
            .expect("K-SG window");
            if !quiet {
                cx.activate(true)
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scrub_continues_outside_and_changes_speed_without_jumping() {
        let mut scrub = Scrub::new(1210., 0.01);
        assert_eq!(scrub.advance(1410., false).x, 2.);
        assert_eq!(scrub.advance(1410., true).x, 2.);
        assert_eq!(scrub.advance(1450., true).x, 4.);
        assert_eq!(scrub.advance(-50., false).x, -11.);
        assert_eq!(scrub.advance(-50., false).x, -11.);
    }
    #[test]
    fn enter_displayed_units() {
        let mut input = NumberInput {
            field: Field::Twist,
            percent: true,
            text: "-350".into(),
        };
        assert_eq!(input.value(), Some(-3.5));
        input.percent = false;
        input.text = "24.5".into();
        assert_eq!(input.value(), Some(24.5));
        for invalid in ["-", ".", "1.2.3", "NaN", "inf"] {
            input.text = invalid.into();
            assert_eq!(input.value(), None);
        }
    }
}

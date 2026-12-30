//! Context (right-click) and radial (`Tab`) menus with icon-first layout.
use super::*;
use crate::{icons::*, paint::pos, workspace::tip};
use gpui::{
    Div, Edges, FontWeight, PathBuilder, Stateful, anchored, canvas, deferred, div, point, px, rgb,
    rgba,
};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_8, TAU};

/// Inner deadzone radius of the radial menu in pixels.
const RADIAL_DEADZONE: f64 = 28.;
/// Inner and outer radii of the 8 radial sectors in pixels.
const RADIAL_IN: f64 = 36.;
const RADIAL_OUT: f64 = 128.;
/// Radius where each sector's icon + auxiliary label sits.
const RADIAL_MID: f64 = 84.;
/// Half-size of the radial menu overlay box.
const RADIAL_BOX: f64 = RADIAL_OUT + 18.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Submenu {
    Effects,
    Symmetry,
    Relations,
    Combine,
    Arrange,
    Anchor,
    Curve,
    Direct,
}

impl Submenu {
    fn title(self) -> &'static str {
        match self {
            Self::Effects => "Effects",
            Self::Symmetry => "Make symmetric",
            Self::Relations => "Relations",
            Self::Combine => "Combine",
            Self::Arrange => "Arrange",
            Self::Anchor => "Anchor",
            Self::Curve => "Curve",
            Self::Direct => "Direct selection",
        }
    }
    fn subtitle(self) -> &'static str {
        match self {
            Self::Effects => "非破壊の変形を追加",
            Self::Symmetry => "形を対称にする",
            Self::Relations => "図形や点の関係を保つ",
            Self::Combine => "複数の図形を組み合わせる",
            Self::Arrange => "反転・グループ・重なり順",
            Self::Anchor => "点の種類を切り替え",
            Self::Curve => "曲線とパスの調整",
            Self::Direct => "表示・連動モード",
        }
    }
}

#[derive(Clone)]
pub(crate) struct ContextMenu {
    /// Window coordinates where the menu is anchored.
    pub at: Point,
    /// Open 2nd-level submenu, if any.
    pub submenu: Option<Submenu>,
    /// True when launched directly into a visual grid picker from the radial menu.
    pub direct_submenu: bool,
}

#[derive(Clone)]
pub(crate) struct RadialMenu {
    /// Center in window coordinates, clamped inside the canvas view.
    pub center: Point,
    /// Latest pointer position in window coordinates.
    pub pointer: Point,
    /// Stays open after a short tap without dragging so the user can click a slice.
    pub sticky: bool,
    /// Tool active when the menu opened.
    pub tool: Tool,
}

#[derive(Default)]
pub(crate) struct Menus {
    pub context: Option<ContextMenu>,
    pub radial: Option<RadialMenu>,
}

impl Menus {
    pub fn open(&self) -> bool {
        self.context.is_some() || self.radial.is_some()
    }
    pub fn close(&mut self) -> bool {
        let had = self.open();
        self.context = None;
        self.radial = None;
        had
    }
}

#[derive(Clone)]
enum MenuCmd {
    Action(Action),
    Submenu(Submenu),
    DeletePoints,
}

#[derive(Clone)]
struct MenuItem {
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    shortcut: &'static str,
    hint: &'static str,
    cmd: MenuCmd,
    enabled: bool,
    active: bool,
}

impl MenuItem {
    fn action(
        id: &'static str,
        icon: &'static str,
        label: &'static str,
        shortcut: &'static str,
        hint: &'static str,
        action: Action,
    ) -> Self {
        Self {
            id,
            icon,
            label,
            shortcut,
            hint,
            cmd: MenuCmd::Action(action),
            enabled: true,
            active: false,
        }
    }
    fn submenu(
        id: &'static str,
        icon: &'static str,
        label: &'static str,
        hint: &'static str,
        sub: Submenu,
    ) -> Self {
        Self {
            id,
            icon,
            label,
            shortcut: "",
            hint,
            cmd: MenuCmd::Submenu(sub),
            enabled: true,
            active: false,
        }
    }
    fn enabled(mut self, ok: bool, reason: &'static str) -> Self {
        self.enabled = ok;
        if !ok && !reason.is_empty() {
            self.hint = reason;
        }
        self
    }
    fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }
}

/// Map a pointer offset from the radial center to one of 8 fixed sectors (0 = Top, clockwise).
pub(crate) fn radial_sector(center: Point, pointer: Point) -> Option<usize> {
    let v = pointer - center;
    if v.hypot() < RADIAL_DEADZONE {
        return None;
    }
    // 0 = straight up (-PI/2), increasing clockwise.
    let mut angle = v.y.atan2(v.x) + FRAC_PI_2 + FRAC_PI_8;
    if angle < 0. {
        angle += TAU;
    }
    Some(((angle / (TAU / 8.)).floor() as usize) % 8)
}

pub(crate) fn relation_icon(kind: RelationKind) -> &'static str {
    use RelationKind::*;
    match kind {
        EqualWidth => REL_EQ_WIDTH,
        EqualSpacing => REL_EQ_SPACE,
        EqualLength => REL_EQ_LENGTH,
        EqualRadius => REL_EQ_RADIUS,
        Horizontal => REL_HORIZONTAL,
        Vertical => REL_VERTICAL,
        Parallel => REL_PARALLEL,
        Perpendicular => REL_PERP,
        Tangent => REL_TANGENT,
        Coincident => REL_COINCIDENT,
        Distance => REL_DISTANCE,
        MinDistance => REL_MIN_DIST,
        MaxWidth => REL_MAX_WIDTH,
        MinWidth => REL_MIN_WIDTH,
        Fixed => REL_FIXED,
    }
}

fn effect_icon(effect: Effect) -> &'static str {
    match effect {
        Effect::CornerPin { .. } => FX_PIN,
        Effect::Twist { .. } => FX_TWIST,
        Effect::Bevel { .. } => FX_BEVEL,
        Effect::Bend { .. } => FX_BEND,
        Effect::Wave { .. } => FX_WAVE,
        Effect::Bulge { .. } => FX_BULGE,
        Effect::Offset { .. } => FX_OFFSET,
        Effect::Pucker { .. } => FX_PUCKER,
        Effect::Repeat { .. } => FX_REPEAT,
        Effect::Extrude { .. } => FX_EXTRUDE,
    }
}

fn effect_hint(effect: Effect) -> &'static str {
    match effect {
        Effect::CornerPin { .. } => "四隅を動かして遠近・自由変形します (Q)",
        Effect::Twist { .. } => "中心からねじります",
        Effect::Bevel { .. } => "角を面取り・丸め・えぐります",
        Effect::Bend { .. } => "全体を弓なりに曲げます",
        Effect::Wave { .. } => "波打つように変形します",
        Effect::Bulge { .. } => "中央を膨らませる、または絞ります",
        Effect::Offset { .. } => "輪郭を外へ広げる、または縮めます",
        Effect::Pucker { .. } => "辺を内側へ絞る、または外へ膨らませます",
        Effect::Repeat { .. } => "円周上や直線状に複製を並べます",
        Effect::Extrude { .. } => "奥行きのある側面を付けます",
    }
}

impl Studio {
    pub(crate) fn close_menus(&mut self) -> bool {
        self.menus.close()
    }
    /// Open the right-click context menu at `window_pos`, or cancel active drag/transform.
    pub(crate) fn right_down(
        &mut self,
        e: &MouseDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.variations.is_some() || self.scripted() {
            return;
        }
        // Keep existing right-click cancel behavior during modal transforms or symmetry placement.
        if self.shaping.is_some() || self.editor.transforming().is_some() {
            self.cancel_transform(e, w, cx);
            return;
        }
        if self.editor.dragging()
            || self.pan.is_some()
            || !self.ornaments.stroke.is_empty()
            || self.pen.active()
        {
            return;
        }
        let p = pt(e.position);
        if !self.on_canvas(p) {
            if self.menus.close() {
                cx.notify();
            }
            return;
        }
        self.focus.focus(w);
        self.settle_rename();
        let named = self.choose_named(p, w);
        self.open_context_menu(p, e.modifiers.shift || named);
        cx.notify();
    }
    pub(crate) fn open_context_menu(&mut self, window_pos: Point, shift: bool) {
        let q = self.world(window_pos);
        self.cursor = q;
        // If right-clicking an unselected shape in Select tool, select it first so actions target it.
        if self.tool == Tool::Select
            && !shift
            && let Some(id) = self.editor.hit(q, self.camera.zoom)
            && !self.editor.selected().contains(&id)
        {
            self.editor.select(Some(id), false);
        }
        self.menus.radial = None;
        self.menus.context = Some(ContextMenu {
            at: window_pos,
            submenu: None,
            direct_submenu: false,
        });
    }
    /// Open the radial menu on `Tab` key press (ignore auto-repeat).
    pub(crate) fn open_radial(&mut self, center_window: Point) {
        let margin = RADIAL_OUT + 14.;
        let clamped = if self.view.width() > margin * 2. && self.view.height() > margin * 2. {
            Point::new(
                center_window
                    .x
                    .clamp(self.view.x0 + margin, self.view.x1 - margin),
                center_window
                    .y
                    .clamp(self.view.y0 + margin, self.view.y1 - margin),
            )
        } else {
            center_window
        };
        self.menus.context = None;
        self.menus.radial = Some(RadialMenu {
            center: clamped,
            pointer: clamped,
            sticky: false,
            tool: self.tool,
        });
    }
    /// Called on `Tab` key up: executes the flicked sector or switches to sticky click mode.
    pub(crate) fn release_radial(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(r) = self.menus.radial.clone() else {
            return;
        };
        if r.sticky {
            return;
        }
        if let Some(sector) = radial_sector(r.center, r.pointer) {
            let items = self.radial_items(r.tool);
            self.menus.radial = None;
            if let Some(item) = items.get(sector)
                && item.enabled
            {
                self.run_menu_cmd(item.cmd.clone(), r.center, w, cx);
            }
            cx.notify();
        } else if let Some(radial) = self.menus.radial.as_mut() {
            // Short tap without moving: keep open so the user can click a slice.
            radial.sticky = true;
            cx.notify();
        }
    }
    /// Update pointer position while radial menu is open. Returns true if consumed.
    pub(crate) fn radial_motion(&mut self, window_pos: Point) -> bool {
        if let Some(r) = self.menus.radial.as_mut() {
            r.pointer = window_pos;
            true
        } else {
            false
        }
    }
    /// Hint text for the status bar while a menu is open.
    pub(crate) fn menu_hint(&self) -> Option<String> {
        if let Some(r) = &self.menus.radial {
            let items = self.radial_items(r.tool);
            if let Some(idx) = radial_sector(r.center, r.pointer)
                && let Some(item) = items.get(idx)
            {
                let key = if item.shortcut.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", item.shortcut)
                };
                return Some(format!(
                    "{}{key}   ·   {}",
                    item.label,
                    if item.hint.is_empty() {
                        "離すと実行、またはクリックで実行"
                    } else {
                        item.hint
                    }
                ));
            }
            return Some(if r.sticky {
                "アイコンをクリックして実行   ·   Esc または Tab で閉じる".into()
            } else {
                "方向へ動かして Tab を離すと実行   ·   動かさず離すとクリック選択".into()
            });
        }
        if self.menus.context.is_some() {
            return Some("操作を選んでクリック   ·   Esc で閉じる".into());
        }
        None
    }
    fn run_menu_cmd(
        &mut self,
        cmd: MenuCmd,
        anchor: Point,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match cmd {
            MenuCmd::Action(action) => {
                self.menus.close();
                self.act(action, w, cx);
            }
            MenuCmd::Submenu(sub) => {
                self.menus.radial = None;
                self.menus.context = Some(ContextMenu {
                    at: anchor,
                    submenu: Some(sub),
                    direct_submenu: true,
                });
                cx.notify();
            }
            MenuCmd::DeletePoints => {
                self.menus.close();
                if !self.editor.anchors().is_empty() {
                    if self.editor.join_target().is_some() {
                        self.note =
                            "Ctrl J で端点を結合するか、パスを1つだけクリックしてください".into();
                    } else if self.editor.delete_points() {
                        self.target = None;
                        self.curve_hover = None;
                    } else {
                        self.note = "開いたパスは2点、閉じたパスは3点が必要です".into();
                    }
                }
                cx.notify();
            }
        }
    }
    fn can_expand_selection(&self) -> bool {
        let ed = &self.editor;
        !ed.selected().is_empty()
            && ed.selected().iter().any(|&id| {
                let i = ed.item(id);
                !i.deformers().is_empty()
                    || !i.serifs().is_empty()
                    || !i.widths().is_empty()
                    || i.skeleton().is_some()
                    || i.min_width > 0.
            })
    }
    fn has_selection_frames(&self) -> bool {
        self.editor
            .selected()
            .iter()
            .any(|&id| self.editor.item(id).kind.frame())
    }
    fn has_relations_available(&self) -> bool {
        let ed = &self.editor;
        !ed.sealed()
            && (RelationKind::ALL.into_iter().any(|k| ed.can_relate(k))
                || ed.selected().len() > 1
                || ed.anchors().len() > 1)
    }
    fn context_root_items(&self) -> Vec<Option<MenuItem>> {
        let ed = &self.editor;
        let selected = ed.selected().len();
        let sealed = ed.sealed();
        if selected == 0 {
            return vec![
                Some(MenuItem::action(
                    "ctx-paste",
                    PASTE,
                    "Paste",
                    "Ctrl+V",
                    "コピーした図形を貼り付けます",
                    Action::Paste,
                )),
                Some(MenuItem::action(
                    "ctx-fit",
                    FIT,
                    "Fit all",
                    "Home",
                    "全体が収まるように表示します",
                    Action::Fit(false),
                )),
                None,
                Some(
                    MenuItem::action(
                        "ctx-grid",
                        GRID,
                        "Grid",
                        "G",
                        "グリッドの表示を切り替えます",
                        Action::Grid,
                    )
                    .active(self.grid),
                ),
                Some(
                    MenuItem::action(
                        "ctx-snap",
                        SNAP,
                        "Snap",
                        "X",
                        "グリッドへの吸着を切り替えます",
                        Action::Snap,
                    )
                    .active(ed.snap),
                ),
                Some(
                    MenuItem::action(
                        "ctx-smart",
                        NEXT,
                        "Smart guides",
                        "M",
                        "ほかの図形の位置に吸着します",
                        Action::Smart,
                    )
                    .active(ed.smart),
                ),
                None,
                Some(
                    MenuItem::action(
                        "ctx-undo",
                        UNDO,
                        "Undo",
                        "Ctrl+Z",
                        "元に戻します",
                        Action::Undo,
                    )
                    .enabled(ed.can_undo(), "戻せる操作がありません"),
                ),
                Some(
                    MenuItem::action(
                        "ctx-redo",
                        REDO,
                        "Redo",
                        "Ctrl+Y",
                        "やり直します",
                        Action::Redo,
                    )
                    .enabled(ed.can_redo(), "やり直せる操作がありません"),
                ),
            ];
        }
        if self.tool == Tool::Direct {
            let has_anchors = !ed.anchors().is_empty();
            return vec![
                Some(
                    MenuItem::submenu(
                        "ctx-anchor",
                        ANCHOR_SMOOTH,
                        "Anchor",
                        "点の種類（Corner / Smooth / Symmetric / Auto）",
                        Submenu::Anchor,
                    )
                    .enabled(has_anchors, "アンカーポイントを選択すると使えます"),
                ),
                Some(MenuItem::submenu(
                    "ctx-curve",
                    HARMONIZE,
                    "Curve",
                    "Harmonize / Lock G2 / Inspect / Add tips / Join",
                    Submenu::Curve,
                )),
                Some(MenuItem::submenu(
                    "ctx-direct",
                    CURVATURE,
                    "Direct selection",
                    "Curvature / Joints / Mirror edits / Proportional",
                    Submenu::Direct,
                )),
                Some(
                    MenuItem::submenu(
                        "ctx-relations",
                        RELATIONS,
                        "Relations",
                        "図形や点に拘束・関係を付けます",
                        Submenu::Relations,
                    )
                    .enabled(
                        self.has_relations_available(),
                        "関係を付けられる図形や点を選ぶと使えます",
                    ),
                ),
                None,
                Some(
                    MenuItem::submenu(
                        "ctx-effects",
                        FX_MENU,
                        "Effects",
                        "Bend / Twist / Bevel などの非破壊エフェクト",
                        Submenu::Effects,
                    )
                    .enabled(
                        !sealed && !self.has_selection_frames(),
                        "この選択には Effects をかけられません",
                    ),
                ),
                Some(
                    MenuItem::submenu(
                        "ctx-sym",
                        SYM_MIRROR,
                        "Make symmetric",
                        "Mirror / Point / Radial で対称にします",
                        Submenu::Symmetry,
                    )
                    .enabled(
                        !sealed && ed.curve_id().is_some(),
                        "単一の図形を選ぶと使えます",
                    ),
                ),
                None,
                Some(MenuItem {
                    id: "ctx-del-pt",
                    icon: DELETE_ICON,
                    label: "Delete points",
                    shortcut: "Del",
                    hint: if has_anchors {
                        "選択中の点を削除します"
                    } else {
                        "削除する点を選択してください"
                    },
                    cmd: MenuCmd::DeletePoints,
                    enabled: has_anchors,
                    active: false,
                }),
            ];
        }
        // Select tool (or other tools with selection)
        let frame = self.has_selection_frames();
        let can_sym = !sealed && ed.curve_id().is_some();
        let can_combine = !sealed && !frame && selected >= 2;
        vec![
            Some(
                MenuItem::submenu(
                    "ctx-effects",
                    FX_MENU,
                    "Effects",
                    "非破壊の変形エフェクトを追加・確定",
                    Submenu::Effects,
                )
                .enabled(!sealed && !frame, "フレームには Effects をかけられません"),
            ),
            Some(
                MenuItem::submenu(
                    "ctx-sym",
                    SYM_MIRROR,
                    "Make symmetric",
                    "線対称・点対称・放射対称にする",
                    Submenu::Symmetry,
                )
                .enabled(can_sym, "1つの図形を選ぶと使えます"),
            ),
            Some(
                MenuItem::submenu(
                    "ctx-relations",
                    RELATIONS,
                    "Relations",
                    "幅・間隔・平行・固定などの関係を付けます",
                    Submenu::Relations,
                )
                .enabled(
                    self.has_relations_available(),
                    "関係を付けられる図形を選ぶと使えます",
                ),
            ),
            Some(
                MenuItem::submenu(
                    "ctx-combine",
                    COMBINE,
                    "Combine",
                    "Union / Subtract / Metaball / Blend / Mask",
                    Submenu::Combine,
                )
                .enabled(
                    can_combine
                        || ed.selected_metaball().is_some()
                        || ed.selected_morph().is_some(),
                    "2つ以上の図形を選ぶと使えます",
                ),
            ),
            Some(MenuItem::submenu(
                "ctx-arrange",
                ARRANGE,
                "Arrange",
                "反転・グループ化・重なり順",
                Submenu::Arrange,
            )),
            Some(
                MenuItem::action(
                    "ctx-curvature",
                    CURVATURE,
                    "Curvature",
                    "K",
                    "曲がりの強さを線の長さで示します",
                    Action::Curvature,
                )
                .active(self.comb),
            ),
            None,
            Some(MenuItem::action(
                "ctx-dup",
                DUPLICATE,
                "Duplicate",
                "Ctrl+D",
                "選択中の図形を複製します",
                Action::Edit(Command::Duplicate),
            )),
            Some(MenuItem::action(
                "ctx-copy",
                COPY,
                "Copy",
                "Ctrl+C",
                "選択中の図形をコピーします",
                Action::Copy,
            )),
            Some(MenuItem::action(
                "ctx-delete",
                DELETE_ICON,
                "Delete",
                "Del",
                "選択中の図形を削除します",
                Action::Edit(Command::Delete),
            )),
        ]
    }
    fn submenu_items(&self, sub: Submenu) -> Vec<MenuItem> {
        let ed = &self.editor;
        let count = ed.selected().len();
        let sealed = ed.sealed();
        match sub {
            Submenu::Effects => {
                let mut items: Vec<MenuItem> = Effect::all()
                    .into_iter()
                    .map(|effect| {
                        let shortcut = if matches!(effect, Effect::CornerPin { .. }) {
                            "Q"
                        } else {
                            ""
                        };
                        MenuItem::action(
                            effect.name(),
                            effect_icon(effect),
                            effect.name(),
                            shortcut,
                            effect_hint(effect),
                            Action::Effect(EffectEdit::Add(effect)),
                        )
                    })
                    .collect();
                items.push(
                    MenuItem::action(
                        "fx-expand",
                        EXPAND,
                        "Expand",
                        "",
                        "エフェクトを確定してパスに変換します",
                        Action::Effect(EffectEdit::Expand),
                    )
                    .enabled(
                        self.can_expand_selection(),
                        "確定できるエフェクトがありません",
                    ),
                );
                items
            }
            Submenu::Symmetry => {
                let has_axis = ed.symmetry_axis().is_some();
                let mut items = vec![
                    MenuItem::action(
                        "sym-mirror",
                        SYM_MIRROR,
                        "Mirror",
                        "",
                        "軸の片側をもう片側へ反転して対称にします",
                        Action::Shape(SymmetryKind::Mirror),
                    )
                    .active(self.shaping == Some(SymmetryKind::Mirror)),
                    MenuItem::action(
                        "sym-point",
                        SYM_POINT,
                        "Point",
                        "",
                        "中心に対して180°回転対称にします",
                        Action::Shape(SymmetryKind::Point),
                    )
                    .active(self.shaping == Some(SymmetryKind::Point)),
                    MenuItem::action(
                        "sym-radial",
                        SYM_RADIAL,
                        "Radial",
                        "",
                        "中心の周りに放射対称で並べます",
                        Action::Shape(SymmetryKind::Radial),
                    )
                    .active(self.shaping == Some(SymmetryKind::Radial)),
                    MenuItem::action(
                        "sym-release",
                        SYM_RELEASE,
                        "Release",
                        "",
                        "対称の連動を解除します（形はそのまま）",
                        Action::ReleaseSymmetry,
                    )
                    .enabled(has_axis, "保存された対称がありません"),
                ];
                if self.tool == Tool::Direct {
                    items.push(
                        MenuItem::action(
                            "sym-mirror-edits",
                            MIRROR_EDITS,
                            "Mirror edits",
                            "B",
                            "対称な点を連動して動かします",
                            Action::Symmetry,
                        )
                        .active(ed.mirror),
                    );
                }
                items
            }
            Submenu::Relations => {
                let several = ed.selected().len() > 1 || ed.anchors().len() > 1;
                RelationKind::ALL
                    .into_iter()
                    .filter_map(|kind| {
                        let fits = ed.can_relate(kind);
                        if !fits && !several {
                            return None;
                        }
                        let on = fits && ed.related(kind).is_some();
                        Some(
                            MenuItem::action(
                                kind.name(),
                                relation_icon(kind),
                                kind.name(),
                                "",
                                kind.about(),
                                Action::Relate(kind),
                            )
                            .enabled(fits, "この選択には付けられません")
                            .active(on),
                        )
                    })
                    .collect()
            }
            Submenu::Combine => {
                let current = ed.selected_effect(Channel::Fill).map(|f| f.operation);
                let multi = count >= 2 && !sealed;
                let has_metaball = ed.selected_metaball().is_some();
                let has_blend = ed.selected_morph().is_some();
                let masked = ed.selected().iter().any(|&id| {
                    let groups = ed.doc().groups();
                    ed.doc()
                        .chain(ed.item(id))
                        .any(|g| groups[&g].mask.is_some())
                });
                let mut items = vec![
                    MenuItem::action(
                        "comb-union",
                        BOOL_UNION,
                        "Union",
                        "",
                        "重なる図形を合体します",
                        Action::Boolean(Channel::Fill, Some(Operation::Union)),
                    )
                    .enabled(multi, "2つ以上の図形を選ぶと使えます")
                    .active(current == Some(Operation::Union)),
                    MenuItem::action(
                        "comb-subtract",
                        BOOL_SUBTRACT,
                        "Subtract",
                        "",
                        "手前の図形で奥を切り抜きます",
                        Action::Boolean(Channel::Fill, Some(Operation::Subtract)),
                    )
                    .enabled(multi, "2つ以上の図形を選ぶと使えます")
                    .active(current == Some(Operation::Subtract)),
                    MenuItem::action(
                        "comb-intersect",
                        BOOL_INTERSECT,
                        "Intersect",
                        "",
                        "重なっている部分だけを残します",
                        Action::Boolean(Channel::Fill, Some(Operation::Intersect)),
                    )
                    .enabled(multi, "2つ以上の図形を選ぶと使えます")
                    .active(current == Some(Operation::Intersect)),
                    MenuItem::action(
                        "comb-xor",
                        BOOL_XOR,
                        "XOR",
                        "",
                        "重なりを除いた部分を残します",
                        Action::Boolean(Channel::Fill, Some(Operation::Xor)),
                    )
                    .enabled(multi, "2つ以上の図形を選ぶと使えます")
                    .active(current == Some(Operation::Xor)),
                    MenuItem::action(
                        "comb-metaball",
                        METABALL,
                        if has_metaball {
                            "Release blob"
                        } else {
                            "Metaball"
                        },
                        if has_metaball {
                            "Ctrl+Shift+B"
                        } else {
                            "Ctrl+B"
                        },
                        if has_metaball {
                            "メタボールを解除します"
                        } else {
                            "離れた図形を滑らかにつなぎます"
                        },
                        if has_metaball {
                            Action::ReleaseMetaball
                        } else {
                            Action::Metaball
                        },
                    )
                    .enabled(has_metaball || multi, "2つ以上の図形を選ぶと使えます")
                    .active(has_metaball),
                    MenuItem::action(
                        "comb-blend",
                        BLEND,
                        if has_blend { "Release blend" } else { "Blend" },
                        if has_blend { "" } else { "Ctrl+Alt+B" },
                        if has_blend {
                            "Blend を解除します"
                        } else {
                            "2つの図形の中間の形を作ります"
                        },
                        if has_blend {
                            Action::ReleaseBlend
                        } else {
                            Action::Blend
                        },
                    )
                    .enabled(
                        has_blend || (count == 2 && !sealed),
                        "2つの図形を選ぶと使えます",
                    )
                    .active(has_blend),
                    MenuItem::action(
                        "comb-mask",
                        MASK,
                        if masked { "Release mask" } else { "Mask" },
                        if masked { "Ctrl+Shift+M" } else { "Ctrl+M" },
                        if masked {
                            "マスクを解除します"
                        } else {
                            "一番手前の図形で切り抜きます"
                        },
                        if masked {
                            Action::ReleaseMask
                        } else {
                            Action::Mask
                        },
                    )
                    .enabled(masked || multi, "2つ以上の図形を選ぶと使えます")
                    .active(masked),
                ];
                if current.is_some() {
                    items.push(MenuItem::action(
                        "comb-release-bool",
                        REMOVE,
                        "Release",
                        "",
                        "Pathfinder の合成を解除します",
                        Action::Boolean(Channel::Fill, None),
                    ));
                }
                items
            }
            Submenu::Arrange => {
                let can_group = count > 1 && !(sealed && ed.selected_copy().is_some());
                let can_ungroup = ed.selected_group().is_some() && !sealed;
                vec![
                    MenuItem::action(
                        "arr-fliph",
                        FLIP_H,
                        "Flip H",
                        "O",
                        "左右に反転します",
                        Action::Flip(false),
                    ),
                    MenuItem::action(
                        "arr-flipv",
                        FLIP_V,
                        "Flip V",
                        "Shift+O",
                        "上下に反転します",
                        Action::Flip(true),
                    ),
                    MenuItem::action(
                        "arr-group",
                        GROUP,
                        "Group",
                        "Ctrl+G",
                        "選択中の図形をグループにします",
                        Action::Group,
                    )
                    .enabled(can_group, "2つ以上の図形を選ぶと使えます"),
                    MenuItem::action(
                        "arr-ungroup",
                        UNGROUP,
                        "Ungroup",
                        "Ctrl+Shift+G",
                        "グループを解除します",
                        Action::Ungroup,
                    )
                    .enabled(can_ungroup, "グループを選ぶと使えます"),
                    MenuItem::action(
                        "arr-raise",
                        RAISE,
                        "Raise",
                        "Ctrl+]",
                        "1つ手前へ移動します",
                        Action::Edit(Command::Raise),
                    ),
                    MenuItem::action(
                        "arr-lower",
                        LOWER,
                        "Lower",
                        "Ctrl+[",
                        "1つ奥へ移動します",
                        Action::Edit(Command::Lower),
                    ),
                ]
            }
            Submenu::Anchor => {
                let now = ed.selected_kind().flatten();
                vec![
                    MenuItem::action(
                        "anc-corner",
                        ANCHOR_CORNER,
                        "Corner",
                        "",
                        "左右のハンドルが別々に動きます",
                        Action::Anchor(AnchorKind::Corner),
                    )
                    .active(now == Some(AnchorKind::Corner)),
                    MenuItem::action(
                        "anc-smooth",
                        ANCHOR_SMOOTH,
                        "Smooth",
                        "",
                        "左右のハンドルが一直線を保ちます",
                        Action::Anchor(AnchorKind::Smooth),
                    )
                    .active(now == Some(AnchorKind::Smooth)),
                    MenuItem::action(
                        "anc-sym",
                        ANCHOR_SYMMETRIC,
                        "Symmetric",
                        "",
                        "左右のハンドルが同じ長さで一直線を保ちます",
                        Action::Anchor(AnchorKind::Symmetric),
                    )
                    .active(now == Some(AnchorKind::Symmetric)),
                    MenuItem::action(
                        "anc-auto",
                        ANCHOR_AUTO,
                        "Auto",
                        "",
                        "隣の点に合わせてハンドルを自動で決めます",
                        Action::Anchor(AnchorKind::Auto),
                    )
                    .active(now == Some(AnchorKind::Auto)),
                ]
            }
            Submenu::Curve => {
                let has_anchors = !ed.anchors().is_empty();
                let joints = ed.selected_junctions();
                let lockable = joints.iter().any(|j| j.lockable);
                let locked = lockable
                    && ed.curve_id().is_some_and(|id| {
                        let locks = &ed.item(id).g2_locks;
                        joints
                            .iter()
                            .filter(|j| j.lockable)
                            .all(|j| locks.contains(&j.index))
                    });
                vec![
                    MenuItem::action(
                        "crv-harmonize",
                        HARMONIZE,
                        "Harmonize",
                        "Y",
                        "接続点を少し動かして G2 にします",
                        Action::Harmonize,
                    ),
                    MenuItem::action(
                        "crv-balance",
                        CURVE,
                        "Balance",
                        "",
                        "左右のハンドルの張りをそろえます",
                        Action::Balance,
                    ),
                    MenuItem::action(
                        "crv-g2",
                        LOCK_G2,
                        "Lock G2",
                        "L",
                        "曲率の連続性 (G2) を固定します",
                        Action::LockG2,
                    )
                    .enabled(lockable, "滑らかな接続点を選ぶと使えます")
                    .active(locked),
                    MenuItem::action(
                        "crv-tips",
                        TIP_POINTS,
                        "Add tips",
                        "E",
                        "カーブの先端に点を追加します",
                        Action::Tips(None),
                    ),
                    MenuItem::action(
                        "crv-inspect",
                        INSPECT,
                        "Inspect",
                        "N",
                        "交差、急な曲がり、とがりを探します",
                        Action::Inspect,
                    ),
                    MenuItem::action(
                        "crv-join",
                        JOIN_PATH,
                        "Join",
                        "Ctrl+J",
                        "端をつなぐか、パスを閉じます",
                        Action::JoinPaths,
                    ),
                    MenuItem::action(
                        "crv-open",
                        OPEN_PATH,
                        "Open path",
                        "C",
                        "選択した点でパスを切り開きます",
                        Action::OpenPath,
                    )
                    .enabled(has_anchors, "アンカーポイントを選ぶと使えます"),
                ]
            }
            Submenu::Direct => {
                let next_sym = ed.mirroring().is_some_and(|m| m.count > 1);
                let connected = ed.proportional_mode == ProportionalMode::Connected;
                let next_mode = if connected {
                    ProportionalMode::Distance
                } else {
                    ProportionalMode::Connected
                };
                vec![
                    MenuItem::action(
                        "dir-curvature",
                        CURVATURE,
                        "Curvature",
                        "K",
                        "曲がりの強さを線の長さで示します",
                        Action::Curvature,
                    )
                    .active(self.comb),
                    MenuItem::action(
                        "dir-joints",
                        JOINTS,
                        "Joints",
                        "J",
                        "接続の滑らかさを色で示します（G0/G1/G2）",
                        Action::Continuity,
                    )
                    .active(self.diagnostics),
                    MenuItem::action(
                        "dir-mirror",
                        MIRROR_EDITS,
                        "Mirror edits",
                        "B",
                        "対称な相手や反対側を連動させます",
                        Action::Symmetry,
                    )
                    .active(ed.mirror),
                    MenuItem::action(
                        "dir-next-sym",
                        NEXT_SYM,
                        "Next symmetry",
                        "Shift+B",
                        "別の対称軸や相手に切り替えます",
                        Action::NextSymmetry,
                    )
                    .enabled(next_sym, "切り替えられる対称候補がありません"),
                    MenuItem::action(
                        "dir-prop",
                        PROPORTIONAL,
                        "Proportional",
                        "D",
                        "近くの点も一緒に動かします",
                        Action::Proportional,
                    )
                    .active(ed.proportional),
                    MenuItem::action(
                        "dir-prop-mode",
                        CURVE,
                        if connected { "Connected" } else { "Distance" },
                        "Shift+D",
                        if connected {
                            "輪郭沿いの距離（クリックで直線距離に切替）"
                        } else {
                            "直線距離（クリックで輪郭沿いに切替）"
                        },
                        Action::ProportionalMode(next_mode),
                    )
                    .enabled(
                        ed.proportional,
                        "Proportional を有効にすると切り替えられます",
                    )
                    .active(ed.proportional && connected),
                ]
            }
        }
    }
    /// Fixed 8-direction radial slots (0 = Top, clockwise). Disabled items keep their slot!
    fn radial_items(&self, tool: Tool) -> [MenuItem; 8] {
        let ed = &self.editor;
        let selected = ed.selected().len();
        let sealed = ed.sealed();
        if tool == Tool::Direct {
            let has_anchors = !ed.anchors().is_empty();
            return [
                MenuItem::submenu(
                    "rad-anchor",
                    ANCHOR_SMOOTH,
                    "Anchor",
                    "点の種類（Corner / Smooth / Symmetric / Auto）",
                    Submenu::Anchor,
                )
                .enabled(has_anchors, "点を選択すると使えます"),
                MenuItem::submenu(
                    "rad-curve",
                    HARMONIZE,
                    "Curve",
                    "Harmonize / Lock G2 / Add tips / Join / Open",
                    Submenu::Curve,
                )
                .enabled(ed.curve_id().is_some(), "パスを選択すると使えます"),
                MenuItem::action(
                    "rad-curvature",
                    CURVATURE,
                    "Curvature",
                    "K",
                    "曲がりの強さを線の長さで示します",
                    Action::Curvature,
                )
                .active(self.comb),
                MenuItem::action(
                    "rad-joints",
                    JOINTS,
                    "Joints",
                    "J",
                    "接続の滑らかさを色で示します（G0/G1/G2）",
                    Action::Continuity,
                )
                .active(self.diagnostics),
                MenuItem::action(
                    "rad-inspect",
                    INSPECT,
                    "Inspect",
                    "N",
                    "交差、急な曲がり、とがりを探します",
                    Action::Inspect,
                )
                .enabled(ed.curve_id().is_some(), "パスを選択すると使えます")
                .active(ed.report().is_some()),
                MenuItem::submenu(
                    "rad-relations",
                    RELATIONS,
                    "Relations",
                    "図形や点に拘束・関係を付けます",
                    Submenu::Relations,
                )
                .enabled(
                    self.has_relations_available(),
                    "関係を付けられる図形や点を選ぶと使えます",
                ),
                MenuItem::action(
                    "rad-mirror-edits",
                    MIRROR_EDITS,
                    "Mirror edits",
                    "B",
                    "対称な点を連動して動かします",
                    Action::Symmetry,
                )
                .active(ed.mirror),
                MenuItem::action(
                    "rad-proportional",
                    PROPORTIONAL,
                    "Proportional",
                    "D",
                    "周囲の点もなだらかに連動させます",
                    Action::Proportional,
                )
                .active(ed.proportional),
            ];
        }
        let has_sel = selected > 0;
        let frame = self.has_selection_frames();
        let can_group = selected > 1 && !(sealed && ed.selected_copy().is_some());
        let can_ungroup = ed.selected_group().is_some() && !sealed;
        let group_item = if can_ungroup && !can_group {
            MenuItem::action(
                "rad-ungroup",
                UNGROUP,
                "Ungroup",
                "Ctrl+Shift+G",
                "グループを解除します",
                Action::Ungroup,
            )
        } else {
            MenuItem::action(
                "rad-group",
                GROUP,
                "Group",
                "Ctrl+G",
                "選択中の図形をグループにします",
                Action::Group,
            )
            .enabled(can_group, "2つ以上の図形を選ぶと使えます")
        };
        [
            MenuItem::submenu(
                "rad-effects",
                FX_MENU,
                "Effects",
                "エフェクト一覧をアイコンから選びます",
                Submenu::Effects,
            )
            .enabled(has_sel && !sealed && !frame, "図形を選択すると使えます"),
            MenuItem::submenu(
                "rad-sym",
                SYM_MIRROR,
                "Symmetric",
                "対称の種類をアイコンから選びます",
                Submenu::Symmetry,
            )
            .enabled(
                !sealed && ed.curve_id().is_some(),
                "1つの図形を選ぶと使えます",
            ),
            MenuItem::action(
                "rad-fliph",
                FLIP_H,
                "Flip H",
                "O",
                "左右に反転します",
                Action::Flip(false),
            )
            .enabled(has_sel, "図形を選択すると使えます"),
            MenuItem::action(
                "rad-dup",
                DUPLICATE,
                "Duplicate",
                "Ctrl+D",
                "選択中の図形を複製します",
                Action::Edit(Command::Duplicate),
            )
            .enabled(has_sel, "図形を選択すると使えます"),
            group_item,
            MenuItem::submenu(
                "rad-combine",
                COMBINE,
                "Combine",
                "合体・くり抜き・Metaball・Blend・Mask",
                Submenu::Combine,
            )
            .enabled(
                (!sealed && !frame && selected >= 2)
                    || ed.selected_metaball().is_some()
                    || ed.selected_morph().is_some(),
                "2つ以上の図形を選ぶと使えます",
            ),
            MenuItem::submenu(
                "rad-relations",
                RELATIONS,
                "Relations",
                "幅・間隔・平行・固定などの関係を付けます",
                Submenu::Relations,
            )
            .enabled(
                self.has_relations_available(),
                "関係を付けられる図形を選ぶと使えます",
            ),
            MenuItem::action(
                "rad-curvature",
                CURVATURE,
                "Curvature",
                "K",
                "曲がりの強さを線の長さで示します",
                Action::Curvature,
            )
            .active(self.comb),
        ]
    }

    /// Render the context menu or radial menu above the workspace.
    pub(crate) fn menu_overlay(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if let Some(radial) = &self.menus.radial {
            return Some(self.render_radial(radial, cx).into_any_element());
        }
        if let Some(ctx) = &self.menus.context {
            return Some(self.render_context(ctx, cx).into_any_element());
        }
        None
    }

    fn render_context(&self, ctx: &ContextMenu, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let at = ctx.at;
        let container = if ctx.direct_submenu {
            let sub = ctx.submenu.unwrap_or(Submenu::Effects);
            self.render_submenu_card(sub, at, cx)
        } else {
            let mut root = div()
                .flex()
                .flex_col()
                .w(px(214.))
                .p(px(5.))
                .gap(px(2.))
                .rounded(px(11.))
                .border_1()
                .border_color(rgb(t.edge))
                .bg(rgb(t.panel))
                .shadow_md();
            for entry in self.context_root_items() {
                match entry {
                    None => {
                        root = root.child(div().h(px(1.)).mx(px(6.)).my(px(3.)).bg(rgb(t.edge)));
                    }
                    Some(item) => {
                        root = root.child(self.render_context_row(item, ctx.submenu, at, cx));
                    }
                }
            }
            let mut wrap = div().flex().items_start().gap(px(6.)).child(root);
            if let Some(sub) = ctx.submenu {
                wrap = wrap.child(self.render_submenu_card(sub, at, cx));
            }
            wrap
        };
        deferred(
            anchored()
                .position(pos(at))
                .snap_to_window_with_margin(Edges::all(px(10.)))
                .child(
                    div()
                        .occlude()
                        .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                            if s.menus.close() {
                                cx.notify();
                            }
                        }))
                        .child(container),
                ),
        )
        .with_priority(10)
    }

    fn render_context_row(
        &self,
        item: MenuItem,
        open_sub: Option<Submenu>,
        anchor: Point,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let t = self.theme();
        let sub_kind = match item.cmd {
            MenuCmd::Submenu(sub) => Some(sub),
            _ => None,
        };
        let is_open = sub_kind.is_some() && sub_kind == open_sub;
        let icon_bg = if is_open || item.active {
            t.accent
        } else {
            t.field
        };
        let icon_fg = if is_open || item.active {
            0xffffff
        } else if item.enabled {
            t.ink
        } else {
            t.dot
        };
        let text_fg = if !item.enabled {
            t.dot
        } else if is_open || item.active {
            t.accent
        } else {
            t.ink
        };
        let row_bg = if is_open { t.selected } else { t.panel };
        let cmd = item.cmd.clone();
        let enabled = item.enabled;
        div()
            .id(item.id)
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(34.))
            .px(px(6.))
            .rounded(px(7.))
            .bg(rgb(row_bg))
            .when(enabled, |b| {
                b.cursor_pointer()
                    .hover(|s| s.bg(rgb(t.selected)))
                    .on_hover(cx.listener(move |s, hovered, _, cx| {
                        if *hovered
                            && let Some(ctx) = s.menus.context.as_mut()
                            && ctx.submenu != sub_kind
                        {
                            ctx.submenu = sub_kind;
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, _, w, cx| {
                            cx.stop_propagation();
                            if let MenuCmd::Submenu(sub) = cmd {
                                if let Some(ctx) = s.menus.context.as_mut() {
                                    ctx.submenu = Some(sub);
                                    cx.notify();
                                }
                            } else {
                                s.run_menu_cmd(cmd.clone(), anchor, w, cx);
                            }
                        }),
                    )
            })
            .when(!enabled, |b| b.opacity(0.65))
            // Prominent icon badge
            .child(
                div()
                    .size(px(26.))
                    .flex_none()
                    .rounded(px(6.))
                    .bg(rgb(icon_bg))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(item.icon, icon_fg, 17.)),
            )
            // Auxiliary text label
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .font_weight(if is_open || item.active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(rgb(text_fg))
                    .child(item.label),
            )
            .when(!item.shortcut.is_empty(), |b| {
                b.child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgb(t.muted))
                        .child(item.shortcut),
                )
            })
            .when(sub_kind.is_some(), |b| {
                b.child(icon(NEXT, if enabled { t.muted } else { t.dot }, 12.))
            })
            .when(!item.hint.is_empty(), |b| b.tooltip(tip(item.hint)))
    }

    /// Icon-first 2-column visual card grid for 2nd-level submenus & radial sub-pickers.
    fn render_submenu_card(&self, sub: Submenu, anchor: Point, cx: &mut Context<Self>) -> Div {
        let t = self.theme();
        let items = self.submenu_items(sub);
        let mut grid = div().flex().flex_col().gap(px(5.));
        for pair in items.chunks(2) {
            let mut line = div().flex().gap(px(5.));
            for item in pair {
                line = line.child(self.render_icon_tile(item.clone(), anchor, cx));
            }
            if pair.len() == 1 {
                line = line.child(div().w(px(94.)));
            }
            grid = grid.child(line);
        }
        div()
            .flex()
            .flex_col()
            .p(px(8.))
            .gap(px(6.))
            .rounded(px(11.))
            .border_1()
            .border_color(rgb(t.edge))
            .bg(rgb(t.panel))
            .shadow_md()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .px(px(2.))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(t.ink))
                            .child(sub.title()),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(t.muted))
                            .child(sub.subtitle()),
                    ),
            )
            .child(grid)
    }

    fn render_icon_tile(
        &self,
        item: MenuItem,
        anchor: Point,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let t = self.theme();
        let cmd = item.cmd.clone();
        let enabled = item.enabled;
        let bg = if item.active { t.selected } else { t.field };
        let border = if item.active { t.accent } else { t.edge };
        let fg = if !enabled {
            t.dot
        } else if item.active {
            t.accent
        } else {
            t.ink
        };
        div()
            .id(item.id)
            .w(px(94.))
            .py(px(7.))
            .px(px(5.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(border))
            .bg(rgb(bg))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(3.))
            .when(enabled, |b| {
                b.cursor_pointer()
                    .hover(|s| s.bg(rgb(t.selected)).border_color(rgb(t.accent)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, _, w, cx| {
                            cx.stop_propagation();
                            s.run_menu_cmd(cmd.clone(), anchor, w, cx);
                        }),
                    )
            })
            .when(!enabled, |b| b.opacity(0.55))
            // Large primary icon
            .child(icon(item.icon, fg, 24.))
            // Compact auxiliary label
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_center()
                    .text_size(px(10.5))
                    .font_weight(if item.active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(rgb(if enabled { t.ink } else { t.muted }))
                    .child(item.label),
            )
            .when(!item.shortcut.is_empty(), |b| {
                b.child(
                    div()
                        .text_size(px(9.))
                        .text_color(rgb(t.muted))
                        .child(item.shortcut),
                )
            })
            .when(!item.hint.is_empty(), |b| b.tooltip(tip(item.hint)))
    }

    fn render_radial(&self, radial: &RadialMenu, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let items = self.radial_items(radial.tool);
        let active = radial_sector(radial.center, radial.pointer);
        let center = radial.center;
        let pointer = radial.pointer;
        let sticky = radial.sticky;
        let enabled_flags: [bool; 8] = std::array::from_fn(|i| items[i].enabled);
        let active_flags: [bool; 8] = std::array::from_fn(|i| items[i].active);
        let dark = self.dark;

        // Canvas layer draws the 8 vector wedges, center hub, and directional flick ray.
        let wedges = canvas(
            |_, _, _| (),
            move |bounds, _, w, _| {
                let ox = f32::from(bounds.origin.x) as f64 + RADIAL_BOX;
                let oy = f32::from(bounds.origin.y) as f64 + RADIAL_BOX;
                let c = Point::new(ox, oy);
                // Soft circular backdrop
                if let Some(ring) = circle_path(c, RADIAL_OUT + 6., 48) {
                    w.paint_path(ring, rgba(if dark { 0x00000055 } else { 0x1018281c }));
                }
                let gap = 0.032; // subtle angular separation between wedges
                for i in 0..8 {
                    let mid = -FRAC_PI_2 + i as f64 * (TAU / 8.);
                    let a0 = mid - FRAC_PI_8 + gap;
                    let a1 = mid + FRAC_PI_8 - gap;
                    let hovered = active == Some(i) && enabled_flags[i];
                    let fill_hex = if !enabled_flags[i] {
                        t.field
                    } else if hovered {
                        t.accent
                    } else if active_flags[i] {
                        t.selected
                    } else {
                        t.panel
                    };
                    let stroke_hex = if hovered || active_flags[i] {
                        t.accent
                    } else {
                        t.edge
                    };
                    if let Some(mesh) = wedge_fill(c, RADIAL_IN, RADIAL_OUT, a0, a1) {
                        w.paint_path(mesh, rgb(fill_hex));
                    }
                    if let Some(line) = wedge_stroke(c, RADIAL_IN, RADIAL_OUT, a0, a1) {
                        w.paint_path(line, rgb(stroke_hex));
                    }
                }
                // Center hub
                if let Some(hub) = circle_path(c, RADIAL_IN - 5., 32) {
                    w.paint_path(hub, rgb(t.panel));
                }
                if let Some(hub_ring) = circle_stroke(c, RADIAL_IN - 5., 32, 1.4) {
                    w.paint_path(hub_ring, rgb(t.edge));
                }
                // Short directional needle from hub edge toward the active sector
                let delta = pointer - center;
                let dist = delta.hypot();
                if dist >= RADIAL_DEADZONE {
                    let dir = delta * (1. / dist);
                    let start = c + dir * (RADIAL_IN - 5.);
                    let tip = c + dir * (RADIAL_IN + 10.);
                    let mut ray = PathBuilder::stroke(px(2.4));
                    ray.move_to(pos(start));
                    ray.line_to(pos(tip));
                    if let Ok(path) = ray.build() {
                        w.paint_path(path, rgb(t.accent));
                    }
                    if let Some(dot) = circle_path(tip, 3.5, 16) {
                        w.paint_path(dot, rgb(t.accent));
                    }
                }
            },
        )
        .size_full();

        let mut overlay = div()
            .relative()
            .size(px((RADIAL_BOX * 2.) as f32))
            .occlude()
            .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                if s.menus.close() {
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|s, _, _, cx| {
                    cx.stop_propagation();
                    s.menus.close();
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    let p = pt(e.position);
                    if let Some(idx) = radial_sector(center, p) {
                        let current = s.radial_items(s.tool);
                        if let Some(item) = current.get(idx)
                            && item.enabled
                        {
                            s.run_menu_cmd(item.cmd.clone(), center, w, cx);
                            return;
                        }
                    }
                    s.menus.close();
                    cx.notify();
                }),
            )
            .child(wedges);

        // Place prominent icon + auxiliary compact label at each of the 8 fixed directions.
        for (i, item) in items.into_iter().enumerate() {
            let mid = -FRAC_PI_2 + i as f64 * (TAU / 8.);
            let lx = RADIAL_BOX + mid.cos() * RADIAL_MID;
            let ly = RADIAL_BOX + mid.sin() * RADIAL_MID;
            let hovered = active == Some(i) && item.enabled;
            let icon_color = if !item.enabled {
                t.muted
            } else if hovered {
                0xffffff
            } else if item.active {
                t.accent
            } else {
                t.ink
            };
            let text_color = if !item.enabled {
                t.muted
            } else if hovered {
                0xffffff
            } else if item.active {
                t.accent
            } else {
                t.muted
            };
            overlay = overlay.child(
                div()
                    .absolute()
                    .left(px((lx - 34.) as f32))
                    .top(px((ly - 22.) as f32))
                    .w(px(68.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.))
                    .when(!item.enabled, |b| b.opacity(0.42))
                    .child(icon(item.icon, icon_color, 23.))
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_center()
                            .text_size(px(10.))
                            .font_weight(if hovered || item.active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(rgb(text_color))
                            .child(item.label),
                    ),
            );
        }

        // Center hub label
        overlay = overlay.child(
            div()
                .absolute()
                .left(px((RADIAL_BOX - 22.) as f32))
                .top(px((RADIAL_BOX - 9.) as f32))
                .w(px(44.))
                .text_center()
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.muted))
                .child(if sticky { "Esc" } else { "Tab" }),
        );

        let origin = point(
            px((center.x - RADIAL_BOX) as f32),
            px((center.y - RADIAL_BOX) as f32),
        );
        deferred(anchored().position(origin).child(overlay)).with_priority(12)
    }
}

fn circle_path(c: Point, r: f64, steps: usize) -> Option<gpui::Path<Pixels>> {
    let mut pb = PathBuilder::fill();
    for k in 0..steps {
        let a = k as f64 * TAU / steps as f64;
        let p = pos(c + Vec2::new(a.cos() * r, a.sin() * r));
        if k == 0 {
            pb.move_to(p);
        } else {
            pb.line_to(p);
        }
    }
    pb.close();
    pb.build().ok()
}

fn circle_stroke(c: Point, r: f64, steps: usize, width: f32) -> Option<gpui::Path<Pixels>> {
    let mut pb = PathBuilder::stroke(px(width));
    for k in 0..=steps {
        let a = k as f64 * TAU / steps as f64;
        let p = pos(c + Vec2::new(a.cos() * r, a.sin() * r));
        if k == 0 {
            pb.move_to(p);
        } else {
            pb.line_to(p);
        }
    }
    pb.build().ok()
}

fn wedge_points(c: Point, r_in: f64, r_out: f64, a0: f64, a1: f64) -> Vec<gpui::Point<Pixels>> {
    const ARC_STEPS: usize = 12;
    let mut pts = Vec::with_capacity((ARC_STEPS + 1) * 2);
    for k in 0..=ARC_STEPS {
        let a = a0 + (a1 - a0) * (k as f64 / ARC_STEPS as f64);
        pts.push(pos(c + Vec2::new(a.cos() * r_out, a.sin() * r_out)));
    }
    for k in (0..=ARC_STEPS).rev() {
        let a = a0 + (a1 - a0) * (k as f64 / ARC_STEPS as f64);
        pts.push(pos(c + Vec2::new(a.cos() * r_in, a.sin() * r_in)));
    }
    pts
}

fn wedge_fill(c: Point, r_in: f64, r_out: f64, a0: f64, a1: f64) -> Option<gpui::Path<Pixels>> {
    let pts = wedge_points(c, r_in, r_out, a0, a1);
    let mut pb = PathBuilder::fill();
    for (i, &p) in pts.iter().enumerate() {
        if i == 0 {
            pb.move_to(p);
        } else {
            pb.line_to(p);
        }
    }
    pb.close();
    pb.build().ok()
}

fn wedge_stroke(c: Point, r_in: f64, r_out: f64, a0: f64, a1: f64) -> Option<gpui::Path<Pixels>> {
    let pts = wedge_points(c, r_in, r_out, a0, a1);
    let mut pb = PathBuilder::stroke(px(1.2));
    for (i, &p) in pts.iter().enumerate() {
        if i == 0 {
            pb.move_to(p);
        } else {
            pb.line_to(p);
        }
    }
    if let Some(&first) = pts.first() {
        pb.line_to(first);
    }
    pb.build().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::AssetSource;

    #[test]
    fn radial_sector_maps_all_eight_directions_and_deadzone() {
        let c = Point::new(400., 300.);
        assert_eq!(radial_sector(c, c), None);
        assert_eq!(radial_sector(c, c + Vec2::new(10., -10.)), None);
        // 8 cardinal & diagonal directions clockwise from Top (0)
        let dirs = [
            (0., -80.),   // 0: N
            (60., -60.),  // 1: NE
            (80., 0.),    // 2: E
            (60., 60.),   // 3: SE
            (0., 80.),    // 4: S
            (-60., 60.),  // 5: SW
            (-80., 0.),   // 6: W
            (-60., -60.), // 7: NW
        ];
        for (expected, (dx, dy)) in dirs.into_iter().enumerate() {
            assert_eq!(
                radial_sector(c, c + Vec2::new(dx, dy)),
                Some(expected),
                "dir ({dx}, {dy})"
            );
        }
    }

    #[test]
    fn all_menu_icons_produce_valid_svg_paths() {
        for key in [
            FX_MENU,
            FX_PIN,
            FX_TWIST,
            FX_BEVEL,
            FX_BEND,
            FX_WAVE,
            FX_BULGE,
            FX_OFFSET,
            FX_PUCKER,
            FX_REPEAT,
            FX_EXTRUDE,
            EXPAND,
            SYM_MIRROR,
            SYM_POINT,
            SYM_RADIAL,
            SYM_RELEASE,
            BOOL_UNION,
            BOOL_SUBTRACT,
            BOOL_INTERSECT,
            BOOL_XOR,
            BLEND,
            FLIP_H,
            FLIP_V,
            GROUP,
            UNGROUP,
            COPY,
            PASTE,
            FIT,
            DELETE_ICON,
            ANCHOR_CORNER,
            ANCHOR_SMOOTH,
            ANCHOR_SYMMETRIC,
            ANCHOR_AUTO,
            HARMONIZE,
            LOCK_G2,
            MIRROR_EDITS,
            JOIN_PATH,
            OPEN_PATH,
            PROPORTIONAL,
            ARRANGE,
            COMBINE,
            CURVATURE,
            JOINTS,
            INSPECT,
            TIP_POINTS,
            NEXT_SYM,
            RELATIONS,
            REL_EQ_WIDTH,
            REL_EQ_SPACE,
            REL_EQ_LENGTH,
            REL_EQ_RADIUS,
            REL_HORIZONTAL,
            REL_VERTICAL,
            REL_PARALLEL,
            REL_PERP,
            REL_TANGENT,
            REL_COINCIDENT,
            REL_DISTANCE,
            REL_MIN_DIST,
            REL_MAX_WIDTH,
            REL_MIN_WIDTH,
            REL_FIXED,
        ] {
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
}

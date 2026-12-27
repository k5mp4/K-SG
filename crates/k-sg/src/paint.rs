use super::*;
use gpui::{
    App, BorderStyle, Bounds, ContentMask, PathBuilder, Pixels, TextRun, Window, fill, font,
    outline, point, px, quad, rgb, rgba, size,
};
use k_sg_core::{BezPath, PathEl};

pub(crate) fn grade_color(grade: Continuity, dark: bool) -> u32 {
    match (grade, dark) {
        (Continuity::Smooth, false) => 0x008369,
        (Continuity::Smooth, true) => 0x47d7b2,
        (Continuity::Tangent, false) => 0xc57600,
        (Continuity::Tangent, true) => 0xffba51,
        (Continuity::Corner, false) => 0xda3856,
        (Continuity::Corner, true) => 0xff7684,
        (Continuity::Singular, _) => 0x9298ab,
    }
}
pub fn pos(p: Point) -> gpui::Point<Pixels> {
    point(px(p.x as f32), px(p.y as f32))
}
fn bounds(r: Rect) -> Bounds<Pixels> {
    Bounds::new(
        pos(r.origin()),
        size(px(r.width() as f32), px(r.height() as f32)),
    )
}
#[derive(Default)]
pub struct Cache {
    view: Option<(Camera, Point)>,
    meshes: std::collections::HashMap<(Id, bool), (BezPath, f64, gpui::Path<Pixels>)>,
}
impl Cache {
    fn begin(&mut self, camera: Camera, center: Point) {
        if self.view != Some((camera, center)) {
            self.meshes.clear();
            self.view = Some((camera, center));
        }
    }
    fn draw(
        &mut self,
        w: &mut Window,
        id: Id,
        data: &BezPath,
        map: impl Fn(Point) -> Point,
        width: Option<f64>,
        color: gpui::Rgba,
    ) {
        if let Some(mesh) = self.mesh(id, data, map, width) {
            w.paint_path(mesh, color)
        }
    }
    fn mesh(
        &mut self,
        id: Id,
        data: &BezPath,
        map: impl Fn(Point) -> Point,
        width: Option<f64>,
    ) -> Option<gpui::Path<Pixels>> {
        let key = (id, width.is_some());
        let weight = width.unwrap_or_default();
        if let Some((src, stroke, mesh)) = self.meshes.get(&key)
            && *stroke == weight
            && src == data
        {
            return Some(mesh.clone());
        }
        let mesh = build(data, map, width)?;
        if data.elements().len() <= 8192
            && (self.meshes.len() < 256 || self.meshes.contains_key(&key))
        {
            self.meshes
                .insert(key, (data.clone(), weight, mesh.clone()));
        }
        Some(mesh)
    }
}

pub fn path(
    w: &mut Window,
    data: &BezPath,
    map: impl Fn(Point) -> Point,
    width: Option<f64>,
    color: u32,
) {
    if let Some(path) = build(data, map, width) {
        w.paint_path(path, rgb(color))
    }
}
fn build(
    data: &BezPath,
    map: impl Fn(Point) -> Point,
    width: Option<f64>,
) -> Option<gpui::Path<Pixels>> {
    let mut b = match width {
        Some(v) if v <= 0. => return None,
        Some(v) => PathBuilder::stroke(px(v as f32)),
        None => PathBuilder::fill(),
    };
    let p = |v| pos(map(v));
    for e in data.elements() {
        match *e {
            PathEl::MoveTo(v) => b.move_to(p(v)),
            PathEl::LineTo(v) => b.line_to(p(v)),
            PathEl::QuadTo(a, v) => b.curve_to(p(v), p(a)),
            PathEl::CurveTo(a, c, v) => b.cubic_bezier_to(p(v), p(a), p(c)),
            PathEl::ClosePath => b.close(),
        }
    }
    b.build().ok()
}
fn label(w: &mut Window, cx: &mut App, p: Point, text: String, ink: u32) {
    label_sized(w, cx, p, text, ink, 12.)
}
pub(crate) fn label_sized(
    w: &mut Window,
    cx: &mut App,
    p: Point,
    text: String,
    ink: u32,
    size: f32,
) {
    let text = text.replace(['\n', '\r'], " ");
    let run = TextRun {
        len: text.len(),
        font: font("Segoe UI"),
        color: rgb(ink).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = w
        .text_system()
        .shape_line(text.into(), px(size), &[run], None);
    let _ = line.paint(pos(p), px(size * 1.5), w, cx);
}
impl Studio {
    pub(crate) fn over_round(&self) -> bool {
        self.hot_grip().is_some()
    }
    fn hot_grip(&self) -> Option<RoundGrip> {
        if !matches!(self.tool, Tool::Select | Tool::Direct) {
            return None;
        }
        let direct = self.tool == Tool::Direct;
        self.editor.grip_at(self.cursor, self.camera.zoom, direct)
    }
    /// Golden rings for all corners that can be rounded. Quiet until the
    /// pointer comes close, or the anchor of the corner is chosen.
    fn draw_rings(&self, w: &mut Window, cx: &mut App, map: impl Fn(Point) -> Point) {
        let (ed, z) = (&self.editor, self.camera.zoom);
        let direct = self.tool == Tool::Direct;
        let hot = self.hot_grip().map(|g| (g.id, g.corner));
        for g in ed.round_grips(z, direct) {
            let center = map(g.position(z));
            let active = ed.rounding() || hot == Some((g.id, g.corner));
            let chosen =
                direct && matches!(g.corner, RoundCorner::Path(k) if ed.anchors().contains(&k));
            if active || chosen {
                let mut line = BezPath::new();
                line.move_to(map(g.origin));
                line.line_to(center);
                path(w, &line, |p| p, Some(1.25), 0xf29a17);
            }
            ring(
                w,
                center,
                if active {
                    16.
                } else if chosen {
                    13.
                } else {
                    9.5
                },
            );
            if active {
                let text = if matches!(g.corner, RoundCorner::Radial(_)) {
                    format!("R  {:.0}%", g.radius * 100.)
                } else {
                    format!("R  {:.1}", g.radius)
                };
                tag(w, cx, center + Vec2::new(13., -12.), text)
            }
        }
    }
    /// Use the same screen-space geometry for drawing and hit testing. Do not
    /// put a badge over a control point, even at a low zoom.
    pub(crate) fn joint_badge(&self) -> Option<(Rect, Junction, bool)> {
        let ed = &self.editor;
        if self.tool != Tool::Direct
            || ed.dragging()
            || ed.anchors().len() != 1
            || ed.join_target().is_some()
        {
            return None;
        }
        let id = ed.curve_id()?;
        let j = ed.selected_junctions().into_iter().next()?;
        if !j.lockable {
            return None;
        }
        let locked = ed.item(id).g2_locks.contains(&j.index);
        let map = |v| self.view.center() + self.camera.screen(v).to_vec2();
        let pos = map(j.at);
        let handles = curve_handles(&ed.eval(id).path);
        let grip = ed.round_grip().map(|g| map(g.position(self.camera.zoom)));
        for (dx, dy) in [
            (18., -42.),
            (-106., -42.),
            (18., 20.),
            (-106., 20.),
            (-44., -65.),
            (-44., 43.),
        ] {
            let rect = Rect::from_origin_size(pos + Vec2::new(dx, dy), (88., 23.));
            let area = rect.inflate(7., 7.);
            if area.intersect(self.view) != area
                || handles.iter().any(|h| area.contains(map(h.at)))
                || grip.is_some_and(|p| area.contains(p))
            {
                continue;
            }
            return Some((rect, j, locked));
        }
        None
    }
    pub fn draw(&mut self, w: &mut Window, cx: &mut App, b: Bounds<Pixels>) {
        let cam = self.camera;
        let z = cam.zoom;
        let center = pt(b.center());
        let map = |v| center + cam.screen(v).to_vec2();
        let screen =
            |r: Rect| Rect::from_origin_size(map(r.origin()), (r.width() * z, r.height() * z));
        let size = Vec2::new(
            f32::from(b.size.width) as f64,
            f32::from(b.size.height) as f64,
        );
        let view = Rect::from_center_size(cam.center, ((size.x + 80.) / z, (size.y + 80.) / z));
        let theme = self.theme();
        w.with_content_mask(Some(ContentMask { bounds: b }), |w| {
            let ed = &self.editor;
            self.cache.begin(cam, center);
            let visible = ed.visible(view);
            if self.grid {
                // Opaque frames cover the dots underneath. Only inspect a bounded set.
                let covers: Vec<_> = visible
                    .iter()
                    .filter_map(|&id| {
                        let i = ed.item(id);
                        (i.kind.frame() && i.fill.is_some() && i.appearance.fill_alpha == 1.)
                            .then(|| screen(ed.eval(id).rect).inflate(-2., -2.))
                    })
                    .take(8)
                    .collect();
                let step = cam.grid() * z;
                let origin = map(Point::ZERO) - pt(b.origin);
                let gliding = self.glide.is_some();
                let place = |v: f64| if gliding { v } else { v.floor() };
                // Dots between those of the next coarser grid fade in, because
                // the spacing itself can only double.
                let fine = ((step - 16.) / 16.).clamp(0., 1.);
                let first = Vec2::new((-origin.x / step).ceil(), (-origin.y / step).ceil());
                let mut i = first.x;
                while origin.x + i * step < size.x {
                    let x = origin.x + i * step;
                    let mut j = first.y;
                    while origin.y + j * step < size.y {
                        let y = origin.y + j * step;
                        let coarse = i % 2. == 0. && j % 2. == 0.;
                        j += 1.;
                        let alpha = if coarse { 1. } else { fine };
                        if alpha < 0.02 {
                            continue;
                        }
                        let dot = Rect::from_origin_size(
                            pt(b.origin) + Vec2::new(place(x), place(y)),
                            (1.5, 1.5),
                        );
                        if !covers.iter().any(|r| r.contains(dot.origin())) {
                            let ink = rgba((theme.dot << 8) | (alpha * 255.).round() as u32);
                            w.paint_quad(fill(bounds(dot), ink).corner_radii(px(0.75)));
                        }
                    }
                    i += 1.;
                }
            }
            // Everything that a click would select. A mask stands for its content.
            let mut hovered = match self.hover {
                Some(id) if self.tool == Tool::Select => ed.unit(id),
                hover => hover.into_iter().collect(),
            };
            let all = hovered.clone();
            hovered.retain(|&id| ed.masked_by(id).is_none_or(|m| !all.contains(&m)));
            for id in visible {
                let i = ed.item(id);
                let e = ed.eval(id);
                let r = screen(e.rect);
                if i.kind.frame() {
                    let base = bounds(r);
                    w.paint_quad(outline(base, rgba(0x10152224), BorderStyle::Solid));
                    label(
                        w,
                        cx,
                        r.origin() + Vec2::new(0., -24.),
                        i.name.clone(),
                        if ed.primary() == Some(id) {
                            theme.accent
                        } else {
                            theme.muted
                        },
                    );
                }
                w.with_content_mask(
                    ed.clip(id).map(|r| ContentMask {
                        bounds: bounds(screen(r)),
                    }),
                    |w| {
                        let tint =
                            |c: u32, alpha: f64| rgba((c << 8) | (alpha * 255.).round() as u32);
                        if let Some(c) = i.fill {
                            for (k, side) in e.sides().iter().enumerate() {
                                if !side.area.is_empty() {
                                    let ink = tint(side.color(c), i.appearance.fill_alpha);
                                    // Reserved keys above the document IDs, like for lines.
                                    let key = id | ((k as Id + 1) << 56) | (1 << 61);
                                    self.cache.draw(w, key, &side.area, map, None, ink)
                                }
                            }
                            let ink = tint(c, i.appearance.fill_alpha);
                            match i.kind {
                                _ if e.fill_area.is_some() => {
                                    let area = e.fill_area.as_ref().unwrap();
                                    if !area.is_empty() {
                                        self.cache.draw(w, id, area, map, None, ink)
                                    }
                                }
                                _ if e.is_deformed() => {
                                    self.cache.draw(w, id, e.outline(), map, None, ink)
                                }
                                Kind::Frame { .. } => w.paint_quad(fill(bounds(r), ink)),
                                Kind::Rectangle { radius } => {
                                    let [top_left, top_right, bottom_right, bottom_left] =
                                        rectangle_radii(e.rect, radius, &i.corner_overrides)
                                            .map(|v| px((v * z) as f32));
                                    w.paint_quad(fill(bounds(r), ink).corner_radii(gpui::Corners {
                                        top_left,
                                        top_right,
                                        bottom_right,
                                        bottom_left,
                                    }))
                                }
                                Kind::Ellipse if (r.width() - r.height()).abs() < 0.001 => w
                                    .paint_quad(
                                        fill(bounds(r), ink)
                                            .corner_radii(px((r.width() * 0.5) as f32)),
                                    ),
                                _ => self.cache.draw(w, id, &e.path, map, None, ink),
                            }
                        }
                        if let Some(c) = i.stroke {
                            let ink = tint(c, i.appearance.stroke_alpha);
                            if let Some(area) = &e.stroke_area {
                                // Document IDs use the low 60 bits. Reserve a separate fill mesh for outlines.
                                if !area.is_empty() {
                                    self.cache.draw(w, id | (1 << 63), area, map, None, ink)
                                }
                            } else {
                                self.cache
                                    .draw(w, id, e.outline(), map, Some(i.width * z), ink)
                            }
                        }
                        if hovered.contains(&id) && !ed.selected().contains(&id) && !ed.dragging() {
                            let shape = match ed.flowing(id) {
                                Some(whole) if self.tool == Tool::Select => whole,
                                _ => Some(e.outline()),
                            };
                            if let Some(shape) = shape {
                                path(w, shape, map, Some(1.5), theme.accent)
                            }
                        }
                    },
                );
            }
            for g in ed.guides() {
                let p = map(g.target);
                let mut line = BezPath::new();
                if g.axis == 0 {
                    line.move_to((p.x, pt(b.origin).y));
                    line.line_to((p.x, pt(b.origin).y + size.y));
                } else {
                    line.move_to((pt(b.origin).x, p.y));
                    line.line_to((pt(b.origin).x + size.x, p.y));
                }
                path(w, &line, |p| p, Some(1.), 0xef408c);
                marker(w, p, true, true, 0xef408c);
            }
            if let Some(rect) = ed.marquee() {
                let box_bounds = bounds(screen(rect));
                w.paint_quad(fill(box_bounds, rgba((theme.accent << 8) | 28)));
                w.paint_quad(outline(box_bounds, rgb(theme.accent), BorderStyle::Dashed));
            }
            if ed.adjusting_points() && self.tool != Tool::Direct {
                for &id in ed.selected() {
                    if matches!(ed.item(id).kind, Kind::Path(_)) {
                        let data = &ed.eval(id).path;
                        path(w, data, map, Some(1.35), theme.accent);
                        for h in curve_handles(data).iter().filter(|h| h.origin.is_none()) {
                            marker(w, map(h.at), false, false, theme.accent)
                        }
                    }
                }
                return;
            }
            if self.tool == Tool::Pen {
                self.draw_pen(w, map, theme.accent);
                return;
            }
            if matches!(self.tool, Tool::Build | Tool::Pivot | Tool::Serif) {
                for &id in ed.selected() {
                    if !ed.item(id).kind.frame() {
                        // A second reserved key keeps this outline apart from the item's stroke.
                        let ink = rgb(theme.accent);
                        self.cache.draw(
                            w,
                            id | (1 << 62),
                            ed.eval(id).outline(),
                            map,
                            Some(1.35),
                            ink,
                        );
                    }
                }
                if self.tool == Tool::Build {
                    self.draw_builder(w, map, theme.accent)
                } else if self.tool == Tool::Serif {
                    self.draw_serifs(w, cx, map)
                } else {
                    self.draw_pivots(w, cx, map, theme.accent)
                }
                return;
            }
            let preview = self.tool == Tool::Select
                && self.held(w).alt
                && !ed.dragging()
                && self.pan.is_none();
            if (self.tool == Tool::Direct || preview)
                && let Some(id) = ed.curve_id()
            {
                let data = &ed.eval(id).path;
                path(w, data, map, Some(1.35), theme.accent);
                if ed.eval(id).is_deformed() {
                    path(w, ed.eval(id).outline(), map, Some(1.), theme.muted)
                }
                if self.comb {
                    let (teeth, envelope) = curvature_comb(data, z, 1.);
                    if !teeth.is_empty() {
                        path(w, &teeth, map, Some(0.85), 0x059888);
                        path(w, &envelope, map, Some(1.5), 0x03786f);
                    }
                }
                let handles = curve_handles(data);
                if !preview {
                    self.draw_symmetry(w, map, id, &handles)
                }
                if !preview && self.scrub.is_none() {
                    self.draw_influence(w, map)
                }
                let mut guide = BezPath::new();
                for h in &handles {
                    if let Some(p) = h.origin {
                        guide.move_to(map(p));
                        guide.line_to(map(h.at));
                    }
                }
                if !guide.elements().is_empty() {
                    path(w, &guide, |p| p, Some(1.), theme.accent)
                }
                if let Some((other, end)) = ed.join_target()
                    && let Some(&k) = ed.anchors().first()
                    && let Some(start) = data.elements().get(k).and_then(|e| e.end_point())
                {
                    path(w, &ed.eval(other).path, map, Some(1.35), theme.accent);
                    let mut link = BezPath::new();
                    link.move_to(map(start));
                    link.line_to(map(end));
                    path(w, &link, |p| p, Some(1.3), 0xef408c);
                    marker(w, map(end), false, true, theme.accent);
                }
                let locks = &ed.item(id).g2_locks;
                if !preview && (self.diagnostics || !locks.is_empty()) {
                    for j in junctions(data) {
                        let locked = locks.contains(&j.index);
                        if !self.diagnostics && !locked {
                            continue;
                        }
                        let p = map(j.at);
                        let conflict = locked && j.continuity != Continuity::Smooth;
                        let color = if conflict {
                            0xd51b50
                        } else {
                            grade_color(j.continuity, self.dark)
                        };
                        let d = if locked { 20. } else { 16. };
                        // The heavy ring plus a separate square marks a persisted lock.
                        w.paint_quad(quad(
                            bounds(Rect::from_center_size(p, (d, d))),
                            px((d / 2.) as f32),
                            rgba(0),
                            px(if locked { 2.8 } else { 1.8 }),
                            rgb(color),
                            BorderStyle::Solid,
                        ));
                        if locked {
                            let tag = p + Vec2::new(8., -8.);
                            w.paint_quad(quad(
                                bounds(Rect::from_center_size(tag, (8., 8.))),
                                px(2.),
                                rgb(if conflict { color } else { theme.accent }),
                                px(1.),
                                rgb(0xffffff),
                                BorderStyle::Solid,
                            ));
                            if conflict {
                                label(w, cx, tag + Vec2::new(6., -11.), "!".into(), color)
                            }
                        }
                    }
                }
                let tangent = ed.tangent_drag();
                // Amber marks the base handle, pink the one that would turn.
                let transform = ed.transforming();
                let pair = self
                    .handle_pair(self.curve_hover.filter(|_| !ed.dragging()))
                    .filter(|_| !ed.dragging() || transform.is_some() || ed.marquee().is_some());
                let role = |t: CurveTarget| {
                    let (base, others) = pair.as_ref()?;
                    if t == *base {
                        Some(0xd97e00)
                    } else {
                        others.contains(&t).then_some(0xd52f79)
                    }
                };
                for h in handles {
                    let editing = tangent.is_some_and(|(_, target, _)| target == h.target);
                    let active = editing
                        || match h.target {
                            CurveTarget::Anchor(k) => ed.anchors().contains(&k),
                            _ => self.target == Some(h.target),
                        }
                        || self.curve_hover == Some(h.target);
                    let ink = if editing && matches!(tangent, Some((TangentMode::Independent, ..)))
                    {
                        0xda3856
                    } else {
                        role(h.target).unwrap_or(theme.accent)
                    };
                    if role(h.target).is_some()
                        && let Some(origin) = h.origin
                    {
                        let mut line = BezPath::new();
                        line.move_to(map(origin));
                        line.line_to(map(h.at));
                        path(w, &line, |p| p, Some(2.), ink);
                    }
                    let active = active || role(h.target).is_some();
                    marker(w, map(h.at), h.origin.is_some(), active, ink);
                    if !ed.dragging()
                        && let Some((base, others)) = &pair
                        && others.contains(&h.target)
                        && let Some(angle) = handle_angle(data, *base, h.target)
                    {
                        let text = if angle < 0.05 {
                            "平行".into()
                        } else {
                            format!("{angle:.1}°")
                        };
                        let pos = map(h.at) + Vec2::new(14., -32.);
                        w.paint_quad(
                            fill(bounds(Rect::from_origin_size(pos, (66., 24.))), rgb(ink))
                                .corner_radii(px(5.)),
                        );
                        label(w, cx, pos + Vec2::new(9., 2.), text, 0xffffff);
                    }
                    if editing && let Some(origin) = h.origin {
                        let vector = h.at - origin;
                        let pos = map(h.at) + Vec2::new(14., -32.);
                        w.paint_quad(
                            fill(bounds(Rect::from_origin_size(pos, (139., 24.))), rgb(ink))
                                .corner_radii(px(5.)),
                        );
                        label(
                            w,
                            cx,
                            pos + Vec2::new(8., 2.),
                            format!(
                                "L {:.1}   ·   {:.1}°",
                                vector.hypot(),
                                vector.atan2().to_degrees()
                            ),
                            0xffffff,
                        );
                    }
                    if ed.dragging()
                        && tangent.is_none()
                        && ed.marquee().is_none()
                        && self.target == Some(h.target)
                        && let CurveTarget::Anchor(_) = h.target
                    {
                        let pos = map(h.at) + Vec2::new(15., -30.);
                        w.paint_quad(
                            fill(
                                bounds(Rect::from_origin_size(pos, (152., 23.))),
                                rgb(theme.accent),
                            )
                            .corner_radii(px(5.)),
                        );
                        label(
                            w,
                            cx,
                            pos + Vec2::new(7., 2.),
                            format!("X {:.1}    Y {:.1}", h.at.x, h.at.y),
                            0xffffff,
                        );
                    }
                }
                if let Some(t) = transform {
                    self.draw_transform(w, cx, map, t)
                }
                if !preview {
                    self.draw_rings(w, cx, map)
                }
                if let Some((rect, j, locked)) = self.joint_badge() {
                    let conflict = locked && j.continuity != Continuity::Smooth;
                    let color = if conflict {
                        0xd51b50
                    } else if locked {
                        0x007b65
                    } else {
                        0x303543
                    };
                    let text = if conflict {
                        "!  G2 競合".into()
                    } else if locked {
                        "G2   ·   ON".into()
                    } else {
                        format!("{}   ·   OFF", j.continuity.name())
                    };
                    w.paint_quad(fill(bounds(rect), rgb(color)).corner_radii(px(6.)));
                    label(w, cx, rect.origin() + Vec2::new(10., 2.), text, 0xffffff);
                }
                return;
            }
            for &id in ed.selected() {
                let clipped = ed
                    .masked_by(id)
                    .is_some_and(|m| !ed.selected().contains(&m));
                if ed.in_combination(id) || ed.is_mask(id) || clipped || ed.merged(id).is_some() {
                    path(w, ed.eval(id).outline(), map, Some(1.15), theme.accent);
                }
            }
            // Handles belong to the source, so show where it is.
            if ed.pinned().is_none() {
                for &id in ed.selected() {
                    if ed.eval(id).is_deformed() {
                        path(w, &ed.eval(id).path, map, Some(1.), theme.muted)
                    }
                }
            }
            if let Some(pins) = ed.pins().filter(|_| ed.marquee().is_none()) {
                let moving = ed.dragging();
                let mut quad = BezPath::new();
                quad.move_to(pins[0]);
                pins[1..].iter().for_each(|&p| quad.line_to(p));
                quad.close_path();
                path(w, &quad, map, Some(1.5), theme.accent);
                for (k, p) in pins.into_iter().enumerate() {
                    let hot = self.hot == Some(Handle::Pin(k));
                    marker_sized(w, map(p), if hot { 15. } else { 12. }, hot, theme.accent);
                    if hot && moving {
                        let text = format!("X {:.1}   Y {:.1}", p.x, p.y);
                        tag(w, cx, map(p) + Vec2::new(14., -32.), text)
                    }
                }
                return;
            }
            if let Some(halo) = ed.halo() {
                path(w, halo, map, Some(1.25), 0xf29a17)
            }
            // The entered group, as long as something in it is selected.
            if let Some(g) = ed.scope() {
                let around = |&id: &Id| ed.doc().chain(ed.item(id)).any(|k| k == g);
                let shown = ed.doc().items().map(|i| i.id).filter(around);
                let area = shown
                    .filter(|&id| !ed.hidden(id) && ed.masked_by(id).is_none())
                    .map(|id| ed.eval(id).rect)
                    .reduce(|a, b| a.union(b));
                if let Some(r) = area {
                    let r = screen(r).inflate(8., 8.);
                    w.paint_quad(
                        outline(bounds(r), rgb(theme.muted), BorderStyle::Dashed)
                            .corner_radii(px(4.)),
                    )
                }
            }
            if let Some((at, angle)) = ed.pivoting() {
                if let Some(r) = ed.original() {
                    let turn = Affine::rotate_about(angle.to_radians(), at);
                    let mut frame = BezPath::new();
                    frame.move_to(r.origin());
                    frame.line_to((r.x1, r.y0));
                    frame.line_to((r.x1, r.y1));
                    frame.line_to((r.x0, r.y1));
                    frame.close_path();
                    path(w, &(turn * frame), map, Some(1.2), theme.accent)
                }
                self.draw_turn(w, cx, map);
                return;
            }
            if let Some(r) = ed.original() {
                w.paint_quad(outline(
                    bounds(screen(r)),
                    rgba(0x6674e785),
                    BorderStyle::Dashed,
                ))
            }
            if let Some(r) = ed.bounds(true) {
                let sr = screen(r);
                w.paint_quad(outline(bounds(sr), rgb(theme.accent), BorderStyle::Solid));
                if ed.selected().len() > 1 {
                    let clipped =
                        |id: Id| ed.masked_by(id).is_some_and(|m| ed.selected().contains(&m));
                    // Outlines show the parts of a metaball already.
                    let plain = |id: Id| !clipped(id) && ed.merged(id).is_none();
                    for &id in ed.selected().iter().filter(|&&id| plain(id)) {
                        w.paint_quad(outline(
                            bounds(screen(ed.eval(id).rect)),
                            rgba(0x6674e785),
                            BorderStyle::Solid,
                        ))
                    }
                }
                let handles = if ed.marquee().is_some() {
                    vec![]
                } else {
                    ed.handles(z)
                };
                for (handle, p) in handles {
                    let p = map(p);
                    if matches!(handle, Handle::Radius(_)) {
                        ring(w, p, if self.hot == Some(handle) { 16. } else { 9.5 });
                        continue;
                    }
                    if handle == Handle::Reach {
                        let active = self.hot == Some(handle) || ed.halo().is_some();
                        let mut line = BezPath::new();
                        line.move_to((sr.x1, p.y));
                        line.line_to(p);
                        path(w, &line, |p| p, Some(1.25), 0xf29a17);
                        let d = if active { 16. } else { 13. };
                        w.paint_quad(quad(
                            bounds(Rect::from_center_size(p, (d, d))),
                            px(9.),
                            rgb(0xeb9312),
                            px(2.),
                            rgb(0xffffff),
                            BorderStyle::Solid,
                        ));
                        if active && let Some((_, m)) = ed.selected_metaball() {
                            let text = format!("Reach  {:.1}", m.reach);
                            tag(w, cx, p + Vec2::new(13., -12.), text)
                        }
                        continue;
                    }
                    let selected =
                        matches!(handle, Handle::Round(k) if ed.radial_corner() == Some(k));
                    let hot = self.hot == Some(handle) || selected;
                    let corner = matches!(handle, Handle::Corner(_));
                    if handle == Handle::Rotate
                        || (!corner && hot && !matches!(handle, Handle::Round(_)))
                    {
                        let mut l = BezPath::new();
                        l.move_to(if handle == Handle::Rotate {
                            p + (sr.center() - p).normalize() * 22.
                        } else {
                            sr.center()
                        });
                        l.line_to(p);
                        path(w, &l, |p| p, Some(1.), theme.accent)
                    }
                    let n = if hot {
                        13.
                    } else if corner {
                        8.
                    } else {
                        11.
                    };
                    let fill = if selected {
                        0xff9e19
                    } else if let Handle::Round(k) = handle {
                        if hot
                            || ed
                                .item(ed.primary().unwrap())
                                .corner_overrides
                                .contains_key(&k)
                        {
                            theme.accent
                        } else {
                            0xffffff
                        }
                    } else if corner && !hot {
                        0xffffff
                    } else if handle == Handle::Inner {
                        0xffb020
                    } else {
                        theme.accent
                    };
                    let edge = if fill == 0xffffff {
                        theme.accent
                    } else {
                        0xffffff
                    };
                    w.paint_quad(quad(
                        bounds(Rect::from_center_size(p, (n, n))),
                        px(if corner { 1. } else { 8. }),
                        rgb(fill),
                        px(1.5),
                        rgb(edge),
                        BorderStyle::Solid,
                    ));
                }
                self.draw_rings(w, cx, map);
                if ed.dragging() && ed.marquee().is_none() && !ed.rounding() && ed.halo().is_none()
                {
                    let p = Point::new(sr.center().x - 48., sr.y1 + 12.);
                    w.paint_quad(
                        fill(
                            bounds(Rect::from_origin_size(p, (96., 22.))),
                            rgb(theme.accent),
                        )
                        .corner_radii(px(4.)),
                    );
                    label(
                        w,
                        cx,
                        p + Vec2::new(10., 2.),
                        format!("{:.0}  ×  {:.0}", r.width(), r.height()),
                        0xffffff,
                    );
                }
            }
        });
    }
}
/// Colors of the two ends of a side, on the canvas and in the inspector.
pub(crate) const SERIF_ENDS: [u32; 2] = [0xd97e00, 0x5566e8];
/// The handle of a corner that can be rounded.
fn ring(w: &mut Window, center: Point, size: f64) {
    w.paint_quad(quad(
        bounds(Rect::from_center_size(center, (size, size))),
        px(9.),
        rgb(0xffffff),
        px(if size < 12. { 2. } else { 3. }),
        rgb(0xeb9312),
        BorderStyle::Solid,
    ))
}
fn tag(w: &mut Window, cx: &mut App, p: Point, text: String) {
    let width = 24. + text.chars().count() as f64 * 6.8;
    let area = Rect::from_origin_size(p, (width, 24.));
    w.paint_quad(fill(bounds(area), rgb(0x332c21)).corner_radii(px(5.)));
    label(w, cx, p + Vec2::new(8., 3.), text, 0xffce65)
}
fn marker(w: &mut Window, p: Point, round: bool, active: bool, accent: u32) {
    let size = if active { 10. } else { 8. };
    let (inside, edge) = if active || round {
        (accent, 0xffffff)
    } else {
        (0xffffff, accent)
    };
    w.paint_quad(quad(
        bounds(Rect::from_center_size(p, (size, size))),
        px(if round { 6. } else { 1. }),
        rgb(inside),
        px(1.5),
        rgb(edge),
        BorderStyle::Solid,
    ))
}
/// A round pin that stands out from the square handles of a box.
fn marker_sized(w: &mut Window, p: Point, size: f64, active: bool, accent: u32) {
    let (inside, edge) = if active {
        (accent, 0xffffff)
    } else {
        (0xffffff, accent)
    };
    w.paint_quad(quad(
        bounds(Rect::from_center_size(p, (size, size))),
        px(9.),
        rgb(inside),
        px(2.5),
        rgb(edge),
        BorderStyle::Solid,
    ))
}
/// A pale tint and a white rim stay visible on artwork of the same color.
fn emphasize(w: &mut Window, data: &BezPath, map: impl Fn(Point) -> Point + Copy, ink: u32) {
    let pale = (ink & 0xfefefe) / 2 + 0x7f7f7f;
    if let Some(area) = build(data, map, None) {
        w.paint_path(area, rgba((pale << 8) | 0xa0))
    }
    path(w, data, map, Some(5.), 0xffffff);
    path(w, data, map, Some(2.2), ink);
}
impl Studio {
    /// No highlight once the pointer has left the canvas.
    pub(crate) fn pointing(&self) -> bool {
        self.pan.is_none()
            && self
                .view
                .contains(self.view.center() + self.camera.screen(self.cursor).to_vec2())
    }
    fn draw_builder(&self, w: &mut Window, map: impl Fn(Point) -> Point + Copy, accent: u32) {
        let hovered = self
            .editor
            .region_at(self.cursor)
            .filter(|_| self.pointing() && !self.held(w).shift);
        let (chosen, erase) = match self.editor.building() {
            Some((chosen, erase)) => (chosen.to_vec(), erase),
            None => (hovered.into_iter().collect(), self.held(w).alt),
        };
        let ink = if erase { 0xe5344d } else { accent };
        for k in chosen {
            emphasize(w, &self.editor.regions()[k].path, map, ink)
        }
    }
    fn draw_serifs(&self, w: &mut Window, cx: &mut App, map: impl Fn(Point) -> Point + Copy) {
        let theme = self.theme();
        let (ed, z) = (&self.editor, self.camera.zoom);
        // The sides belong to the source.
        for &id in ed.selected() {
            if ed.eval(id).is_deformed() {
                path(w, &ed.eval(id).path, map, Some(1.), theme.muted)
            }
        }
        let bold = |w: &mut Window, line: &BezPath, ink| {
            path(w, line, map, Some(5.5), 0xffffff);
            path(w, line, map, Some(3.), ink)
        };
        let idle = self.pointing() && !ed.dragging();
        let hot = ed
            .pulling_serif()
            .or_else(|| ed.serif_handle_at(self.cursor, z).filter(|_| idle));
        for (_, tips) in ed.serif_tips() {
            for p in tips {
                marker(w, map(p), true, false, theme.muted)
            }
        }
        for e in ed.serif_edges() {
            bold(w, &e.line, 0xef408c)
        }
        if hot.is_none()
            && idle
            && let Some(e) = ed.serif_edge_at(self.cursor, z)
            && !ed.serif_edges().contains(&e)
        {
            bold(w, &e.line, theme.accent)
        }
        let handles = ed.serif_handles();
        let chosen = ed.chosen_serif_handles();
        let ink = |end: usize| SERIF_ENDS[end];
        for h in handles.iter().filter(|h| h.part == SerifPart::Knee) {
            // Both sides of the curve hang on this point.
            for k in handles
                .iter()
                .filter(|k| k.beside(h) && k.part != SerifPart::Knee)
            {
                let mut line = BezPath::new();
                line.move_to(map(k.at));
                line.line_to(map(h.at));
                path(w, &line, |p| p, Some(1.), ink(h.end))
            }
        }
        for h in &handles {
            let same = |k: &SerifHandle| k.beside(h) && k.part == h.part;
            let on = hot.as_ref().is_some_and(same) || chosen.iter().any(same);
            let p = map(h.at);
            match h.part {
                SerifPart::Tip => {
                    marker_sized(w, p, if on { 15. } else { 12. }, on, ink(h.end));
                    let name = ["A", "B"][h.end];
                    label(
                        w,
                        cx,
                        p + Vec2::new([-13., 5.][h.end], -28.),
                        name.into(),
                        ink(h.end),
                    )
                }
                SerifPart::Root => marker(w, p, false, on, ink(h.end)),
                SerifPart::Knee => marker(w, p, true, on, ink(h.end)),
            }
        }
        if ed.dragging()
            && let Some(h) = hot
        {
            let text = match h.part {
                SerifPart::Root => ed.picked_serif().map(|s| {
                    let reach = s.get(h.end, SerifParam::Reach);
                    format!("Reach  {:.0}%", reach * 100.)
                }),
                _ => Some(format!("X {:.1}   Y {:.1}", h.at.x, h.at.y)),
            };
            if let Some(text) = text {
                tag(w, cx, map(h.at) + Vec2::new(14., -32.), text)
            }
        }
        if let Some(t) = ed.transforming() {
            self.draw_transform(w, cx, map, t)
        }
    }
    fn draw_pivots(
        &self,
        w: &mut Window,
        cx: &mut App,
        map: impl Fn(Point) -> Point + Copy,
        accent: u32,
    ) {
        let ed = &self.editor;
        let drag = ed.pivoting();
        let active = drag.map(|t| t.0).or(self.center);
        // The shape that turns stands out even before the pointer reaches it.
        for id in ed.turning() {
            let data = &ed.eval(id).path;
            path(w, data, map, Some(5.5), 0xffffff);
            path(w, data, map, Some(2.6), accent);
        }
        if drag.is_none()
            && self.pointing()
            && self.pivot_marker().is_none()
            && let Some(at) = active
            && let Some(part) = ed.pivot_at(self.cursor, self.camera.zoom, at)
        {
            emphasize(w, &part.outline, map, accent);
        }
        let hot = self.pivot_marker().filter(|_| drag.is_none());
        let marks = if drag.is_some() {
            active.into_iter().collect()
        } else {
            ed.pivots()
        };
        for p in marks {
            let on = active == Some(p);
            let d = if on || hot == Some(p) { 13. } else { 11. };
            w.paint_quad(quad(
                bounds(Rect::from_center_size(map(p), (d, d))),
                px(7.),
                rgb(if on { 0xef408c } else { 0xffffff }),
                px(2.),
                rgb(if on { 0xffffff } else { 0xef408c }),
                BorderStyle::Solid,
            ));
            if on {
                w.paint_quad(quad(
                    bounds(Rect::from_center_size(map(p), (21., 21.))),
                    px(11.),
                    rgba(0),
                    px(2.),
                    rgb(0xef408c),
                    BorderStyle::Solid,
                ));
            }
        }
        self.draw_turn(w, cx, map)
    }
    /// The current angle of a turning drag.
    fn draw_turn(&self, w: &mut Window, cx: &mut App, map: impl Fn(Point) -> Point + Copy) {
        let moved = self.editor.pivot_moved();
        if let Some((at, angle)) = self.editor.pivoting().filter(|_| moved) {
            let end = map(self.cursor);
            let mut arm = BezPath::new();
            arm.move_to(map(at));
            arm.line_to(end);
            path(w, &arm, |p| p, Some(1.2), 0xef408c);
            let p = end + Vec2::new(14., -32.);
            w.paint_quad(
                fill(bounds(Rect::from_origin_size(p, (68., 24.))), rgb(0xd52f79))
                    .corner_radii(px(5.)),
            );
            label(
                w,
                cx,
                p + Vec2::new(9., 2.),
                format!("{angle:.1}°"),
                0xffffff,
            );
        }
    }
    /// A curved arrow in place of the pointer, bent around the center.
    pub(crate) fn draw_turn_cursor(&self, w: &mut Window) {
        let Some(v) = self.turn_cursor(w) else { return };
        let at = self.view.center() + self.camera.screen(self.cursor).to_vec2();
        let turn = Affine::translate(at.to_vec2()) * Affine::rotate(v.atan2());
        // Drawn for a center on the left, and symmetric.
        let mut arc = BezPath::new();
        arc.move_to((-4.5, -8.));
        arc.quad_to((5.5, 0.), (-4.5, 8.));
        for s in [-1., 1.] {
            arc.move_to((-4., 3. * s));
            arc.line_to((-5., 8.5 * s));
            arc.line_to((0.5, 9. * s));
        }
        let arc = turn * arc;
        path(w, &arc, |p| p, Some(5.), 0xffffff);
        path(w, &arc, |p| p, Some(2.), 0x17191f)
    }
    fn draw_transform(
        &self,
        w: &mut Window,
        cx: &mut App,
        map: impl Fn(Point) -> Point + Copy,
        t: Transforming,
    ) {
        let (at, end) = (map(t.pivot), map(self.cursor));
        let mut line = BezPath::new();
        let value = self.editor.handle_value();
        let (ink, text) = match (t.kind, t.axis) {
            (Transform::Stretch, _) => {
                line.move_to(at);
                line.line_to(end);
                let mut text = format!("× {:.2}", t.factor);
                if let Some((_, length)) = value {
                    text += &format!("   L {length:.1}")
                }
                (0x5a6072, text)
            }
            (Transform::Rotate, _) => {
                line.move_to(at);
                line.line_to(end);
                let mut text = format!("{:+.1}°", t.angle.to_degrees());
                if let Some((angle, _)) = value {
                    text += &format!("   →   {angle:.1}°")
                }
                (0x5a6072, text)
            }
            (_, Some(0)) => {
                line.move_to((self.view.x0, at.y));
                line.line_to((self.view.x1, at.y));
                (0xe0384f, format!("X  {:+.1}", t.delta.x))
            }
            (_, Some(_)) => {
                line.move_to((at.x, self.view.y0));
                line.line_to((at.x, self.view.y1));
                (0x3f8f2f, format!("Y  {:+.1}", t.delta.y))
            }
            _ => (
                0x5a6072,
                format!("X  {:+.1}   Y  {:+.1}", t.delta.x, t.delta.y),
            ),
        };
        let mut text = text;
        if let Some(other) = self.editor.parallel_to() {
            path(w, other, map, Some(3.), 0xef408c);
            text += "   Parallel"
        }
        if !line.elements().is_empty() {
            path(w, &line, |p| p, Some(1.2), ink)
        }
        let p = end + Vec2::new(16., 14.);
        let width = 22. + text.chars().count() as f64 * 6.6;
        w.paint_quad(
            fill(bounds(Rect::from_origin_size(p, (width, 24.))), rgb(ink)).corner_radii(px(5.)),
        );
        label(w, cx, p + Vec2::new(9., 2.), text, 0xffffff);
    }
    /// Which part of the outline moves along with an anchor, and how much.
    fn draw_influence(&self, w: &mut Window, map: impl Fn(Point) -> Point + Copy) {
        const INK: u32 = 0x00a5e0;
        let hover = match self.curve_hover {
            Some(CurveTarget::Anchor(k)) => Some(k),
            _ => None,
        };
        let Some(influence) = self.editor.influence(hover) else {
            return;
        };
        if let Some(line) = build(&influence.outline, map, Some(6.)) {
            w.paint_path(line, rgba((INK << 8) | 0x70))
        }
        // A larger disc follows more closely.
        for (p, weight) in influence.anchors {
            let d = 12. + 20. * weight;
            w.paint_quad(quad(
                bounds(Rect::from_center_size(map(p), (d, d))),
                px((d / 2.) as f32),
                rgba((INK << 8) | 0x66),
                px(1.5),
                rgb(INK),
                BorderStyle::Solid,
            ))
        }
    }
    /// The axis or center, what follows, and where the active points reappear.
    fn draw_symmetry(
        &self,
        w: &mut Window,
        map: impl Fn(Point) -> Point + Copy,
        id: Id,
        handles: &[CurveHandle],
    ) {
        const INK: u32 = 0x9a4dff;
        let ed = &self.editor;
        let Some(m) = ed.mirroring() else { return };
        let mut area = ed.eval(id).rect;
        for &(other, _) in &m.partners {
            area = area.union(ed.eval(other).rect);
            path(w, &ed.eval(other).path, map, Some(1.35), INK)
        }
        let all: Vec<_> = m.partners.iter().map(|p| p.1).chain(m.own).collect();
        for (k, &s) in all.iter().enumerate() {
            match s {
                // Two mirrored pairs may share one axis.
                _ if all[..k].contains(&s) => (),
                Symmetry::Line { at, angle } => {
                    let u = Vec2::from_angle(angle);
                    // From the middle of the artwork, over its whole extent.
                    let at = at + u * (area.center() - at).dot(u);
                    let reach = (area.width() * u.x.abs() + area.height() * u.y.abs()) * 0.5
                        + 24. / self.camera.zoom;
                    let mut b = PathBuilder::stroke(px(1.4)).dash_array(&[px(7.), px(5.)]);
                    b.move_to(pos(map(at - u * reach)));
                    b.line_to(pos(map(at + u * reach)));
                    if let Ok(line) = b.build() {
                        w.paint_path(line, rgb(INK))
                    }
                }
                Symmetry::Point(at) => {
                    let mut cross = BezPath::new();
                    let c = map(at);
                    for v in [Vec2::new(7., 0.), Vec2::new(0., 7.)] {
                        cross.move_to(c - v);
                        cross.line_to(c + v)
                    }
                    path(w, &cross, |p| p, Some(1.6), INK);
                    w.paint_quad(quad(
                        bounds(Rect::from_center_size(c, (10., 10.))),
                        px(5.),
                        rgba(0),
                        px(1.6),
                        rgb(INK),
                        BorderStyle::Solid,
                    ))
                }
            }
        }
        let hover = self.curve_hover.filter(|_| !ed.dragging());
        for h in handles {
            let chosen = match h.target {
                CurveTarget::Anchor(k) => ed.anchors().contains(&k),
                t => ed.selected_handles().contains(&t),
            };
            if !chosen && hover != Some(h.target) {
                continue;
            }
            for &s in &all {
                let twin = map(s.affine() * h.at);
                if twin.distance(map(h.at)) < 1. {
                    continue;
                }
                // Wider than the rings that mark joints.
                w.paint_quad(quad(
                    bounds(Rect::from_center_size(twin, (26., 26.))),
                    px(13.),
                    rgba(0),
                    px(2.),
                    rgb(INK),
                    BorderStyle::Solid,
                ))
            }
        }
    }
    fn draw_pen(&self, w: &mut Window, map: impl Fn(Point) -> Point + Copy, accent: u32) {
        let pen = &self.pen;
        if !pen.active() {
            return;
        }
        let closing =
            pen.can_close() && pen.closes(self.cursor, self.camera.zoom) && !pen.pressing();
        let ghost = (!pen.pressing()
            && self
                .view
                .contains(self.view.center() + self.camera.screen(self.cursor).to_vec2()))
        .then_some(self.cursor);
        let draft = pen.path(closing, ghost);
        if draft.elements().len() > 1 {
            path(w, &draft, map, Some(1.8), accent)
        }
        for (j, n) in pen.nodes().iter().enumerate() {
            if n.tangent != Vec2::ZERO {
                let a = map(n.point - n.tangent);
                let b = map(n.point + n.tangent);
                let mut line = BezPath::new();
                line.move_to(a);
                line.line_to(b);
                path(w, &line, |v| v, Some(1.), accent);
                marker(w, a, true, false, accent);
                marker(w, b, true, false, accent)
            }
            marker(
                w,
                map(n.point),
                closing && j == 0,
                j + 1 == pen.nodes().len() || closing && j == 0,
                accent,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meshes_respect_geometry_stroke_and_view() {
        let mut cache = Cache::default();
        let camera = Camera::default();
        cache.begin(camera, Point::ZERO);
        let rect = Rect::new(0., 0., 200., 200.);
        let a = Kind::Ellipse.path(rect);
        let b = Kind::Superellipse(4.).path(rect);
        let reuse = |_| panic!("unchanged geometry was rebuilt");
        cache.mesh(1, &a, |v| v, None).unwrap();
        cache.mesh(1, &a, |v| v, Some(2.)).unwrap();
        cache.begin(camera, Point::ZERO);
        cache.mesh(1, &a, reuse, None).unwrap();
        cache.mesh(1, &a, reuse, Some(2.)).unwrap();
        cache.mesh(1, &b, |v| v, None).unwrap();
        cache.mesh(1, &a, |v| v, Some(3.)).unwrap();
        assert_eq!(cache.meshes[&(1, false)].0, b);
        assert_eq!(cache.meshes[&(1, true)].1, 3.);
        cache.begin(camera, Point::new(5., 6.));
        assert!(cache.meshes.is_empty());
        cache.mesh(1, &a, |v| v, None).unwrap();
        cache.begin(Camera { zoom: 2., ..camera }, Point::new(5., 6.));
        assert!(cache.meshes.is_empty());
    }

    #[test]
    #[ignore = "manual CPU timing for static GPUI fill paths"]
    fn measure_tessellation() {
        use std::{hint::black_box, time::Instant};
        let data = Kind::Radial(Radial {
            count: 96,
            ..Radial::default()
        })
        .path(Rect::new(0., 0., 240., 240.));
        let mut cache = Cache::default();
        cache.mesh(1, &data, |v| v, None).unwrap();
        assert!(!cache.meshes.is_empty());
        for cached in [false, true] {
            let start = Instant::now();
            let n = 1000;
            for _ in 0..n {
                let mesh = if cached {
                    cache.mesh(1, black_box(&data), |v| v, None)
                } else {
                    build(black_box(&data), |v| v, None)
                };
                black_box(mesh.unwrap());
            }
            println!(
                "cached={cached} {:.2} us/path",
                start.elapsed().as_secs_f64() * 1e6 / n as f64
            );
        }
    }
}

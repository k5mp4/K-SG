//! Pointers that tell what a press would do. GPUI 0.2.2 shows a plain arrow on
//! Windows for every hand, copy and diagonal, so the canvas brings its own.
//! One description serves the system pointer and the pictures of scripts.
use super::*;
use crate::{icons, paint};
use k_sg_core::PathEl;

/// Light around a pointer, so that it stays visible on dark artwork.
const HALO: f64 = 1.3;
const DARK: u32 = 0x17191f;
const LIGHT: u32 = 0xffffff;
/// What GPUI shows for the canvas, under the pointers of this module.
pub(crate) const BENEATH: gpui::CursorStyle = if cfg!(windows) {
    gpui::CursorStyle::Arrow
} else {
    gpui::CursorStyle::None
};
/// Turning arrows come in steps, because every direction is a picture.
const TURN: f64 = 5.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Badge {
    None,
    Move,
    Marquee,
    Round,
    Anchor,
    Handle,
    Edge,
    Plus,
    Minus,
    /// The next point begins a new path, or closes this one.
    Start,
    Close,
    Center,
    Mirror,
    Build,
    Serif,
    Width,
    Leaf,
    Shape(&'static str),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Pointer {
    /// Tools for whole shapes.
    Arrow(Badge),
    /// Tools for points and sides.
    Hollow(Badge),
    Copy,
    /// Only along this direction, in degrees from 0 to 179.
    Slide(i16),
    /// Around a center that lies opposite to this direction.
    Turn(i16),
    Grab,
    Grabbing,
    Cross(Badge),
    Pen(Badge),
    Pencil,
    /// Into letters, or a new text.
    Text(bool),
    Press,
}
impl Pointer {
    fn slide(v: Vec2) -> Self {
        Self::Slide((v.atan2().to_degrees().round() as i16).rem_euclid(180))
    }
    fn turn(v: Vec2) -> Self {
        let step = (v.atan2().to_degrees() / TURN).round() * TURN;
        Self::Turn((step as i16).rem_euclid(360))
    }
    /// The corners of a box are pulled along its diagonals.
    fn scale(corner: usize) -> Self {
        Self::Slide(if corner.is_multiple_of(2) { 45 } else { 135 })
    }
}

/// A part of the picture. A width makes it a line. The pointed spot is 0, 0.
struct Layer {
    path: BezPath,
    width: Option<f64>,
    color: u32,
}
fn svg(data: &str) -> BezPath {
    BezPath::from_svg(data).expect("built-in path")
}
/// A closed area with an outline.
fn solid(path: BezPath, fill: u32, line: f64) -> [Layer; 2] {
    [
        Layer {
            path: path.clone(),
            width: None,
            color: fill,
        },
        Layer {
            path,
            width: Some(line),
            color: DARK,
        },
    ]
}
fn line(path: BezPath, width: f64) -> Layer {
    Layer {
        path,
        width: Some(width),
        color: DARK,
    }
}
/// A small sign in a box of 12, sharp at whole numbers, and whether its area is filled with light.
fn sign(badge: Badge) -> Option<(BezPath, bool)> {
    let (data, solid) = match badge {
        Badge::None => return None,
        Badge::Move => (
            "M6 0V12M0 6H12M4 2L6 0L8 2M4 10L6 12L8 10M2 4L0 6L2 8M10 4L12 6L10 8",
            false,
        ),
        Badge::Marquee => (
            "M0 2.5V0H2.5M5 0H6M8.5 0H11V2.5M11 5V6M11 8.5V11H8.5M6 11H5M2.5 11H0V8.5M0 6V5",
            false,
        ),
        Badge::Round => ("M1 11V7Q1 1 7 1H11", false),
        Badge::Anchor => ("M2 2H9V9H2Z", true),
        Badge::Handle => (
            "M3.5 8.5L8.5 3.5M12 2A2 2 0 1 1 8 2A2 2 0 1 1 12 2ZM4 10A2 2 0 1 1 0 10A2 2 0 1 1 4 10Z",
            true,
        ),
        Badge::Edge => ("M0 10C1 1 10 1 11 10", false),
        Badge::Plus => ("M5 0V10M0 5H10", false),
        Badge::Minus => ("M0 5H10", false),
        Badge::Start => ("M2 2L9 9M9 2L2 9", false),
        Badge::Close => ("M9.5 5.5A4 4 0 1 1 1.5 5.5A4 4 0 1 1 9.5 5.5Z", true),
        Badge::Center => (
            "M9.5 6A3.5 3.5 0 1 1 2.5 6A3.5 3.5 0 1 1 9.5 6ZM6 0V3M6 9V12M0 6H3M9 6H12",
            true,
        ),
        Badge::Mirror => ("M6 0V12M3 3L0 6L3 9M9 3L12 6L9 9", false),
        Badge::Build => (
            "M7 4A3.5 3.5 0 1 1 0 4A3.5 3.5 0 1 1 7 4ZM11 7A3.5 3.5 0 1 1 4 7A3.5 3.5 0 1 1 11 7Z",
            false,
        ),
        Badge::Serif => ("M1 1H9M5 1V10M1 10H9", false),
        Badge::Width => ("M0 3.5Q5.5 -2 11 3.5M0 7.5Q5.5 13 11 7.5", false),
        Badge::Leaf => ("M1 10C1 3 5 0 10 1C11 6 8 10 1 10ZM1 10L7 4", true),
        Badge::Shape(icon) => {
            return Some((Affine::scale(0.5) * svg(icon), false));
        }
    };
    Some((svg(data), solid))
}
fn badge(out: &mut Vec<Layer>, badge: Badge, at: (f64, f64)) {
    if let Some((path, filled)) = sign(badge) {
        let path = Affine::translate(at) * path;
        if filled {
            out.extend(solid(path, LIGHT, 1.3))
        } else {
            out.push(line(path, 1.4))
        }
    }
}
const ARROW: &str = "M0 0V17L4.4 13L7.4 19.5L10.4 18L7.5 11.8L13 11Z";
impl Pointer {
    fn layers(self) -> Vec<Layer> {
        let mut out = vec![];
        // Icons are drawn in a box of 24. Move the given spot to the pointed one.
        let icon = |data: &str, scale: f64, spot: (f64, f64)| {
            Affine::scale(scale) * Affine::translate((-spot.0, -spot.1)) * svg(data)
        };
        match self {
            Self::Arrow(sign) => {
                out.push(Layer {
                    path: svg(ARROW),
                    width: None,
                    color: DARK,
                });
                badge(&mut out, sign, (14., 13.))
            }
            Self::Hollow(sign) => {
                out.extend(solid(svg(ARROW), LIGHT, 1.4));
                badge(&mut out, sign, (14., 13.))
            }
            Self::Copy => {
                out.extend(solid(Affine::translate((8., 3.)) * svg(ARROW), LIGHT, 1.3));
                out.push(Layer {
                    path: svg(ARROW),
                    width: Some(2. * HALO),
                    color: LIGHT,
                });
                out.push(Layer {
                    path: svg(ARROW),
                    width: None,
                    color: DARK,
                })
            }
            Self::Slide(angle) => {
                let turn = Affine::rotate(f64::from(angle).to_radians());
                out.push(line(turn * svg("M-6 0H6"), 2.));
                out.push(Layer {
                    path: turn * svg("M-11 0L-5 -4.6V4.6ZM11 0L5 -4.6V4.6Z"),
                    width: None,
                    color: DARK,
                })
            }
            Self::Turn(angle) => {
                let turn = Affine::rotate(f64::from(angle).to_radians());
                // Drawn for a center on the left, and symmetric.
                out.push(line(turn * svg("M-3.4 -7Q5.5 0 -3.4 7"), 2.));
                let heads = "M-7 -10L-0.4 -10L-5.6 -3.4ZM-7 10L-0.4 10L-5.6 3.4Z";
                out.push(Layer {
                    path: turn * svg(heads),
                    width: None,
                    color: DARK,
                })
            }
            Self::Grab => out.extend(solid(icon(icons::HAND, 0.86, (11., 13.)), LIGHT, 1.4)),
            Self::Grabbing => {
                let fist = "M4.5 13.5V11Q6 8.6 7.8 10V8.2Q9.6 6 11.4 8Q13.3 6 15 8.2Q17 6.8 18.5 9.2V14.5C18.5 21 15 22 11.6 22C7.4 22 4.5 18.5 4.5 13.5Z";
                out.extend(solid(icon(fist, 0.86, (11., 13.)), LIGHT, 1.4));
                let knuckles = "M7.8 10V12.5M11.4 8.4V11.5M15 8.6V11.5";
                out.push(line(icon(knuckles, 0.86, (11., 13.)), 1.2))
            }
            Self::Cross(sign) => {
                out.push(line(
                    svg("M-9.5 0H-2.5M2.5 0H9.5M0 -9.5V-2.5M0 2.5V9.5"),
                    1.5,
                ));
                badge(&mut out, sign, (6., 6.))
            }
            Self::Pen(sign) => {
                let nib = "M3 3L16 6L20 14L14 20L6 16Z";
                out.extend(solid(icon(nib, 0.86, (3., 3.)), LIGHT, 1.4));
                let slit = "M3 3L10 10M14 21L21 14";
                out.push(line(icon(slit, 0.86, (3., 3.)), 1.4));
                badge(&mut out, sign, (15., 15.5))
            }
            Self::Pencil => {
                let body = "M3 21L5 15L16 4L20 8L9 19Z";
                out.extend(solid(icon(body, 0.9, (3., 21.)), LIGHT, 1.4));
                out.push(line(icon("M13.5 6.5L17.5 10.5", 0.9, (3., 21.)), 1.4));
                let lead = "M3 21L4 18L6 20Z";
                out.extend(solid(icon(lead, 0.9, (3., 21.)), DARK, 0.6))
            }
            Self::Text(inside) => {
                let beam =
                    "M-3.5 -9Q0 -9 0 -6.5V6.5Q0 9 -3.5 9M3.5 -9Q0 -9 0 -6.5M3.5 9Q0 9 0 6.5M-2 0H2";
                out.push(line(svg(beam), 1.5));
                if !inside {
                    badge(&mut out, Badge::Plus, (5., 3.))
                }
            }
            Self::Press => {
                let hand = "M8 13V3.6Q9.6 1.4 11.2 3.6V10.4Q12.8 8.8 14.4 10.6Q16 9.4 17.4 11.4Q19.2 10.6 20 12.6V16C20 21 17 22.5 13.6 22.5C10 22.5 8.6 21 7 18.4L3.6 13.6Q4 11 6.2 12.2Z";
                out.extend(solid(icon(hand, 0.9, (9.6, 2.4)), LIGHT, 1.4))
            }
        }
        out
    }
    /// Draw the pointer into the window, for scripts and other systems.
    pub(crate) fn paint(self, w: &mut Window, at: Point, pressed: bool) {
        let map = |v: Point| at + v.to_vec2();
        let layers = self.layers();
        for l in &layers {
            let width = l.width.unwrap_or(0.) + 2. * HALO;
            paint::path(w, &l.path, map, Some(width), LIGHT)
        }
        for l in &layers {
            let ink = if pressed && l.color == DARK {
                0xe0218a
            } else {
                l.color
            };
            paint::path(w, &l.path, map, l.width, ink)
        }
    }
}

/// Straight pieces. Every part of an area goes back to its start.
fn pieces(path: &BezPath, area: bool) -> Vec<(Point, Point)> {
    let (mut out, mut start, mut last) = (vec![], Point::ZERO, Point::ZERO);
    let mut go = |last: &mut Point, to: Point| {
        out.push((*last, to));
        *last = to
    };
    for e in path.elements() {
        match *e {
            PathEl::MoveTo(p) => {
                if area {
                    go(&mut last, start)
                }
                (start, last) = (p, p)
            }
            PathEl::LineTo(p) => go(&mut last, p),
            PathEl::QuadTo(a, p) => {
                let from = last;
                for i in 1..=8 {
                    let t = f64::from(i) / 8.;
                    let q = from.lerp(a, t).lerp(a.lerp(p, t), t);
                    go(&mut last, q)
                }
            }
            PathEl::CurveTo(a, b, p) => {
                let from = last;
                for i in 1..=8 {
                    let t = f64::from(i) / 8.;
                    let (u, v, w) = (from.lerp(a, t), a.lerp(b, t), b.lerp(p, t));
                    go(&mut last, u.lerp(v, t).lerp(v.lerp(w, t), t))
                }
            }
            PathEl::ClosePath => go(&mut last, start),
        }
    }
    if area {
        go(&mut last, start)
    }
    out
}
/// Signed distance to the paint of a layer, negative inside.
fn distance(all: &[(Point, Point)], width: Option<f64>, p: Point) -> f64 {
    let (mut near, mut inside) = (f64::INFINITY, false);
    for &(a, b) in all {
        let (along, to) = (b - a, p - a);
        let t = (to.dot(along) / along.hypot2().max(1e-12)).clamp(0., 1.);
        near = near.min((to - along * t).hypot());
        if (a.y > p.y) != (b.y > p.y) && to.x < along.x * to.y / along.y {
            inside = !inside
        }
    }
    match width {
        Some(v) => near - v / 2.,
        None if inside => -near,
        None => near,
    }
}
/// The picture of a pointer for a screen scale.
struct Picture {
    size: usize,
    hot: [u32; 2],
    /// Blue, green, red and opacity, from the top left.
    pixels: Vec<[u8; 4]>,
}
fn picture(pointer: Pointer, scale: f64) -> Picture {
    let layers: Vec<_> = pointer
        .layers()
        .into_iter()
        .map(|l| (pieces(&l.path, l.width.is_none()), l.width, l.color))
        .collect();
    let mut area = Rect::ZERO;
    for (all, width, _) in &layers {
        let pad = width.unwrap_or(0.) / 2. + HALO + 1.;
        for p in all.iter().flat_map(|v| [v.0, v.1]) {
            area = area.union(Rect::from_center_size(p, (2. * pad, 2. * pad)))
        }
    }
    // The hot spot must hit a pixel, and Windows expects at least 32.
    let hot = [-area.x0, -area.y0].map(|v| (v * scale).ceil());
    let most = (area.x1 * scale + hot[0]).max(area.y1 * scale + hot[1]);
    let size = (most.ceil() as usize + 1).max((32. * scale).round() as usize);
    let cover = |d: f64| (0.5 - d * scale).clamp(0., 1.);
    let mut pixels = Vec::with_capacity(size * size);
    for y in 0..size {
        for x in 0..size {
            // The tip of an arrow lies in the middle of its pixel.
            let p = Point::new((x as f64 - hot[0]) / scale, (y as f64 - hot[1]) / scale);
            let away: Vec<_> = layers.iter().map(|l| distance(&l.0, l.1, p)).collect();
            let near = away.iter().copied().fold(f64::INFINITY, f64::min);
            let alpha = cover(near - HALO);
            let mut color = [255.; 3];
            for (l, d) in layers.iter().zip(away) {
                let part = cover(d);
                for (k, v) in color.iter_mut().enumerate() {
                    *v += (f64::from((l.2 >> (8 * k)) & 0xff) - *v) * part
                }
            }
            let [b, g, r] = color.map(|v| v.round() as u8);
            pixels.push([b, g, r, (alpha * 255.).round() as u8])
        }
    }
    Picture {
        size,
        hot: hot.map(|v| v as u32),
        pixels,
    }
}

#[cfg(windows)]
pub(crate) mod native {
    //! The system pointer. Drawn by Windows, so it never lags behind the mouse.
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        collections::HashMap,
        ffi::c_void,
        ptr::null_mut,
    };
    type Handle = *mut c_void;
    const WM_SETCURSOR: u32 = 0x20;
    const WM_MOUSEMOVE: u32 = 0x200;
    const HTCLIENT: isize = 1;

    #[repr(C)]
    struct Info {
        icon: i32,
        x: u32,
        y: u32,
        mask: Handle,
        color: Handle,
    }
    #[repr(C)]
    #[derive(Default)]
    struct Header {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bits: u16,
        compression: u32,
        image: u32,
        resolution: [i32; 2],
        colors: [u32; 2],
        /// An unused color table of one entry.
        table: u32,
    }
    type Subclass = unsafe extern "system" fn(Handle, u32, usize, isize, usize, usize) -> isize;
    #[link(name = "comctl32")]
    unsafe extern "system" {
        fn SetWindowSubclass(window: Handle, callback: Subclass, id: usize, data: usize) -> i32;
        fn DefSubclassProc(window: Handle, message: u32, key: usize, data: isize) -> isize;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> Handle;
        fn SetCursor(cursor: Handle) -> Handle;
        fn CreateIconIndirect(info: &Info) -> Handle;
        fn PostMessageW(window: Handle, message: u32, key: usize, data: isize) -> i32;
        #[cfg(test)]
        fn SendMessageW(window: Handle, message: u32, key: usize, data: isize) -> isize;
        #[cfg(test)]
        fn GetCursor() -> Handle;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateDIBSection(
            context: Handle,
            header: &Header,
            usage: u32,
            bits: &mut *mut [u8; 4],
            section: Handle,
            offset: u32,
        ) -> Handle;
        fn CreateBitmap(w: i32, h: i32, planes: u32, bits: u32, data: *const c_void) -> Handle;
        fn DeleteObject(object: Handle) -> i32;
    }
    thread_local! {
        static WINDOW: Cell<Handle> = const { Cell::new(null_mut()) };
        /// What the canvas asks for. None of our own while this is null.
        static SHOWN: Cell<Handle> = const { Cell::new(null_mut()) };
        /// Pointers live as long as the app, one for each picture.
        static MADE: RefCell<HashMap<(Pointer, u32), usize>> = Default::default();
    }

    fn make(p: &Picture) -> Handle {
        let size = p.size as i32;
        let header = Header {
            size: 40,
            width: size,
            height: -size,
            planes: 1,
            bits: 32,
            ..Default::default()
        };
        // SAFETY: The section holds size × size pixels of four bytes, exactly as
        // many as are copied. Windows copies both bitmaps, so they are freed.
        unsafe {
            let mut bits = null_mut();
            let color = CreateDIBSection(null_mut(), &header, 0, &mut bits, null_mut(), 0);
            if color.is_null() || bits.is_null() {
                return null_mut();
            }
            std::ptr::copy_nonoverlapping(p.pixels.as_ptr(), bits, p.pixels.len());
            // Lines of the mask are padded to 16 bits. Opacity decides instead.
            let blank = vec![0_u8; p.size.div_ceil(16) * 2 * p.size];
            let mask = CreateBitmap(size, size, 1, 1, blank.as_ptr().cast());
            let cursor = CreateIconIndirect(&Info {
                icon: 0,
                x: p.hot[0],
                y: p.hot[1],
                mask,
                color,
            });
            DeleteObject(mask);
            DeleteObject(color);
            cursor
        }
    }
    fn handle(pointer: Pointer, scale: f32) -> Handle {
        let key = (pointer, (scale * 100.).round() as u32);
        let new = || make(&picture(pointer, f64::from(scale))) as usize;
        MADE.with_borrow_mut(|all| *all.entry(key).or_insert_with(new)) as Handle
    }
    /// Show a pointer at once, or leave the choice to GPUI again.
    pub(crate) fn show(what: Option<(Pointer, f32)>) {
        let new = what.map_or(null_mut(), |(p, scale)| handle(p, scale));
        if SHOWN.replace(new) == new {
            return;
        }
        // SAFETY: Pointers are never destroyed. The message is posted, so the
        // window handles it outside of the borrows of GPUI.
        unsafe {
            if new.is_null() {
                let window = WINDOW.get();
                let place = HTCLIENT | (WM_MOUSEMOVE as isize) << 16;
                PostMessageW(window, WM_SETCURSOR, window as usize, place);
            } else {
                SetCursor(new);
            }
        }
    }
    /// GPUI chooses the pointer again for each movement of the mouse.
    unsafe extern "system" fn choose(
        window: Handle,
        message: u32,
        key: usize,
        data: isize,
        _: usize,
        _: usize,
    ) -> isize {
        let own = SHOWN.get();
        // SAFETY: Windows supplies the window and arguments for this invocation.
        unsafe {
            if message == WM_SETCURSOR && data & 0xffff == HTCLIENT && !own.is_null() {
                SetCursor(own);
                return 1;
            }
            DefSubclassProc(window, message, key, data)
        }
    }
    pub fn install() {
        // SAFETY: The active window belongs to the calling thread. The callback
        // has static lifetime and only reads values of this thread.
        unsafe {
            let window = GetActiveWindow();
            if !window.is_null() {
                WINDOW.set(window);
                SetWindowSubclass(window, choose, 2, 0);
            }
        }
    }
    /// Whether the window answers with this pointer when the mouse moves.
    #[cfg(test)]
    pub(crate) fn answers(pointer: Pointer, scale: f32) -> bool {
        let window = WINDOW.get();
        // SAFETY: The message goes to a window of this thread.
        unsafe {
            SetCursor(null_mut());
            SendMessageW(window, WM_SETCURSOR, window as usize, HTCLIENT);
            GetCursor() == handle(pointer, scale)
        }
    }
    #[cfg(test)]
    pub(crate) fn works(pointer: Pointer) -> bool {
        !handle(pointer, 1.).is_null() && !handle(pointer, 1.75).is_null()
    }
}
#[cfg(windows)]
pub use native::install;

impl Studio {
    /// The system pointer follows the mouse over the canvas. A drag that began
    /// here keeps its pointer, wherever it goes.
    pub(crate) fn steer(&mut self, inside: bool, pointer: Pointer, w: &mut Window) {
        let real = !(self.scripted() || cfg!(test));
        let inside = inside
            && w.is_window_hovered()
            && self.on_canvas(pt(w.mouse_position()))
            && !self.menus.open()
            && self.variations.is_none();
        self.steering = real && (inside || self.steering && self.gripping());
        let shown = self.steering.then_some(pointer);
        #[cfg(windows)]
        native::show(shown.map(|p| (p, w.scale_factor())));
        #[cfg(not(windows))]
        if let Some(p) = shown {
            p.paint(w, pt(w.mouse_position()), false)
        }
    }
    /// Whether a button is held for something on the canvas.
    fn gripping(&self) -> bool {
        self.pan.is_some()
            || self.pen.pressing()
            || self.letters.selecting
            || !self.ornaments.stroke.is_empty()
            || self.editor.dragging() && self.editor.transforming().is_none()
    }
    /// The arrow of the tool: filled for whole shapes, hollow for points.
    fn arrow(&self, badge: Badge) -> Pointer {
        if matches!(self.tool, Tool::Direct | Tool::Serif | Tool::Width) {
            Pointer::Hollow(badge)
        } else {
            Pointer::Arrow(badge)
        }
    }
    /// What the pointer would do, or does right now.
    pub(crate) fn pointer(&self, w: &Window) -> Pointer {
        let ed = &self.editor;
        let (q, z) = (self.cursor, self.camera.zoom);
        let busy = ed.dragging();
        if self.pan.is_some() {
            return Pointer::Grabbing;
        }
        if self.space || self.tool == Tool::Pan {
            return Pointer::Grab;
        }
        if self.shaping.is_some() {
            return Pointer::Arrow(Badge::Mirror);
        }
        if self.over_name_field(w) {
            return Pointer::Text(true);
        }
        if let Some(t) = ed.transforming() {
            return match (t.kind, t.axis) {
                (Transform::Rotate, _) => Pointer::turn(q - t.pivot),
                (Transform::Stretch, _) => Pointer::slide(q - t.pivot),
                (Transform::Grab, _) if t.sliding == Some(true) => Pointer::Hollow(Badge::Edge),
                (Transform::Grab, Some(0)) => Pointer::Slide(0),
                (Transform::Grab, Some(_)) => Pointer::Slide(90),
                (Transform::Grab, None) => self.arrow(Badge::Move),
            };
        }
        if (ed.dragging_axis() || self.over_axis())
            && let Some(axis) = ed.symmetry_axis()
        {
            return Pointer::slide(axis.normal());
        }
        if self.badge_scrub.is_some() {
            return Pointer::Slide(0);
        }
        if !busy && let Some((id, _)) = self.badge_at(q) {
            let number = ed.relation(id).is_some_and(|t| t.kind.measure().is_some());
            return if number {
                Pointer::Slide(0)
            } else {
                Pointer::Press
            };
        }
        if ed.dragging_anchor() || self.over_anchor() {
            return self.arrow(Badge::Move);
        }
        if ed.marquee().is_some() {
            return self.arrow(Badge::Marquee);
        }
        if ed.rounding() {
            return self.arrow(Badge::Round);
        }
        match self.tool {
            Tool::Select => self.select_pointer(w),
            Tool::Direct => self.direct_pointer(w),
            Tool::Build => {
                let m = self.held(w);
                Pointer::Arrow(match ed.building() {
                    Some((_, true)) => Badge::Minus,
                    Some(_) => Badge::Plus,
                    None if m.alt => Badge::Minus,
                    None if !m.shift && ed.region_at(q).is_some() => Badge::Plus,
                    None => Badge::Build,
                })
            }
            Tool::Pivot => {
                if let Some((at, _)) = ed.pivoting() {
                    return Pointer::turn(q - at);
                }
                if self.pivot_marker().is_some() {
                    return Pointer::Press;
                }
                let turns =
                    |at: &Point| !ed.turning().is_empty() || ed.pivot_at(q, z, *at).is_some();
                match self.center.filter(turns) {
                    Some(at) => Pointer::turn(q - at),
                    None => Pointer::Arrow(Badge::Center),
                }
            }
            Tool::Serif => Pointer::Hollow(if busy {
                Badge::Move
            } else if ed.serif_handle_at(q, z).is_some() {
                Badge::Anchor
            } else if ed.serif_edge_at(q, z).is_some() {
                Badge::Edge
            } else {
                Badge::Serif
            }),
            Tool::Width => self.width_pointer(),
            Tool::Ornament => Pointer::Arrow(self.ornament_badge()),
            Tool::Pencil => Pointer::Pencil,
            Tool::Text => {
                let inside = self.letters.selecting || self.hover.is_some() || ed.type_hit(q, z);
                Pointer::Text(inside)
            }
            Tool::Pen => Pointer::Pen(if self.pen.pressing() {
                Badge::Handle
            } else if self.pen.nodes().is_empty() {
                Badge::Start
            } else if self.pen.can_close() && self.pen.closes(q, z) {
                Badge::Close
            } else {
                Badge::None
            }),
            Tool::Pan => Pointer::Grab,
            Tool::Frame => Pointer::Cross(Badge::Shape(icons::FRAME)),
            Tool::Rect => Pointer::Cross(Badge::Shape(icons::RECT)),
            Tool::Ellipse => Pointer::Cross(Badge::Shape(icons::ELLIPSE)),
            Tool::Super => Pointer::Cross(Badge::Shape(icons::SUPER)),
            Tool::Star => Pointer::Cross(Badge::Shape(icons::STAR)),
            Tool::Radial | Tool::Flower | Tool::Burst | Tool::Pinwheel => {
                Pointer::Cross(Badge::Shape(icons::RADIAL))
            }
        }
    }
    fn select_pointer(&self, w: &Window) -> Pointer {
        let ed = &self.editor;
        let (q, z) = (self.cursor, self.camera.zoom);
        if let Some(h) = ed.pulling() {
            return self.handle_pointer(h);
        }
        if let Some(v) = self.turn_cursor(w) {
            return Pointer::turn(v);
        }
        if ed.copying() {
            return Pointer::Copy;
        }
        if ed.moving() {
            return Pointer::Arrow(Badge::Move);
        }
        if ed.dragging() || !self.pointing() {
            return Pointer::Arrow(Badge::None);
        }
        let m = self.held(w);
        // In the same order as a press looks for them.
        if self.names.hot.is_some() {
            return if m.alt {
                Pointer::Copy
            } else {
                Pointer::Arrow(Badge::Move)
            };
        }
        if m.alt && self.curve_hover.is_some() {
            return self.point_pointer(self.curve_hover);
        }
        if !m.alt && self.over_round() {
            return Pointer::Arrow(Badge::Round);
        }
        if let Some(h) = ed
            .handle_at(q, z)
            .filter(|_| ed.selection_mode != SelectionMode::Face)
        {
            return self.handle_pointer(h);
        }
        let known = |id: &Id| ed.selected().contains(id);
        // Asked anew, so that a key alone also changes the pointer.
        let under = ed.hit(q, z);
        if m.alt {
            return match under {
                Some(_) => Pointer::Copy,
                None => Pointer::Arrow(Badge::None),
            };
        }
        Pointer::Arrow(match under {
            Some(id) if m.shift && known(&id) => Badge::Minus,
            Some(_) if m.shift => Badge::Plus,
            // The blank area of a frame begins a marquee, until it is selected.
            Some(id) if known(&id) || !ed.item(id).kind.frame() => Badge::Move,
            _ => Badge::None,
        })
    }
    fn handle_pointer(&self, h: Handle) -> Pointer {
        let ed = &self.editor;
        let center = ed.bounds(true).map_or(self.cursor, |r| r.center());
        match h {
            Handle::Corner(k) => Pointer::scale(k),
            Handle::Side(k) => Pointer::Slide(if k % 2 == 0 { 90 } else { 0 }),
            Handle::Radius(_) => Pointer::Arrow(Badge::Round),
            Handle::Rotate => Pointer::turn(self.cursor - center),
            Handle::Pin(_) => Pointer::Hollow(Badge::Anchor),
            Handle::Inner => {
                let all = ed.handles(self.camera.zoom);
                let at = all.iter().find(|v| v.0 == h).map_or(self.cursor, |v| v.1);
                Pointer::slide(at - center)
            }
            Handle::Round(_) | Handle::Reach | Handle::Power => Pointer::Slide(0),
        }
    }
    fn point_pointer(&self, target: Option<CurveTarget>) -> Pointer {
        Pointer::Hollow(match target {
            Some(CurveTarget::Anchor(_)) => Badge::Anchor,
            Some(CurveTarget::Control(..)) => Badge::Handle,
            Some(CurveTarget::Segment(..)) => Badge::Edge,
            None => Badge::None,
        })
    }
    fn direct_pointer(&self, w: &Window) -> Pointer {
        let ed = &self.editor;
        if ed.tangent_drag().is_some() {
            return Pointer::Hollow(Badge::Handle);
        }
        if ed.pulling_tunni().is_some() {
            return Pointer::Hollow(Badge::Edge);
        }
        if ed.dragging() {
            return Pointer::Hollow(Badge::Move);
        }
        if !self.pointing() {
            return Pointer::Hollow(Badge::None);
        }
        let at = self.view.center() + self.camera.screen(self.cursor).to_vec2();
        if self.joint_badge().is_some_and(|b| b.0.contains(at)) {
            return Pointer::Press;
        }
        let alt = self.held(w).alt;
        if !alt && self.over_round() {
            return Pointer::Hollow(Badge::Round);
        }
        if self.tunni_at(self.cursor).is_some() {
            return Pointer::Hollow(Badge::Edge);
        }
        match self.curve_hover {
            // Alt pulls new handles out of a point.
            Some(CurveTarget::Anchor(_)) if alt => Pointer::Hollow(Badge::Handle),
            target => self.point_pointer(target),
        }
    }
    fn width_pointer(&self) -> Pointer {
        let ed = &self.editor;
        let radius = 11. / self.camera.zoom;
        // The sides go out from the middle line, and the middle along it.
        let along = |part: WidthPart, normal: Vec2| match part {
            WidthPart::Center => Pointer::slide(Vec2::new(-normal.y, normal.x)),
            WidthPart::Left | WidthPart::Right => Pointer::slide(normal),
        };
        if let Some((id, region, stop, part, _)) = ed.active_width_handle() {
            let mut all = ed.width_overlays().into_iter().flat_map(|v| v.handles);
            let held = all.find(|h| (h.id, h.region, h.stop) == (id, region, stop));
            return held.map_or(Pointer::Hollow(Badge::Move), |h| along(part, h.normal));
        }
        if ed.dragging() {
            return Pointer::Hollow(Badge::Width);
        }
        if let Some(h) = ed.width_handle_at(self.cursor, radius) {
            return along(h.part, h.normal);
        }
        Pointer::Hollow(if ed.width_spine_at(self.cursor, radius).is_some() {
            Badge::Plus
        } else {
            Badge::Width
        })
    }
}

#[cfg(test)]
pub(crate) const ALL: [Pointer; 40] = {
    use {Badge as B, Pointer as P};
    [
        P::Arrow(B::None),
        P::Arrow(B::Move),
        P::Arrow(B::Marquee),
        P::Arrow(B::Round),
        P::Arrow(B::Plus),
        P::Arrow(B::Minus),
        P::Arrow(B::Mirror),
        P::Arrow(B::Build),
        P::Arrow(B::Center),
        P::Arrow(B::Leaf),
        P::Copy,
        P::Hollow(B::None),
        P::Hollow(B::Move),
        P::Hollow(B::Marquee),
        P::Hollow(B::Anchor),
        P::Hollow(B::Handle),
        P::Hollow(B::Edge),
        P::Hollow(B::Round),
        P::Hollow(B::Serif),
        P::Hollow(B::Width),
        P::Slide(0),
        P::Slide(45),
        P::Slide(90),
        P::Slide(135),
        P::Turn(0),
        P::Turn(45),
        P::Turn(225),
        P::Grab,
        P::Grabbing,
        P::Press,
        P::Pen(B::Start),
        P::Pen(B::None),
        P::Pen(B::Close),
        P::Pencil,
        P::Text(true),
        P::Text(false),
        P::Cross(B::Shape(icons::FRAME)),
        P::Cross(B::Shape(icons::RECT)),
        P::Cross(B::Shape(icons::RADIAL)),
        P::Cross(B::Shape(icons::STAR)),
    ]
};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directions_repeat_after_a_turn() {
        assert_eq!(Pointer::slide(Vec2::new(1., 1.)), Pointer::Slide(45));
        assert_eq!(Pointer::slide(Vec2::new(-1., -1.)), Pointer::Slide(45));
        assert_eq!(Pointer::slide(Vec2::new(-1., 0.)), Pointer::Slide(0));
        assert_eq!(Pointer::turn(Vec2::new(0., -1.)), Pointer::Turn(270));
        assert_eq!(Pointer::turn(Vec2::new(1., -0.001)), Pointer::Turn(0));
        // Opposite corners share a diagonal, neighbors do not.
        assert_eq!(Pointer::scale(0), Pointer::scale(2));
        assert_ne!(Pointer::scale(0), Pointer::scale(1));
    }
    #[test]
    fn pictures_show_what_they_point_at() {
        for scale in [1., 1.25, 1.5, 2.] {
            let mut seen = std::collections::HashSet::new();
            for p in ALL {
                let v = picture(p, scale);
                assert_eq!(v.pixels.len(), v.size * v.size);
                assert!((32..=(48. * scale) as usize).contains(&v.size), "{p:?}");
                assert!(v.hot.iter().all(|&h| (h as usize) < v.size), "{p:?}");
                assert!(seen.insert(v.pixels.clone()), "{p:?} looks like another");
                // Nothing is cut off at the border.
                let edge = |k: usize| {
                    let (x, y) = (k % v.size, k / v.size);
                    x == 0 || y == 0 || x + 1 == v.size || y + 1 == v.size
                };
                let solid = |k: &usize| v.pixels[*k][3] > 128;
                let cut = (0..v.pixels.len()).find(|&k| edge(k) && solid(&k));
                assert_eq!(cut, None, "{p:?} at {scale}, {} wide", v.size);
                assert!((0..v.pixels.len()).filter(solid).count() > 60, "{p:?}");
                // The tip of an arrow is part of the picture.
                if matches!(p, Pointer::Arrow(_) | Pointer::Hollow(_) | Pointer::Copy) {
                    assert!(v.pixels[v.hot[1] as usize * v.size + v.hot[0] as usize][3] > 128)
                }
            }
        }
    }
    #[cfg(windows)]
    #[test]
    fn windows_accepts_every_pointer() {
        assert!(ALL.into_iter().all(native::works))
    }
}

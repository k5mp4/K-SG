//! Effects that reshape a finished outline and leave its source alone. Each item
//! keeps an ordered list of them, and the first one works on the source.
use super::*;
use kurbo::{CubicBez, ParamCurve, ParamCurveArclen, ParamCurveDeriv, PathSeg};
use serde::{Deserialize, Serialize};

mod areas;
pub(crate) mod profile;
pub(crate) mod serif;
mod width;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    /// Move the corners of the frame, clockwise from the top left, in its units.
    CornerPin {
        pins: [Point; 4],
        /// Keep straight lines straight, as in a photo of a flat picture.
        /// Otherwise spread the movement evenly over the frame.
        perspective: bool,
    },
    /// Turn the middle by an angle in degrees that fades out towards the corners
    /// of the frame.
    Twist { angle: f64 },
    /// Cut the corners. The size is the length taken from both sides.
    Bevel {
        size: f64,
        /// 0 cuts straight, 1 rounds, and -1 hollows out.
        round: f64,
    },
    /// Bend the frame to an arc that spans an angle in degrees.
    Bend { angle: f64, vertical: bool },
    /// Push across the frame in waves.
    Wave {
        /// Height of the waves, as a part of the frame.
        amount: f64,
        /// Waves along the frame.
        count: f64,
        /// In degrees.
        phase: f64,
        vertical: bool,
    },
    /// Blow up the middle, or pinch it for a negative amount.
    Bulge { amount: f64 },
    /// Grow by a distance, or shrink for a negative one.
    Offset { distance: f64, round: bool },
    /// Pull the middle between anchors to the center, or push it away from there.
    Pucker { amount: f64 },
    /// Place copies on a circle or in a row. Distances are parts of the frame.
    Repeat {
        count: u32,
        radial: bool,
        /// From the shape down to the center of the circle.
        radius: f64,
        /// The part of the circle in degrees. A full turn has no end.
        angle: f64,
        /// Step to the next copy in a row.
        x: f64,
        y: f64,
    },
    /// Add the sides of a block behind the shape.
    Extrude {
        depth: f64,
        angle: f64,
        /// How much darker the sides are than the fill.
        shade: f64,
    },
}
/// Numbers of the effects, for fields of the inspector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Param {
    Angle,
    Size,
    Round,
    Amount,
    Count,
    Phase,
    Distance,
    Radius,
    X,
    Y,
    Depth,
    Shade,
}
impl Param {
    pub fn name(self) -> &'static str {
        match self {
            Self::Angle => "Angle",
            Self::Size => "Size",
            Self::Round => "Round",
            Self::Amount => "Amount",
            Self::Count => "Count",
            Self::Phase => "Phase",
            Self::Distance => "Distance",
            Self::Radius => "Radius",
            Self::X => "X",
            Self::Y => "Y",
            Self::Depth => "Depth",
            Self::Shade => "Shade",
        }
    }
    /// A part of a whole, shown in percent.
    pub fn relative(self) -> bool {
        use Param::*;
        matches!(self, Round | Amount | Radius | X | Y | Shade)
    }
}
const SQUARE: [Point; 4] = [
    Point::new(0., 0.),
    Point::new(1., 0.),
    Point::new(1., 1.),
    Point::new(0., 1.),
];
/// Sharper turns than this are corners. Bent outlines are pieced together from
/// curves that meet almost smoothly.
pub(crate) const CORNER: f64 = 0.17;

impl Effect {
    pub const ANGLE: f64 = 1440.;
    const PIN: f64 = 1000.;
    const WAVES: f64 = 32.;
    const COPIES: u32 = 64;
    const FAR: f64 = 20.;
    /// One of each kind with settings to start from. Sizes of 0 are chosen to
    /// suit the shape when the effect is added.
    pub fn all() -> [Self; 10] {
        [
            Self::corner_pin(),
            Self::Bend {
                angle: 90.,
                vertical: false,
            },
            Self::Twist { angle: 90. },
            Self::Bulge { amount: 0.5 },
            Self::Wave {
                amount: 0.25,
                count: 2.,
                phase: 0.,
                vertical: false,
            },
            Self::Bevel {
                size: 0.,
                round: 0.,
            },
            Self::Offset {
                distance: 0.,
                round: false,
            },
            Self::Pucker { amount: -0.5 },
            Self::Extrude {
                depth: 0.,
                angle: 45.,
                shade: 0.4,
            },
            Self::Repeat {
                count: 6,
                radial: true,
                radius: 0.,
                angle: 360.,
                x: 1.2,
                y: 0.,
            },
        ]
    }
    pub fn corner_pin() -> Self {
        Self::CornerPin {
            pins: SQUARE,
            perspective: true,
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Self::CornerPin { .. } => "Corner pin",
            Self::Twist { .. } => "Twist",
            Self::Bevel { .. } => "Bevel",
            Self::Bend { .. } => "Bend",
            Self::Wave { .. } => "Wave",
            Self::Bulge { .. } => "Bulge",
            Self::Offset { .. } => "Offset",
            Self::Pucker { .. } => "Pucker / Bloat",
            Self::Repeat { .. } => "Repeat",
            Self::Extrude { .. } => "Extrude",
        }
    }
    /// The numbers that apply in the current mode.
    pub fn numbers(&self) -> Vec<(Param, f64)> {
        use Param::*;
        match *self {
            Self::CornerPin { .. } => vec![],
            Self::Twist { angle } | Self::Bend { angle, .. } => vec![(Angle, angle)],
            Self::Bevel { size, round } => vec![(Size, size), (Round, round)],
            Self::Wave {
                amount,
                count,
                phase,
                ..
            } => vec![(Amount, amount), (Count, count), (Phase, phase)],
            Self::Bulge { amount } | Self::Pucker { amount } => vec![(Amount, amount)],
            Self::Offset { distance, .. } => vec![(Distance, distance)],
            Self::Repeat {
                count,
                radial: true,
                radius,
                angle,
                ..
            } => vec![(Count, count.into()), (Radius, radius), (Angle, angle)],
            Self::Repeat { count, x, y, .. } => vec![(Count, count.into()), (X, x), (Y, y)],
            Self::Extrude {
                depth,
                angle,
                shade,
            } => vec![(Depth, depth), (Angle, angle), (Shade, shade)],
        }
    }
    /// The names of both ways to work, and whether the second one is chosen.
    pub fn mode(&self) -> Option<([&'static str; 2], bool)> {
        const AXES: [&str; 2] = ["Horizontal", "Vertical"];
        match *self {
            Self::CornerPin { perspective, .. } => Some((["Perspective", "Stretch"], !perspective)),
            Self::Bend { vertical, .. } | Self::Wave { vertical, .. } => Some((AXES, vertical)),
            Self::Offset { round, .. } => Some((["Miter", "Round"], round)),
            Self::Repeat { radial, .. } => Some((["Radial", "Linear"], !radial)),
            _ => None,
        }
    }
    pub(crate) fn set_mode(&mut self, second: bool) {
        match self {
            Self::CornerPin { perspective, .. } => *perspective = !second,
            Self::Bend { vertical, .. } | Self::Wave { vertical, .. } => *vertical = second,
            Self::Offset { round, .. } => *round = second,
            Self::Repeat { radial, .. } => *radial = !second,
            _ => (),
        }
    }
    /// Choose the sizes that were left open for an area to work on.
    pub(crate) fn suit(&mut self, area: Rect) {
        let side = area.width().min(area.height());
        let part = |k: f64| {
            let v = (side * k).clamp(0.1, 1e6);
            if v > 2. { v.round() } else { v }
        };
        match self {
            Self::Bevel { size, .. } if *size == 0. => *size = part(0.15),
            Self::Offset { distance, .. } if *distance == 0. => *distance = part(0.1),
            Self::Extrude { depth, .. } if *depth == 0. => *depth = part(0.25),
            Self::Repeat { radius, count, .. } if *radius == 0. => {
                // Neighbors keep apart, even at their inner corners.
                let half = (std::f64::consts::PI / f64::from((*count).max(3))).tan();
                let wide = area.width() / area.height();
                *radius = ((0.5 + 0.5 * wide / half) * 110.)
                    .ceil()
                    .min(Self::FAR * 100.)
                    / 100.
            }
            _ => (),
        }
    }
    fn valid(&self) -> bool {
        match self {
            Self::CornerPin { pins, .. } => pins
                .iter()
                .all(|p| p.x.abs() <= Self::PIN && p.y.abs() <= Self::PIN),
            Self::Twist { angle } => angle.abs() <= Self::ANGLE,
            Self::Bevel { size, round } => {
                (0.0..=1e7).contains(size) && (-1.0..=1.).contains(round)
            }
            Self::Bend { angle, .. } => angle.abs() <= 360.,
            Self::Wave {
                amount,
                count,
                phase,
                ..
            } => amount.abs() <= 5. && (0.0..=Self::WAVES).contains(count) && phase.abs() <= 360.,
            Self::Bulge { amount } | Self::Pucker { amount } => amount.abs() <= 1.,
            Self::Offset { distance, .. } => distance.abs() <= 1e6,
            Self::Repeat {
                count,
                radius,
                angle,
                x,
                y,
                ..
            } => {
                (1..=Self::COPIES).contains(count)
                    && angle.abs() <= 360.
                    && [radius, x, y].iter().all(|v| v.abs() <= Self::FAR)
            }
            Self::Extrude {
                depth,
                angle,
                shade,
            } => (0.0..=1e6).contains(depth) && angle.abs() <= 360. && (0.0..=1.).contains(shade),
        }
    }
    /// Nothing would change.
    fn neutral(&self) -> bool {
        match self {
            Self::CornerPin { pins, .. } => *pins == SQUARE,
            Self::Twist { angle } | Self::Bend { angle, .. } => *angle == 0.,
            Self::Bevel { size, .. } => *size == 0.,
            Self::Wave { amount, .. } | Self::Bulge { amount } | Self::Pucker { amount } => {
                *amount == 0.
            }
            Self::Offset { distance, .. } => *distance == 0.,
            Self::Repeat { count, .. } => *count == 1,
            Self::Extrude { depth, .. } => *depth == 0.,
        }
    }
    pub(crate) fn set(&mut self, param: Param, v: f64) {
        match (self, param) {
            (Self::Twist { angle }, Param::Angle) => *angle = v.clamp(-Self::ANGLE, Self::ANGLE),
            (Self::Bevel { size, .. }, Param::Size) => *size = v.clamp(0., 1e7),
            (Self::Bevel { round, .. }, Param::Round) => *round = v.clamp(-1., 1.),
            (
                Self::Bend { angle, .. } | Self::Repeat { angle, .. } | Self::Extrude { angle, .. },
                Param::Angle,
            ) => *angle = v.clamp(-360., 360.),
            (Self::Wave { amount, .. }, Param::Amount) => *amount = v.clamp(-5., 5.),
            (Self::Wave { count, .. }, Param::Count) => *count = v.clamp(0., Self::WAVES),
            (Self::Wave { phase, .. }, Param::Phase) => *phase = v.clamp(-360., 360.),
            (Self::Bulge { amount } | Self::Pucker { amount }, Param::Amount) => {
                *amount = v.clamp(-1., 1.)
            }
            (Self::Offset { distance, .. }, Param::Distance) => *distance = v.clamp(-1e6, 1e6),
            (Self::Repeat { count, .. }, Param::Count) => {
                *count = v.round().clamp(1., Self::COPIES.into()) as u32
            }
            (Self::Repeat { radius: n, .. }, Param::Radius)
            | (Self::Repeat { x: n, .. }, Param::X)
            | (Self::Repeat { y: n, .. }, Param::Y) => *n = v.clamp(-Self::FAR, Self::FAR),
            (Self::Extrude { depth, .. }, Param::Depth) => *depth = v.clamp(0., 1e6),
            (Self::Extrude { shade, .. }, Param::Shade) => *shade = v.clamp(0., 1.),
            _ => (),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Deformer {
    pub effect: Effect,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Places the unit square in the unit box of the item. It moves and scales
    /// with the item, may cover several items, and turns when the item does.
    #[serde(default, skip_serializing_if = "is_identity")]
    pub(crate) frame: Affine,
}
fn is_identity(a: &Affine) -> bool {
    *a == Affine::IDENTITY
}
/// An area behind the shape, in a darker tone of its fill.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    pub area: BezPath,
    pub shade: f64,
}
impl Side {
    pub fn color(&self, fill: u32) -> u32 {
        [16, 8, 0].iter().fold(0, |c, &k| {
            let v = f64::from((fill >> k) & 255) * (1. - self.shade);
            c | (v.round() as u32) << k
        })
    }
}
/// An outline that remembers which of its elements end between two anchors,
/// where an effect only split a side to follow it.
#[derive(Clone, Default)]
struct Layer {
    path: BezPath,
    soft: Vec<bool>,
}
impl Layer {
    fn new(path: BezPath) -> Self {
        let soft = vec![false; path.elements().len()];
        Self { path, soft }
    }
    fn push(&mut self, el: PathEl, soft: bool) {
        self.path.push(el);
        self.soft.push(soft)
    }
    fn usable(&self) -> bool {
        self.path.is_finite() && !self.path.elements().is_empty()
    }
}
/// What the effects make of an outline.
pub(crate) struct Deformed {
    pub path: BezPath,
    /// From the back to the front.
    pub sides: Vec<Side>,
}
/// From the unit box to the box of an item.
pub(crate) fn unit(r: Rect) -> Affine {
    Affine::new([r.width(), 0., 0., r.height(), r.x0, r.y0])
}
impl Deformer {
    pub const MANY: usize = 16;
    const ELEMENTS: usize = 20_000;
    pub(crate) fn new(effect: Effect, frame: Affine) -> Self {
        // Leave out rounding errors of the ordinary case.
        let plain = frame
            .as_coeffs()
            .iter()
            .zip(Affine::IDENTITY.as_coeffs())
            .all(|(a, b)| (a - b).abs() < 1e-9);
        Self {
            effect,
            hidden: false,
            frame: if plain { Affine::IDENTITY } else { frame },
        }
    }
    pub(crate) fn valid(&self) -> bool {
        self.effect.valid() && self.frame.is_finite() && self.frame.determinant() != 0.
    }
    pub(crate) fn works(&self) -> bool {
        !self.hidden && !self.effect.neutral()
    }
    fn apply(&self, layer: &Layer, item: Affine, filled: bool) -> Layer {
        let path = &layer.path;
        let frame = item * self.frame;
        let at = SQUARE.map(|p| frame * p);
        let center = frame * Point::new(0.5, 0.5);
        let reach = at.iter().map(|p| p.distance(center)).fold(0., f64::max);
        let tolerance = reach * 4e-5;
        let [xx, xy, yx, yy, ..] = frame.as_coeffs();
        let (across, down) = (Vec2::new(xx, xy), Vec2::new(yx, yy));
        match self.effect {
            Effect::CornerPin { pins, perspective } => {
                let back = frame.inverse();
                let map = pin(pins, perspective);
                remap(layer, |p| frame * map(back * p), reach, tolerance, 0)
            }
            Effect::Twist { angle } => {
                // A mirrored frame twists the other way.
                let angle = angle.to_radians() * frame.determinant().signum();
                let turn = |p: Point| {
                    let v = p - center;
                    let a = angle * (1. - v.hypot() / reach);
                    let (sin, cos) = a.sin_cos();
                    center + Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
                };
                let turns = angle.abs() / std::f64::consts::FRAC_PI_2;
                let least = 1 + turns.max(1.).log2().ceil() as u32;
                remap(layer, turn, reach, tolerance, least)
            }
            Effect::Bevel { size, round } => Layer::new(bevel(path, size, round)),
            Effect::Bend { angle, vertical } => {
                let a = angle.to_radians();
                let (along, up) = if vertical {
                    (down, across)
                } else {
                    (across, down)
                };
                let (length, width) = (along.hypot(), up.hypot());
                let radius = length / a;
                let middle = radius * (1. - (a * 0.5).cos()) * 0.5;
                let back = frame.inverse();
                let map = |p: Point| {
                    let q = back * p - Point::new(0.5, 0.5);
                    let (s, t) = if vertical { (q.y, q.x) } else { (q.x, q.y) };
                    // Nothing passes through the center of the arc.
                    let r = radius * (1. - t * width / radius).max(0.);
                    let (sin, cos) = (s * a).sin_cos();
                    center + along * (r * sin / length) + up * ((radius - r * cos - middle) / width)
                };
                let least = (angle.abs() / 45.).max(1.).log2().ceil() as u32;
                remap(layer, map, reach, tolerance, least)
            }
            Effect::Wave {
                amount,
                count,
                phase,
                vertical,
            } => {
                let back = frame.inverse();
                let phase = phase.to_radians();
                let map = |p: Point| {
                    let mut q = back * p;
                    let place = if vertical { q.y } else { q.x };
                    let push = (std::f64::consts::TAU * count * (place - 0.5) + phase).sin();
                    *if vertical { &mut q.x } else { &mut q.y } += amount * push;
                    frame * q
                };
                let least = (count * 4.).max(1.).log2().ceil() as u32;
                remap(layer, map, reach, tolerance, least)
            }
            Effect::Bulge { amount } => {
                let c = if amount > 0. { amount } else { amount * 0.75 };
                let map = |p: Point| {
                    let v = p - center;
                    let far = v.hypot2() / (reach * reach);
                    if far >= 1. {
                        return p;
                    }
                    center + v * ((1. + c) / (1. + c * far))
                };
                remap(layer, map, reach, tolerance, 1)
            }
            Effect::Offset { distance, round } => areas::grow(layer, distance, round),
            Effect::Pucker { amount } => areas::pucker(layer, center, amount, tolerance),
            Effect::Repeat {
                count,
                radial,
                radius,
                angle,
                x,
                y,
            } => {
                // As many as a path can hold.
                let room = Self::ELEMENTS / path.elements().len().max(1);
                let count = (count as usize).min(room).max(1);
                let parts = if angle.abs() >= 360. {
                    count
                } else {
                    (count - 1).max(1)
                };
                let turn = angle.to_radians() / parts as f64 * frame.determinant().signum();
                let motions: Vec<_> = (0..count)
                    .map(|k| {
                        if radial {
                            Affine::rotate_about(turn * k as f64, center + down * radius)
                        } else {
                            Affine::translate((across * x + down * y) * k as f64)
                        }
                    })
                    .collect();
                areas::copies(layer, &motions, filled)
            }
            // This one works on all layers together.
            Effect::Extrude { .. } => layer.clone(),
        }
    }
    /// Where the back of a block is, seen from its front.
    fn depth(&self, item: Affine) -> Option<(Vec2, f64)> {
        let Effect::Extrude {
            depth,
            angle,
            shade,
        } = self.effect
        else {
            return None;
        };
        let [xx, xy, yx, yy, ..] = (item * self.frame).as_coeffs();
        let (sin, cos) = angle.to_radians().sin_cos();
        let way = Vec2::new(xx, xy).normalize() * cos + Vec2::new(yx, yy).normalize() * sin;
        Some((way.normalize() * depth, shade))
    }
}
impl Item {
    pub fn deformers(&self) -> &[Deformer] {
        &self.deformers
    }
    /// The outline after all visible effects. None if they change nothing.
    pub(crate) fn deformed(&self, source: &BezPath, rect: Rect) -> Option<Deformed> {
        let filled = self.fill.is_some();
        let least = self.least_width();
        let mut wide = least > 0.;
        let widen = |shape: &BezPath| width::widen(shape, least).map(Layer::new);
        let mut front = self.skeleton_outline(source, rect).map(Layer::new);
        if !self.serifs.is_empty() {
            let base = front.as_ref().map_or(source, |f| &f.path);
            if let Some(next) = serif::decorate(base, &self.serifs, least) {
                front = Some(Layer::new(next));
            }
        }
        if !self.widths.is_empty() {
            let base = front
                .as_ref()
                .map_or_else(|| Layer::new(source.clone()), Clone::clone);
            if let Some(next) = profile::apply_all(&base, &self.widths, unit(rect)) {
                front = Some(next);
            }
        }
        let mut sides: Vec<(Layer, f64)> = Vec::new();
        for d in self.deformers.iter().filter(|d| d.works()) {
            let shape = front.get_or_insert_with(|| Layer::new(source.clone()));
            // The sides of a block follow the finished front.
            if wide && matches!(d.effect, Effect::Extrude { .. }) {
                wide = false;
                if let Some(next) = widen(&shape.path).filter(Layer::usable) {
                    *shape = next
                }
            }
            if let Some((way, shade)) = d.depth(unit(rect)) {
                let mut areas = vec![&shape.path];
                areas.extend(sides.iter().map(|s| &s.0.path));
                if filled && let Some(area) = areas::sweep(&areas, way) {
                    sides.insert(0, (Layer::new(area), shade))
                }
                continue;
            }
            for layer in std::iter::once(shape).chain(sides.iter_mut().map(|s| &mut s.0)) {
                let next = d.apply(layer, unit(rect), filled);
                if next.usable() {
                    *layer = next
                }
            }
        }
        if wide
            && let Some(next) =
                widen(front.as_ref().map_or(source, |f| &f.path)).filter(Layer::usable)
        {
            front = Some(next)
        }
        let path = front?.path;
        let mut sides: Vec<_> = sides
            .into_iter()
            .map(|(layer, shade)| Side {
                area: layer.path,
                shade,
            })
            .collect();
        if self.appearance.fill_alpha < 1. {
            // What lies behind would show through.
            let mut above = path.clone();
            for side in sides.iter_mut().rev() {
                let whole = std::mem::take(&mut side.area);
                side.area = areas::without(&whole, &above);
                above = whole
            }
        }
        Some(Deformed { path, sides })
    }
    /// Keep the effects in their place while the box of the item changes from an
    /// old one, or let them follow a rigid motion.
    pub(crate) fn carry(&mut self, old: Rect, motion: Affine) {
        if old == self.rect && motion == Affine::IDENTITY {
            return;
        }
        let by = unit(self.rect).inverse() * motion * unit(old);
        for d in &mut self.deformers {
            d.frame = by * d.frame
        }
        for w in &mut self.widths {
            w.carry(by)
        }
        if let Some(r) = &mut self.recipe {
            r.frame = by * r.frame
        }
        if let Some(t) = &mut self.text {
            t.frame = by * t.frame
        }
        if let Some(s) = &mut self.skeleton {
            s.frame = by * s.frame
        }
        self.symmetry = self.symmetry.map(|a| a.moved(by).turned(motion));
        for k in &mut self.kept {
            k.at = by * k.at
        }
        if let Some(d) = &mut self.decor {
            d.carry(by, motion)
        }
    }
}

/// Mapping of the unit square to four points.
fn pin(p: [Point; 4], perspective: bool) -> impl Fn(Point) -> Point {
    let side = |k: usize| {
        let (a, b, c) = (p[k], p[(k + 1) % 4], p[(k + 2) % 4]);
        (b - a).cross(c - b)
    };
    let turns: [f64; 4] = std::array::from_fn(side);
    let least = turns.iter().fold(f64::MAX, |a, b| a.min(b.abs()));
    let convex = least > 1e-9 && (turns.iter().all(|v| *v > 0.) || turns.iter().all(|v| *v < 0.));
    // No picture of a flat square looks like a dented or crossed quad, so those
    // always spread evenly.
    let (g, h) = if perspective && convex {
        let (a, b) = (p[1] - p[2], p[3] - p[2]);
        let s = (p[0] - p[1]) + (p[2] - p[3]);
        let det = a.cross(b);
        (s.cross(b) / det, a.cross(s) / det)
    } else {
        (0., 0.)
    };
    let weights = [1., 1. + g, 1. + g + h, 1. + h];
    let floor = weights.iter().fold(f64::MAX, |a, b| a.min(*b)) * 0.05;
    move |q| {
        let (u, v) = (q.x, q.y);
        let part = [(1. - u) * (1. - v), u * (1. - v), u * v, (1. - u) * v];
        let mut sum = Vec2::ZERO;
        for k in 0..4 {
            sum += p[k].to_vec2() * (part[k] * weights[k])
        }
        // Artwork outside of the frame must not reach the horizon.
        (sum / (1. + g * u + h * v).max(floor)).to_point()
    }
}

/// Follow a mapping of the plane with curves. The ends keep the exact position
/// and direction, so smooth outlines stay smooth.
fn remap(
    layer: &Layer,
    map: impl Fn(Point) -> Point,
    reach: f64,
    tolerance: f64,
    least: u32,
) -> Layer {
    let plane = Plane {
        map,
        reach,
        tolerance,
        least,
    };
    let mut out = Layer::default();
    let (mut start, mut last) = (Point::ZERO, Point::ZERO);
    for (&el, &soft) in layer.path.elements().iter().zip(&layer.soft) {
        let seg = match el {
            PathEl::MoveTo(p) => {
                out.push(PathEl::MoveTo((plane.map)(p)), false);
                (start, last) = (p, p);
                continue;
            }
            PathEl::LineTo(p) => PathSeg::Line(kurbo::Line::new(last, p)),
            PathEl::QuadTo(a, p) => PathSeg::Quad(kurbo::QuadBez::new(last, a, p)),
            PathEl::CurveTo(a, b, p) => PathSeg::Cubic(CubicBez::new(last, a, b, p)),
            PathEl::ClosePath => {
                if last != start {
                    let n = out.path.elements().len();
                    let line = PathSeg::Line(kurbo::Line::new(last, start));
                    plane.segment(line, false, &mut out);
                    // Closing draws a straight side by itself.
                    if out.path.elements().len() == n + 1
                        && matches!(out.path.elements().last(), Some(PathEl::LineTo(_)))
                    {
                        out.path.pop();
                        out.soft.pop();
                    }
                }
                out.push(PathEl::ClosePath, false);
                last = start;
                continue;
            }
        };
        plane.segment(seg, soft, &mut out);
        last = seg.end()
    }
    out
}
/// Bend an outline whose size is about 1.
pub(crate) fn bend(path: &BezPath, map: impl Fn(Point) -> Point, tolerance: f64) -> BezPath {
    remap(&Layer::new(path.clone()), map, 1., tolerance, 2).path
}
/// Move an outline whose size is about 1 sideways. The function gives the way to
/// go for a place and the normal there, and must keep the direction of curves.
pub(crate) fn shift(path: &BezPath, by: impl Fn(Point, Vec2) -> Vec2, tolerance: f64) -> BezPath {
    let normal = |v: Vec2| Vec2::new(-v.y, v.x);
    let mut out = Layer::default();
    for (range, closed) in path_tools::contours(path) {
        let mut contour = BezPath::from_vec(path.elements()[range].to_vec());
        if closed {
            contour.close_path()
        }
        let segs: Vec<PathSeg> = contour
            .segments()
            .filter(|s| direction(s, false) != Vec2::ZERO)
            .collect();
        let n = segs.len();
        // Where two sides meet, both move as far as they do elsewhere.
        let corners: Vec<Point> = (0..n)
            .map(|k| {
                let p = segs[k].start();
                let u = normal(direction(&segs[(k + n - 1) % n], true));
                let v = normal(direction(&segs[k], false));
                let (a, b) = (by(p, u), by(p, v));
                let turn = u.cross(v);
                if turn.abs() < 0.02 {
                    return p + (a + b) * 0.5;
                }
                let (x, y) = (a.dot(u), b.dot(v));
                let to = Vec2::new(x * v.y - y * u.y, y * u.x - x * v.x) / turn;
                let most = a.hypot().max(b.hypot()) * 2.5;
                p + to * (most / to.hypot().max(1e-12)).min(1.)
            })
            .collect();
        for (k, seg) in segs.iter().enumerate() {
            let (from, to) = (corners[k], corners[(k + 1) % n]);
            if k == 0 {
                out.push(PathEl::MoveTo(from), false)
            }
            if matches!(seg, PathSeg::Line(_)) {
                if k + 1 < n {
                    out.push(PathEl::LineTo(to), false)
                }
                continue;
            }
            let seg = seg.to_cubic();
            let speed = seg.deriv();
            let ends = [
                direction(&PathSeg::Cubic(seg), false),
                direction(&PathSeg::Cubic(seg), true),
            ];
            let way = |t: f64| {
                let v = speed.eval(t).to_vec2();
                if v.hypot() > 1e-6 {
                    v.normalize()
                } else {
                    ends[usize::from(t > 0.5)]
                }
            };
            let plain = |t: f64| {
                let p = seg.eval(t);
                p + by(p, normal(way(t)))
            };
            let (a, b) = (from - plain(0.), to - plain(1.));
            let at = |t: f64| plain(t) + a * (1. - t).powi(3) + b * t.powi(3);
            let tangent = |t: f64| {
                const STEP: f64 = 1e-4;
                let (s, e) = ((t - STEP).max(0.), (t + STEP).min(1.));
                let v = (at(e) - at(s)) / (e - s);
                // The direction at the ends is exact.
                match t {
                    0. => ends[0] * v.dot(ends[0]),
                    1. => ends[1] * v.dot(ends[1]),
                    _ => v,
                }
            };
            let fit = Fit {
                at: &at,
                tangent: &tangent,
                tolerance,
                soft: false,
            };
            fit.part(0., 1., 0, 0, &mut out)
        }
        out.push(PathEl::ClosePath, false)
    }
    out.path
}
struct Plane<F> {
    map: F,
    reach: f64,
    tolerance: f64,
    /// Halve segments as long as the frame at least this often.
    least: u32,
}
impl<F: Fn(Point) -> Point> Plane<F> {
    fn segment(&self, seg: PathSeg, soft: bool, out: &mut Layer) {
        let at = |t| (self.map)(seg.eval(t));
        if matches!(seg, PathSeg::Line(_)) {
            let (a, b) = (at(0.), at(1.));
            let side = b - a;
            // Uneven steps do not fall in with the rhythm of waves.
            let straight = (1..14).all(|k| {
                let v = at((k as f64 * 0.618_034).fract()) - a;
                v.cross(side).abs() <= self.tolerance * 0.01 * side.hypot()
                    && (0.0..=side.hypot2()).contains(&v.dot(side))
            });
            if straight {
                out.push(PathEl::LineTo(b), soft);
                return;
            }
        }
        let size = seg.start().distance(seg.end()) / self.reach;
        let least = if size > 0.1 {
            self.least
        } else {
            (size * f64::from(1u32 << self.least)).max(1.).log2().ceil() as u32
        };
        let seg = match seg {
            // Handles of a third keep the speed even.
            PathSeg::Line(l) => {
                let third = (l.p1 - l.p0) / 3.;
                CubicBez::new(l.p0, l.p0 + third, l.p1 - third, l.p1)
            }
            _ => seg.to_cubic(),
        };
        let tangent = |t: f64| {
            let (p, v) = (seg.eval(t), seg.deriv().eval(t).to_vec2());
            let length = v.hypot();
            if length < self.reach * 1e-12 {
                return Vec2::ZERO;
            }
            let step = v * (self.reach * 1e-5 / length);
            ((self.map)(p + step) - (self.map)(p - step)) * (length / (self.reach * 2e-5))
        };
        let fit = Fit {
            at: &|t| (self.map)(seg.eval(t)),
            tangent: &tangent,
            tolerance: self.tolerance,
            soft,
        };
        fit.part(0., 1., 0, least, out)
    }
}
/// Curves along a moving point, given by its place and speed.
struct Fit<'a, A, T> {
    at: &'a A,
    tangent: &'a T,
    tolerance: f64,
    /// Whether the whole way ends between two anchors.
    soft: bool,
}
impl<A: Fn(f64) -> Point, T: Fn(f64) -> Vec2> Fit<'_, A, T> {
    fn part(&self, a: f64, b: f64, depth: u32, least: u32, out: &mut Layer) {
        let third = (b - a) / 3.;
        let (p, q) = ((self.at)(a), (self.at)(b));
        let (u, v) = ((self.tangent)(a) * third, (self.tangent)(b) * third);
        let curve = CubicBez::new(p, p + u, q - v, q);
        let close = [0.25, 0.5, 0.75]
            .iter()
            .all(|&t| curve.eval(t).distance((self.at)(a + (b - a) * t)) <= self.tolerance);
        if depth >= 9 || (close && depth >= least) {
            let el = PathEl::CurveTo(curve.p1, curve.p2, curve.p3);
            out.push(el, self.soft || b < 1.);
            return;
        }
        let mid = (a + b) * 0.5;
        self.part(a, mid, depth + 1, least, out);
        self.part(mid, b, depth + 1, least, out);
    }
}

/// Curves along a moving point, given by its place and speed for 0 to 1.
pub(crate) fn trace(
    at: &impl Fn(f64) -> Point,
    tangent: &impl Fn(f64) -> Vec2,
    tolerance: f64,
    least: u32,
) -> Vec<PathEl> {
    let mut out = Layer::default();
    let fit = Fit {
        at,
        tangent,
        tolerance,
        soft: false,
    };
    out.push(PathEl::MoveTo(at(0.)), false);
    fit.part(0., 1., 0, least, &mut out);
    out.path.elements()[1..].to_vec()
}

/// Direction at an end, even where a handle has no length.
pub(crate) fn direction(seg: &PathSeg, end: bool) -> Vec2 {
    let c = seg.to_cubic();
    let p = if end {
        [c.p3, c.p2, c.p1, c.p0]
    } else {
        [c.p0, c.p1, c.p2, c.p3]
    };
    let size = p[0].distance(p[3]).max(p[0].distance(p[1])).max(1e-12);
    let v = p[1..]
        .iter()
        .map(|&q| q - p[0])
        .find(|v| v.hypot() > size * 1e-6)
        .unwrap_or_default();
    let v = if v == Vec2::ZERO { v } else { v.normalize() };
    if end { -v } else { v }
}
const EXACT: f64 = 1e-6;
/// The segments between two corners, without a length at either end.
fn trimmed(run: &[(PathSeg, f64)], from: f64, to: f64) -> Vec<PathSeg> {
    let mut at = 0.;
    let mut out = Vec::new();
    for (seg, length) in run {
        let (a, b) = ((from - at).max(0.), (to - at).min(*length));
        at += length;
        if b - a <= length.max(1e-9) * 1e-7 {
            continue;
        }
        let place = |s: f64| {
            if s <= 0. {
                0.
            } else if s >= *length {
                1.
            } else {
                seg.inv_arclen(s, length * EXACT)
            }
        };
        out.push(if a <= 0. && b >= *length {
            *seg
        } else {
            seg.subsegment(place(a)..place(b))
        });
    }
    out
}
/// The contours one by one.
pub(crate) fn split(path: &BezPath) -> Vec<BezPath> {
    let mut out: Vec<BezPath> = Vec::new();
    for &el in path.elements() {
        if matches!(el, PathEl::MoveTo(_)) || out.is_empty() {
            out.push(BezPath::new())
        }
        out.last_mut().unwrap().push(el)
    }
    out
}
fn bevel(path: &BezPath, size: f64, round: f64) -> BezPath {
    let mut out = BezPath::new();
    for part in split(path) {
        let closed = matches!(part.elements().last(), Some(PathEl::ClosePath));
        match bevel_contour(&part, closed, size, round) {
            Some(cut) => out.extend(cut),
            None => out.extend(part),
        }
    }
    out
}
fn bevel_contour(path: &BezPath, closed: bool, size: f64, round: f64) -> Option<BezPath> {
    let mut segs: Vec<_> = path
        .segments()
        .map(|s| (s, s.arclen(s.start().distance(s.end()).max(1e-6) * EXACT)))
        .filter(|(_, length)| *length > 1e-9)
        .collect();
    let n = segs.len();
    let sharp = |a: usize, b: usize| {
        let (u, v) = (direction(&segs[a].0, true), direction(&segs[b].0, false));
        u.dot(v).clamp(-1., 1.).acos() > CORNER
    };
    let mut corners: Vec<_> = (1..n).filter(|&k| sharp(k - 1, k)).collect();
    if closed && n > 0 && sharp(n - 1, 0) {
        corners.insert(0, 0)
    }
    if corners.is_empty() {
        return None;
    }
    // Runs of segments between the corners. A closed contour starts at one.
    if closed {
        let first = corners[0];
        segs.rotate_left(first);
        for k in &mut corners {
            *k -= first
        }
    } else {
        corners.insert(0, 0)
    }
    corners.push(n);
    let runs: Vec<_> = corners.windows(2).map(|w| &segs[w[0]..w[1]]).collect();
    let lengths: Vec<f64> = runs.iter().map(|r| r.iter().map(|s| s.1).sum()).collect();
    let m = runs.len();
    // What the corner before each run takes away.
    let cuts: Vec<f64> = (0..m)
        .map(|k| {
            if k == 0 && !closed {
                0.
            } else {
                size.min(lengths[k] * 0.5)
                    .min(lengths[(k + m - 1) % m] * 0.5)
            }
        })
        .collect();
    let mut out = BezPath::new();
    let mut pen: Option<(Point, Vec2)> = None;
    let join = |out: &mut BezPath, to: Point, v: Vec2, pen: Option<(Point, Vec2)>| {
        let Some((from, u)) = pen else {
            out.move_to(to);
            return;
        };
        let chord = to - from;
        let length = chord.hypot();
        if length < 1e-9 {
            return;
        }
        if round == 0. {
            out.line_to(to);
            return;
        }
        let turn = u.dot(v).clamp(-1., 1.).acos();
        let arm = length / (2. * (turn * 0.5).sin()) * (4. / 3.) * (turn * 0.25).tan();
        let along = chord / length;
        // Scale how far the arc of a circle rises over the cut.
        let lift = |d: Vec2| {
            let flat = along * d.dot(along);
            flat + (d - flat) * round
        };
        out.curve_to(from + lift(u * arm), to + lift(-v * arm), to);
    };
    let mut first = None;
    for (k, run) in runs.iter().enumerate() {
        let after = if k + 1 < m || closed {
            cuts[(k + 1) % m]
        } else {
            0.
        };
        // Where a side is used up, both corners meet in its middle.
        let middle = trimmed(run, cuts[k], lengths[k] - after);
        let (from, to) = match (middle.first(), middle.last()) {
            (Some(a), Some(b)) => (
                (a.start(), direction(a, false)),
                (b.end(), direction(b, true)),
            ),
            _ => {
                let half = trimmed(run, 0., cuts[k]);
                let s = half.last()?;
                let end = (s.end(), direction(s, true));
                (end, end)
            }
        };
        join(&mut out, from.0, from.1, pen);
        first.get_or_insert(from);
        for seg in middle {
            out.push(seg.as_path_el())
        }
        pen = Some(to);
    }
    if closed {
        let (p, v) = first?;
        join(&mut out, p, v, pen);
        out.close_path()
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Shape;

    fn square() -> BezPath {
        Rect::new(0., 0., 100., 100.).to_path(0.1)
    }
    #[test]
    fn perspective_keeps_lines_and_meets_the_pins() {
        let pins = [
            Point::new(0.25, 0.),
            Point::new(0.75, 0.),
            Point::new(1., 1.),
            Point::new(0., 1.),
        ];
        let map = pin(pins, true);
        for (from, to) in SQUARE.into_iter().zip(pins) {
            assert!(map(from).distance(to) < 1e-12)
        }
        // The diagonals still cross at the image of the center.
        let c = map(Point::new(0.5, 0.5));
        assert!((c - pins[0]).cross(pins[2] - pins[0]).abs() < 1e-12);
        assert!((c - pins[1]).cross(pins[3] - pins[1]).abs() < 1e-12);
        assert!((pin(pins, false)(Point::new(0.5, 0.5)).y - 0.5).abs() < 1e-12);
    }
    #[test]
    fn dented_and_crossed_quads_stay_finite() {
        for pins in [
            [SQUARE[0], SQUARE[1], Point::new(0.2, 0.2), SQUARE[3]],
            [SQUARE[1], SQUARE[0], SQUARE[2], SQUARE[3]],
            [SQUARE[0]; 4],
        ] {
            let map = pin(pins, true);
            for k in 0..=20 {
                let p = map(Point::new(k as f64 / 10. - 0.5, 0.3));
                assert!(p.x.abs() < 10. && p.y.abs() < 10.)
            }
        }
    }
    #[test]
    fn straight_cut_removes_four_triangles() {
        let cut = bevel(&square(), 20., 0.);
        assert!((cut.area() - (10_000. - 4. * 200.)).abs() < 1e-6);
        let round = bevel(&square(), 20., 1.);
        let expected = 10_000. - (4. - std::f64::consts::PI) * 400.;
        assert!((round.area() - expected).abs() < 1.);
        assert!(bevel(&square(), 20., -1.).area() < cut.area() - 100.);
    }
    #[test]
    fn cuts_meet_in_the_middle_of_short_sides() {
        let cut = bevel(&square(), 500., 0.);
        assert!((cut.area() - 5_000.).abs() < 1e-3, "{}", cut.area());
        assert_eq!(
            cut.elements()
                .iter()
                .filter(|e| matches!(e, PathEl::MoveTo(_)))
                .count(),
            1
        );
    }
    #[test]
    fn open_paths_keep_their_ends() {
        let line = BezPath::from_svg("M0 0L100 0L100 50").unwrap();
        let cut = bevel(&line, 10., 0.);
        let el = cut.elements();
        assert_eq!(el[0], PathEl::MoveTo(Point::ZERO));
        assert_eq!(el.last().unwrap().end_point(), Some(Point::new(100., 50.)));
        assert_eq!(el.len(), 4);
        // Smooth outlines have nothing to cut.
        let circle = Kind::Ellipse.path(Rect::new(0., 0., 80., 80.));
        assert_eq!(bevel(&circle, 10., 0.), circle);
    }
    #[test]
    fn twist_follows_its_formula_and_stays_smooth() {
        let circle = Kind::Ellipse.path(Rect::new(20., 40., 60., 80.));
        let r = Rect::new(0., 0., 100., 100.);
        let d = Deformer::new(Effect::Twist { angle: 300. }, Affine::IDENTITY);
        let bent = d.apply(&Layer::new(circle), unit(r), true).path;
        let back = Deformer::new(Effect::Twist { angle: -300. }, Affine::IDENTITY);
        // The distance to the center does not change, so the reverse undoes it.
        for s in bent.segments() {
            let line = kurbo::Line::new(s.eval(0.37), s.eval(0.37) + Vec2::new(1e-6, 0.));
            let mut one = BezPath::new();
            one.move_to(line.p0);
            one.line_to(line.p1);
            let one = back.apply(&Layer::new(one), unit(r), true).path;
            let p = one.elements()[0].end_point().unwrap();
            let far = (p.distance(Point::new(40., 60.)) - 20.).abs();
            assert!(far < 0.03, "{far}");
        }
        assert!(junctions(&bent).iter().all(|j| j.angle.unwrap_or(0.) < 0.2));
    }
}

//! Ornaments of a path: lines of changing width, parallel lines, spirals,
//! brushes, branches and live symmetry. The path stays as it is, and every layer
//! can be hidden, reordered or changed at any time.
use super::*;
use crate::deform::{direction, trace, unit};
use kurbo::{CubicBez, Shape};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

mod brush;
mod import;
mod library;
mod place;
mod presets;
mod rail;
mod ramp;
mod ribbon;
mod show;
pub(crate) use brush::Masters;
pub use brush::{Brush, Brushes, Plan};
pub use import::{Imported, import_brush};
pub use library::{Library, LibraryBrush, Profile};
pub use place::{BrushMode, BrushSide, Edit, SpotStop};
pub use presets::{Preset, presets};
pub use rail::{CurveSample, Rail};
use ramp::FLAT;
pub use ramp::{Ramp, RampKind, RampShape, RampStop};
use ribbon::{Ribbon, solid};
pub(crate) use show::Shown;
pub use show::{Batch, Decorated, Piece, Spot};

pub(crate) const FULL: [f64; 2] = [0., 1.];

/// All ornaments of one item.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Decor {
    /// From the back to the front. Symmetry always comes last.
    pub layers: Vec<DecorLayer>,
    /// Shows the ornaments without the path they follow.
    pub bare: bool,
    /// The artwork was mirrored, and with it the sides of the path.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) mirrored: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecorLayer {
    pub make: Make,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// None takes the color of the path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    #[serde(default = "opaque")]
    pub alpha: f64,
}
fn opaque() -> f64 {
    1.
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Make {
    Width(WidthLine),
    Offset(OffsetLines),
    Spiral(Spiral),
    Brush(Box<CurveBrush>),
    Branch(Box<Branch>),
    Symmetry(LiveSymmetry),
}
/// A line along the path whose width follows a profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidthLine {
    pub width: f64,
    pub range: [f64; 2],
    /// Parts of the line that run out to a point at both ends.
    pub taper: [f64; 2],
    pub shape: Ramp,
    /// The side of the normal, once it has a profile of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<Ramp>,
    pub round: bool,
}
impl Default for WidthLine {
    fn default() -> Self {
        Self {
            width: 10.,
            range: FULL,
            taper: [0.5; 2],
            shape: Ramp::default(),
            right: None,
            round: false,
        }
    }
}
/// Lines beside the path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OffsetLines {
    pub count: u32,
    pub distance: f64,
    pub width: f64,
    /// Width of each line compared with the one before it.
    pub ratio: f64,
    pub range: [f64; 2],
    pub taper: [f64; 2],
    pub side: BrushSide,
    /// Of the distance.
    pub shape: Ramp,
    pub weight: Ramp,
}
impl Default for OffsetLines {
    fn default() -> Self {
        Self {
            count: 1,
            distance: 12.,
            width: 2.,
            ratio: 0.7,
            range: FULL,
            taper: [0.2; 2],
            side: BrushSide::Left,
            shape: Ramp::default(),
            weight: Ramp::default(),
        }
    }
}
/// Curls that continue the path beyond its ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spiral {
    pub ends: [SpiralEnd; 2],
    pub width: f64,
    pub taper: f64,
    /// A ball in the middle, as a multiple of the width.
    pub ball: f64,
}
impl Default for Spiral {
    fn default() -> Self {
        Self {
            ends: [SpiralEnd::default(); 2],
            width: 4.,
            taper: 0.6,
            ball: 1.8,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpiralEnd {
    pub on: bool,
    pub radius: f64,
    pub turns: f64,
    pub decay: f64,
    /// Turns away from the direction of the path, in degrees.
    pub turn: f64,
    /// Curls to the left instead of the right.
    pub flip: bool,
}
impl Default for SpiralEnd {
    fn default() -> Self {
        Self {
            on: true,
            radius: 32.,
            turns: 1.4,
            decay: 0.85,
            turn: 0.,
            flip: false,
        }
    }
}
/// Copies of a brush along the path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CurveBrush {
    pub brush: Id,
    pub mode: BrushMode,
    /// Length of the longer side of the brush.
    pub size: f64,
    pub scale: Vec2,
    pub spacing: f64,
    /// Change the spacing a little, so that it comes out even.
    pub fit: bool,
    pub count: u32,
    pub rotation: f64,
    pub offset: f64,
    pub range: [f64; 2],
    pub phase: f64,
    pub flip: [bool; 2],
    /// Turn with the path.
    pub align: bool,
    pub side: BrushSide,
    /// Moves the anchor point, in units of the longer side.
    pub anchor: Vec2,
    /// Keep the colors of the brush.
    pub colors: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ramps: BTreeMap<RampKind, Ramp>,
    /// How much size, spacing, rotation and offset vary.
    pub random: [f64; 4],
    pub seed: u32,
    /// Places of attached copies.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<SpotStop>,
    /// Parts at the beginning and the end that Stretch between keeps.
    pub caps: [f64; 2],
    /// What single copies do differently, by their number.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub edits: BTreeMap<u32, Edit>,
}
impl Default for CurveBrush {
    fn default() -> Self {
        Self {
            brush: 0,
            mode: BrushMode::Repeat,
            size: 40.,
            scale: Vec2::new(1., 1.),
            spacing: 40.,
            fit: true,
            count: 8,
            rotation: 0.,
            offset: 0.,
            range: FULL,
            phase: 0.,
            flip: [false; 2],
            align: true,
            side: BrushSide::Left,
            anchor: Vec2::ZERO,
            colors: false,
            ramps: BTreeMap::new(),
            random: [0.; 4],
            seed: 1,
            stops: vec![],
            caps: [0.25; 2],
            edits: BTreeMap::new(),
        }
    }
}
/// A path of its own that grows out of the path, with its own ornaments.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    /// Drawn from its start. Its first point sits on the parent.
    pub(crate) child: Arc<Item>,
    pub at: f64,
    /// More branches from the first place to the end of the range.
    #[serde(default = "single")]
    pub count: u32,
    #[serde(default = "opaque")]
    pub end: f64,
    pub angle: f64,
    #[serde(default = "opaque")]
    pub size: f64,
    #[serde(default)]
    pub side: BrushSide,
    /// Turn with the parent.
    pub tangent: bool,
    /// Start as wide as the parent is there.
    pub inherit: bool,
    /// Keep the colors of the branch instead of those of the parent.
    #[serde(default)]
    pub colors: bool,
}
fn single() -> u32 {
    1
}
impl Branch {
    pub fn child(&self) -> &Item {
        &self.child
    }
}
impl Default for Branch {
    fn default() -> Self {
        let path =
            BezPath::from_svg("M0 0C34 2 58 -10 70 -30C80 -47 74 -66 58 -66C46 -66 42 -52 52 -46")
                .unwrap();
        let (kind, rect) = normalize_path(&path).unwrap();
        let mut child = Item::new(kind, rect, INK);
        child.name = "Branch".into();
        child.fill = None;
        child.stroke = Some(INK);
        child.width = 2.;
        child.decor = Some(Box::new(Decor {
            layers: vec![DecorLayer::new(Make::Width(WidthLine {
                width: 6.,
                taper: [0., 0.8],
                ..Default::default()
            }))],
            bare: true,
            mirrored: false,
        }));
        Self {
            child: Arc::new(child),
            at: 0.3,
            count: 1,
            end: 0.8,
            angle: 0.,
            size: 1.,
            side: BrushSide::Left,
            tangent: true,
            inherit: false,
            colors: false,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MirrorKind {
    /// Left and right.
    X,
    /// Top and bottom.
    Y,
    #[default]
    XY,
    Radial,
    /// One axis at any angle.
    Axis,
}
impl MirrorKind {
    pub const ALL: [Self; 5] = [Self::X, Self::Y, Self::XY, Self::Radial, Self::Axis];
    pub fn name(self) -> &'static str {
        match self {
            Self::X => "Mirror X",
            Self::Y => "Mirror Y",
            Self::XY => "Mirror XY",
            Self::Radial => "Radial",
            Self::Axis => "Axis",
        }
    }
}
/// Shows the path and its ornaments again on the other sides.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveSymmetry {
    pub kind: MirrorKind,
    /// On all axes, in the unit box of the item.
    pub(crate) at: Point,
    /// Turns the axes, in degrees.
    pub angle: f64,
    pub count: u32,
}
impl Default for LiveSymmetry {
    fn default() -> Self {
        Self {
            kind: MirrorKind::XY,
            at: Point::new(1., 1.),
            angle: 0.,
            count: 6,
        }
    }
}
impl LiveSymmetry {
    /// Mirror lines as directions in degrees. None for a center.
    pub fn lines(&self) -> Vec<f64> {
        match self.kind {
            MirrorKind::X | MirrorKind::Axis => vec![self.angle + 90.],
            MirrorKind::Y => vec![self.angle],
            MirrorKind::XY => vec![self.angle + 90., self.angle],
            MirrorKind::Radial => vec![],
        }
    }
    /// The motions to all other places, around a center on the canvas.
    pub(crate) fn maps(&self, center: Point) -> Vec<Affine> {
        let around = |m: Affine| {
            Affine::translate(center.to_vec2()) * m * Affine::translate(-center.to_vec2())
        };
        let mirror = |angle: f64| {
            // Exact along the axes of the canvas.
            let whole = angle.rem_euclid(180.);
            if whole == 0. {
                return around(Affine::FLIP_Y);
            }
            if whole == 90. {
                return around(Affine::FLIP_X);
            }
            let (sin, cos) = (2. * angle.to_radians()).sin_cos();
            around(Affine::new([cos, sin, sin, -cos, 0., 0.]))
        };
        match self.kind {
            MirrorKind::Radial => (1..self.count)
                .map(|k| {
                    let angle = std::f64::consts::TAU * f64::from(k) / f64::from(self.count);
                    around(Affine::rotate(angle))
                })
                .collect(),
            _ => {
                let lines: Vec<_> = self.lines().into_iter().map(mirror).collect();
                match lines[..] {
                    [a, b] => vec![a, b, a * b],
                    _ => lines,
                }
            }
        }
    }
}

/// A number of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DecorParam {
    Size,
    ScaleX,
    ScaleY,
    Spacing,
    Count,
    Rotation,
    Offset,
    Start,
    End,
    Phase,
    AnchorX,
    AnchorY,
    Opacity,
    Width,
    WidthRatio,
    Distance,
    TaperStart,
    TaperEnd,
    CapStart,
    CapEnd,
    Taper,
    Ball,
    /// Of the curl at the start or the end.
    Radius(usize),
    Turns(usize),
    Decay(usize),
    Turn(usize),
    Position,
    Angle,
    RandomSize,
    RandomSpacing,
    RandomRotation,
    RandomOffset,
    Seed,
}
impl DecorParam {
    pub fn name(self) -> &'static str {
        match self {
            Self::Size => "Size",
            Self::ScaleX => "Scale X",
            Self::ScaleY => "Scale Y",
            Self::Spacing => "Spacing",
            Self::Count => "Count",
            Self::Rotation | Self::Turn(_) => "Rotation",
            Self::Offset => "Offset",
            Self::Start => "Start",
            Self::End => "End",
            Self::Phase => "Phase",
            Self::AnchorX => "Anchor X",
            Self::AnchorY => "Anchor Y",
            Self::Opacity => "Opacity",
            Self::Width => "Width",
            Self::WidthRatio => "Width ratio",
            Self::Distance => "Distance",
            Self::TaperStart => "Taper start",
            Self::TaperEnd => "Taper end",
            Self::CapStart => "Keep start",
            Self::CapEnd => "Keep end",
            Self::Taper => "Taper",
            Self::Ball => "Ball",
            Self::Radius(_) => "Radius",
            Self::Turns(_) => "Turns",
            Self::Decay(_) => "Decay",
            Self::Position => "Position",
            Self::Angle => "Angle",
            Self::RandomSize => "Size ±",
            Self::RandomSpacing => "Spacing ±",
            Self::RandomRotation => "Rotation ±",
            Self::RandomOffset => "Offset ±",
            Self::Seed => "Seed",
        }
    }
    /// Shown as a percentage.
    pub fn relative(self) -> bool {
        matches!(
            self,
            Self::ScaleX
                | Self::ScaleY
                | Self::Start
                | Self::End
                | Self::Phase
                | Self::AnchorX
                | Self::AnchorY
                | Self::Opacity
                | Self::WidthRatio
                | Self::TaperStart
                | Self::TaperEnd
                | Self::CapStart
                | Self::CapEnd
                | Self::Taper
                | Self::Ball
                | Self::Decay(_)
                | Self::Position
                | Self::RandomSize
                | Self::RandomSpacing
                | Self::RandomRotation
                | Self::RandomOffset
        )
    }
    pub fn degrees(self) -> bool {
        matches!(self, Self::Rotation | Self::Turn(_) | Self::Angle)
    }
    /// The limits, and the part of them that a slider covers.
    fn limits(self) -> ((f64, f64), (f64, f64)) {
        let same = |a, b| ((a, b), (a, b));
        match self {
            Self::Size => ((0.01, 1e5), (0., 200.)),
            Self::ScaleX | Self::ScaleY => ((0.01, 100.), (0., 2.)),
            Self::Spacing => ((0.1, 1e5), (0., 200.)),
            Self::Count => ((1., 500.), (1., 40.)),
            Self::Rotation | Self::Turn(_) | Self::Angle => ((-3600., 3600.), (-180., 180.)),
            Self::Offset => ((-1e5, 1e5), (-60., 60.)),
            Self::Distance => ((-1e5, 1e5), (0., 60.)),
            Self::AnchorX | Self::AnchorY => ((-10., 10.), (-1., 1.)),
            Self::Width => ((0., 1e4), (0., 40.)),
            Self::WidthRatio => ((0., 10.), (0., 2.)),
            Self::CapStart | Self::CapEnd => same(0., 0.49),
            Self::Ball => ((0., 10.), (0., 4.)),
            Self::Radius(_) => ((0.1, 1e5), (0., 100.)),
            Self::Turns(_) => ((0.05, 12.), (0., 4.)),
            Self::Decay(_) => same(0., 0.99),
            Self::RandomRotation
            | Self::RandomSize
            | Self::RandomSpacing
            | Self::RandomOffset
            | Self::Start
            | Self::End
            | Self::Phase
            | Self::Opacity
            | Self::TaperStart
            | Self::TaperEnd
            | Self::Taper
            | Self::Position => same(0., 1.),
            Self::Seed => ((0., 9999.), (0., 100.)),
        }
    }
    /// The numbers at both ends of a slider.
    pub fn range(self) -> (f64, f64) {
        self.limits().1
    }
}

impl DecorLayer {
    pub fn new(make: Make) -> Self {
        Self {
            make,
            hidden: false,
            color: None,
            alpha: 1.,
        }
    }
    pub fn name(&self) -> &'static str {
        match self.make {
            Make::Width(_) => "Width profile",
            Make::Offset(_) => "Offset curve",
            Make::Spiral(_) => "Spiral",
            Make::Brush(_) => "Curve brush",
            Make::Branch(_) => "Branch",
            Make::Symmetry(_) => "Live symmetry",
        }
    }
    pub fn brush(&self) -> Option<&CurveBrush> {
        match &self.make {
            Make::Brush(b) => Some(b),
            _ => None,
        }
    }
    fn range(&self) -> Option<[f64; 2]> {
        match &self.make {
            Make::Width(l) => Some(l.range),
            Make::Offset(l) => Some(l.range),
            Make::Brush(b) if b.mode != BrushMode::Attach => Some(b.range),
            Make::Branch(b) if b.count > 1 => Some([b.at, b.end]),
            _ => None,
        }
    }
    pub fn get(&self, p: DecorParam) -> Option<f64> {
        use DecorParam::*;
        if p == Opacity {
            return Some(self.alpha);
        }
        Some(match (&self.make, p) {
            (_, Start) => self.range()?[0],
            (_, End) => self.range()?[1],
            (Make::Width(l), Width) => l.width,
            (Make::Width(l), TaperStart) => l.taper[0],
            (Make::Width(l), TaperEnd) => l.taper[1],
            (Make::Offset(l), Count) => f64::from(l.count),
            (Make::Offset(l), Distance) => l.distance,
            (Make::Offset(l), Width) => l.width,
            (Make::Offset(l), WidthRatio) => l.ratio,
            (Make::Offset(l), TaperStart) => l.taper[0],
            (Make::Offset(l), TaperEnd) => l.taper[1],
            (Make::Spiral(s), Width) => s.width,
            (Make::Spiral(s), Taper) => s.taper,
            (Make::Spiral(s), Ball) => s.ball,
            (Make::Spiral(s), Radius(k)) => s.ends.get(k)?.radius,
            (Make::Spiral(s), Turns(k)) => s.ends.get(k)?.turns,
            (Make::Spiral(s), Decay(k)) => s.ends.get(k)?.decay,
            (Make::Spiral(s), Turn(k)) => s.ends.get(k)?.turn,
            (Make::Brush(b), _) => match p {
                Size => b.size,
                ScaleX => b.scale.x,
                ScaleY => b.scale.y,
                Spacing => b.spacing,
                Count => f64::from(b.count),
                Rotation => b.rotation,
                Offset => b.offset,
                Phase => b.phase,
                AnchorX => b.anchor.x,
                AnchorY => b.anchor.y,
                CapStart => b.caps[0],
                CapEnd => b.caps[1],
                RandomSize => b.random[0],
                RandomSpacing => b.random[1],
                RandomRotation => b.random[2],
                RandomOffset => b.random[3],
                Seed => f64::from(b.seed),
                _ => return None,
            },
            (Make::Branch(b), Position) => b.at,
            (Make::Branch(b), Count) => f64::from(b.count),
            (Make::Branch(b), Angle) => b.angle,
            (Make::Branch(b), ScaleX) => b.size,
            (Make::Symmetry(s), Angle) => s.angle,
            (Make::Symmetry(s), Count) if s.kind == MirrorKind::Radial => f64::from(s.count),
            _ => return None,
        })
    }
    pub(crate) fn set(&mut self, p: DecorParam, v: f64) {
        use DecorParam::*;
        if !v.is_finite() {
            return;
        }
        let ((least, most), _) = p.limits();
        let mut v = v.clamp(least, most);
        if p.degrees() {
            v = (v + 180.).rem_euclid(360.) - 180.;
            // Half a turn may be reached from both sides.
            if v == -180. {
                v = 180.
            }
        }
        if p == Opacity {
            self.alpha = v;
            return;
        }
        if matches!(p, Start | End) {
            let range = match &mut self.make {
                Make::Width(l) => &mut l.range,
                Make::Offset(l) => &mut l.range,
                Make::Brush(b) => &mut b.range,
                Make::Branch(b) => {
                    if p == Start {
                        b.at = v.min(b.end)
                    } else {
                        b.end = v.max(b.at)
                    }
                    return;
                }
                _ => return,
            };
            if p == Start {
                range[0] = v.min(range[1])
            } else {
                range[1] = v.max(range[0])
            }
            return;
        }
        let whole = |least: u32| (v.round() as u32).max(least);
        match (&mut self.make, p) {
            (Make::Width(l), Width) => l.width = v,
            (Make::Width(l), TaperStart) => l.taper[0] = v,
            (Make::Width(l), TaperEnd) => l.taper[1] = v,
            (Make::Offset(l), Count) => l.count = whole(1).min(24),
            (Make::Offset(l), Distance) => l.distance = v,
            (Make::Offset(l), Width) => l.width = v,
            (Make::Offset(l), WidthRatio) => l.ratio = v,
            (Make::Offset(l), TaperStart) => l.taper[0] = v,
            (Make::Offset(l), TaperEnd) => l.taper[1] = v,
            (Make::Spiral(s), Width) => s.width = v,
            (Make::Spiral(s), Taper) => s.taper = v,
            (Make::Spiral(s), Ball) => s.ball = v,
            (Make::Spiral(s), Radius(k @ 0..=1)) => s.ends[k].radius = v,
            (Make::Spiral(s), Turns(k @ 0..=1)) => s.ends[k].turns = v,
            (Make::Spiral(s), Decay(k @ 0..=1)) => s.ends[k].decay = v,
            (Make::Spiral(s), Turn(k @ 0..=1)) => s.ends[k].turn = v,
            (Make::Brush(b), _) => match p {
                Size => b.size = v,
                ScaleX => b.scale.x = v,
                ScaleY => b.scale.y = v,
                Spacing => b.spacing = v,
                Count => b.count = whole(1),
                Rotation => b.rotation = v,
                Offset => b.offset = v,
                Phase => b.phase = v,
                AnchorX => b.anchor.x = v,
                AnchorY => b.anchor.y = v,
                CapStart => b.caps[0] = v,
                CapEnd => b.caps[1] = v,
                RandomSize => b.random[0] = v,
                RandomSpacing => b.random[1] = v,
                RandomRotation => b.random[2] = v,
                RandomOffset => b.random[3] = v,
                Seed => b.seed = whole(0),
                _ => (),
            },
            (Make::Branch(b), Position) => {
                b.at = v;
                b.end = b.end.max(v)
            }
            (Make::Branch(b), Count) => b.count = whole(1).min(200),
            (Make::Branch(b), Angle) => b.angle = v,
            (Make::Branch(b), ScaleX) => b.size = v,
            (Make::Symmetry(s), Angle) => s.angle = v,
            (Make::Symmetry(s), Count) => s.count = whole(2).min(72),
            _ => (),
        }
    }
    /// Numbers that matter for the current settings, below their titles.
    pub fn params(&self) -> Vec<(&'static str, Vec<DecorParam>)> {
        use DecorParam::*;
        match &self.make {
            Make::Width(_) => vec![
                ("", vec![Width, Opacity]),
                ("Range", vec![Start, End, TaperStart, TaperEnd]),
            ],
            Make::Offset(l) => {
                let mut first = vec![Count, Distance, Width];
                if l.count > 1 {
                    first.push(WidthRatio)
                }
                first.push(Opacity);
                vec![
                    ("", first),
                    ("Range", vec![Start, End, TaperStart, TaperEnd]),
                ]
            }
            Make::Spiral(s) => {
                let mut all = vec![("", vec![Width, Taper, Ball, Opacity])];
                for (k, name) in ["Start", "End"].into_iter().enumerate() {
                    if s.ends[k].on {
                        all.push((name, vec![Radius(k), Turns(k), Decay(k), Turn(k)]))
                    }
                }
                all
            }
            Make::Brush(b) => {
                let mut first = vec![Size];
                match b.mode {
                    BrushMode::Repeat | BrushMode::Bend => first.push(Spacing),
                    BrushMode::Distribute => first.push(Count),
                    BrushMode::Between => first.extend([CapStart, CapEnd]),
                    BrushMode::Stretch | BrushMode::Attach => (),
                }
                first.extend([Offset, Rotation, Opacity]);
                let mut all = vec![("", first)];
                let mut range = vec![];
                if b.mode != BrushMode::Attach {
                    range.extend([Start, End])
                }
                if matches!(
                    b.mode,
                    BrushMode::Repeat | BrushMode::Distribute | BrushMode::Bend
                ) {
                    range.push(Phase)
                }
                if !range.is_empty() {
                    all.push(("Range", range))
                }
                let mut shape = vec![ScaleX, ScaleY];
                if !b.mode.whole() {
                    shape.push(AnchorX)
                }
                shape.push(AnchorY);
                all.push(("Shape", shape));
                if !b.mode.whole() {
                    all.push((
                        "Scatter",
                        vec![
                            RandomSize,
                            RandomSpacing,
                            RandomRotation,
                            RandomOffset,
                            Seed,
                        ],
                    ))
                }
                all
            }
            Make::Branch(b) => {
                let mut first = vec![Position];
                if b.count > 1 {
                    first = vec![Start, End]
                }
                first.extend([Count, Angle, ScaleX, Opacity]);
                vec![("", first)]
            }
            Make::Symmetry(s) => {
                let mut first = vec![Angle];
                if s.kind == MirrorKind::Radial {
                    first = vec![Count]
                }
                vec![("", first)]
            }
        }
    }
    /// What a number is in a new layer.
    pub fn home(&self, p: DecorParam) -> f64 {
        let make = match &self.make {
            Make::Width(_) => Make::Width(Default::default()),
            Make::Offset(_) => Make::Offset(Default::default()),
            Make::Spiral(_) => Make::Spiral(Default::default()),
            Make::Brush(b) => Make::Brush(Box::new(CurveBrush {
                mode: b.mode,
                spacing: b.size,
                ..Default::default()
            })),
            Make::Branch(b) => Make::Branch(Box::new(Branch {
                count: b.count,
                ..Default::default()
            })),
            Make::Symmetry(s) => Make::Symmetry(LiveSymmetry {
                kind: s.kind,
                ..Default::default()
            }),
        };
        Self::new(make).get(p).unwrap_or_default()
    }
    /// The curves over the length of the path that this layer has.
    pub fn ramps(&self) -> Vec<RampKind> {
        match &self.make {
            Make::Width(l) if l.right.is_some() => vec![RampKind::Left, RampKind::Right],
            Make::Width(_) => vec![RampKind::Width],
            Make::Offset(_) => vec![RampKind::Offset, RampKind::Width],
            Make::Brush(b) => {
                use RampKind::*;
                match b.mode {
                    BrushMode::Attach => vec![Size, Rotation, Offset, Width, Opacity],
                    BrushMode::Stretch | BrushMode::Between => vec![Width, Offset],
                    _ => vec![Size, Spacing, Rotation, Offset, Width, Opacity],
                }
            }
            _ => vec![],
        }
    }
    pub fn ramp(&self, kind: RampKind) -> Option<&Ramp> {
        match (&self.make, kind) {
            (Make::Width(l), RampKind::Right) => Some(l.right.as_ref().unwrap_or(&l.shape)),
            (Make::Width(l), RampKind::Width | RampKind::Left) => Some(&l.shape),
            (Make::Offset(l), RampKind::Offset) => Some(&l.shape),
            (Make::Offset(l), RampKind::Width) => Some(&l.weight),
            (Make::Brush(b), _) if self.ramps().contains(&kind) => {
                Some(b.ramps.get(&kind).unwrap_or(&FLAT))
            }
            _ => None,
        }
    }
    pub(crate) fn put_ramp(&mut self, kind: RampKind, ramp: Ramp) {
        match (&mut self.make, kind) {
            (Make::Width(l), RampKind::Right) => l.right = Some(ramp),
            (Make::Width(l), RampKind::Width | RampKind::Left) => l.shape = ramp,
            (Make::Offset(l), RampKind::Offset) => l.shape = ramp,
            (Make::Offset(l), RampKind::Width) => l.weight = ramp,
            (Make::Brush(b), _) => {
                if ramp.neutral() {
                    b.ramps.remove(&kind);
                } else {
                    b.ramps.insert(kind, ramp);
                }
            }
            _ => (),
        }
    }
    fn valid(&self) -> bool {
        use DecorParam::*;
        const ALL: [DecorParam; 38] = [
            Size,
            ScaleX,
            ScaleY,
            Spacing,
            Count,
            Rotation,
            Offset,
            Start,
            End,
            Phase,
            AnchorX,
            AnchorY,
            Opacity,
            Width,
            WidthRatio,
            Distance,
            TaperStart,
            TaperEnd,
            CapStart,
            CapEnd,
            Taper,
            Ball,
            Radius(0),
            Turns(0),
            Decay(0),
            Turn(0),
            Radius(1),
            Turns(1),
            Decay(1),
            Turn(1),
            Position,
            Angle,
            RandomSize,
            RandomSpacing,
            RandomRotation,
            RandomOffset,
            Seed,
            Seed,
        ];
        let numbers = ALL.iter().all(|&p| {
            let ((least, most), _) = p.limits();
            self.get(p).is_none_or(|v| (least..=most).contains(&v))
        });
        let more = match &self.make {
            Make::Width(l) => l.shape.valid() && l.right.as_ref().is_none_or(Ramp::valid),
            Make::Offset(l) => l.count <= 24 && l.shape.valid() && l.weight.valid(),
            Make::Spiral(_) => true,
            Make::Brush(b) => b.valid(),
            Make::Branch(b) => {
                b.count <= 200
                    && (0.0..=1.).contains(&b.end)
                    && !b.child.kind.frame()
                    && b.child.valid()
                    && b.child
                        .decor
                        .as_ref()
                        .is_none_or(|d| d.depth() < Decor::DEEP)
            }
            Make::Symmetry(s) => {
                (2..=72).contains(&s.count) && s.at.is_finite() && s.at.to_vec2().hypot() < 1e12
            }
        };
        numbers && more && self.color.is_none_or(|c| c <= 0xffffff)
    }
}
impl Decor {
    pub const MANY: usize = 24;
    /// Branches of branches end here.
    const DEEP: usize = 4;

    fn depth(&self) -> usize {
        let inner = self.layers.iter().filter_map(|l| match &l.make {
            Make::Branch(b) => Some(b.child.decor.as_ref().map_or(0, |d| d.depth())),
            _ => None,
        });
        1 + inner.max().unwrap_or(0)
    }
    pub(crate) fn valid(&self) -> bool {
        self.layers.len() <= Self::MANY
            && self.depth() <= Self::DEEP
            && self.layers.iter().all(DecorLayer::valid)
    }
    /// Keep the axes in their place while the box of the item changes, or let
    /// them follow a rigid motion.
    pub(crate) fn carry(&mut self, by: Affine, motion: Affine) {
        self.mirrored ^= motion.determinant() < 0.;
        for layer in &mut self.layers {
            if let Make::Symmetry(s) = &mut layer.make {
                s.at = by * s.at;
                let v = Vec2::from_angle(s.angle.to_radians());
                let v = motion * v.to_point() - motion * Point::ORIGIN;
                if motion != Affine::IDENTITY && v.hypot() > 1e-12 {
                    let angle = v.atan2().to_degrees();
                    let near = angle.round();
                    s.angle = if (angle - near).abs() < 1e-9 {
                        near
                    } else {
                        angle
                    }
                }
            }
        }
    }
    /// All brushes in use, also those of branches.
    pub(crate) fn brushes(&self, out: &mut std::collections::BTreeSet<Id>) {
        for layer in &self.layers {
            match &layer.make {
                Make::Brush(b) => {
                    out.insert(b.brush);
                }
                Make::Branch(b) => {
                    if let Some(d) = &b.child.decor {
                        d.brushes(out)
                    }
                }
                _ => (),
            }
        }
    }
    /// Use other numbers for the brushes.
    pub(crate) fn rename(&mut self, ids: &HashMap<Id, Id>) {
        for layer in &mut self.layers {
            match &mut layer.make {
                Make::Brush(b) => b.brush = ids.get(&b.brush).copied().unwrap_or(b.brush),
                Make::Branch(b) if b.child.decor.is_some() => {
                    let child = Arc::make_mut(&mut b.child);
                    child.decor.as_mut().unwrap().rename(ids)
                }
                _ => (),
            }
        }
    }
    pub fn symmetries(&self) -> impl Iterator<Item = (usize, &LiveSymmetry)> {
        self.layers
            .iter()
            .enumerate()
            .filter_map(|(k, l)| match &l.make {
                Make::Symmetry(s) if !l.hidden => Some((k, s)),
                _ => None,
            })
    }
}
impl Item {
    pub fn decor(&self) -> Option<&Decor> {
        self.decor.as_deref()
    }
    /// The color of ornaments without a color of their own.
    pub fn ink(&self) -> u32 {
        self.stroke.or(self.fill).unwrap_or(INK)
    }
}

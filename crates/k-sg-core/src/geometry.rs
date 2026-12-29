use kurbo::{Affine, BezPath, Ellipse, Point, Rect, Shape, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub center: Point,
    pub zoom: f64,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            center: Point::ZERO,
            zoom: 1.,
        }
    }
}
impl Camera {
    // Screen coordinates relative to the center of the canvas, in logical px.
    pub fn screen(self, p: Point) -> Point {
        ((p - self.center) * self.zoom).to_point()
    }
    pub fn world(self, p: Point) -> Point {
        self.center + p.to_vec2() / self.zoom
    }
    pub fn zoom_at(&mut self, p: Point, factor: f64) {
        if !factor.is_finite() || factor <= 0. || !p.is_finite() {
            return;
        }
        let anchor = self.world(p);
        self.zoom = (self.zoom * factor).clamp(0.01, 256.);
        self.center = anchor - p.to_vec2() / self.zoom;
    }
    pub fn fit(&mut self, r: Rect, viewport: Vec2) {
        self.center = r.center();
        self.zoom = ((viewport.x - 128.).max(40.) / r.width())
            .min((viewport.y - 128.).max(40.) / r.height())
            .clamp(0.01, 8.);
    }
    /// Leave the lower half free for variations without moving the source in the document.
    pub fn variation_view(bounds: Rect, viewport: Vec2) -> Self {
        let span = (viewport.x * 0.36).min(viewport.y * 0.34);
        let zoom = (span / bounds.width().max(bounds.height()).max(0.01)).clamp(0.01, 256.);
        let margin = viewport.y * 0.08;
        let anchor = Vec2::new(viewport.x * 0.5 - margin, viewport.y * 0.5 - margin);
        Self {
            center: bounds.origin() + anchor / zoom,
            zoom,
        }
    }
    /// Go a fraction of the way to another view. The one point that both views
    /// show at the same place stays there, so zooming keeps its anchor.
    pub fn toward(self, goal: Self, t: f64) -> Self {
        let zoom = (self.zoom.ln() + (goal.zoom / self.zoom).ln() * t).exp();
        let span = goal.zoom.recip() - self.zoom.recip();
        let part = if span.abs() * self.zoom > 1e-6 {
            (zoom.recip() - self.zoom.recip()) / span
        } else {
            t
        };
        Self {
            center: self.center.lerp(goal.center, part),
            zoom,
        }
    }
    /// No visible difference remains.
    pub fn reached(self, goal: Self) -> bool {
        (goal.zoom / self.zoom).ln().abs() < 2e-4
            && self.center.distance(goal.center) * goal.zoom < 0.1
    }
    pub fn grid(self) -> f64 {
        2_f64.powf((16. / self.zoom).log2().ceil())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Radial {
    pub count: u32,
    pub outer: f64,
    pub inner: f64,
    pub outer_tension: f64,
    pub inner_tension: f64,
    pub roundness: f64,
    pub twist: f64,
    pub rotation: f64,
}
impl Default for Radial {
    fn default() -> Self {
        Self {
            count: 10,
            outer: 1.,
            inner: 0.5,
            outer_tension: 0.85,
            inner_tension: 0.35,
            roundness: 0.65,
            twist: 0.,
            rotation: 0.,
        }
    }
}
impl Radial {
    pub const COUNT: std::ops::RangeInclusive<u32> = 3..=192;
    pub const INNER: std::ops::RangeInclusive<f64> = 0.0..=2.;
    pub const OUTER: std::ops::RangeInclusive<f64> = 0.01..=2.;
    pub const ROUND: f64 = 4.;
    pub const TENSION: f64 = 5.;
    pub const TWIST: f64 = 20.;

    pub fn valid(self) -> bool {
        Self::COUNT.contains(&self.count)
            && Self::OUTER.contains(&self.outer)
            && Self::INNER.contains(&self.inner)
            && self.twist.abs() <= Self::TWIST
            && self.rotation.abs() <= 360.
            && self.roundness.abs() <= Self::ROUND
            && self.outer_tension.abs() <= Self::TENSION
            && self.inner_tension.abs() <= Self::TENSION
    }
    pub fn vertex(self, r: Rect, i: u32) -> Point {
        let odd = i % 2 == 1;
        let a = self.rotation.to_radians() - FRAC_PI_2
            + TAU * (i as f64 + if odd { self.twist } else { 0. }) / (2 * self.count) as f64;
        let radius = self.outer * 0.5 * if odd { self.inner } else { 1. };
        r.center() + Vec2::new(a.cos() * r.width(), a.sin() * r.height()) * radius
    }
    fn path(self, r: Rect, overrides: &BTreeMap<u32, f64>) -> BezPath {
        let n = self.count * 2;
        let mut path = BezPath::new();
        for i in 0..n {
            let v = self.vertex(r, i);
            let amount = overrides.get(&i).copied().unwrap_or(self.roundness) * 0.49;
            let a = v.lerp(self.vertex(r, (i + n - 1) % n), amount);
            let b = v.lerp(self.vertex(r, (i + 1) % n), amount);
            let t = if i % 2 == 0 {
                self.outer_tension
            } else {
                self.inner_tension
            };
            if i == 0 {
                path.move_to(a)
            } else {
                path.line_to(a)
            }
            if amount != 0. {
                path.curve_to(a.lerp(v, t), b.lerp(v, t), b);
            }
        }
        path.close_path();
        path
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Kind {
    Frame { clip: bool },
    Rectangle { radius: f64 },
    Ellipse,
    Radial(Radial),
    Superellipse(f64),
    // Normalized to the unit box. Never flatten source curves on resize.
    Path(BezPath),
}
impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Frame { .. } => "Frame",
            Self::Rectangle { .. } => "Rectangle",
            Self::Ellipse => "Ellipse",
            Self::Radial(_) => "Radial",
            Self::Superellipse(_) => "Superellipse",
            Self::Path(_) => "Path",
        }
    }
    /// The most elements of one path.
    pub(crate) const ELEMENTS: usize = 20_000;
    pub fn frame(&self) -> bool {
        matches!(self, Self::Frame { .. })
    }
    pub fn valid(&self) -> bool {
        match self {
            Self::Radial(s) => s.valid(),
            Self::Rectangle { radius } => (0.0..=1e7).contains(radius),
            Self::Superellipse(n) => (1.0..=12.).contains(n),
            Self::Path(p) => {
                p.is_finite()
                    && p.elements().len() <= Self::ELEMENTS
                    && matches!(p.elements().first(), Some(kurbo::PathEl::MoveTo(_)))
                    && p.elements().iter().all(|e| {
                        use kurbo::PathEl::*;
                        let local = |v: &Point| v.x.abs() < 10. && v.y.abs() < 10.;
                        match e {
                            MoveTo(v) | LineTo(v) => local(v),
                            QuadTo(a, v) => local(a) && local(v),
                            CurveTo(a, b, v) => local(a) && local(b) && local(v),
                            ClosePath => true,
                        }
                    })
            }
            _ => true,
        }
    }
    pub fn path(&self, r: Rect) -> BezPath {
        self.path_with_corners(r, &BTreeMap::new())
    }
    pub(crate) fn path_with_corners(&self, r: Rect, overrides: &BTreeMap<u32, f64>) -> BezPath {
        match self {
            Self::Frame { .. } => r.to_path(0.1),
            Self::Rectangle { radius } => {
                let [tl, tr, br, bl] = rectangle_radii(r, *radius, overrides);
                let rounded = r
                    .to_rounded_rect(kurbo::RoundedRectRadii::new(tl, tr, br, bl))
                    .to_path(0.1);
                // Zero-radius arcs would otherwise create duplicate direct-selection anchors.
                let mut path = BezPath::new();
                let mut previous = None;
                for e in rounded.iter() {
                    if let kurbo::PathEl::CurveTo(a, b, c) = e
                        && a == b
                        && b == c
                        && previous == Some(c)
                    {
                        continue;
                    }
                    previous = e.end_point();
                    path.push(e);
                }
                path
            }
            Self::Ellipse => {
                // Kurbo emits a full arc, without a closing command. Use the
                // exact start point so the seam is one editable anchor.
                let mut path = Ellipse::from_rect(r).to_path(0.1);
                let first = path.elements()[0].end_point().unwrap();
                if let Some(kurbo::PathEl::CurveTo(_, _, end)) = path.elements_mut().last_mut() {
                    *end = first;
                    path.close_path();
                }
                path
            }
            Self::Radial(s) => s.path(r, overrides),
            Self::Path(p) => {
                Affine::translate(r.origin().to_vec2())
                    * Affine::scale_non_uniform(r.width(), r.height())
                    * p
            }
            Self::Superellipse(n) => crate::simplify::superellipse(*n, r),
        }
    }
}

pub fn valid_rect(r: Rect) -> bool {
    r.is_finite()
        && r.x0.abs() <= 1e10
        && r.y0.abs() <= 1e10
        && [r.width(), r.height()]
            .iter()
            .all(|d| (0.00001..=1e7).contains(d))
}
pub fn corners(r: Rect) -> [Point; 4] {
    [
        r.origin(),
        Point::new(r.x1, r.y0),
        Point::new(r.x1, r.y1),
        Point::new(r.x0, r.y1),
    ]
}

/// Clockwise from top left. Resizing preserves the requested values.
pub fn rectangle_radii(r: Rect, base: f64, overrides: &BTreeMap<u32, f64>) -> [f64; 4] {
    let max = r.width().min(r.height()) * 0.5;
    std::array::from_fn(|i| overrides.get(&(i as u32)).copied().unwrap_or(base).min(max))
}

//! Curves over the length of a path. All settings that change along a path use
//! the same ones, so they share one editor.
use super::*;
use crate::deform::profile::pchip;

/// What a curve changes. 1 leaves everything as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RampKind {
    Size,
    Spacing,
    Rotation,
    Offset,
    Width,
    Opacity,
    /// One side of a line.
    Left,
    Right,
}
impl RampKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Size => "Size",
            Self::Spacing => "Spacing",
            Self::Rotation => "Rotation",
            Self::Offset => "Offset",
            Self::Width => "Width",
            Self::Opacity => "Opacity",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RampStop {
    pub t: f64,
    pub v: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ramp {
    pub stops: Vec<RampStop>,
    /// Straight lines between the stops otherwise.
    pub smooth: bool,
}
impl Default for Ramp {
    fn default() -> Self {
        Self::shape(RampShape::Flat)
    }
}
/// Curves to start from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RampShape {
    Flat,
    Rise,
    Fall,
    Swell,
    Dip,
}
impl RampShape {
    pub const ALL: [Self; 5] = [Self::Flat, Self::Rise, Self::Fall, Self::Swell, Self::Dip];
    pub fn name(self) -> &'static str {
        match self {
            Self::Flat => "Flat",
            Self::Rise => "Rise",
            Self::Fall => "Fall",
            Self::Swell => "Swell",
            Self::Dip => "Dip",
        }
    }
}
/// Changes nothing.
pub(crate) static FLAT: Ramp = Ramp {
    stops: vec![],
    smooth: true,
};
impl Ramp {
    pub const MANY: usize = 32;
    pub const MOST: f64 = 4.;
    pub fn shape(shape: RampShape) -> Self {
        let values: &[(f64, f64)] = match shape {
            RampShape::Flat => &[(0., 1.), (1., 1.)],
            RampShape::Rise => &[(0., 0.2), (1., 1.)],
            RampShape::Fall => &[(0., 1.), (1., 0.2)],
            RampShape::Swell => &[(0., 0.3), (0.5, 1.), (1., 0.3)],
            RampShape::Dip => &[(0., 1.), (0.5, 0.3), (1., 1.)],
        };
        Self {
            stops: values.iter().map(|&(t, v)| RampStop { t, v }).collect(),
            smooth: true,
        }
    }
    pub(crate) fn valid(&self) -> bool {
        self.stops.len() <= Self::MANY
            && self
                .stops
                .iter()
                .all(|s| (0.0..=1.).contains(&s.t) && (0.0..=Self::MOST).contains(&s.v))
            && self.stops.windows(2).all(|w| w[0].t <= w[1].t)
    }
    pub fn neutral(&self) -> bool {
        self.stops.iter().all(|s| s.v == 1.)
    }
    /// The value at a part of the length.
    pub fn at(&self, u: f64) -> f64 {
        let (Some(first), Some(last)) = (self.stops.first(), self.stops.last()) else {
            return 1.;
        };
        if u <= first.t {
            return first.v;
        }
        if u >= last.t {
            return last.v;
        }
        if self.smooth {
            let (xs, ys): (Vec<_>, Vec<_>) = self.stops.iter().map(|s| (s.t, s.v)).unzip();
            return pchip(&xs, &ys, u, [true; 2]).max(0.);
        }
        let k = self.stops.partition_point(|s| s.t <= u);
        let (a, b) = (self.stops[k - 1], self.stops[k]);
        a.v + (b.v - a.v) * (u - a.t) / (b.t - a.t).max(1e-12)
    }
    /// Move a stop between its neighbors.
    pub(crate) fn moved(&self, k: usize, t: f64, v: f64) -> Self {
        let mut out = self.clone();
        let low = k.checked_sub(1).map_or(0., |j| self.stops[j].t);
        let high = self.stops.get(k + 1).map_or(1., |s| s.t);
        out.stops[k] = RampStop {
            t: t.clamp(low, high),
            v: v.clamp(0., Self::MOST),
        };
        out
    }
    /// One more stop on the curve. Returns its place.
    pub(crate) fn split(&mut self, t: f64) -> Option<usize> {
        if self.stops.len() >= Self::MANY {
            return None;
        }
        if self.stops.is_empty() {
            *self = Self::default()
        }
        let v = self.at(t);
        let k = self.stops.partition_point(|s| s.t <= t);
        self.stops.insert(k, RampStop { t, v });
        Some(k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_pass_their_stops_without_overshoot() {
        let mut ramp = Ramp::shape(RampShape::Swell);
        for smooth in [true, false] {
            ramp.smooth = smooth;
            for s in &ramp.stops {
                assert!((ramp.at(s.t) - s.v).abs() < 1e-12)
            }
            for k in 0..=50 {
                let v = ramp.at(k as f64 / 50.);
                assert!((0.3 - 1e-9..=1. + 1e-9).contains(&v), "{v}")
            }
        }
        assert_eq!(FLAT.at(0.4), 1.);
        let old = ramp.at(0.3);
        let k = ramp.split(0.3).unwrap();
        assert_eq!((k, ramp.stops[k].v), (1, old));
        // A stop never passes its neighbor.
        assert_eq!(ramp.moved(1, 0.9, 9.).stops[1], RampStop { t: 0.5, v: 4. })
    }
}

//! Shape and spacing tokens (docs/DESIGN.md §2, corner hierarchy).

/// Corner radius tokens. Components pick one by their level, never a raw radius.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    None,
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
    /// Fully rounded: half the shorter side, resolved by the caller.
    Full,
}

/// The Roundness setting scales every radius from sharp (0) to 1.5×.
pub const ROUNDNESS_RANGE: std::ops::RangeInclusive<f64> = 0.0..=1.5;

impl Corner {
    /// Base radius in logical pixels at roundness 1.0. `Full` returns `f64::INFINITY`:
    /// clamp it to half the shape's shorter side.
    pub fn base(self) -> f64 {
        match self {
            Corner::None => 0.0,
            Corner::Xs => 4.0,
            Corner::Sm => 8.0,
            Corner::Md => 12.0,
            Corner::Lg => 16.0,
            Corner::Xl => 24.0,
            Corner::Full => f64::INFINITY,
        }
    }

    /// Radius for a `w`×`h` shape at the given roundness, never more than half the
    /// shorter side (so `Full` makes a pill and small shapes never self-intersect).
    pub fn radius(self, roundness: f64, w: f64, h: f64) -> f64 {
        let half = (w.min(h) / 2.0).max(0.0);
        match self {
            Corner::Full if roundness > 0.0 => half,
            // INFINITY × 0 would be NaN.
            Corner::Full => 0.0,
            _ => (self.base() * roundness.clamp(*ROUNDNESS_RANGE.start(), *ROUNDNESS_RANGE.end()))
                .min(half),
        }
    }
}

/// Radius of a shape nested inside another: `inner = outer − padding`, so nested
/// corners stay concentric instead of looking pinched.
pub fn nested_radius(outer: f64, padding: f64) -> f64 {
    (outer - padding).max(0.0)
}

/// Spacing on the 4 px grid: `space(1)` = 4 … `space(8)` = 32.
pub const fn space(step: u32) -> u32 {
    step * 4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radii_scale_and_clamp() {
        assert_eq!(Corner::Lg.radius(1.0, 800.0, 600.0), 16.0);
        assert_eq!(Corner::Lg.radius(1.5, 800.0, 600.0), 24.0);
        assert_eq!(Corner::Lg.radius(0.0, 800.0, 600.0), 0.0);
        assert_eq!(
            Corner::Lg.radius(9.0, 800.0, 600.0),
            24.0,
            "roundness is clamped"
        );
        assert_eq!(
            Corner::Xl.radius(1.0, 20.0, 10.0),
            5.0,
            "never past half the side"
        );
        assert_eq!(Corner::Full.radius(1.0, 100.0, 30.0), 15.0);
        assert_eq!(
            Corner::Full.radius(0.0, 100.0, 30.0),
            0.0,
            "sharp means sharp"
        );
        assert_eq!(nested_radius(16.0, 4.0), 12.0);
        assert_eq!(nested_radius(4.0, 8.0), 0.0);
        assert_eq!(space(8), 32);
    }
}

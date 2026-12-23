//! Elevation tokens (docs/DESIGN.md §2): how far a surface sits above the one
//! below it, expressed as a shadow. The shadow colour is the scheme's `shadow`
//! role; these tokens give its geometry and strength.
//!
//! DESIGN.md describes each level as an ambient + key shadow pair. The
//! compositor currently draws one combined shadow per surface (one shader pass),
//! so each level is a single shadow tuned to read like the pair.

/// A drop shadow in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    /// Vertical offset (light comes from above).
    pub offset_y: f64,
    /// Blur extent: how far the shadow fades out past the shape's edge.
    pub blur: f64,
    /// Opacity multiplied into the `shadow` colour, 0..=1.
    pub opacity: f64,
}

impl Shadow {
    /// How far past the shape the shadow can reach on any side; a surface's
    /// drawing area must grow by this much to show it.
    pub fn extent(&self) -> f64 {
        self.blur + self.offset_y.abs()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Elevation {
    Level0,
    Level1,
    Level2,
    Level3,
    Level4,
    Level5,
}

impl Elevation {
    /// The shadow for this level; `None` for level 0 (flat).
    pub fn shadow(self) -> Option<Shadow> {
        let (offset_y, blur, opacity) = match self {
            Elevation::Level0 => return None,
            Elevation::Level1 => (1.0, 3.0, 0.30),
            Elevation::Level2 => (2.0, 6.0, 0.32),
            Elevation::Level3 => (4.0, 10.0, 0.34),
            Elevation::Level4 => (6.0, 14.0, 0.36),
            Elevation::Level5 => (8.0, 18.0, 0.38),
        };
        Some(Shadow {
            offset_y,
            blur,
            opacity,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_grow() {
        assert_eq!(Elevation::Level0.shadow(), None);
        let levels = [
            Elevation::Level1,
            Elevation::Level2,
            Elevation::Level3,
            Elevation::Level4,
            Elevation::Level5,
        ];
        let extents: Vec<f64> = levels
            .iter()
            .map(|l| l.shadow().unwrap().extent())
            .collect();
        assert!(extents.windows(2).all(|w| w[0] < w[1]), "{extents:?}");
        // Level 1 must fit in half the default 8 px tiling gap.
        assert!(extents[0] <= 4.0);
    }
}

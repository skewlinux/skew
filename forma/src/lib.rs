//! Skew Forma: the design tokens every Skew component draws with (docs/DESIGN.md).
//!
//! - [`color`]: sRGB colours and WCAG contrast.
//! - [`scheme`]: the semantic colour roles, generated from a seed colour with
//!   Material 3 colour science (D-011) or taken from a handcrafted palette.
//! - [`theme`]: `.forma.toml` theme files, the three personalisation modes (D-015).
//! - [`shape`]: corner radii and spacing.
//! - [`elevation`]: shadows per elevation level.
//! - [`motion`]: interruptible springs and the motion setting.
//! - [`wallpaper`]: seed colour extraction for wallpaper mode.
//! - [`terminal`]: ANSI palette harmonised with the theme.

pub mod color;
pub mod elevation;
pub mod motion;
pub mod scheme;
pub mod shape;
pub mod terminal;
pub mod theme;
pub mod wallpaper;

pub use color::Color;
pub use elevation::{Elevation, Shadow};
pub use motion::{MotionLevel, Spring, SpringParams};
pub use scheme::{Scheme, Variant};
pub use shape::Corner;
pub use theme::{Appearance, Theme, ThemeError, ThemeMode};

//! Layout policies.
//!
//! Layouts are pure functions from an ordered window list plus a usable area
//! to target rectangles. They know nothing about Wayland, which keeps them
//! unit-testable and lets the same window set be re-arranged by a different
//! policy at any time without touching the clients themselves.

mod floating;
mod tiling;

pub use floating::cascade_position;
pub use tiling::{master_stack, TilingParams};

use serde::{Deserialize, Serialize};

/// Integer rectangle in logical compositor coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    /// Shrink on all sides by `by`, never producing a negative size.
    pub fn inset(self, by: i32) -> Self {
        Self {
            x: self.x + by,
            y: self.y + by,
            w: (self.w - 2 * by).max(1),
            h: (self.h - 2 * by).max(1),
        }
    }
}

/// Which policy arranges a workspace.
///
/// Classic and Modern desktop modes (see docs/ARCHITECTURE.md) both use the
/// `Floating` policy; they differ in shell chrome, not in window placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LayoutKind {
    #[default]
    Floating,
    Tiling,
}

impl LayoutKind {
    pub fn toggled(self) -> Self {
        match self {
            Self::Floating => Self::Tiling,
            Self::Tiling => Self::Floating,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "floating" => Some(Self::Floating),
            "tiling" => Some(Self::Tiling),
            _ => None,
        }
    }
}

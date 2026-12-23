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

/// Screen direction for focus and swap commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "up" => Some(Self::Up),
            "down" => Some(Self::Down),
            _ => None,
        }
    }
}

/// Index of the rect nearest to `rects[from]` in direction `dir`.
///
/// Candidates must have their centre strictly on that side. Distance along
/// the direction counts once, sideways offset twice, so a window straight
/// ahead beats a closer one off to the side. Ties go to the earliest index.
pub fn neighbor(rects: &[Rect], from: usize, dir: Direction) -> Option<usize> {
    let center = |r: &Rect| (2 * r.x + r.w, 2 * r.y + r.h); // doubled to stay integral
    let (fx, fy) = center(rects.get(from)?);
    rects
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != from)
        .filter_map(|(i, r)| {
            let (cx, cy) = center(r);
            let (ahead, side) = match dir {
                Direction::Left => (fx - cx, cy - fy),
                Direction::Right => (cx - fx, cy - fy),
                Direction::Up => (fy - cy, cx - fx),
                Direction::Down => (cy - fy, cx - fx),
            };
            (ahead > 0).then_some((ahead + 2 * side.abs(), i))
        })
        .min()
        .map(|(_, i)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbor_in_master_stack() {
        // master on the left, two stacked on the right
        let r = master_stack(3, Rect::new(0, 0, 1000, 600), &TilingParams::default());
        assert_eq!(neighbor(&r, 0, Direction::Right), Some(1));
        assert_eq!(neighbor(&r, 1, Direction::Down), Some(2));
        assert_eq!(neighbor(&r, 2, Direction::Up), Some(1));
        assert_eq!(neighbor(&r, 2, Direction::Left), Some(0));
        assert_eq!(neighbor(&r, 0, Direction::Left), None);
        assert_eq!(neighbor(&r, 9, Direction::Left), None);
    }
}

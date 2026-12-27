//! Layout policies.
//!
//! Layouts are pure functions from an ordered window list plus a usable area
//! to target rectangles. They know nothing about Wayland, which keeps them
//! unit-testable and lets the same window set be re-arranged by a different
//! policy at any time without touching the clients themselves.

pub mod dwindle;
mod floating;
mod tiling;

pub use dwindle::Dwindle;
pub use floating::{cascade_position, fit_min_size};
pub use tiling::TilingParams;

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

/// Top-level desktop mode: layout policy plus shell chrome profile.
///
/// Gaming mode is a separate gamescope session (D-008) and is not a
/// compositor mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DesktopMode {
    #[default]
    Classic,
    Modern,
    Tiling,
}

impl DesktopMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "classic" => Some(Self::Classic),
            "modern" => Some(Self::Modern),
            "tiling" => Some(Self::Tiling),
            _ => None,
        }
    }

    pub fn default_layout(self) -> LayoutKind {
        match self {
            Self::Classic | Self::Modern => LayoutKind::Floating,
            Self::Tiling => LayoutKind::Tiling,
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
    fn neighbor_in_dwindle() {
        // one on the left, two stacked on the right
        let mut t = Dwindle::default();
        t.insert(&0, None, 0.5);
        t.insert(&1, Some(&0), 0.5);
        t.insert(&2, Some(&1), 0.5);
        let r: Vec<Rect> = t
            .layout(Rect::new(0, 0, 1000, 600), 8, 8)
            .into_iter()
            .map(|(_, r)| r)
            .collect();
        assert_eq!(neighbor(&r, 0, Direction::Right), Some(1));
        assert_eq!(neighbor(&r, 1, Direction::Down), Some(2));
        assert_eq!(neighbor(&r, 2, Direction::Up), Some(1));
        assert_eq!(neighbor(&r, 2, Direction::Left), Some(0));
        assert_eq!(neighbor(&r, 0, Direction::Left), None);
        assert_eq!(neighbor(&r, 9, Direction::Left), None);
    }
}

/// Which edges of a window an interactive resize moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Edges {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

impl Edges {
    /// The edges nearest to `(px, py)` inside `rect`: its quadrant, as in
    /// Hyprland/sway mod+right-drag (the closest corner follows the pointer).
    pub fn nearest(rect: Rect, px: i32, py: i32) -> Self {
        let left = px < rect.x + rect.w / 2;
        let top = py < rect.y + rect.h / 2;
        Self {
            left,
            right: !left,
            top,
            bottom: !top,
        }
    }
}

/// Smallest size an interactive resize may produce.
pub const MIN_RESIZE: (i32, i32) = (96, 64);

/// Rectangle after dragging `edges` of `initial` by `(dx, dy)`. The opposite
/// edges stay fixed, and the size never drops below `MIN_RESIZE`.
pub fn resize_rect(initial: Rect, edges: Edges, dx: i32, dy: i32) -> Rect {
    let (min_w, min_h) = MIN_RESIZE;
    let mut r = initial;
    if edges.left {
        r.w = (initial.w - dx).max(min_w);
        r.x = initial.x + initial.w - r.w;
    } else if edges.right {
        r.w = (initial.w + dx).max(min_w);
    }
    if edges.top {
        r.h = (initial.h - dy).max(min_h);
        r.y = initial.y + initial.h - r.h;
    } else if edges.bottom {
        r.h = (initial.h + dy).max(min_h);
    }
    r
}

/// Window position keeping the edges opposite to `edges` where they were in
/// `initial`, once the client settled on `size` (it may refuse our size).
pub fn anchored_position(initial: Rect, edges: Edges, size: (i32, i32)) -> (i32, i32) {
    let x = if edges.left {
        initial.x + initial.w - size.0
    } else {
        initial.x
    };
    let y = if edges.top {
        initial.y + initial.h - size.1
    } else {
        initial.y
    };
    (x, y)
}

#[cfg(test)]
mod resize_tests {
    use super::*;

    const R: Rect = Rect::new(100, 100, 400, 300);
    const BR: Edges = Edges {
        left: false,
        right: true,
        top: false,
        bottom: true,
    };
    const TL: Edges = Edges {
        left: true,
        right: false,
        top: true,
        bottom: false,
    };

    #[test]
    fn bottom_right_grows_in_place() {
        assert_eq!(resize_rect(R, BR, 50, 20), Rect::new(100, 100, 450, 320));
    }

    #[test]
    fn top_left_keeps_bottom_right_corner() {
        let r = resize_rect(R, TL, 30, -40);
        assert_eq!(r, Rect::new(130, 60, 370, 340));
        assert_eq!((r.x + r.w, r.y + r.h), (R.x + R.w, R.y + R.h));
    }

    #[test]
    fn clamps_to_minimum_without_moving_the_anchor() {
        let r = resize_rect(R, TL, 1000, 1000);
        assert_eq!((r.w, r.h), MIN_RESIZE);
        assert_eq!((r.x + r.w, r.y + r.h), (500, 400));
    }

    #[test]
    fn single_edge_only_changes_one_axis() {
        let right = Edges {
            right: true,
            ..Edges::default()
        };
        assert_eq!(resize_rect(R, right, 10, 99), Rect::new(100, 100, 410, 300));
    }

    #[test]
    fn nearest_picks_quadrant() {
        assert_eq!(Edges::nearest(R, 120, 120), TL);
        assert_eq!(Edges::nearest(R, 480, 380), BR);
    }

    #[test]
    fn anchored_position_respects_client_size() {
        // Client refused to shrink below 380 wide: right edge must stay at 500.
        assert_eq!(anchored_position(R, TL, (380, 300)), (120, 100));
        assert_eq!(anchored_position(R, BR, (380, 300)), (100, 100));
    }
}

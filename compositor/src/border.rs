//! Compositor-drawn borders around tiled windows (M4).
//!
//! Tiled windows have no client decorations, so the compositor draws a thin
//! frame in the gap the layout leaves for it: `apply_layout` insets each tile
//! by the border width and records the tile here. Colours come from the Forma
//! scheme (`primary` for the focused window, `outline-variant` otherwise), so a
//! theme change recolours them on the next frame.
//!
//! Each side is a solid-colour element with a persistent id and commit
//! counter: the id stays the same while the window lives and the counter only
//! moves when the side's geometry or colour changes, so the damage tracker
//! redraws a border only when it moves or changes colour.

use smithay::{
    backend::renderer::element::{solid::SolidColorRenderElement, Id, Kind},
    backend::renderer::utils::CommitCounter,
    desktop::Window,
    utils::{Logical, Physical, Point, Rectangle, Scale},
};

use crate::layout::Rect;

/// Default border width in logical pixels.
pub const DEFAULT_WIDTH: i32 = 2;

struct Frame {
    window: Window,
    /// The window's rectangle (the border is drawn outside it).
    rect: Rect,
    /// Top, bottom, left, right.
    sides: [Side; 4],
}

struct Side {
    id: Id,
    commit: CommitCounter,
    last: Option<(Rectangle<i32, Physical>, [f32; 4])>,
}

impl Default for Side {
    fn default() -> Self {
        Self {
            id: Id::new(),
            commit: CommitCounter::default(),
            last: None,
        }
    }
}

#[derive(Default)]
pub struct Borders {
    frames: Vec<Frame>,
    width: i32,
}

impl Borders {
    /// Replace the set of framed windows. Buffers of windows that stay framed
    /// are kept so their element ids remain stable.
    pub fn set(&mut self, width: i32, windows: impl IntoIterator<Item = (Window, Rect)>) {
        let mut old = std::mem::take(&mut self.frames);
        self.width = width;
        if width <= 0 {
            return;
        }
        for (window, rect) in windows {
            let sides = match old.iter().position(|f| f.window == window) {
                Some(i) => old.swap_remove(i).sides,
                None => Default::default(),
            };
            self.frames.push(Frame {
                window,
                rect,
                sides,
            });
        }
    }

    /// Stop framing a window that was unmapped.
    pub fn forget(&mut self, window: &Window) {
        self.frames.retain(|f| &f.window != window);
    }

    /// Solid-colour elements for the borders visible on an output whose
    /// logical geometry is `output`.
    pub fn elements(
        &mut self,
        output: Rectangle<i32, Logical>,
        scale: f64,
        focused: Option<&Window>,
        active: [f32; 4],
        inactive: [f32; 4],
    ) -> Vec<SolidColorRenderElement> {
        let bw = self.width;
        let mut out = Vec::new();
        for frame in &mut self.frames {
            let color = if Some(&frame.window) == focused {
                active
            } else {
                inactive
            };
            for (side, r) in frame.sides.iter_mut().zip(sides(frame.rect, bw)) {
                if !r.overlaps(output) {
                    continue;
                }
                let geo = to_physical(r, output.loc, scale);
                if side.last != Some((geo, color)) {
                    side.last = Some((geo, color));
                    side.commit.increment();
                }
                out.push(SolidColorRenderElement::new(
                    side.id.clone(),
                    geo,
                    side.commit,
                    color,
                    Kind::Unspecified,
                ));
            }
        }
        out
    }
}

/// The four border strips around `r` (top and bottom span the corners).
fn sides(r: Rect, bw: i32) -> [Rectangle<i32, Logical>; 4] {
    let rect = |x, y, w, h| Rectangle::new((x, y).into(), (w, h).into());
    [
        rect(r.x - bw, r.y - bw, r.w + 2 * bw, bw),
        rect(r.x - bw, r.y + r.h, r.w + 2 * bw, bw),
        rect(r.x - bw, r.y, bw, r.h),
        rect(r.x + r.w, r.y, bw, r.h),
    ]
}

/// Convert a global logical rectangle to output-local physical pixels.
/// Both corners are rounded (instead of position and size separately) so
/// adjacent strips meet without seams at fractional scales.
fn to_physical(
    r: Rectangle<i32, Logical>,
    origin: Point<i32, Logical>,
    scale: f64,
) -> Rectangle<i32, Physical> {
    let s = Scale::from(scale);
    let local = Rectangle::new(r.loc - origin, r.size);
    let a = local.loc.to_f64().to_physical(s).to_i32_round();
    let b = (local.loc + local.size.to_point())
        .to_f64()
        .to_physical(s)
        .to_i32_round::<i32>();
    Rectangle::new(a, (b.x - a.x, b.y - a.y).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_surround_rect_without_overlap() {
        let r = Rect {
            x: 10,
            y: 20,
            w: 100,
            h: 50,
        };
        let [top, bottom, left, right] = sides(r, 2);
        assert_eq!(
            (top.loc.x, top.loc.y, top.size.w, top.size.h),
            (8, 18, 104, 2)
        );
        assert_eq!((bottom.loc.y, bottom.size.w), (70, 104));
        assert_eq!((left.loc.x, left.size.h), (8, 50));
        assert_eq!((right.loc.x, right.loc.y), (110, 20));
        let total: i32 = [top, bottom, left, right]
            .iter()
            .map(|s| s.size.w * s.size.h)
            .sum();
        assert_eq!(total, 104 * 54 - 100 * 50);
    }

    #[test]
    fn fractional_scale_strips_meet() {
        // At 1.5x, a strip at x=1 (1.5px) must start where the previous ends.
        let origin = Point::from((0, 0));
        let a = to_physical(Rectangle::new((0, 0).into(), (1, 1).into()), origin, 1.5);
        let b = to_physical(Rectangle::new((1, 0).into(), (1, 1).into()), origin, 1.5);
        assert_eq!(a.loc.x + a.size.w, b.loc.x);
    }
}

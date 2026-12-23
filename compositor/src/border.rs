//! Compositor-drawn frames around tiled windows (M4): a rounded border and a
//! drop shadow.
//!
//! Tiled windows have no client decorations, so the compositor draws them.
//! `apply_layout` insets each tile by the border width and records the window
//! rectangle here. Everything else comes from Forma at draw time, so theme
//! changes apply on the next frame:
//! - colour: `primary` for the focused window, `outline-variant` otherwise;
//! - shape: the tile's outer corner is the `md` token scaled by Roundness, and
//!   the window content is clipped to the nested radius (outer − border);
//! - shadow: elevation level 1 in the `shadow` colour.
//!
//! Each window keeps one `PixelShaderElement` whose id lives as long as the
//! window, and its area and uniforms are only touched when they change, so the
//! damage tracker redraws a frame only when it moves or restyles.

use forma::{shape::nested_radius, Color, Corner, Elevation};
use smithay::{
    backend::renderer::{
        element::Kind,
        gles::{element::PixelShaderElement, GlesPixelProgram, Uniform},
    },
    desktop::Window,
    utils::{Logical, Physical, Point, Rectangle},
};

use crate::layout::Rect;

/// Default border width in logical pixels.
pub const DEFAULT_WIDTH: i32 = 2;

/// Corner token for tiled windows (docs/DESIGN.md, corner hierarchy).
const TILED_CORNER: Corner = Corner::Md;
/// Elevation of tiled windows: a shadow that fits in half the default gap.
const TILED_ELEVATION: Elevation = Elevation::Level1;

/// Everything that determines how a frame looks, compared frame to frame.
#[derive(Debug, Clone, PartialEq)]
struct Params {
    area: Rectangle<i32, Logical>,
    rect: [f32; 4],
    radius: f32,
    border: f32,
    border_color: [f32; 4],
    shadow_color: [f32; 4],
    shadow: [f32; 2],
    px: f32,
}

impl Params {
    fn uniforms(&self) -> Vec<Uniform<'static>> {
        vec![
            Uniform::new("rect", self.rect),
            Uniform::new("radius", self.radius),
            Uniform::new("border", self.border),
            Uniform::new("border_color", self.border_color),
            Uniform::new("shadow_color", self.shadow_color),
            Uniform::new("shadow", self.shadow),
            Uniform::new("px", self.px),
        ]
    }
}

struct Frame {
    window: Window,
    /// The window's rectangle; the border is drawn outside it.
    rect: Rect,
    element: Option<(PixelShaderElement, Params)>,
}

/// Colours and shape settings for one draw, taken from the theme.
pub struct Style {
    pub active: Color,
    pub inactive: Color,
    pub shadow: Color,
    pub roundness: f64,
    /// Horizontal shift of every frame (workspace slide), logical px.
    pub x_offset: i32,
}

#[derive(Default)]
pub struct Borders {
    frames: Vec<Frame>,
    width: i32,
}

impl Borders {
    /// Replace the set of framed windows. Elements of windows that stay framed
    /// are kept so their ids remain stable.
    pub fn set(&mut self, width: i32, windows: impl IntoIterator<Item = (Window, Rect)>) {
        let mut old = std::mem::take(&mut self.frames);
        self.width = width;
        for (window, rect) in windows {
            let element = match old.iter().position(|f| f.window == window) {
                Some(i) => old.swap_remove(i).element,
                None => None,
            };
            self.frames.push(Frame {
                window,
                rect,
                element,
            });
        }
    }

    /// Follow a window moved by an animation.
    pub fn move_to(&mut self, window: &Window, pos: Point<i32, Logical>) {
        if let Some(f) = self.frames.iter_mut().find(|f| &f.window == window) {
            f.rect.x = pos.x;
            f.rect.y = pos.y;
        }
    }

    /// Stop framing a window that was unmapped.
    pub fn forget(&mut self, window: &Window) {
        self.frames.retain(|f| &f.window != window);
    }

    /// The window's rectangle and the radius its content is clipped to, if
    /// it is framed and rounded.
    pub fn clip(&self, window: &Window, roundness: f64) -> Option<(Rect, f64)> {
        let f = self.frames.iter().find(|f| &f.window == window)?;
        let radius = nested_radius(
            outer_radius(f.rect, self.width, roundness),
            self.width.max(0) as f64,
        );
        (radius > 0.0).then_some((f.rect, radius))
    }

    /// Frame elements for the windows visible on an output whose logical
    /// geometry is `output`.
    pub fn elements(
        &mut self,
        program: &GlesPixelProgram,
        output: Rectangle<i32, Logical>,
        scale: f64,
        focused: Option<&Window>,
        style: &Style,
        opacity: impl Fn(&Window) -> f32,
    ) -> Vec<PixelShaderElement> {
        let x_offset = style.x_offset;
        let bw = self.width.max(0);
        let shadow = TILED_ELEVATION.shadow();
        let extent = shadow.map_or(0, |s| s.extent().ceil() as i32);
        let shadow_color = match shadow {
            Some(s) => style
                .shadow
                .with_alpha(scale_alpha(style.shadow.a, s.opacity)),
            None => Color::rgb(0, 0, 0).with_alpha(0),
        };
        let mut out = Vec::new();
        for frame in &mut self.frames {
            if bw == 0 && shadow.is_none() {
                continue;
            }
            let r = frame.rect;
            let (ow, oh) = (r.w + 2 * bw, r.h + 2 * bw);
            let area = Rectangle::new(
                Point::from((r.x - bw - extent + x_offset, r.y - bw - extent)),
                (ow + 2 * extent, oh + 2 * extent).into(),
            );
            if !area.overlaps(output) {
                continue;
            }
            let color = if Some(&frame.window) == focused {
                style.active
            } else {
                style.inactive
            };
            // Fades with the window (premultiplied, so scale all channels).
            let fade = |c: [f32; 4]| {
                let o = opacity(&frame.window);
                c.map(|v| v * o)
            };
            let params = Params {
                area: Rectangle::new(area.loc - output.loc, area.size),
                rect: [extent as f32, extent as f32, ow as f32, oh as f32],
                radius: outer_radius(r, bw, style.roundness) as f32,
                border: bw as f32,
                border_color: fade(color.to_f32_premultiplied()),
                shadow_color: fade(shadow_color.to_f32_premultiplied()),
                shadow: shadow.map_or([0.0, 0.0], |s| [s.offset_y as f32, s.blur as f32]),
                px: (1.0 / scale) as f32,
            };
            let element = match &mut frame.element {
                Some((element, last)) => {
                    if last.area != params.area {
                        element.resize(params.area, None);
                    }
                    let same_look = Params {
                        area: last.area,
                        ..params.clone()
                    } == *last;
                    if !same_look {
                        element.update_uniforms(params.uniforms());
                    }
                    *last = params;
                    element
                }
                slot @ None => {
                    let element = PixelShaderElement::new(
                        program.clone(),
                        params.area,
                        None,
                        1.0,
                        params.uniforms(),
                        Kind::Unspecified,
                    );
                    &mut slot.insert((element, params)).0
                }
            };
            out.push(element.clone());
        }
        out
    }
}

/// Outer corner radius of a framed window's tile.
fn outer_radius(r: Rect, bw: i32, roundness: f64) -> f64 {
    let bw = bw.max(0);
    TILED_CORNER.radius(roundness, (r.w + 2 * bw) as f64, (r.h + 2 * bw) as f64)
}

fn scale_alpha(a: u8, opacity: f64) -> u8 {
    (a as f64 * opacity.clamp(0.0, 1.0)).round() as u8
}

/// Convert an output-local logical rectangle to physical pixels, rounding
/// both corners so adjacent shapes meet without seams at fractional scales.
pub fn to_physical(r: Rectangle<i32, Logical>, scale: f64) -> Rectangle<i32, Physical> {
    let a = r.loc.to_f64().to_physical(scale).to_i32_round();
    let b = (r.loc + r.size.to_point())
        .to_f64()
        .to_physical(scale)
        .to_i32_round::<i32>();
    Rectangle::new(a, (b.x - a.x, b.y - a.y).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_radius_is_nested() {
        let r = Rect {
            x: 0,
            y: 0,
            w: 400,
            h: 300,
        };
        // md = 12 at roundness 1; content = 12 − 2.
        assert_eq!(outer_radius(r, 2, 1.0), 12.0);
        assert_eq!(nested_radius(outer_radius(r, 2, 1.0), 2.0), 10.0);
        assert_eq!(outer_radius(r, 2, 0.0), 0.0);
        assert_eq!(outer_radius(r, 2, 1.5), 18.0);
    }

    #[test]
    fn fractional_scale_shapes_meet() {
        let a = to_physical(Rectangle::new((0, 0).into(), (1, 1).into()), 1.5);
        let b = to_physical(Rectangle::new((1, 0).into(), (1, 1).into()), 1.5);
        assert_eq!(a.loc.x + a.size.w, b.loc.x);
    }
}

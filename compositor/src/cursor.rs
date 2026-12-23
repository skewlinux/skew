//! Pointer cursor drawing, modelled on Smithay's anvil example (`cursor.rs`
//! and `drawing.rs`). Three sources are supported:
//!
//! - `Surface`: a client-provided cursor surface, drawn at the pointer minus
//!   its hotspot (read from `CursorImageSurfaceData`).
//! - `Named`: an icon from the xcursor theme (`XCURSOR_THEME`, default
//!   `default`; `XCURSOR_SIZE`, default 24), or the built-in arrow when the
//!   theme provides nothing.
//! - `Hidden`: nothing is drawn.
//!
//! Cursors are returned as custom render elements, which `render_output`
//! places above all windows and layer surfaces.

use std::{collections::HashMap, env, fs, time::Duration};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement},
                Kind,
            },
            ImportAll, ImportMem, Renderer,
        },
    },
    desktop::utils::send_frames_surface_tree,
    input::pointer::{CursorIcon, CursorImageStatus, CursorImageSurfaceData},
    output::Output,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    render_elements,
    utils::{IsAlive, Logical, Physical, Point, Transform},
    wayland::compositor::with_states,
};
use xcursor::{
    parser::{parse_xcursor, Image},
    CursorTheme,
};

const DEFAULT_THEME: &str = "default";
const DEFAULT_SIZE: u32 = 24;

/// Built-in arrow used when the theme provides no usable cursor.
/// `X` is the black outline, `o` the white fill, a space is transparent.
const FALLBACK_ARROW: [&str; 18] = [
    "X           ",
    "XX          ",
    "XoX         ",
    "XooX        ",
    "XoooX       ",
    "XooooX      ",
    "XoooooX     ",
    "XooooooX    ",
    "XoooooooX   ",
    "XooooooooX  ",
    "XoooooooooX ",
    "XooooooXXXX ",
    "XooXooX     ",
    "XoX XooX    ",
    "XX  XooX    ",
    "X    XooX   ",
    "     XooX   ",
    "      XX    ",
];

render_elements! {
    /// Everything the compositor draws for the pointer.
    pub CursorRenderElement<R> where R: ImportAll + ImportMem;
    Surface=WaylandSurfaceRenderElement<R>,
    Memory=MemoryRenderBufferRenderElement<R>,
}

/// One image of a named cursor, uploaded as a memory buffer.
struct CursorFrame {
    /// How long this frame is shown in an animation, in milliseconds.
    delay_ms: u32,
    /// In image (physical) pixels.
    hotspot: Point<i32, Physical>,
    buffer: MemoryRenderBuffer,
}

/// A named cursor: one frame for static icons, several for animated ones.
/// Never empty.
struct NamedCursor {
    frames: Vec<CursorFrame>,
}

impl NamedCursor {
    /// Anvil-style animation: the frame is chosen by elapsed time, looping
    /// over the sum of the frame delays.
    fn frame_at(&self, elapsed: Duration) -> &CursorFrame {
        let index = frame_index(
            self.frames.iter().map(|frame| frame.delay_ms),
            elapsed.as_millis(),
        );
        &self.frames[index]
    }
}

pub struct CursorState {
    /// Latest image requested by the focused client (or the default).
    pub status: CursorImageStatus,
    theme: CursorTheme,
    size: u32,
    /// Loaded icons. `None` records an icon the theme does not provide, so
    /// the lookup is not retried every frame; the built-in arrow is used then.
    named: HashMap<CursorIcon, Option<NamedCursor>>,
    /// Output scale the `named` cache was loaded for; a change reloads icons
    /// at the new pixel size so themed cursors stay sharp.
    named_scale: f64,
    fallback: NamedCursor,
}

impl CursorState {
    pub fn new() -> Self {
        let theme_name = env::var("XCURSOR_THEME")
            .ok()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| DEFAULT_THEME.to_owned());
        let size = match env::var("XCURSOR_SIZE") {
            Ok(raw) => match raw.parse::<u32>() {
                Ok(size) if size > 0 => size,
                _ => {
                    tracing::warn!(%raw, "invalid XCURSOR_SIZE, using {DEFAULT_SIZE}");
                    DEFAULT_SIZE
                }
            },
            Err(_) => DEFAULT_SIZE,
        };
        Self {
            status: CursorImageStatus::default_named(),
            theme: CursorTheme::load(&theme_name),
            size,
            named: HashMap::new(),
            named_scale: 1.0,
            fallback: fallback_cursor(),
        }
    }

    /// Render elements for the pointer at `pointer` (logical output coordinates).
    /// `scale` is the output's fractional scale; `elapsed` drives animated cursors.
    pub fn elements<R>(
        &mut self,
        renderer: &mut R,
        pointer: Point<f64, Logical>,
        scale: f64,
        elapsed: Duration,
    ) -> Vec<CursorRenderElement<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Send + 'static,
    {
        if let CursorImageStatus::Surface(surface) = &self.status {
            if surface.alive() {
                let surface = surface.clone();
                return surface_elements(renderer, &surface, pointer, scale);
            }
            // The client destroyed its cursor surface: fall back to the default.
            self.status = CursorImageStatus::default_named();
        }
        match self.status {
            CursorImageStatus::Named(icon) => {
                self.named_elements(renderer, icon, pointer, scale, elapsed)
            }
            // `Hidden`, plus `Surface` which was reset above.
            CursorImageStatus::Hidden | CursorImageStatus::Surface(_) => Vec::new(),
        }
    }

    /// Send frame callbacks to a client cursor surface so it can animate.
    pub fn send_frames(&self, output: &Output, elapsed: Duration) {
        if let CursorImageStatus::Surface(surface) = &self.status {
            if surface.alive() {
                send_frames_surface_tree(surface, output, elapsed, Some(Duration::ZERO), |_, _| {
                    Some(output.clone())
                });
            }
        }
    }

    fn named_elements<R>(
        &mut self,
        renderer: &mut R,
        icon: CursorIcon,
        pointer: Point<f64, Logical>,
        scale: f64,
        elapsed: Duration,
    ) -> Vec<CursorRenderElement<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Send + 'static,
    {
        if self.named_scale != scale {
            self.named.clear();
            self.named_scale = scale;
        }
        let theme = &self.theme;
        let size = (f64::from(self.size) * scale).round().max(1.0) as u32;
        let loaded = self.named.entry(icon).or_insert_with(|| {
            let cursor = load_named(theme, icon, size);
            if cursor.is_none() {
                tracing::warn!(icon = icon.name(), "no xcursor found, using built-in arrow");
            }
            cursor
        });
        let cursor = loaded.as_ref().unwrap_or(&self.fallback);
        let frame = cursor.frame_at(elapsed);

        // Theme images are loaded at physical size, so the hotspot is physical too.
        let pointer = pointer.to_physical(scale);
        let location = Point::<f64, Physical>::from((
            pointer.x.round() - f64::from(frame.hotspot.x),
            pointer.y.round() - f64::from(frame.hotspot.y),
        ));
        match MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            location,
            &frame.buffer,
            None,
            None,
            None,
            Kind::Cursor,
        ) {
            Ok(element) => vec![CursorRenderElement::Memory(element)],
            Err(err) => {
                tracing::warn!(?err, "cannot upload cursor image");
                Vec::new()
            }
        }
    }
}

impl Default for CursorState {
    fn default() -> Self {
        Self::new()
    }
}

fn surface_elements<R>(
    renderer: &mut R,
    surface: &WlSurface,
    pointer: Point<f64, Logical>,
    scale: f64,
) -> Vec<CursorRenderElement<R>>
where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Clone + Send + 'static,
{
    // Client cursor surfaces are logical: subtract the hotspot, then scale.
    let hotspot = surface_hotspot(surface).to_f64();
    let origin = (pointer - hotspot).to_physical_precise_round(scale);
    render_elements_from_surface_tree(renderer, surface, origin, scale, 1.0, Kind::Cursor)
        .into_iter()
        .map(CursorRenderElement::Surface)
        .collect()
}

/// Hotspot a client set with `wl_pointer.set_cursor`; zero if unset.
fn surface_hotspot(surface: &WlSurface) -> Point<i32, Logical> {
    with_states(surface, |states| {
        states
            .data_map
            .get::<CursorImageSurfaceData>()
            .and_then(|attributes| attributes.lock().ok())
            .map(|attributes| attributes.hotspot)
            .unwrap_or_default()
    })
}

/// Load `icon` from the theme, falling back to the theme's `default` cursor.
fn load_named(theme: &CursorTheme, icon: CursorIcon, size: u32) -> Option<NamedCursor> {
    [icon.name(), DEFAULT_THEME]
        .into_iter()
        .find_map(|name| load_xcursor_file(theme, name, size))
}

fn load_xcursor_file(theme: &CursorTheme, name: &str, size: u32) -> Option<NamedCursor> {
    let path = theme.load_icon(name)?;
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) => {
            tracing::warn!(?err, ?path, "cannot read cursor file");
            return None;
        }
    };
    let Some(images) = parse_xcursor(&bytes) else {
        tracing::warn!(?path, "cursor file is not a valid xcursor");
        return None;
    };
    let frames: Vec<CursorFrame> = nearest_size(&images, size)
        .filter(|image| image_is_well_formed(image))
        .map(frame_from_image)
        .collect();
    (!frames.is_empty()).then_some(NamedCursor { frames })
}

/// Images of the xcursor size closest to `size`, in file (animation) order.
fn nearest_size(images: &[Image], size: u32) -> impl Iterator<Item = &Image> {
    let best = images
        .iter()
        .min_by_key(|image| image.size.abs_diff(size))
        .map(|image| image.size);
    images.iter().filter(move |image| Some(image.size) == best)
}

/// The pixel buffer must match its declared dimensions; `from_slice` panics otherwise.
fn image_is_well_formed(image: &Image) -> bool {
    let (width, height) = (image.width as usize, image.height as usize);
    width > 0 && height > 0 && image.pixels_rgba.len() == width * height * 4
}

fn frame_from_image(image: &Image) -> CursorFrame {
    // xcursor pixels are RGBA in memory, which is DRM's ABGR8888 layout.
    let buffer = MemoryRenderBuffer::from_slice(
        &image.pixels_rgba,
        Fourcc::Abgr8888,
        (image.width as i32, image.height as i32),
        1,
        Transform::Normal,
        None,
    );
    CursorFrame {
        delay_ms: image.delay,
        hotspot: Point::from((image.xhot as i32, image.yhot as i32)),
        buffer,
    }
}

fn fallback_cursor() -> NamedCursor {
    let width = FALLBACK_ARROW[0].len();
    let height = FALLBACK_ARROW.len();
    let mut pixels = Vec::with_capacity(width * height * 4);
    for row in FALLBACK_ARROW {
        for symbol in row.bytes().chain(std::iter::repeat(b' ')).take(width) {
            let rgba: [u8; 4] = match symbol {
                b'X' => [0, 0, 0, 255],
                b'o' => [255, 255, 255, 255],
                _ => [0, 0, 0, 0],
            };
            pixels.extend_from_slice(&rgba);
        }
    }
    NamedCursor {
        frames: vec![CursorFrame {
            delay_ms: 0,
            hotspot: Point::from((0, 0)),
            buffer: MemoryRenderBuffer::from_slice(
                &pixels,
                Fourcc::Abgr8888,
                (width as i32, height as i32),
                1,
                Transform::Normal,
                None,
            ),
        }],
    }
}

/// Index of the animation frame shown after `elapsed_ms`, looping over the
/// total delay. Returns 0 when there is no animation (empty or zero delays).
fn frame_index(delays: impl Iterator<Item = u32> + Clone, elapsed_ms: u128) -> usize {
    let total: u128 = delays.clone().map(u128::from).sum();
    if total == 0 {
        return 0;
    }
    let mut remaining = elapsed_ms % total;
    for (index, delay) in delays.enumerate() {
        let delay = u128::from(delay);
        if remaining < delay {
            return index;
        }
        remaining -= delay;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_index_static_cursor_is_frame_zero() {
        assert_eq!(frame_index([0u32].into_iter(), 12_345), 0);
        assert_eq!(frame_index(std::iter::empty(), 12_345), 0);
    }

    #[test]
    fn frame_index_follows_delays_and_loops() {
        let delays = [10u32, 20];
        assert_eq!(frame_index(delays.into_iter(), 0), 0);
        assert_eq!(frame_index(delays.into_iter(), 9), 0);
        assert_eq!(frame_index(delays.into_iter(), 10), 1);
        assert_eq!(frame_index(delays.into_iter(), 29), 1);
        assert_eq!(frame_index(delays.into_iter(), 30), 0);
        assert_eq!(frame_index(delays.into_iter(), 45), 1);
    }

    #[test]
    fn fallback_arrow_is_rectangular_and_buffer_matches() {
        assert!(FALLBACK_ARROW
            .iter()
            .all(|row| row.len() == FALLBACK_ARROW[0].len()));
        let cursor = fallback_cursor();
        assert_eq!(cursor.frames.len(), 1);
        assert_eq!(cursor.frames[0].hotspot, Point::from((0, 0)));
    }

    #[test]
    fn nearest_size_picks_closest_nominal_size() {
        let image = |size| Image {
            size,
            width: 1,
            height: 1,
            xhot: 0,
            yhot: 0,
            delay: 0,
            pixels_rgba: vec![0; 4],
            pixels_argb: vec![0; 4],
        };
        let images = [image(16), image(24), image(24), image(48)];
        let picked: Vec<u32> = nearest_size(&images, 30).map(|i| i.size).collect();
        assert_eq!(picked, vec![24, 24]);
        let picked: Vec<u32> = nearest_size(&images, 40).map(|i| i.size).collect();
        assert_eq!(picked, vec![48]);
    }
}

// wp-cursor-shape-v1: clients ask for a named shape instead of uploading a
// cursor surface. Smithay validates the request (pointer focus, serial) and
// turns it into `SeatHandler::cursor_image(CursorImageStatus::Named(..))`,
// which `CursorState` already draws from the xcursor theme. The tablet
// handler is required by Smithay's dispatch; we have no tablet support yet,
// so its default (ignore tablet cursor changes) is fine.
impl smithay::wayland::tablet_manager::TabletSeatHandler for crate::state::Skew {}
smithay::delegate_cursor_shape!(crate::state::Skew);

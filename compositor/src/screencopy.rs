//! `zwlr_screencopy_manager_v1` (version 3): screenshots and screen sharing
//! for grim and xdg-desktop-portal-wlr. Shared-memory buffers only (no dmabuf).
//!
//! A frame is answered by the backend's render loop, not by the client's
//! request: `render_pending` runs right after an output has been drawn and
//! renders the same element list again into an offscreen texture, so the
//! capture matches the screen. The cursor is part of that element list, so
//! `overlay_cursor` is accepted and ignored. The headless backend has no
//! renderer; its frames fail at once.

use std::{sync::Mutex, time::Duration};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            damage::OutputDamageTracker,
            gles::{GlesRenderer, GlesTexture},
            Bind, ExportMem, Offscreen,
        },
    },
    output::Output,
    reexports::{
        wayland_protocols_wlr::screencopy::v1::server::{
            zwlr_screencopy_frame_v1::{self, Flags, ZwlrScreencopyFrameV1},
            zwlr_screencopy_manager_v1::{self, ZwlrScreencopyManagerV1},
        },
        wayland_server::{
            protocol::{wl_buffer::WlBuffer, wl_shm},
            Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
        },
    },
    utils::{Buffer, Clock, Logical, Monotonic, Physical, Rectangle, Size, Transform},
    wayland::shm::{with_buffer_contents, with_buffer_contents_mut},
};

use crate::{render::OutputElement, state::Skew};

/// The only format offered: wl_shm Argb8888 (bytes B, G, R, A on little endian).
const FORMAT: wl_shm::Format = wl_shm::Format::Argb8888;
const BYTES_PER_PIXEL: i32 = 4;
/// Protocol version advertised by the manager (`buffer_done` needs 3).
const MANAGER_VERSION: u32 = 3;

/// GL reads pixels bottom row first, so the readback comes out upside down.
/// `write_frame` flips the rows, and every frame goes out with empty flags.
const READBACK_ROWS_BOTTOM_UP: bool = true;

/// What a frame copies: the output and the region in its physical pixels.
type Target = (Output, Rectangle<i32, Physical>);

/// User data of a `zwlr_screencopy_frame_v1`.
pub struct FrameData {
    /// `None` when the frame already failed: copies then fail too.
    target: Option<Target>,
    /// A frame takes exactly one copy.
    used: Mutex<bool>,
}

/// A copy requested by a client, waiting for its output to be rendered.
struct Pending {
    frame: ZwlrScreencopyFrameV1,
    buffer: WlBuffer,
    output: Output,
    region: Rectangle<i32, Physical>,
    with_damage: bool,
}

/// Screencopy state held by the compositor.
#[derive(Default)]
pub struct ScreencopyState {
    /// Set by the backends that can render (winit, drm). Frames fail otherwise.
    pub enabled: bool,
    pending: Vec<Pending>,
}

impl ScreencopyState {
    pub fn init(dh: &DisplayHandle) -> Self {
        let _global = dh.create_global::<Skew, ZwlrScreencopyManagerV1, ()>(MANAGER_VERSION, ());
        Self::default()
    }
}

/// Whole output in physical pixels, as the renderer sees it.
fn physical_output(output: &Output) -> Option<Rectangle<i32, Physical>> {
    let mode = output.current_mode()?;
    Some(Rectangle::from_size(
        output.current_transform().transform_size(mode.size),
    ))
}

/// `region` (output-local logical coordinates; `None` = the whole output) in
/// physical pixels, clamped to the output. `None` if nothing is left.
fn physical_region(
    output: &Output,
    region: Option<Rectangle<i32, Logical>>,
) -> Option<Rectangle<i32, Physical>> {
    let full = physical_output(output)?;
    let Some(region) = region else {
        return Some(full);
    };
    let scale = output.current_scale().fractional_scale();
    let clamped = region
        .to_physical_precise_round::<_, i32>(scale)
        .intersection(full)?;
    (clamped.size.w > 0 && clamped.size.h > 0).then_some(clamped)
}

/// Answers a capture request: the frame is created, `buffer` (and
/// `buffer_done`) describe the copy it accepts, or it fails at once.
fn init_frame(
    state: &Skew,
    frame: New<ZwlrScreencopyFrameV1>,
    data_init: &mut DataInit<'_, Skew>,
    output: Option<Output>,
    region: Option<Rectangle<i32, Logical>>,
) {
    let target = output
        .and_then(|output| physical_region(&output, region).map(|region| (output, region)))
        .filter(|_| state.screencopy.enabled);
    let frame = data_init.init(
        frame,
        FrameData {
            target: target.clone(),
            used: Mutex::new(false),
        },
    );
    match &target {
        Some((_, region)) => {
            let stride = region.size.w * BYTES_PER_PIXEL;
            frame.buffer(
                FORMAT,
                region.size.w as u32,
                region.size.h as u32,
                stride as u32,
            );
            if frame.version() >= 3 {
                frame.buffer_done();
            }
        }
        None => frame.failed(),
    }
}

fn copy(
    state: &mut Skew,
    frame: &ZwlrScreencopyFrameV1,
    data: &FrameData,
    buffer: WlBuffer,
    with_damage: bool,
) {
    {
        let mut used = data.used.lock().unwrap_or_else(|e| e.into_inner());
        if *used {
            frame.post_error(
                zwlr_screencopy_frame_v1::Error::AlreadyUsed,
                "frame was already copied into a buffer",
            );
            return;
        }
        *used = true;
    }
    let Some((output, region)) = data.target.clone() else {
        frame.failed();
        return;
    };
    let stride = region.size.w * BYTES_PER_PIXEL;
    let matches = with_buffer_contents(&buffer, |_, _, bd| {
        bd.format == FORMAT
            && bd.width == region.size.w
            && bd.height == region.size.h
            && bd.stride == stride
            && bd.offset >= 0
    });
    if !matches!(matches, Ok(true)) {
        frame.post_error(
            zwlr_screencopy_frame_v1::Error::InvalidBuffer,
            "buffer must be wl_shm Argb8888 with the size and stride of the frame",
        );
        return;
    }
    state.screencopy.pending.push(Pending {
        frame: frame.clone(),
        buffer,
        output,
        region,
        with_damage,
    });
}

/// Serves the copies queued for `output`. Called by the backend right after
/// it drew `elements` on `output` (the same list, so the cursor is included).
pub fn render_pending(
    state: &mut Skew,
    renderer: &mut GlesRenderer,
    output: &Output,
    elements: &[OutputElement],
) {
    let queue = std::mem::take(&mut state.screencopy.pending);
    let (mine, rest): (Vec<Pending>, Vec<Pending>) = queue
        .into_iter()
        .filter(|p| p.frame.is_alive())
        .partition(|p| p.output == *output);
    state.screencopy.pending = rest;
    if mine.is_empty() {
        return;
    }

    let background = state.theme.background();
    match read_output(renderer, output, elements, background) {
        Ok((size, pixels)) => {
            for pending in &mine {
                if let Err(err) = write_frame(pending, size, &pixels) {
                    tracing::warn!(%err, "screencopy: cannot fill the client buffer");
                    pending.frame.failed();
                    continue;
                }
                if pending.with_damage {
                    pending.frame.damage(
                        0,
                        0,
                        pending.region.size.w as u32,
                        pending.region.size.h as u32,
                    );
                }
                pending.frame.flags(Flags::empty());
                let now = Duration::from(Clock::<Monotonic>::new().now());
                let secs = now.as_secs();
                pending
                    .frame
                    .ready((secs >> 32) as u32, secs as u32, now.subsec_nanos());
            }
        }
        Err(err) => {
            tracing::warn!(%err, output = %output.name(), "screencopy: render failed");
            for pending in &mine {
                pending.frame.failed();
            }
        }
    }
}

/// Renders `elements` into an offscreen texture of the output's physical size
/// and reads it back as Argb8888 rows, bottom row first.
fn read_output(
    renderer: &mut GlesRenderer,
    output: &Output,
    elements: &[OutputElement],
    background: impl Into<smithay::backend::renderer::Color32F>,
) -> Result<(Size<i32, Physical>, Vec<u8>), String> {
    let size = physical_output(output).ok_or("output has no mode")?.size;
    let scale = output.current_scale().fractional_scale();
    let buffer_size = Size::<i32, Buffer>::from((size.w, size.h));
    let mut texture: GlesTexture =
        Offscreen::<GlesTexture>::create_buffer(renderer, Fourcc::Abgr8888, buffer_size)
            .map_err(|e| e.to_string())?;
    let mut fb = renderer.bind(&mut texture).map_err(|e| e.to_string())?;
    // Normal transform: the offscreen image is the screen's logical picture.
    let mut tracker = OutputDamageTracker::new(size, scale, Transform::Normal);
    tracker
        .render_output(renderer, &mut fb, 0, elements, background)
        .map_err(|e| e.to_string())?;
    let mapping = renderer
        .copy_framebuffer(&fb, Rectangle::from_size(buffer_size), Fourcc::Argb8888)
        .map_err(|e| e.to_string())?;
    drop(fb);
    let pixels = renderer
        .map_texture(&mapping)
        .map_err(|e| e.to_string())?
        .to_vec();
    Ok((size, pixels))
}

/// Copies the region of `src` (a whole-output readback) into the client buffer.
fn write_frame(pending: &Pending, size: Size<i32, Physical>, src: &[u8]) -> Result<(), String> {
    let (w, h) = (
        pending.region.size.w as usize,
        pending.region.size.h as usize,
    );
    let (sw, sh) = (size.w as usize, size.h as usize);
    let (rx, ry) = (pending.region.loc.x as usize, pending.region.loc.y as usize);
    if rx + w > sw || ry + h > sh || src.len() < sw * sh * BYTES_PER_PIXEL as usize {
        return Err("region lies outside the readback".into());
    }
    let inner = with_buffer_contents_mut(&pending.buffer, |ptr, len, bd| {
        let stride = bd.stride as usize;
        let offset = bd.offset as usize;
        if bd.format != FORMAT
            || bd.width as usize != w
            || bd.height as usize != h
            || stride != w * 4
            || offset + h * stride > len
        {
            return Err("client buffer no longer matches the frame".to_string());
        }
        // SAFETY: smithay maps `len` bytes at `ptr` for the duration of this
        // closure, and the range written below was checked to lie inside them.
        let dst = unsafe { std::slice::from_raw_parts_mut(ptr, len) };
        for row in 0..h {
            let src_row = if READBACK_ROWS_BOTTOM_UP {
                sh - 1 - (ry + row)
            } else {
                ry + row
            };
            let s = (src_row * sw + rx) * 4;
            let d = offset + row * stride;
            dst[d..d + w * 4].copy_from_slice(&src[s..s + w * 4]);
        }
        Ok(())
    })
    .map_err(|e| format!("{e:?}"))?;
    inner
}

/// The output is gone: its queued copies can never be rendered.
pub fn fail_output(state: &mut Skew, output: &Output) {
    let queue = std::mem::take(&mut state.screencopy.pending);
    let (gone, rest): (Vec<Pending>, Vec<Pending>) =
        queue.into_iter().partition(|p| p.output == *output);
    state.screencopy.pending = rest;
    for pending in gone {
        pending.frame.failed();
    }
}

impl GlobalDispatch<ZwlrScreencopyManagerV1, ()> for Skew {
    // Sandboxed clients capture through xdg-desktop-portal instead (see `security`).
    fn can_view(client: Client, _global_data: &()) -> bool {
        crate::security::is_unrestricted(&client)
    }

    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ZwlrScreencopyManagerV1>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<ZwlrScreencopyManagerV1, ()> for Skew {
    fn request(
        state: &mut Self,
        _client: &Client,
        _resource: &ZwlrScreencopyManagerV1,
        request: zwlr_screencopy_manager_v1::Request,
        _data: &(),
        _dhandle: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            zwlr_screencopy_manager_v1::Request::CaptureOutput {
                frame,
                overlay_cursor: _,
                output,
            } => {
                let output = Output::from_resource(&output);
                init_frame(state, frame, data_init, output, None);
            }
            zwlr_screencopy_manager_v1::Request::CaptureOutputRegion {
                frame,
                overlay_cursor: _,
                output,
                x,
                y,
                width,
                height,
            } => {
                let output = Output::from_resource(&output);
                let region = (width > 0 && height > 0)
                    .then(|| Rectangle::new((x, y).into(), (width, height).into()));
                init_frame(state, frame, data_init, output, region);
            }
            // Destroy is handled by the protocol machinery; the enum is non-exhaustive.
            _ => {}
        }
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, FrameData> for Skew {
    fn request(
        state: &mut Self,
        _client: &Client,
        resource: &ZwlrScreencopyFrameV1,
        request: zwlr_screencopy_frame_v1::Request,
        data: &FrameData,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            zwlr_screencopy_frame_v1::Request::Copy { buffer } => {
                copy(state, resource, data, buffer, false);
            }
            zwlr_screencopy_frame_v1::Request::CopyWithDamage { buffer } => {
                copy(state, resource, data, buffer, true);
            }
            zwlr_screencopy_frame_v1::Request::Destroy => {
                state.screencopy.pending.retain(|p| p.frame != *resource);
            }
            _ => {}
        }
    }
}

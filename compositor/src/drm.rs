//! DRM/KMS backend: runs the compositor directly on the GPU and input devices
//! of a VT, as a real session (started from a TTY or a display manager).
//!
//! Scope (M3): one GPU (the seat's primary GPU, or `SKEW_DRM_DEVICE`), every
//! connected monitor at its preferred mode, placed left to right; libinput
//! for keyboards and pointers; libseat for device access and VT switching
//! (Ctrl+Alt+F1..F12). Modelled on Smithay's anvil `udev.rs`, without
//! multi-GPU rendering, DRM leasing or dmabuf feedback.

use std::{
    cell::RefCell, collections::HashMap, error::Error, path::PathBuf, rc::Rc, time::Duration,
};

use smithay::{
    backend::{
        allocator::{
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
            Fourcc,
        },
        drm::{
            compositor::FrameFlags,
            exporter::gbm::GbmFramebufferExporter,
            output::{DrmOutput, DrmOutputManager, DrmOutputRenderElements},
            DrmDevice, DrmDeviceFd, DrmEvent, DrmNode,
        },
        egl::{EGLContext, EGLDisplay},
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::{
            element::surface::WaylandSurfaceRenderElement, gles::GlesRenderer, ImportDma,
            ImportMemWl,
        },
        session::{libseat::LibSeatSession, Event as SessionEvent, Session},
        udev::{all_gpus, primary_gpu, UdevBackend, UdevEvent},
    },
    desktop::{
        layer_map_for_output,
        space::{space_render_elements, SpaceRenderElements},
    },
    output::{Mode, Output, PhysicalProperties, Scale},
    reexports::{
        calloop::{
            timer::{TimeoutAction, Timer},
            EventLoop, LoopHandle,
        },
        drm::control::{connector, crtc, Device as _, ModeTypeFlags},
        input::Libinput,
        rustix::fs::OFlags,
    },
    render_elements,
    utils::DeviceFd,
};

use crate::{cursor::CursorRenderElement, state::Skew};

const BACKGROUND: [f32; 4] = [0.075, 0.08, 0.095, 1.0];
/// Scanout formats, preferred first (8-bit; 10-bit comes with HDR work).
const COLOR_FORMATS: [Fourcc; 2] = [Fourcc::Argb8888, Fourcc::Xrgb8888];

type Allocator = GbmAllocator<DrmDeviceFd>;
type Exporter = GbmFramebufferExporter<DrmDeviceFd>;
type Manager = DrmOutputManager<Allocator, Exporter, (), DrmDeviceFd>;
type Surface = DrmOutput<Allocator, Exporter, (), DrmDeviceFd>;

render_elements! {
    pub OutputElement<=GlesRenderer>;
    Cursor=CursorRenderElement<GlesRenderer>,
    Space=SpaceRenderElements<GlesRenderer, WaylandSurfaceRenderElement<GlesRenderer>>,
}

struct Head {
    connector: connector::Handle,
    output: Output,
    surface: Surface,
    /// A page flip is queued; the next frame waits for its vblank.
    flip_pending: bool,
    /// A redraw timer is armed (used when a frame had no damage).
    timer_pending: bool,
}

pub struct Backend {
    session: LibSeatSession,
    node: DrmNode,
    renderer: GlesRenderer,
    manager: Manager,
    heads: HashMap<crtc::Handle, Head>,
    handle: LoopHandle<'static, Skew>,
}

pub type Shared = Rc<RefCell<Backend>>;

pub fn init(
    event_loop: &mut EventLoop<'static, Skew>,
    state: &mut Skew,
) -> Result<(), Box<dyn Error>> {
    let (mut session, notifier) =
        LibSeatSession::new().map_err(|e| format!("cannot start a seat session (libseat): {e}"))?;
    let seat = session.seat();

    let path: PathBuf = std::env::var_os("SKEW_DRM_DEVICE")
        .map(PathBuf::from)
        .or_else(|| primary_gpu(&seat).ok().flatten())
        .or_else(|| all_gpus(&seat).ok()?.into_iter().next())
        .ok_or("no GPU found")?;
    let node = DrmNode::from_path(&path)?;
    tracing::info!(?path, "using GPU");

    let fd = session.open(
        &path,
        OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK,
    )?;
    let fd = DrmDeviceFd::new(DeviceFd::from(fd));
    let (drm, drm_events) = DrmDevice::new(fd.clone(), true)?;
    let gbm = GbmDevice::new(fd)?;
    // SAFETY: the GBM device outlives the display (both live in `Backend`).
    let display = unsafe { EGLDisplay::new(gbm.clone())? };
    let context = EGLContext::new(&display)?;
    // SAFETY: the context is current only on this thread.
    let renderer = unsafe { GlesRenderer::new(context)? };
    state.shm_state.update_formats(renderer.shm_formats());
    let render_formats = renderer.dmabuf_formats();

    let manager = DrmOutputManager::new(
        drm,
        GbmAllocator::new(
            gbm.clone(),
            GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
        ),
        GbmFramebufferExporter::new(gbm.clone(), Some(node)),
        Some(gbm),
        COLOR_FORMATS,
        render_formats,
    );

    // Input: libinput through the seat session, so devices are opened with
    // the session's rights and released on VT switch.
    let mut libinput =
        Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.clone().into());
    libinput
        .udev_assign_seat(&seat)
        .map_err(|()| "libinput: cannot assign seat")?;
    state.session = Some(session.clone());

    let backend: Shared = Rc::new(RefCell::new(Backend {
        session,
        node,
        renderer,
        manager,
        heads: HashMap::new(),
        handle: event_loop.handle(),
    }));
    let handle = event_loop.handle();

    handle.insert_source(
        LibinputInputBackend::new(libinput.clone()),
        |event, _, state| state.process_input_event(event),
    )?;

    let b = backend.clone();
    handle.insert_source(drm_events, move |event, _, state| match event {
        DrmEvent::VBlank(crtc) => {
            let mut b = b.borrow_mut();
            if let Some(head) = b.heads.get_mut(&crtc) {
                if let Err(err) = head.surface.frame_submitted() {
                    tracing::warn!(?err, "frame_submitted failed");
                }
                head.flip_pending = false;
            }
            render(state, &mut b, crtc);
        }
        DrmEvent::Error(err) => tracing::error!(?err, "DRM error"),
    })?;

    let b = backend.clone();
    handle.insert_source(notifier, move |event, _, state| match event {
        SessionEvent::PauseSession => {
            tracing::info!("session paused (VT switched away)");
            libinput.suspend();
            b.borrow_mut().manager.pause();
        }
        SessionEvent::ActivateSession => {
            tracing::info!("session active");
            if let Err(err) = libinput.resume() {
                tracing::error!(?err, "libinput resume failed");
            }
            let mut b = b.borrow_mut();
            if let Err(err) = b.manager.activate(false) {
                tracing::error!(?err, "DRM activate failed");
            }
            let crtcs: Vec<_> = b.heads.keys().copied().collect();
            for crtc in crtcs {
                if let Some(head) = b.heads.get_mut(&crtc) {
                    head.flip_pending = false;
                }
                render(state, &mut b, crtc);
            }
        }
    })?;

    // Monitor hotplug: the kernel reports a "changed" event on the card.
    let udev = UdevBackend::new(&seat)?;
    let b = backend.clone();
    handle.insert_source(udev, move |event, _, state| {
        if let UdevEvent::Changed { device_id } = event {
            if b.borrow().node.dev_id() == device_id {
                scan_connectors(state, &mut b.borrow_mut());
            }
        }
    })?;

    state.drm = Some(backend.clone());
    scan_connectors(state, &mut backend.borrow_mut());
    if backend.borrow().heads.is_empty() {
        return Err("no connected monitor found".into());
    }
    Ok(())
}

impl Skew {
    /// Redraw timer callback (see `render`).
    fn drm_redraw(&mut self, crtc: crtc::Handle) {
        let Some(backend) = self.drm.clone() else {
            return;
        };
        let mut b = backend.borrow_mut();
        if let Some(head) = b.heads.get_mut(&crtc) {
            head.timer_pending = false;
        }
        render(self, &mut b, crtc);
    }
}

/// Connected connectors, each with a CRTC that can drive it and is not yet
/// used by another connector in this scan or by an existing head.
fn connected_heads(b: &Backend) -> Vec<(connector::Info, crtc::Handle)> {
    let dev = b.manager.device();
    let Ok(res) = dev.resource_handles() else {
        return Vec::new();
    };
    let mut taken: Vec<crtc::Handle> = b.heads.keys().copied().collect();
    let mut out = Vec::new();
    for &conn in res.connectors() {
        let Ok(info) = dev.get_connector(conn, false) else {
            continue;
        };
        if info.state() != connector::State::Connected {
            continue;
        }
        // Already driven: keep its CRTC.
        if let Some((&crtc, _)) = b.heads.iter().find(|(_, h)| h.connector == conn) {
            out.push((info, crtc));
            continue;
        }
        let crtc = info
            .encoders()
            .iter()
            .filter_map(|&e| dev.get_encoder(e).ok())
            .flat_map(|enc| res.filter_crtcs(enc.possible_crtcs()))
            .find(|c| !taken.contains(c));
        if let Some(crtc) = crtc {
            taken.push(crtc);
            out.push((info, crtc));
        }
    }
    out
}

fn scan_connectors(state: &mut Skew, b: &mut Backend) {
    let connected = connected_heads(b);
    let gone: Vec<crtc::Handle> = b
        .heads
        .iter()
        .filter(|(_, h)| !connected.iter().any(|(i, _)| i.handle() == h.connector))
        .map(|(&c, _)| c)
        .collect();
    for crtc in gone {
        if let Some(head) = b.heads.remove(&crtc) {
            tracing::info!(name = %head.output.name(), "monitor disconnected");
            state.space.unmap_output(&head.output);
        }
    }
    for (info, crtc) in connected {
        if !b.heads.contains_key(&crtc) {
            connect(state, b, info, crtc);
        }
    }
    // Re-pack outputs left to right and re-arrange windows.
    let scale = state.config.scale;
    state.set_output_scale(scale);
    state.apply_layout();
}

fn connect(state: &mut Skew, b: &mut Backend, info: connector::Info, crtc: crtc::Handle) {
    let name = format!("{}-{}", info.interface().as_str(), info.interface_id());
    let Some(&drm_mode) = info
        .modes()
        .iter()
        .find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED))
        .or_else(|| info.modes().first())
    else {
        tracing::warn!(%name, "connector has no modes");
        return;
    };
    let (mm_w, mm_h) = info.size().unwrap_or((0, 0));
    let output = Output::new(
        name.clone(),
        PhysicalProperties {
            size: (mm_w as i32, mm_h as i32).into(),
            subpixel: info.subpixel().into(),
            make: "Unknown".into(),
            model: "Unknown".into(),
        },
    );
    let mode = Mode::from(drm_mode);
    let x = state
        .space
        .outputs()
        .filter_map(|o| state.space.output_geometry(o))
        .map(|g| g.loc.x + g.size.w)
        .max()
        .unwrap_or(0);
    output.create_global::<Skew>(&state.display_handle);
    output.set_preferred(mode);
    output.change_current_state(
        Some(mode),
        None,
        Some(Scale::Fractional(state.config.scale)),
        Some((x, 0).into()),
    );
    state.space.map_output(&output, (x, 0));

    let surface = match b.manager.initialize_output::<_, OutputElement>(
        crtc,
        drm_mode,
        &[info.handle()],
        &output,
        None,
        &mut b.renderer,
        &DrmOutputRenderElements::default(),
    ) {
        Ok(surface) => surface,
        Err(err) => {
            tracing::warn!(%name, ?err, "cannot drive monitor");
            state.space.unmap_output(&output);
            return;
        }
    };
    tracing::info!(%name, w = mode.size.w, h = mode.size.h, refresh = mode.refresh, "monitor connected");
    b.heads.insert(
        crtc,
        Head {
            connector: info.handle(),
            output,
            surface,
            flip_pending: false,
            timer_pending: false,
        },
    );
    render(state, b, crtc);
}

/// Draw one frame on `crtc` if no flip is pending, then let clients draw.
fn render(state: &mut Skew, b: &mut Backend, crtc: crtc::Handle) {
    let Some(head) = b.heads.get_mut(&crtc) else {
        return;
    };
    if head.flip_pending || !b.session.is_active() {
        return;
    }
    let output = head.output.clone();
    let Some(geo) = state.space.output_geometry(&output) else {
        return;
    };
    let scale = output.current_scale().fractional_scale();
    let elapsed = state.start_time.elapsed();

    let mut elements: Vec<OutputElement> = Vec::new();
    let pointer = state
        .seat
        .get_pointer()
        .expect("seat has pointer")
        .current_location();
    if geo.to_f64().contains(pointer) {
        elements.extend(
            state
                .cursor
                .elements(&mut b.renderer, pointer - geo.loc.to_f64(), scale, elapsed)
                .into_iter()
                .map(OutputElement::Cursor),
        );
    }
    match space_render_elements(&mut b.renderer, [&state.space], &output, 1.0) {
        Ok(space) => elements.extend(space.into_iter().map(OutputElement::Space)),
        Err(err) => tracing::warn!(?err, "no space elements"),
    }

    let queued =
        match head
            .surface
            .render_frame(&mut b.renderer, &elements, BACKGROUND, FrameFlags::DEFAULT)
        {
            Ok(result) if !result.is_empty => match head.surface.queue_frame(()) {
                Ok(()) => true,
                Err(err) => {
                    tracing::warn!(?err, "queue_frame failed");
                    false
                }
            },
            Ok(_) => false,
            Err(err) => {
                tracing::warn!(?err, "render failed");
                false
            }
        };
    head.flip_pending = queued;

    // Nothing changed on screen: no flip, so no vblank will wake us. Poll
    // again after one refresh period so clients keep getting frame callbacks.
    if !queued && !head.timer_pending {
        head.timer_pending = true;
        let period = Duration::from_micros(
            1_000_000_000 / output.current_mode().map_or(60_000, |m| m.refresh.max(1)) as u64,
        );
        let backend_handle = b.handle.clone();
        let _ = backend_handle.insert_source(Timer::from_duration(period), move |_, _, state| {
            state.drm_redraw(crtc);
            TimeoutAction::Drop
        });
    }

    for window in state.space.elements() {
        if state.space.outputs_for_element(window).contains(&output) {
            window.send_frame(&output, elapsed, Some(Duration::ZERO), |_, _| {
                Some(output.clone())
            });
        }
    }
    for layer in layer_map_for_output(&output).layers() {
        layer.send_frame(&output, elapsed, Some(Duration::ZERO), |_, _| {
            Some(output.clone())
        });
    }
    state.cursor.send_frames(&output, elapsed);
    state.space.refresh();
    state.sync_surface_scales();
    state.popups.cleanup();
    let _ = state.display_handle.flush_clients();
}

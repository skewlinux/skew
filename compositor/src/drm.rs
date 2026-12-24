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
        renderer::{gles::GlesRenderer, ImportDma, ImportMemWl},
        session::{libseat::LibSeatSession, Event as SessionEvent, Session},
        udev::{all_gpus, primary_gpu, UdevBackend, UdevEvent},
    },
    desktop::layer_map_for_output,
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
    utils::DeviceFd,
};

use crate::{
    displays,
    render::{output_elements, OutputElement},
    state::Skew,
};

/// Scanout formats, preferred first (8-bit; 10-bit comes with HDR work).
const COLOR_FORMATS: [Fourcc; 2] = [Fourcc::Argb8888, Fourcc::Xrgb8888];

type Allocator = GbmAllocator<DrmDeviceFd>;
type Exporter = GbmFramebufferExporter<DrmDeviceFd>;
type Manager = DrmOutputManager<Allocator, Exporter, (), DrmDeviceFd>;
type Surface = DrmOutput<Allocator, Exporter, (), DrmDeviceFd>;

struct Head {
    connector: connector::Handle,
    output: Output,
    /// The wl_output global, removed when the monitor goes away.
    global: smithay::reexports::wayland_server::backend::GlobalId,
    /// The mode the CRTC was set up with.
    mode: smithay::reexports::drm::control::Mode,
    surface: Surface,
    /// A page flip is queued; the next frame waits for its vblank.
    flip_pending: bool,
    /// A redraw timer is armed (used when a frame had no damage).
    timer_pending: bool,
    /// What was on screen last frame (see `Backend::full_repaint`).
    last_scene: Vec<SceneEntry>,
}

/// One element as drawn: identity, content version, place and opacity.
type SceneEntry = (
    smithay::backend::renderer::element::Id,
    smithay::backend::renderer::utils::CommitCounter,
    smithay::utils::Rectangle<i32, smithay::utils::Physical>,
    u32,
);

pub struct Backend {
    session: LibSeatSession,
    /// Connected libinput devices, so mouse/touchpad settings can be applied
    /// again when the config changes (see `apply_pointer_config`).
    input_devices: Vec<smithay::reexports::input::Device>,
    /// What `render_frame` may put on display planes directly (see `frame_flags`).
    frame_flags: FrameFlags,
    /// Repaint the whole frame whenever anything on screen changed, instead
    /// of only the damaged parts of the reused buffer (see `full_repaint`).
    /// An unchanged screen still renders nothing.
    full_repaint: bool,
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
    let driver = smithay::reexports::drm::Device::get_driver(&fd)
        .map(|d| d.name().to_string_lossy().into_owned())
        .unwrap_or_default();
    let virtual_gpu = VIRTUAL_GPU_DRIVERS.contains(&driver.as_str());
    let frame_flags = frame_flags(
        virtual_gpu,
        std::env::var("SKEW_DRM_SCANOUT").ok().as_deref(),
    );
    let full_repaint = full_repaint(
        virtual_gpu,
        std::env::var("SKEW_DRM_FULL_REPAINT").ok().as_deref(),
    );
    tracing::info!(%driver, scanout = !frame_flags.is_empty(), full_repaint, "DRM driver");
    let (drm, drm_events) = DrmDevice::new(fd.clone(), true)?;
    let gbm = GbmDevice::new(fd)?;
    // SAFETY: the GBM device outlives the display (both live in `Backend`).
    let display = unsafe { EGLDisplay::new(gbm.clone())? };
    let context = EGLContext::new(&display)?;
    // SAFETY: the context is current only on this thread.
    let renderer = unsafe { GlesRenderer::new(context)? };
    state.shm_state.update_formats(renderer.shm_formats());
    state.screencopy.enabled = true;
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
        input_devices: Vec::new(),
        frame_flags,
        full_repaint,
        node,
        renderer,
        manager,
        heads: HashMap::new(),
        handle: event_loop.handle(),
    }));
    let handle = event_loop.handle();

    let devices = backend.clone();
    handle.insert_source(
        LibinputInputBackend::new(libinput.clone()),
        move |event, _, state| {
            match &event {
                smithay::backend::input::InputEvent::DeviceAdded { device } => {
                    let mut device = device.clone();
                    apply_to_device(&mut device, &state.config.pointer);
                    devices.borrow_mut().input_devices.push(device);
                }
                smithay::backend::input::InputEvent::DeviceRemoved { device } => {
                    devices.borrow_mut().input_devices.retain(|d| d != device);
                }
                _ => {}
            }
            state.process_input_event(event)
        },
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

/// Virtual GPUs of VMs (VMware, VirtualBox, QEMU/UTM). They emulate display
/// planes and present by copying buffers out asynchronously: direct scanout
/// flickered and partial repaints left stale blocks there (seen on VMware).
const VIRTUAL_GPU_DRIVERS: [&str; 6] = [
    "vmwgfx",
    "virtio_gpu",
    "qxl",
    "bochs-drm",
    "cirrus",
    "vboxvideo",
];

/// Direct scanout (client buffers straight on display planes) on real GPUs,
/// none on virtual ones. `SKEW_DRM_SCANOUT=on|off` overrides either way.
fn frame_flags(virtual_gpu: bool, env: Option<&str>) -> FrameFlags {
    let on = match env {
        Some("on" | "1" | "true") => true,
        Some("off" | "0" | "false") => false,
        _ => !virtual_gpu,
    };
    if on {
        FrameFlags::DEFAULT
    } else {
        FrameFlags::empty()
    }
}

/// Full repaint on change (see `Backend::full_repaint`) on virtual GPUs only;
/// real ones keep partial repaints. `SKEW_DRM_FULL_REPAINT=on|off` overrides.
fn full_repaint(virtual_gpu: bool, env: Option<&str>) -> bool {
    match env {
        Some("on" | "1" | "true") => true,
        Some("off" | "0" | "false") => false,
        _ => virtual_gpu,
    }
}

/// Switches to `settings` live: monitors that are now off, or whose mode
/// changed, are released and set up again by the connector scan. Fails, changing
/// nothing, if every connected monitor would be off.
pub fn apply_displays(state: &mut Skew, settings: displays::Settings) -> Result<(), String> {
    let Some(backend) = state.drm.clone() else {
        state.displays = settings;
        let scale = state.config.scale;
        state.set_output_scale(scale);
        state.apply_layout();
        return Ok(());
    };
    let mut b = backend.borrow_mut();
    let infos = connected_infos(&b);
    if !infos.is_empty()
        && infos
            .iter()
            .all(|i| settings.get(&connector_name(i)).is_some_and(|o| !o.enabled))
    {
        return Err("at least one display must stay on".into());
    }
    if let Some(name) = infos.iter().map(connector_name).find(|n| {
        settings.get(n).and_then(|o| o.mode).is_some_and(|spec| {
            let info = infos
                .iter()
                .find(|i| &connector_name(i) == n)
                .expect("listed");
            !info.modes().iter().any(|m| {
                let mm = Mode::from(*m);
                spec.matches(mm.size.w, mm.size.h, mm.refresh)
            })
        })
    }) {
        return Err(format!("{name} does not offer that mode"));
    }
    state.displays = settings;
    let stale: Vec<crtc::Handle> = b
        .heads
        .iter()
        .filter(|(_, h)| {
            infos
                .iter()
                .find(|i| i.handle() == h.connector)
                .is_some_and(|info| {
                    let name = connector_name(info);
                    disabled(&state.displays, &infos, &name)
                        || wanted_mode(info, state.displays.get(&name)) != Some(h.mode)
                })
        })
        .map(|(&c, _)| c)
        .collect();
    for crtc in stale {
        if let Some(head) = b.heads.remove(&crtc) {
            drop_head(state, head);
        }
    }
    scan_connectors(state, &mut b);
    Ok(())
}

/// Every connected monitor for the Displays page: name, whether it is on,
/// its modes, and its current mode, scale and position.
pub fn outputs_json(state: &Skew) -> serde_json::Value {
    use serde_json::json;
    let describe = |name: String, enabled: bool, modes: Vec<serde_json::Value>, mm: (u32, u32)| {
        let output = state.space.outputs().find(|o| o.name() == name);
        let geo = output.and_then(|o| state.space.output_geometry(o));
        let current = output.and_then(|o| o.current_mode());
        json!({
            "name": name,
            "label": displays::label(&name),
            "enabled": enabled,
            "modes": modes,
            "current": current.map(|m| json!({ "width": m.size.w, "height": m.size.h, "refresh": m.refresh })),
            "scale": output.map_or(state.config.scale, |o| o.current_scale().fractional_scale()),
            "x": geo.map_or(0, |g| g.loc.x),
            "y": geo.map_or(0, |g| g.loc.y),
            "width_mm": mm.0,
            "height_mm": mm.1,
        })
    };
    let Some(backend) = state.drm.clone() else {
        let list: Vec<_> = state
            .space
            .outputs()
            .map(|o| {
                let modes = o.current_mode().map(|m| json!({ "width": m.size.w, "height": m.size.h, "refresh": m.refresh, "preferred": true }));
                describe(o.name(), true, modes.into_iter().collect(), (0, 0))
            })
            .collect();
        return json!({ "ok": true, "outputs": list, "trial": state.displays_trial.is_some() });
    };
    let b = backend.borrow();
    let infos = connected_infos(&b);
    let list: Vec<_> = infos
        .iter()
        .map(|info| {
            let name = connector_name(info);
            let mut seen = Vec::new();
            let modes: Vec<_> = info
                .modes()
                .iter()
                .filter_map(|m| {
                    let mm = Mode::from(*m);
                    let key = (mm.size.w, mm.size.h, (mm.refresh + 500) / 1000);
                    if seen.contains(&key) {
                        return None;
                    }
                    seen.push(key);
                    Some(
                        json!({ "width": mm.size.w, "height": mm.size.h, "refresh": mm.refresh,
                                 "preferred": m.mode_type().contains(ModeTypeFlags::PREFERRED) }),
                    )
                })
                .collect();
            let enabled = !disabled(&state.displays, &infos, &name);
            describe(name, enabled, modes, info.size().unwrap_or((0, 0)))
        })
        .collect();
    json!({ "ok": true, "outputs": list, "trial": state.displays_trial.is_some() })
}

/// Applies mouse/touchpad settings to one libinput device. Touchpads are the
/// devices with tapping; each option is set only where the device has it, and
/// a device refusing a value is logged, not fatal.
fn apply_to_device(
    device: &mut smithay::reexports::input::Device,
    p: &crate::config::PointerConfig,
) {
    use smithay::reexports::input::DeviceCapability;
    if !device.has_capability(DeviceCapability::Pointer) {
        return;
    }
    let touchpad = device.config_tap_finger_count() > 0;
    let (speed, natural) = if touchpad {
        (p.touchpad_speed, p.touchpad_natural_scroll)
    } else {
        (p.mouse_speed, p.mouse_natural_scroll)
    };
    let name = device.name().to_string();
    if device.config_accel_is_available() {
        if let Err(e) = device.config_accel_set_speed(speed) {
            tracing::warn!(%name, ?e, "pointer speed not applied");
        }
    }
    if device.config_scroll_has_natural_scroll() {
        let _ = device.config_scroll_set_natural_scroll_enabled(natural);
    }
    if touchpad {
        let _ = device.config_tap_set_enabled(p.tap_to_click);
        if device.config_dwt_is_available() {
            let _ = device.config_dwt_set_enabled(p.disable_while_typing);
        }
    }
    tracing::info!(%name, touchpad, speed, natural, "pointer settings applied");
}

/// Applies the current mouse/touchpad settings to every connected device
/// (after a config reload). No-op on the nested and headless backends.
pub fn apply_pointer_config(state: &mut Skew) {
    let Some(backend) = state.drm.clone() else {
        return;
    };
    let pointer = state.config.pointer;
    for device in backend.borrow_mut().input_devices.iter_mut() {
        apply_to_device(device, &pointer);
    }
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
/// Connector name as clients and displays.toml see it, e.g. "HDMI-A-1".
fn connector_name(info: &connector::Info) -> String {
    format!("{}-{}", info.interface().as_str(), info.interface_id())
}

/// Every connected connector, enabled or not.
fn connected_infos(b: &Backend) -> Vec<connector::Info> {
    let dev = b.manager.device();
    let Ok(res) = dev.resource_handles() else {
        return Vec::new();
    };
    res.connectors()
        .iter()
        .filter_map(|&c| dev.get_connector(c, false).ok())
        .filter(|i| i.state() == connector::State::Connected)
        .collect()
}

/// Whether `name` is switched off in `settings`. Ignored when that would
/// leave no monitor on: a black screen cannot be fixed from the desktop.
fn disabled(settings: &displays::Settings, infos: &[connector::Info], name: &str) -> bool {
    let off = |n: &str| settings.get(n).is_some_and(|o| !o.enabled);
    off(name) && infos.iter().any(|i| !off(&connector_name(i)))
}

/// The mode to drive: the saved one if the monitor offers it, else its
/// preferred mode, else its first.
fn wanted_mode(
    info: &connector::Info,
    saved: Option<&displays::OutputSettings>,
) -> Option<smithay::reexports::drm::control::Mode> {
    let modes = info.modes();
    saved
        .and_then(|o| o.mode)
        .and_then(|spec| {
            modes
                .iter()
                .filter(|m| {
                    let mm = Mode::from(**m);
                    spec.matches(mm.size.w, mm.size.h, mm.refresh)
                })
                .min_by_key(|m| (Mode::from(**m).refresh - spec.refresh).abs())
        })
        .or_else(|| {
            modes
                .iter()
                .find(|m| m.mode_type().contains(ModeTypeFlags::PREFERRED))
        })
        .or_else(|| modes.first())
        .copied()
}

fn connected_heads(state: &Skew, b: &Backend) -> Vec<(connector::Info, crtc::Handle)> {
    let dev = b.manager.device();
    let Ok(res) = dev.resource_handles() else {
        return Vec::new();
    };
    let infos = connected_infos(b);
    let mut taken: Vec<crtc::Handle> = b.heads.keys().copied().collect();
    let mut out = Vec::new();
    for info in infos.iter().cloned() {
        let conn = info.handle();
        if disabled(&state.displays, &infos, &connector_name(&info)) {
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
    let connected = connected_heads(state, b);
    let gone: Vec<crtc::Handle> = b
        .heads
        .iter()
        .filter(|(_, h)| !connected.iter().any(|(i, _)| i.handle() == h.connector))
        .map(|(&c, _)| c)
        .collect();
    for crtc in gone {
        if let Some(head) = b.heads.remove(&crtc) {
            tracing::info!(name = %head.output.name(), "monitor disconnected or switched off");
            drop_head(state, head);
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

fn drop_head(state: &mut Skew, head: Head) {
    state.space.unmap_output(&head.output);
    crate::screencopy::fail_output(state, &head.output);
    state.display_handle.remove_global::<Skew>(head.global);
}

fn connect(state: &mut Skew, b: &mut Backend, info: connector::Info, crtc: crtc::Handle) {
    let name = connector_name(&info);
    let Some(drm_mode) = wanted_mode(&info, state.displays.get(&name)) else {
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
    let global = output.create_global::<Skew>(&state.display_handle);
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
            state.display_handle.remove_global::<Skew>(global);
            return;
        }
    };
    tracing::info!(%name, w = mode.size.w, h = mode.size.h, refresh = mode.refresh, "monitor connected");
    b.heads.insert(
        crtc,
        Head {
            connector: info.handle(),
            output,
            global,
            mode: drm_mode,
            surface,
            flip_pending: false,
            timer_pending: false,
            last_scene: Vec::new(),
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
    if state.space.output_geometry(&output).is_none() {
        return;
    }
    let elapsed = state.start_time.elapsed();
    let elements = output_elements(state, &mut b.renderer, &output);

    let background = state.theme.background();
    if b.full_repaint {
        use smithay::backend::renderer::element::Element;
        let scale = output.current_scale().fractional_scale().into();
        let scene: Vec<SceneEntry> = elements
            .iter()
            .map(|e| {
                (
                    e.id().clone(),
                    e.current_commit(),
                    e.geometry(scale),
                    e.alpha().to_bits(),
                )
            })
            .collect();
        if scene != head.last_scene {
            // Buffer ages to zero (buffers kept): the next render redraws every
            // pixel. Not reset_buffers(), which frees them and allocates new
            // framebuffers on every change.
            head.surface.with_compositor(|c| c.reset_buffer_ages());
            head.last_scene = scene;
        }
    }
    let queued =
        match head
            .surface
            .render_frame(&mut b.renderer, &elements, background, b.frame_flags)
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
    // Copies queued by screencopy clients are served from this frame's elements.
    crate::screencopy::render_pending(state, &mut b.renderer, &output, &elements);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vm_only_drm_protections() {
        assert_eq!(frame_flags(true, None), FrameFlags::empty());
        assert_eq!(frame_flags(false, None), FrameFlags::DEFAULT);
        assert_eq!(frame_flags(true, Some("on")), FrameFlags::DEFAULT);
        assert_eq!(frame_flags(false, Some("off")), FrameFlags::empty());
        assert!(full_repaint(true, None));
        assert!(!full_repaint(false, None));
        assert!(full_repaint(false, Some("on")));
    }
}

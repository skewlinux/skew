use std::{ffi::OsString, sync::Arc, time::Instant};

use smithay::{
    desktop::{PopupManager, Space, Window, WindowSurfaceType},
    input::{keyboard::XkbConfig, Seat, SeatState},
    reexports::{
        calloop::{
            generic::Generic, EventLoop, Interest, LoopHandle, LoopSignal, Mode, PostAction,
        },
        wayland_server::{
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
            Display, DisplayHandle,
        },
    },
    utils::{IsAlive, Logical, Point, Rectangle, SERIAL_COUNTER},
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        cursor_shape::CursorShapeManagerState,
        fractional_scale::FractionalScaleManagerState,
        output::OutputManagerState,
        security_context::{SecurityContext, SecurityContextState},
        selection::{data_device::DataDeviceState, primary_selection::PrimarySelectionState},
        shell::{
            wlr_layer::WlrLayerShellState,
            xdg::{decoration::XdgDecorationState, XdgShellState},
        },
        shm::ShmState,
        socket::ListeningSocketSource,
        viewporter::ViewporterState,
        xwayland_shell::XWaylandShellState,
    },
    xwayland::X11Wm,
};

use crate::{
    config::{self, CliArgs, Config},
    cursor::CursorState,
    focus::KeyboardFocusTarget,
    keymap::Keymap,
    layout::{DesktopMode, Direction, LayoutKind, Rect},
    window::WindowExt,
    workspace::{Placement, Workspace},
};

pub const WORKSPACE_COUNT: usize = 10;

/// Something the user asked the compositor to do, from a key binding or IPC.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Spawn(String),
    /// Spawn the configured terminal.
    SpawnTerminal,
    /// Spawn the configured browser.
    SpawnBrowser,
    /// Spawn the configured launcher (or toggle Skew Shell search if default).
    SpawnLauncher,
    /// Toggle Skew Shell search overlay (falls back to configured launcher).
    ToggleSearch,
    /// Toggle Skew Shell system menu (Super+Esc).
    ToggleSystemMenu,
    /// Switch desktop mode (classic, modern, tiling).
    SetMode(DesktopMode),
    /// `None` toggles between floating and tiling.
    SetLayout(Option<LayoutKind>),
    ToggleFloating,
    /// Maximize or restore the focused floating window (the title bar's
    /// maximize button); tiled windows are left alone.
    ToggleMaximize,
    FocusStep(isize),
    SwapStep(isize),
    FocusDir(Direction),
    SwapDir(Direction),
    MasterRatio(f32),
    /// 1-based workspace number.
    Workspace(usize),
    /// Next/previous workspace, wrapping.
    WorkspaceRelative(isize),
    /// The workspace that was active before the current one.
    WorkspaceBack,
    MoveToWorkspace(usize),
    Close,
    ReloadConfig,
    Quit,
}

pub struct Skew {
    pub start_time: Instant,
    pub socket_name: OsString,
    pub display_handle: DisplayHandle,
    pub loop_handle: LoopHandle<'static, Skew>,
    pub loop_signal: LoopSignal,
    pub config: Config,
    pub cli: CliArgs,
    pub keymap: Keymap,
    /// Last config load error; the previous good config stays active.
    pub config_error: Option<String>,
    /// (path, mtime) of the loaded file, polled for live reload.
    pub config_stamp: Option<(std::path::PathBuf, std::time::SystemTime)>,
    /// Active Forma theme (colours, roundness, motion).
    pub theme: crate::theme::ThemeState,
    /// Active desktop mode (classic, modern, tiling).
    pub mode: DesktopMode,
    /// Private `skew-shell-v1` protocol state.
    pub shell: crate::skew_shell::ShellState,
    /// wlr-screencopy frames waiting for their output to be rendered.
    pub screencopy: crate::screencopy::ScreencopyState,

    pub space: Space<Window>,
    pub popups: PopupManager,
    pub workspaces: Vec<Workspace<Window>>,
    /// Workspace with keyboard focus: the one shown on the focused output.
    pub active: usize,
    /// Which workspace each output shows, by output name (see `sync_outputs`).
    pub visible: Vec<(String, usize)>,
    pub previous_active: usize,
    /// Target geometry from the last arrange (reported over IPC).
    pub targets: Vec<(Window, Rect)>,
    /// Borders around tiled windows (drawn by the backends).
    pub borders: crate::border::Borders,
    /// Title bars of floating windows.
    pub decor: crate::decor::Decor,
    /// Maximized floating windows and the rectangle each had before.
    pub maximized: Vec<(Window, Rect)>,
    /// The cursor shows a title-bar icon set by the compositor.
    pub decor_cursor: bool,
    /// Springs moving tiled windows to their new place.
    pub anim: crate::anim::Animator,

    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub shm_state: ShmState,
    /// Held to keep the wl_output/xdg-output globals alive.
    #[allow(dead_code)]
    pub output_manager_state: OutputManagerState,
    /// Held to keep the wp_fractional_scale_manager and wp_viewporter globals alive.
    #[allow(dead_code)]
    pub fractional_scale_state: FractionalScaleManagerState,
    #[allow(dead_code)]
    pub viewporter_state: ViewporterState,
    /// Held to keep the wp_cursor_shape_manager global alive.
    #[allow(dead_code)]
    pub cursor_shape_state: CursorShapeManagerState,
    pub seat_state: SeatState<Skew>,
    pub data_device_state: DataDeviceState,
    pub primary_selection_state: PrimarySelectionState,
    pub seat: Seat<Self>,

    pub xwayland_shell_state: XWaylandShellState,
    pub xwm: Option<X11Wm>,
    /// X display number once Xwayland is ready (`DISPLAY=:N` for children).
    pub xdisplay: Option<u32>,
    /// Override-redirect X11 windows (menus, tooltips): placed by the client.
    pub override_redirect: Vec<Window>,
    /// Interactive resize in progress (or awaiting the client's final commit).
    pub resizing: Option<crate::interactive::Resizing>,

    pub layer_shell_state: WlrLayerShellState,
    /// Held to keep the `wp_security_context_manager_v1` global alive.
    #[allow(dead_code)]
    pub security_context_state: SecurityContextState,
    /// Held to keep the xdg-decoration global alive.
    #[allow(dead_code)]
    pub xdg_decoration_state: XdgDecorationState,
    /// Layer surface holding exclusive keyboard focus (launcher, lock screen).
    pub layer_focus: Option<WlSurface>,
    /// Pointer image: client cursor surfaces, the xcursor theme, or hidden.
    pub cursor: CursorState,
    /// Seat session (DRM backend only): device access and VT switching.
    pub session: Option<smithay::backend::session::libseat::LibSeatSession>,
    /// DRM backend state, reachable from timers and input handlers.
    pub drm: Option<crate::drm::Shared>,
    /// Per-monitor settings in effect (displays.toml, or a change on trial).
    pub displays: crate::displays::Settings,
    /// A Displays change on trial: the settings to go back to and the timer
    /// that does it unless the user keeps the change.
    pub displays_trial: Option<(
        crate::displays::Settings,
        smithay::reexports::calloop::RegistrationToken,
    )>,
}

impl Skew {
    pub fn new(
        event_loop: &mut EventLoop<'static, Self>,
        display: Display<Self>,
        cli: CliArgs,
        config: Config,
        keymap: Keymap,
        config_error: Option<String>,
    ) -> Self {
        let dh = display.handle();
        let compositor_state = CompositorState::new::<Self>(&dh);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);
        let fractional_scale_state = FractionalScaleManagerState::new::<Self>(&dh);
        let viewporter_state = ViewporterState::new::<Self>(&dh);
        let cursor_shape_state = CursorShapeManagerState::new::<Self>(&dh);
        let data_device_state = DataDeviceState::new::<Self>(&dh);
        let mut seat_state = SeatState::new();
        let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, "seat0");
        let kb = &config.keyboard;
        let xkb = xkb_config(&config);
        if seat
            .add_keyboard(xkb, kb.repeat_delay, kb.repeat_rate)
            .is_err()
        {
            tracing::warn!(layout = %kb.layout, "invalid keyboard layout; using default keymap");
            seat.add_keyboard(XkbConfig::default(), kb.repeat_delay, kb.repeat_rate)
                .expect("default xkb keymap must compile");
        }
        seat.add_pointer();

        let primary_selection_state = PrimarySelectionState::new::<Self>(&dh);
        let xwayland_shell_state = XWaylandShellState::new::<Self>(&dh);
        // Panels and overlays are the shell's; sandboxed apps never see the layer shell.
        let layer_shell_state =
            WlrLayerShellState::new_with_filter::<Self, _>(&dh, crate::security::is_unrestricted);
        let security_context_state =
            SecurityContextState::new::<Self, _>(&dh, crate::security::is_unrestricted);
        let xdg_decoration_state = XdgDecorationState::new::<Self>(&dh);
        let shell = crate::skew_shell::ShellState::init(&dh);
        let screencopy = crate::screencopy::ScreencopyState::init(&dh);
        let mode = config.mode;
        let socket_name = Self::init_wayland_listener(display, event_loop);
        let workspaces = (0..WORKSPACE_COUNT)
            .map(|_| {
                let mut ws = Workspace::default();
                ws.layout = config.default_layout;
                ws.tiling = config.tiling;
                ws
            })
            .collect();

        Self {
            start_time: Instant::now(),
            socket_name,
            display_handle: dh,
            loop_handle: event_loop.handle(),
            loop_signal: event_loop.get_signal(),
            config_stamp: config_stamp(&config),
            theme: crate::theme::ThemeState::load(),
            mode,
            shell,
            screencopy,
            config,
            cli,
            keymap,
            config_error,
            space: Space::default(),
            popups: PopupManager::default(),
            workspaces,
            active: 0,
            visible: Vec::new(),
            previous_active: 0,
            targets: Vec::new(),
            borders: Default::default(),
            decor: Default::default(),
            maximized: Vec::new(),
            decor_cursor: false,
            anim: Default::default(),
            compositor_state,
            xdg_shell_state,
            shm_state,
            output_manager_state,
            fractional_scale_state,
            cursor_shape_state,
            viewporter_state,
            seat_state,
            data_device_state,
            primary_selection_state,
            seat,
            xwayland_shell_state,
            xwm: None,
            xdisplay: None,
            override_redirect: Vec::new(),
            resizing: None,
            layer_shell_state,
            security_context_state,
            xdg_decoration_state,
            layer_focus: None,
            cursor: CursorState::new(),
            session: None,
            drm: None,
            displays: crate::displays::load(),
            displays_trial: None,
        }
    }

    fn init_wayland_listener(
        display: Display<Self>,
        event_loop: &mut EventLoop<'static, Self>,
    ) -> OsString {
        let listening_socket =
            ListeningSocketSource::new_auto().expect("no free wayland socket name");
        let socket_name = listening_socket.socket_name().to_os_string();
        let handle = event_loop.handle();
        handle
            .insert_source(listening_socket, |stream, _, state| {
                if let Err(err) = state
                    .display_handle
                    .insert_client(stream, Arc::new(ClientState::default()))
                {
                    tracing::warn!(?err, "failed to insert client");
                }
            })
            .expect("failed to init wayland listener");
        handle
            .insert_source(
                Generic::new(display, Interest::READ, Mode::Level),
                |_, display, state| {
                    // SAFETY: the display is owned by this source and never dropped while dispatching.
                    unsafe {
                        display
                            .get_mut()
                            .dispatch_clients(state)
                            .expect("wayland dispatch failed");
                    }
                    Ok(PostAction::Continue)
                },
            )
            .expect("failed to insert display source");
        socket_name
    }

    pub fn ws(&self) -> &Workspace<Window> {
        &self.workspaces[self.active]
    }

    pub fn ws_mut(&mut self) -> &mut Workspace<Window> {
        &mut self.workspaces[self.active]
    }

    pub fn workspace_of_surface(&self, surface: &WlSurface) -> Option<(usize, Window)> {
        self.workspaces.iter().enumerate().find_map(|(i, ws)| {
            ws.windows()
                .find(|w| w.has_surface(surface))
                .map(|w| (i, w.clone()))
        })
    }

    /// Output showing workspace `ws`, if any.
    pub fn output_of_workspace(&self, ws: usize) -> Option<smithay::output::Output> {
        let (name, _) = self.visible.iter().find(|(_, w)| *w == ws)?;
        self.space.outputs().find(|o| &o.name() == name).cloned()
    }

    pub fn is_visible(&self, ws: usize) -> bool {
        self.visible.iter().any(|(_, w)| *w == ws)
    }

    /// Usable area of the focused output (the one showing `active`).
    pub fn work_area(&self) -> Option<Rect> {
        let output = self
            .output_of_workspace(self.active)
            .or_else(|| self.space.outputs().next().cloned())?;
        self.layer_work_area(&output)
    }

    /// Give every output a workspace after outputs appear or disappear. The
    /// first output keeps `active`; new ones get the lowest free workspace.
    /// Windows of a workspace whose output vanished stay on that workspace,
    /// hidden until it is shown again.
    pub fn sync_outputs(&mut self) {
        let names: Vec<String> = self.space.outputs().map(|o| o.name()).collect();
        self.visible.retain(|(n, _)| names.contains(n));
        if !self.is_visible(self.active) && !names.is_empty() {
            // The focused workspace lost its output: show it on the first free one,
            // or replace the first output's workspace.
            match names
                .iter()
                .find(|n| !self.visible.iter().any(|(v, _)| v == *n))
            {
                Some(n) => self.visible.push((n.clone(), self.active)),
                None => self.visible[0].1 = self.active,
            }
        }
        for name in names {
            if !self.visible.iter().any(|(n, _)| *n == name) {
                if let Some(free) = (0..WORKSPACE_COUNT).find(|w| !self.is_visible(*w)) {
                    self.visible.push((name, free));
                }
            }
        }
        // Hide windows of workspaces no output shows any more.
        for (i, ws) in self.workspaces.iter().enumerate() {
            if !self.visible.iter().any(|(_, w)| *w == i) {
                for w in ws.windows() {
                    self.space.unmap_elem(w);
                }
            }
        }
    }

    /// Re-arrange every visible workspace on its output and push the result to
    /// clients and the space.
    pub fn apply_layout(&mut self) {
        if self.visible.len() != self.space.outputs().count() {
            self.sync_outputs();
        }
        let mut placements = Vec::new();
        for (name, ws) in self.visible.clone() {
            let Some(output) = self.space.outputs().find(|o| o.name() == name).cloned() else {
                continue;
            };
            if let Some(area) = self.layer_work_area(&output) {
                let mut arranged = self.workspaces[ws].arrange(area);
                // A new floating window's title bar must not start above
                // the work area (under a top bar or off screen).
                for p in arranged.iter_mut().filter(|p| !p.tiled) {
                    if let Some(bar) = self.bar_height(&p.window) {
                        let gap = self.config.tiling.outer_gap.max(0);
                        p.rect.y = p.rect.y.max(area.y + gap + bar);
                    }
                }
                placements.extend(arranged);
            }
        }

        // Keep the user's stacking order among floating windows: map them in
        // their current bottom-to-top order, unmapped ones last.
        let stack: Vec<Window> = self.space.elements().cloned().collect();
        let stack_pos = |p: &Placement<Window>| {
            stack
                .iter()
                .position(|w| w == &p.window)
                .unwrap_or(usize::MAX)
        };
        placements.sort_by_key(|p| (!p.tiled, if p.tiled { 0 } else { stack_pos(p) }));

        self.targets.clear();
        let bw = self.config.border_width;
        let mut framed = Vec::new();
        for mut p in placements {
            // Tiled windows give up `bw` on each side for the border, so
            // gaps look the same with or without one. Tiny tiles keep at
            // least 1px of window.
            if p.tiled && bw > 0 {
                let inset = bw.min((p.rect.w - 1) / 2).min((p.rect.h - 1) / 2).max(0);
                p.rect = Rect {
                    x: p.rect.x + inset,
                    y: p.rect.y + inset,
                    w: p.rect.w - 2 * inset,
                    h: p.rect.h - 2 * inset,
                };
                framed.push((p.window.clone(), p.rect));
            }
            p.window.configure_rect(p.rect, p.tiled);
            let target = Point::from((p.rect.x, p.rect.y));
            let pos = if p.tiled {
                let current = self.space.element_location(&p.window);
                self.anim
                    .place(&p.window, current, target, self.theme.theme.motion)
            } else {
                self.anim.stop_moving(&p.window);
                target
            };
            // The frame drawn around it follows the animated position.
            if let Some(f) = framed.last_mut().filter(|f| f.0 == p.window) {
                f.1.x = pos.x;
                f.1.y = pos.y;
            }
            // Space locations are in window-geometry coordinates: Smithay
            // subtracts the client's CSD/shadow offset itself when rendering.
            self.space.map_element(p.window.clone(), pos, false);
            self.targets.push((p.window, p.rect));
        }
        self.borders.set(bw, framed);
        self.update_focus();
    }

    /// Advance window animations; called once per frame before drawing.
    pub fn tick_animations(&mut self) {
        if !self.anim.is_animating() {
            return;
        }
        let space = &self.space;
        let moves = self
            .anim
            .tick(std::time::Instant::now(), |w| space.element_location(w));
        if moves.is_empty() {
            return;
        }
        // `map_element` raises what it moves; restore the stacking order by
        // raising everything else above it again, bottom to top. Animated
        // windows are tiled, which always sit below the rest.
        let stack: Vec<Window> = self.space.elements().cloned().collect();
        for (window, pos) in &moves {
            self.space.map_element(window.clone(), *pos, false);
            self.borders.move_to(window, *pos);
        }
        for w in stack.iter().filter(|w| !moves.iter().any(|(m, _)| m == *w)) {
            self.space.raise_element(w, false);
        }
    }

    /// Sync keyboard focus and activated state with the active workspace.
    pub fn update_focus(&mut self) {
        let focused = self.ws().focused().cloned();
        for w in self.ws().windows() {
            w.set_active(Some(w) == focused.as_ref());
        }
        if let Some(f) = &focused {
            if self.ws().is_floating(f) {
                self.space.raise_element(f, true);
            }
        }
        // An exclusive layer surface (launcher, lock screen) keeps keyboard focus.
        let layer = self.layer_focus.clone().filter(|s| s.alive());
        let target = match layer {
            Some(surface) => Some(KeyboardFocusTarget::Wayland(surface)),
            None => focused.and_then(|w| w.focus_target()),
        };
        let keyboard = self.seat.get_keyboard().expect("seat has keyboard");
        if let Some(KeyboardFocusTarget::X11(x11)) = &target {
            if let Some(xwm) = self.xwm.as_mut() {
                let _ = xwm.raise_window(x11);
            }
        }
        keyboard.set_focus(self, target, SERIAL_COUNTER.next_serial());
        self.sync_shell();
    }

    /// Switch the desktop mode (classic, modern, tiling) live at runtime.
    /// Clients keep running; floating geometry is remembered across switches.
    pub fn set_mode(&mut self, mode: DesktopMode) {
        let layout = mode.default_layout();
        self.mode = mode;
        // The shell also saves the mode through skew-settingsd; the config
        // reload that follows must not count it as another switch.
        self.config.mode = mode;
        self.config.default_layout = layout;
        // Tiling has no taskbar to bring a window back from.
        if mode == DesktopMode::Tiling {
            for i in 0..self.workspaces.len() {
                let hidden: Vec<Window> = self.workspaces[i]
                    .windows()
                    .filter(|w| self.workspaces[i].is_minimized(w))
                    .cloned()
                    .collect();
                for w in &hidden {
                    self.unhide(w);
                }
                self.workspaces[i].restore_all();
            }
        }
        for ws in &mut self.workspaces {
            ws.layout = layout;
            if layout == LayoutKind::Floating {
                let wins: Vec<_> = ws.windows().cloned().collect();
                for w in wins {
                    if ws.is_floating(&w) {
                        // Clear any per-window floating exception when returning to floating mode.
                        ws.clear_force_floating(&w);
                    }
                }
            }
        }
        self.apply_all_decorations();
        self.apply_layout();
    }

    /// Record the current on-screen geometry of a floating window.
    /// Title-bar height of `window` if it gets a compositor title bar: a
    /// floating window whose client takes server-side decorations (xdg) or
    /// asks the window manager for decorations (X11).
    pub fn bar_height(&self, window: &Window) -> Option<i32> {
        let floating = self
            .workspaces
            .iter()
            .any(|ws| ws.contains(window) && ws.is_floating(window));
        if !floating {
            return None;
        }
        let supported = if let Some(t) = window.toplevel() {
            smithay::wayland::compositor::with_states(t.wl_surface(), |s| {
                s.data_map
                    .get::<crate::handlers::ServerDecorated>()
                    .is_some()
            })
        } else {
            window.x11_surface().is_some_and(|x| !x.is_decorated())
        };
        supported.then_some(match self.mode {
            DesktopMode::Classic => crate::decor::BAR_FULL,
            DesktopMode::Modern | DesktopMode::Tiling => crate::decor::BAR_SLIM,
        })
    }

    /// Title bars have a minimize button (and clients may minimize
    /// themselves) in Classic and Modern, where a taskbar or dock can bring
    /// the window back; never in Tiling.
    pub fn can_minimize(&self) -> bool {
        self.mode != DesktopMode::Tiling
    }

    /// Hide `window` until it is restored from the shell.
    pub fn minimize_window(&mut self, window: &Window) {
        if !self.can_minimize() {
            return;
        }
        let Some(idx) = self.workspaces.iter().position(|ws| ws.contains(window)) else {
            return;
        };
        if !self.workspaces[idx].minimize(window) {
            return;
        }
        // Fades out like a closing window (a no-op with motion off).
        self.anim.close(window, self.theme.theme.motion);
        self.space.unmap_elem(window);
        self.targets.retain(|(w, _)| w != window);
        self.borders.forget(window);
        self.decor.clear_pointer_state(window);
        if self.resizing.as_ref().is_some_and(|r| &r.window == window) {
            self.resizing = None;
        }
        window.set_active(false);
        if let Some(x11) = window.x11_surface() {
            if let Err(err) = x11.set_suspended(true) {
                tracing::debug!(?err, "x11 suspend failed");
            }
        }
        if self.is_visible(idx) {
            self.apply_layout();
        } else {
            self.sync_shell();
        }
    }

    /// The window side of restoring; the workspace flag is the caller's.
    fn unhide(&mut self, window: &Window) {
        self.anim.appear(window, self.theme.theme.motion);
        if let Some(x11) = window.x11_surface() {
            if let Err(err) = x11.set_suspended(false) {
                tracing::debug!(?err, "x11 resume failed");
            }
        }
    }

    /// Bring a minimized window back and focus it on its workspace.
    pub fn restore_window(&mut self, window: &Window) {
        let Some(idx) = self.workspaces.iter().position(|ws| ws.contains(window)) else {
            return;
        };
        if !self.workspaces[idx].restore(window) {
            return;
        }
        self.unhide(window);
        if self.is_visible(idx) {
            self.apply_layout();
            if self.workspaces[idx].is_floating(window) {
                self.space.raise_element(window, true);
            }
        } else {
            self.sync_shell();
        }
    }

    /// The title-bar part under `pos`, honouring stacking: a window above
    /// covers the decorations of the windows below it.
    pub fn decor_under(&self, pos: Point<f64, Logical>) -> Option<(Window, crate::decor::Part)> {
        for window in self.space.elements().rev() {
            let Some(g) = self.space.element_geometry(window) else {
                continue;
            };
            let content = Rect::new(g.loc.x, g.loc.y, g.size.w, g.size.h);
            if let Some(bar) = self.bar_height(window) {
                let parts = crate::decor::Parts {
                    minimize: self.can_minimize(),
                    icon: false, // the icon is part of the title as far as hits go
                };
                let geo = crate::decor::geometry(content, bar, parts);
                if let Some(part) = crate::decor::hit(&geo, self.config.border_width, pos.x, pos.y)
                {
                    return Some((window.clone(), part));
                }
            }
            if self
                .space
                .element_under(pos)
                .is_some_and(|(w, _)| w == window)
            {
                return None;
            }
        }
        None
    }

    /// Maximize button / title double-click: fill the work area (bar
    /// included), or go back to the size and place it had before.
    pub fn toggle_maximize(&mut self, window: &Window) {
        if let Some(i) = self.maximized.iter().position(|(w, _)| w == window) {
            let (_, rect) = self.maximized.swap_remove(i);
            self.ws_mut().set_floating_rect(window, rect);
        } else {
            let (Some(g), Some(bar), Some(output)) = (
                self.space.element_geometry(window),
                self.bar_height(window),
                self.visible
                    .iter()
                    .find(|(_, ws)| *ws == self.active)
                    .and_then(|(name, _)| {
                        self.space.outputs().find(|o| &o.name() == name).cloned()
                    }),
            ) else {
                return;
            };
            let Some(area) = self.layer_work_area(&output) else {
                return;
            };
            self.maximized.push((
                window.clone(),
                Rect::new(g.loc.x, g.loc.y, g.size.w, g.size.h),
            ));
            let gap = self.config.tiling.outer_gap.max(0);
            let rect = Rect::new(
                area.x + gap,
                area.y + gap + bar,
                (area.w - 2 * gap).max(1),
                (area.h - 2 * gap - bar).max(1),
            );
            self.ws_mut().set_floating_rect(window, rect);
        }
        self.apply_layout();
    }

    /// Before a new toplevel's first configure: if it floats and its
    /// minimum size (set before its first commit) is larger than the rect
    /// the layout gave it, grow the rect (within the work area, title bar
    /// included) and re-apply the layout.
    pub fn fit_min_size(&mut self, window: &Window) {
        let Some(toplevel) = window.toplevel() else {
            return;
        };
        let min = smithay::wayland::compositor::with_states(toplevel.wl_surface(), |states| {
            states
                .cached_state
                .get::<smithay::wayland::shell::xdg::SurfaceCachedState>()
                .current()
                .min_size
        });
        if min.w <= 0 && min.h <= 0 {
            return;
        }
        let Some((ws, _)) = self.workspace_of_surface(toplevel.wl_surface()) else {
            return;
        };
        if !self.workspaces[ws].is_floating(window) {
            return;
        }
        let Some(rect) = self.targets.iter().find(|(w, _)| w == window).map(|t| t.1) else {
            return;
        };
        let Some(output) = self
            .visible
            .iter()
            .find(|(_, v)| *v == ws)
            .and_then(|(name, _)| self.space.outputs().find(|o| &o.name() == name).cloned())
        else {
            return;
        };
        let Some(area) = self.layer_work_area(&output) else {
            return;
        };
        let gap = self.config.tiling.outer_gap.max(0);
        let bar = self.bar_height(window).unwrap_or(0);
        let usable = Rect::new(
            area.x + gap,
            area.y + gap + bar,
            (area.w - 2 * gap).max(1),
            (area.h - 2 * gap - bar).max(1),
        );
        let fitted = crate::layout::fit_min_size(rect, (min.w, min.h), usable);
        if fitted != rect {
            self.workspaces[ws].set_floating_rect(window, fitted);
            self.apply_layout();
        }
    }

    pub fn remember_floating_geometry(&mut self, window: &Window) {
        let Some(g) = self.space.element_geometry(window) else {
            return;
        };
        let rect = Rect::new(g.loc.x, g.loc.y, g.size.w, g.size.h);
        if let Some(t) = self.targets.iter_mut().find(|(w, _)| w == window) {
            t.1 = rect;
        }
        self.ws_mut().set_floating_rect(window, rect);
    }

    pub fn add_window(&mut self, window: Window) {
        self.anim.appear(&window, self.theme.theme.motion);
        self.ws_mut().add(window);
        self.apply_layout();
    }

    pub fn remove_surface(&mut self, surface: &WlSurface) {
        if let Some((_, window)) = self.workspace_of_surface(surface) {
            self.remove_window(&window);
        }
    }

    pub fn remove_window(&mut self, window: &Window) {
        let Some(idx) = self.workspaces.iter().position(|ws| ws.contains(window)) else {
            return;
        };
        self.workspaces[idx].remove(window);
        self.space.unmap_elem(window);
        self.targets.retain(|(w, _)| w != window);
        self.borders.forget(window);
        self.decor.forget(window);
        self.maximized.retain(|(w, _)| w != window);
        self.anim.close(window, self.theme.theme.motion);
        if self.is_visible(idx) {
            self.apply_layout();
        } else {
            self.sync_shell();
        }
    }

    /// Show workspace `idx` on the focused output. If another output already
    /// shows it, focus moves to that output instead (Hyprland/i3 behaviour).
    pub fn switch_workspace(&mut self, idx: usize) {
        if idx == self.active || idx >= WORKSPACE_COUNT {
            return;
        }
        self.previous_active = self.active;
        if !self.is_visible(idx) {
            let old: Vec<Window> = self.ws().windows().cloned().collect();
            let active = self.active;
            let output = self
                .visible
                .iter()
                .find(|(_, w)| *w == active)
                .and_then(|(name, _)| self.space.outputs().find(|o| &o.name() == name))
                .cloned();
            if let Some(geo) = output.as_ref().and_then(|o| self.space.output_geometry(o)) {
                let name = output.as_ref().map(|o| o.name()).unwrap_or_default();
                self.anim.slide(
                    &name,
                    geo.size.w as f64,
                    idx > active,
                    &old,
                    self.theme.theme.motion,
                );
            }
            for w in &old {
                self.space.unmap_elem(w);
            }
            // With no outputs yet, sync_outputs places it.
            let active = self.active;
            if let Some(slot) = self.visible.iter_mut().find(|(_, w)| *w == active) {
                slot.1 = idx;
            }
        }
        self.active = idx;
        self.apply_layout();
    }

    /// Focus the workspace shown on the output under `pos` (pointer crossed
    /// to another monitor). Returns true if focus moved.
    pub fn focus_output_at(
        &mut self,
        pos: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> bool {
        let Some(output) = self.space.output_under(pos).next().cloned() else {
            return false;
        };
        let Some(&(_, ws)) = self.visible.iter().find(|(n, _)| *n == output.name()) else {
            return false;
        };
        if ws == self.active {
            return false;
        }
        self.previous_active = self.active;
        self.active = ws;
        self.update_focus();
        true
    }

    pub fn move_focused_to_workspace(&mut self, idx: usize) {
        if idx == self.active || idx >= WORKSPACE_COUNT {
            return;
        }
        let Some(w) = self.ws().focused().cloned() else {
            return;
        };
        self.ws_mut().remove(&w);
        self.space.unmap_elem(&w);
        self.workspaces[idx].add(w);
        self.apply_layout();
    }

    /// Reload the config file if it changed on disk (called from a timer).
    pub fn poll_config(&mut self) {
        let path = config::config_path(&self.cli);
        let stamp = path
            .as_ref()
            .and_then(|p| Some((p.clone(), std::fs::metadata(p).ok()?.modified().ok()?)));
        if stamp != self.config_stamp {
            self.config_stamp = stamp;
            if let Err(e) = self.reload_config() {
                tracing::warn!(error = %e, "config reload failed; keeping previous config");
            }
        }
    }

    /// Re-read the config and apply it live. On error nothing changes.
    pub fn reload_config(&mut self) -> Result<(), String> {
        let result = config::load(&self.cli).and_then(|c| c.build_keymap().map(|k| (c, k)));
        let (mut new, keymap) = match result {
            Ok(v) => v,
            Err(e) => {
                self.config_error = Some(e.clone());
                return Err(e);
            }
        };
        new.startup.clear(); // startup commands run once, not on reload
        if new.keyboard != self.config.keyboard {
            let keyboard = self.seat.get_keyboard().expect("seat has keyboard");
            if keyboard.set_xkb_config(self, xkb_config(&new)).is_err() {
                let e = format!("invalid keyboard layout '{}'", new.keyboard.layout);
                self.config_error = Some(e.clone());
                return Err(e);
            }
            keyboard.change_repeat_info(new.keyboard.repeat_rate, new.keyboard.repeat_delay);
        }
        let mode_changed = new.mode != self.config.mode;
        for ws in &mut self.workspaces {
            ws.tiling = new.tiling;
            if ws.is_empty() {
                ws.layout = new.default_layout;
            }
        }
        tracing::info!(path = ?new.path, preset = ?new.keymap, bindings = keymap.len(), "config reloaded");
        self.config = new;
        self.keymap = keymap;
        self.config_error = None;
        self.config_stamp = config_stamp(&self.config);
        self.set_output_scale(self.config.scale);
        crate::drm::apply_pointer_config(self);
        self.apply_all_decorations();
        self.apply_layout();
        // `general.mode` edited in the file (by hand or by skew-settingsd) is a
        // real mode switch: layouts, decorations and the shell profile follow,
        // exactly as for the IPC/shell request.
        if mode_changed {
            self.set_mode(self.config.mode);
            self.sync_shell();
        }
        Ok(())
    }

    pub fn run(&mut self, action: Action) -> Result<(), String> {
        tracing::debug!(?action, "action");
        match action {
            Action::Spawn(cmd) => self.spawn(&cmd)?,
            Action::SpawnTerminal => self.spawn(&self.config.terminal.clone())?,
            Action::SpawnBrowser => self.spawn(&self.config.browser.clone())?,
            Action::SpawnLauncher => {
                if !self.config.launcher_custom && self.shell.has_clients() {
                    self.shell
                        .send_toggle_overlay(crate::skew_shell::OverlayKind::Search);
                } else {
                    self.spawn(&self.config.launcher.clone())?;
                }
            }
            Action::ToggleSearch => {
                if self.shell.has_clients() {
                    self.shell
                        .send_toggle_overlay(crate::skew_shell::OverlayKind::Search);
                } else {
                    self.spawn(&self.config.launcher.clone())?;
                }
            }
            Action::ToggleSystemMenu => {
                if self.shell.has_clients() {
                    self.shell
                        .send_toggle_overlay(crate::skew_shell::OverlayKind::SystemMenu);
                } else {
                    tracing::info!("system-menu requested but no skew-shell client is connected");
                }
            }
            Action::SetMode(mode) => self.set_mode(mode),
            Action::FocusDir(dir) => {
                let placed = self.targets.clone();
                self.ws_mut().focus_direction(&placed, dir);
                self.update_focus();
            }
            Action::SwapDir(dir) => {
                let placed = self.targets.clone();
                self.ws_mut().swap_direction(&placed, dir);
                self.apply_layout();
            }
            Action::WorkspaceRelative(d) => {
                let n = WORKSPACE_COUNT as isize;
                self.switch_workspace((self.active as isize + d).rem_euclid(n) as usize);
            }
            Action::WorkspaceBack => self.switch_workspace(self.previous_active),
            Action::SetLayout(kind) => {
                let ws = self.ws_mut();
                ws.layout = kind.unwrap_or(ws.layout.toggled());
                self.apply_all_decorations();
                self.apply_layout();
            }
            Action::ToggleFloating => {
                if let Some(w) = self.ws().focused().cloned() {
                    self.ws_mut().toggle_force_floating(&w);
                    self.apply_all_decorations();
                    self.apply_layout();
                }
            }
            Action::ToggleMaximize => {
                if let Some(w) = self.ws().focused().cloned() {
                    if self.ws().is_floating(&w) {
                        self.toggle_maximize(&w);
                    }
                }
            }
            Action::FocusStep(d) => {
                self.ws_mut().focus_step(d);
                self.update_focus();
            }
            Action::SwapStep(d) => {
                self.ws_mut().swap_step(d);
                self.apply_layout();
            }
            Action::MasterRatio(d) => {
                self.ws_mut().adjust_master_ratio(d);
                self.apply_layout();
            }
            Action::Workspace(i) => self.switch_workspace(check_ws(i)?),
            Action::MoveToWorkspace(i) => self.move_focused_to_workspace(check_ws(i)?),
            Action::Close => {
                if let Some(w) = self.ws().focused() {
                    w.close();
                }
            }
            Action::Quit => self.loop_signal.stop(),
            Action::ReloadConfig => self.reload_config()?,
        }
        Ok(())
    }

    pub fn spawn(&self, cmd: &str) -> Result<(), String> {
        let mut parts = cmd.split_whitespace();
        let prog = parts.next().ok_or("empty command")?;
        let mut command = std::process::Command::new(prog);
        match self.xdisplay {
            Some(n) => command.env("DISPLAY", format!(":{n}")),
            // No Xwayland: don't leak the host's X display to children.
            None => command.env_remove("DISPLAY"),
        };
        // Software-rendering fallback (skew-session sets this when the GPU
        // driver cannot start, e.g. VMware with 3D off): kms_swrast needs the
        // DRM dumb-buffer rights only the compositor has, so apps render with
        // llvmpipe into shared memory instead.
        if std::env::var_os("MESA_LOADER_DRIVER_OVERRIDE").is_some_and(|v| v == "kms_swrast") {
            command
                .env_remove("MESA_LOADER_DRIVER_OVERRIDE")
                .env("LIBGL_ALWAYS_SOFTWARE", "1");
        }
        command
            .args(parts)
            .env("WAYLAND_DISPLAY", &self.socket_name)
            .env("GDK_BACKEND", "wayland")
            .env("QT_QPA_PLATFORM", "wayland")
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("failed to spawn {prog}: {e}"))
    }

    pub fn surface_under(
        &self,
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        use smithay::wayland::shell::wlr_layer::Layer;
        // Stacking: overlay/top layers, then windows, then bottom/background.
        if let Some(hit) = self.layer_surface_under(pos, &[Layer::Overlay, Layer::Top]) {
            return Some(hit);
        }
        // Title bars and their resize edges belong to the compositor.
        if self.decor_under(pos).is_some() {
            return None;
        }
        if let Some(hit) = self.window_surface_under(pos) {
            return Some(hit);
        }
        self.layer_surface_under(pos, &[Layer::Bottom, Layer::Background])
    }

    fn window_surface_under(
        &self,
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        self.space
            .element_under(pos)
            .and_then(|(window, location)| {
                window
                    .surface_under(pos - location.to_f64(), WindowSurfaceType::ALL)
                    .map(|(s, p)| (s, (p + location).to_f64()))
            })
    }
}

fn xkb_config(c: &Config) -> XkbConfig<'_> {
    let k = &c.keyboard;
    XkbConfig {
        rules: "",
        model: &k.model,
        layout: &k.layout,
        variant: &k.variant,
        options: k.options.clone(),
    }
}

fn config_stamp(c: &Config) -> Option<(std::path::PathBuf, std::time::SystemTime)> {
    let p = c.path.clone()?;
    let m = std::fs::metadata(&p).ok()?.modified().ok()?;
    Some((p, m))
}

fn check_ws(i: usize) -> Result<usize, String> {
    (1..=WORKSPACE_COUNT)
        .contains(&i)
        .then(|| i - 1)
        .ok_or_else(|| format!("workspace must be 1..={WORKSPACE_COUNT}"))
}

pub fn rect_of(r: Rectangle<i32, Logical>) -> Rect {
    Rect::new(r.loc.x, r.loc.y, r.size.w, r.size.h)
}

#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
    /// Set for clients accepted through a `wp_security_context_v1` listener.
    pub security_context: Option<SecurityContext>,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_numbers_are_one_to_ten() {
        assert_eq!(check_ws(1), Ok(0));
        assert_eq!(check_ws(10), Ok(9));
        assert!(check_ws(0).is_err());
        assert!(check_ws(11).is_err());
    }
}

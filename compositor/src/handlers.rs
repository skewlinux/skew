//! Wayland protocol handlers. Window-management decisions are delegated to
//! `Skew` methods in state.rs; this file only translates protocol events.

use smithay::{
    backend::renderer::utils::on_commit_buffer_handler,
    delegate_compositor, delegate_data_device, delegate_output, delegate_primary_selection,
    delegate_seat, delegate_shm, delegate_xdg_decoration, delegate_xdg_shell,
    desktop::{find_popup_root_surface, get_popup_toplevel_coords, PopupKind, Window},
    input::{pointer::CursorImageStatus, Seat, SeatHandler, SeatState},
    reexports::{
        wayland_protocols::xdg::{
            decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecorationMode,
            shell::server::xdg_toplevel,
        },
        wayland_server::{
            protocol::{wl_buffer, wl_seat, wl_surface::WlSurface},
            Client, Resource,
        },
    },
    utils::Serial,
    wayland::{
        buffer::BufferHandler,
        compositor::{
            get_parent, is_sync_subsurface, CompositorClientState, CompositorHandler,
            CompositorState,
        },
        output::OutputHandler,
        seat::WaylandFocus,
        selection::{
            data_device::{
                set_data_device_focus, ClientDndGrabHandler, DataDeviceHandler, DataDeviceState,
                ServerDndGrabHandler,
            },
            primary_selection::{
                set_primary_focus, PrimarySelectionHandler, PrimarySelectionState,
            },
            SelectionHandler, SelectionSource, SelectionTarget,
        },
        shell::xdg::{
            decoration::XdgDecorationHandler, PopupSurface, PositionerState, ToplevelSurface,
            XdgShellHandler, XdgShellState,
        },
        shm::{ShmHandler, ShmState},
    },
};

use std::os::fd::OwnedFd;

use smithay::xwayland::XWaylandClientData;

use crate::{
    focus::KeyboardFocusTarget,
    state::{ClientState, Skew},
    window::WindowExt,
};

impl CompositorHandler for Skew {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        // The Xwayland connection carries Smithay's own client data.
        if let Some(x) = client.get_data::<XWaylandClientData>() {
            return &x.compositor_state;
        }
        &client
            .get_data::<ClientState>()
            .expect("client inserted with ClientState")
            .compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        if self.layer_commit(surface) {
            return;
        }
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            if let Some(window) = self.override_redirect.iter().find(|w| w.has_surface(&root)) {
                window.on_commit();
            } else if let Some((_, window)) = self.workspace_of_surface(&root) {
                window.on_commit();
                if root == *surface {
                    self.resize_commit(&window);
                    if let Some(toplevel) = window.toplevel() {
                        if !toplevel.is_initial_configure_sent() {
                            // The client's min size arrives with this first
                            // commit; floating windows open at least that big.
                            self.fit_min_size(&window);
                            // Pending state already holds the layout's size.
                            toplevel.send_configure();
                            self.update_focus();
                        }
                    }
                    self.sync_shell();
                }
            }
        }
        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(xdg)) = self.popups.find_popup(surface) {
            if !xdg.is_initial_configure_sent() {
                if let Err(err) = xdg.send_configure() {
                    tracing::warn!(?err, "popup initial configure failed");
                }
            }
        }
    }
}

impl BufferHandler for Skew {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl ShmHandler for Skew {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl SeatHandler for Skew {
    type KeyboardFocus = KeyboardFocusTarget;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        self.cursor.status = image;
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&KeyboardFocusTarget>) {
        let dh = &self.display_handle;
        let client = focused
            .and_then(|t| t.wl_surface())
            .and_then(|s| dh.get_client(s.id()).ok());
        set_data_device_focus(dh, seat, client.clone());
        set_primary_focus(dh, seat, client);
    }
}

impl SelectionHandler for Skew {
    type SelectionUserData = ();

    // Bridge the Wayland clipboard/primary selection to Xwayland.
    fn new_selection(
        &mut self,
        ty: SelectionTarget,
        source: Option<SelectionSource>,
        _seat: Seat<Self>,
    ) {
        if let Some(xwm) = self.xwm.as_mut() {
            if let Err(err) = xwm.new_selection(ty, source.map(|s| s.mime_types())) {
                tracing::warn!(?err, ?ty, "failed to set Xwayland selection");
            }
        }
    }

    fn send_selection(
        &mut self,
        ty: SelectionTarget,
        mime_type: String,
        fd: OwnedFd,
        _seat: Seat<Self>,
        _: &(),
    ) {
        if let Some(xwm) = self.xwm.as_mut() {
            if let Err(err) = xwm.send_selection(ty, mime_type, fd, self.loop_handle.clone()) {
                tracing::warn!(?err, "failed to send selection to Xwayland");
            }
        }
    }
}

impl PrimarySelectionHandler for Skew {
    fn primary_selection_state(&self) -> &PrimarySelectionState {
        &self.primary_selection_state
    }
}

impl DataDeviceHandler for Skew {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}
impl ClientDndGrabHandler for Skew {}
impl ServerDndGrabHandler for Skew {}
impl OutputHandler for Skew {}

impl XdgShellHandler for Skew {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        self.add_window(Window::new_wayland_window(surface));
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.remove_surface(surface.wl_surface());
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        self.unconstrain_popup(&surface);
        if let Err(err) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            tracing::warn!(?err, "failed to track popup");
        }
    }

    fn reposition_request(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        token: u32,
    ) {
        surface.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        self.unconstrain_popup(&surface);
        surface.send_repositioned(token);
    }

    fn move_request(&mut self, surface: ToplevelSurface, seat: wl_seat::WlSeat, serial: Serial) {
        if let Some((window, start_data)) = self.client_grab(&surface, &seat, serial) {
            let button = start_data.button;
            self.start_move(window, start_data, button, serial);
        }
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        seat: wl_seat::WlSeat,
        serial: Serial,
        edges: xdg_toplevel::ResizeEdge,
    ) {
        if let Some((window, start_data)) = self.client_grab(&surface, &seat, serial) {
            let button = start_data.button;
            let edges = crate::interactive::edges_from_xdg(edges);
            self.start_resize(window, start_data, edges, button, serial);
        }
    }

    fn grab(&mut self, _surface: PopupSurface, _seat: wl_seat::WlSeat, _serial: Serial) {}

    fn minimize_request(&mut self, surface: ToplevelSurface) {
        if let Some((_, window)) = self.workspace_of_surface(surface.wl_surface()) {
            self.minimize_window(&window);
        }
    }
}

impl Skew {
    /// Validate a client's move/resize request: the pointer must hold an
    /// implicit grab from a press on this client, under the request's serial.
    fn client_grab(
        &self,
        surface: &ToplevelSurface,
        seat: &wl_seat::WlSeat,
        serial: Serial,
    ) -> Option<(Window, smithay::input::pointer::GrabStartData<Skew>)> {
        let seat = Seat::<Self>::from_resource(seat)?;
        let (ws, window) = self.workspace_of_surface(surface.wl_surface())?;
        if ws != self.active {
            return None;
        }
        let pointer = seat.get_pointer()?;
        if !pointer.has_grab(serial) {
            return None;
        }
        let start_data = pointer.grab_start_data()?;
        let same_client = start_data
            .focus
            .as_ref()
            .is_some_and(|(focus, _)| focus.id().same_client_as(&surface.wl_surface().id()));
        same_client.then_some((window, start_data))
    }

    fn unconstrain_popup(&self, popup: &PopupSurface) {
        let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(popup.clone())) else {
            return;
        };
        let Some(window) = self.space.elements().find(|w| w.has_surface(&root)) else {
            return;
        };
        let (Some(output), Some(window_geo)) = (
            self.space.outputs().next(),
            self.space.element_geometry(window),
        ) else {
            return;
        };
        let Some(mut target) = self.space.output_geometry(output) else {
            return;
        };
        target.loc -= get_popup_toplevel_coords(&PopupKind::Xdg(popup.clone()));
        target.loc -= window_geo.loc;
        popup.with_pending_state(|state| {
            state.geometry = state.positioner.get_unconstrained_geometry(target);
        });
    }
}

delegate_compositor!(Skew);
delegate_shm!(Skew);
delegate_seat!(Skew);
delegate_data_device!(Skew);
delegate_output!(Skew);
delegate_xdg_shell!(Skew);
delegate_primary_selection!(Skew);

/// Decoration policy: tiled windows get server-side mode, so clients drop
/// their title bars (the compositor draws only a border, M4); floating
/// windows keep client-side decorations until Forma title bars exist.
impl XdgDecorationHandler for Skew {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        // Remember that this client takes server-side decorations: only those
        // get a compositor title bar when floating (decor.rs).
        smithay::wayland::compositor::with_states(toplevel.wl_surface(), |s| {
            s.data_map.insert_if_missing(|| ServerDecorated)
        });
        self.apply_decoration_policy(&toplevel);
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, _mode: DecorationMode) {
        // The protocol lets the compositor decide; requests don't override policy.
        self.apply_decoration_policy(&toplevel);
    }

    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        self.apply_decoration_policy(&toplevel);
    }
}
delegate_xdg_decoration!(Skew);

impl Skew {
    pub fn apply_all_decorations(&self) {
        for (i, ws) in self.workspaces.iter().enumerate() {
            for w in ws.windows() {
                if let Some(toplevel) = w.toplevel() {
                    let tiled = !self.workspaces[i].is_floating(w);
                    toplevel.with_pending_state(|s| {
                        s.decoration_mode = Some(decoration_mode(tiled));
                    });
                    if toplevel.is_initial_configure_sent() {
                        toplevel.send_pending_configure();
                    }
                }
            }
        }
    }

    fn apply_decoration_policy(&mut self, toplevel: &ToplevelSurface) {
        let tiled = self
            .workspace_of_surface(toplevel.wl_surface())
            .is_some_and(|(i, w)| !self.workspaces[i].is_floating(&w));
        toplevel.with_pending_state(|s| s.decoration_mode = Some(decoration_mode(tiled)));
        if toplevel.is_initial_configure_sent() {
            toplevel.send_pending_configure();
        }
    }
}

/// Marks a toplevel that bound xdg-decoration (see `new_decoration`).
pub struct ServerDecorated;

/// Every window that supports xdg-decoration is decorated by the compositor:
/// tiled ones get the frame of `border.rs`, floating ones a Forma title bar
/// (`decor.rs`). `tiled` is kept so the policy can differ again per state.
pub fn decoration_mode(_tiled: bool) -> DecorationMode {
    DecorationMode::ServerSide
}

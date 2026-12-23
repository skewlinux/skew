//! Xwayland: runs X11 applications as ordinary Skew windows.
//!
//! Managed X11 windows join the same workspaces and layout policies as
//! xdg-shell windows (see window.rs for the shared operations).
//! Override-redirect windows (menus, tooltips) place themselves.

use std::{os::fd::OwnedFd, process::Stdio};

use smithay::{
    desktop::Window,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Rectangle, SERIAL_COUNTER},
    wayland::{
        selection::{
            data_device::{
                clear_data_device_selection, current_data_device_selection_userdata,
                request_data_device_client_selection, set_data_device_selection,
            },
            primary_selection::{
                clear_primary_selection, current_primary_selection_userdata,
                request_primary_client_selection, set_primary_selection,
            },
            SelectionTarget,
        },
        xwayland_shell::{XWaylandShellHandler, XWaylandShellState},
    },
    xwayland::{
        xwm::{Reorder, ResizeEdge, XwmId},
        X11Surface, X11Wm, XWayland, XWaylandEvent, XwmHandler,
    },
};

use crate::{focus::KeyboardFocusTarget, layout::Rect, state::Skew};

impl Skew {
    /// Spawn Xwayland. Failure is logged, not fatal: Wayland apps keep working.
    pub fn start_xwayland(&mut self) {
        let spawned = XWayland::spawn(
            &self.display_handle,
            None,
            std::iter::empty::<(String, String)>(),
            true,
            Stdio::null(),
            Stdio::null(),
            |_| (),
        );
        let (xwayland, client) = match spawned {
            Ok(v) => v,
            Err(err) => {
                tracing::warn!(%err, "could not start Xwayland; X11 apps unavailable");
                return;
            }
        };
        let inserted =
            self.loop_handle
                .insert_source(xwayland, move |event, _, state| match event {
                    XWaylandEvent::Ready {
                        x11_socket,
                        display_number,
                    } => {
                        match X11Wm::start_wm(state.loop_handle.clone(), x11_socket, client.clone())
                        {
                            Ok(wm) => {
                                state.xwm = Some(wm);
                                state.xdisplay = Some(display_number);
                                tracing::info!(
                                    display = format!(":{display_number}"),
                                    "Xwayland ready"
                                );
                            }
                            Err(err) => {
                                tracing::warn!(?err, "failed to start the X11 window manager")
                            }
                        }
                    }
                    XWaylandEvent::Error => tracing::warn!("Xwayland exited during startup"),
                });
        if let Err(err) = inserted {
            tracing::warn!(%err, "failed to watch Xwayland");
        }
    }

    fn managed_x11(&self, x11: &X11Surface) -> Option<(usize, Window)> {
        self.workspaces.iter().enumerate().find_map(|(i, ws)| {
            ws.windows()
                .find(|w| w.x11_surface() == Some(x11))
                .map(|w| (i, w.clone()))
        })
    }
}

impl XWaylandShellHandler for Skew {
    fn xwayland_shell_state(&mut self) -> &mut XWaylandShellState {
        &mut self.xwayland_shell_state
    }

    fn surface_associated(&mut self, _xwm: XwmId, _surface: WlSurface, _window: X11Surface) {
        // The window can take keyboard focus only once its wl_surface exists.
        self.update_focus();
    }
}

impl XwmHandler for Skew {
    fn xwm_state(&mut self, _xwm: XwmId) -> &mut X11Wm {
        self.xwm
            .as_mut()
            .expect("X11 events only arrive while the WM runs")
    }

    fn new_window(&mut self, _xwm: XwmId, _window: X11Surface) {}
    fn new_override_redirect_window(&mut self, _xwm: XwmId, _window: X11Surface) {}

    fn map_window_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Err(err) = window.set_mapped(true) {
            tracing::warn!(?err, "failed to map X11 window");
            return;
        }
        self.add_window(Window::new_x11_window(window));
    }

    fn mapped_override_redirect_window(&mut self, _xwm: XwmId, window: X11Surface) {
        let loc = window.geometry().loc;
        let w = Window::new_x11_window(window);
        self.space.map_element(w.clone(), loc, false);
        self.override_redirect.push(w);
    }

    fn unmapped_window(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(pos) = self
            .override_redirect
            .iter()
            .position(|w| w.x11_surface() == Some(&window))
        {
            let w = self.override_redirect.remove(pos);
            self.space.unmap_elem(&w);
        } else if let Some((_, w)) = self.managed_x11(&window) {
            self.remove_window(&w);
        }
        if !window.is_override_redirect() {
            let _ = window.set_mapped(false);
        }
    }

    fn destroyed_window(&mut self, _xwm: XwmId, _window: X11Surface) {}

    fn minimize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some((_, w)) = self.managed_x11(&window) {
            self.minimize_window(&w);
        }
    }

    fn unminimize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some((_, w)) = self.managed_x11(&window) {
            self.restore_window(&w);
        }
    }

    fn configure_request(
        &mut self,
        _xwm: XwmId,
        window: X11Surface,
        x: Option<i32>,
        y: Option<i32>,
        w: Option<u32>,
        h: Option<u32>,
        _reorder: Option<Reorder>,
    ) {
        let mut geo = window.geometry();
        let requested = |g: &mut Rectangle<i32, Logical>| {
            g.loc.x = x.unwrap_or(g.loc.x);
            g.loc.y = y.unwrap_or(g.loc.y);
            g.size.w = w.map_or(g.size.w, |v| v as i32);
            g.size.h = h.map_or(g.size.h, |v| v as i32);
        };
        match self.managed_x11(&window) {
            // Not managed yet (before map): grant the request as asked.
            None => {
                requested(&mut geo);
                let _ = window.configure(geo);
            }
            Some((ws, managed)) => {
                if self.is_visible(ws) && self.workspaces[ws].is_floating(&managed) {
                    // Floating windows may resize themselves; keep their position.
                    let mut g = geo;
                    requested(&mut g);
                    let rect = Rect::new(geo.loc.x, geo.loc.y, g.size.w, g.size.h);
                    self.ws_mut().set_floating_rect(&managed, rect);
                    self.apply_layout();
                } else {
                    // Tiled: deny by re-sending the layout's geometry (ICCCM
                    // requires a reply either way).
                    let _ = window.configure(geo);
                }
            }
        }
    }

    fn configure_notify(
        &mut self,
        _xwm: XwmId,
        window: X11Surface,
        geometry: Rectangle<i32, Logical>,
        _above: Option<u32>,
    ) {
        if let Some(w) = self
            .override_redirect
            .iter()
            .find(|w| w.x11_surface() == Some(&window))
            .cloned()
        {
            self.space.map_element(w, geometry.loc, false);
        }
    }

    fn resize_request(&mut self, _xwm: XwmId, window: X11Surface, button: u32, edges: ResizeEdge) {
        let Some((ws, managed)) = self.managed_x11(&window) else {
            return;
        };
        let Some(start_data) = self.seat.get_pointer().and_then(|p| p.grab_start_data()) else {
            return;
        };
        if ws == self.active {
            let edges = crate::interactive::edges_from_x11(edges);
            self.start_resize(
                managed,
                start_data,
                edges,
                button,
                SERIAL_COUNTER.next_serial(),
            );
        }
    }

    fn move_request(&mut self, _xwm: XwmId, window: X11Surface, button: u32) {
        let Some((ws, managed)) = self.managed_x11(&window) else {
            return;
        };
        let Some(start_data) = self.seat.get_pointer().and_then(|p| p.grab_start_data()) else {
            return;
        };
        if ws == self.active {
            self.start_move(managed, start_data, button, SERIAL_COUNTER.next_serial());
        }
    }

    fn allow_selection_access(&mut self, xwm: XwmId, _selection: SelectionTarget) -> bool {
        // Only the focused X11 client may read the clipboard.
        let keyboard = self.seat.get_keyboard().expect("seat has keyboard");
        matches!(keyboard.current_focus(), Some(KeyboardFocusTarget::X11(s)) if s.xwm_id() == Some(xwm))
    }

    fn send_selection(
        &mut self,
        _xwm: XwmId,
        selection: SelectionTarget,
        mime_type: String,
        fd: OwnedFd,
    ) {
        let result = match selection {
            SelectionTarget::Clipboard => {
                request_data_device_client_selection(&self.seat, mime_type, fd)
                    .map_err(|e| format!("{e:?}"))
            }
            SelectionTarget::Primary => request_primary_client_selection(&self.seat, mime_type, fd)
                .map_err(|e| format!("{e:?}")),
        };
        if let Err(err) = result {
            tracing::debug!(%err, "Wayland selection unavailable for Xwayland");
        }
    }

    fn new_selection(&mut self, _xwm: XwmId, selection: SelectionTarget, mime_types: Vec<String>) {
        match selection {
            SelectionTarget::Clipboard => {
                set_data_device_selection(&self.display_handle, &self.seat, mime_types, ())
            }
            SelectionTarget::Primary => {
                set_primary_selection(&self.display_handle, &self.seat, mime_types, ())
            }
        }
    }

    fn cleared_selection(&mut self, _xwm: XwmId, selection: SelectionTarget) {
        match selection {
            SelectionTarget::Clipboard => {
                if current_data_device_selection_userdata(&self.seat).is_some() {
                    clear_data_device_selection(&self.display_handle, &self.seat)
                }
            }
            SelectionTarget::Primary => {
                if current_primary_selection_userdata(&self.seat).is_some() {
                    clear_primary_selection(&self.display_handle, &self.seat)
                }
            }
        }
    }

    fn disconnected(&mut self, _xwm: XwmId) {
        tracing::warn!("Xwayland disconnected");
        self.xwm = None;
        self.xdisplay = None;
    }
}

smithay::delegate_xwayland_shell!(Skew);

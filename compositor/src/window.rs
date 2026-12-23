//! Uniform operations over xdg-shell and X11 windows.
//!
//! Window management code calls these instead of matching on the window
//! kind, so floating/tiling logic stays identical for both.

use smithay::{
    desktop::Window,
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Rectangle},
    wayland::{compositor::with_states, seat::WaylandFocus, shell::xdg::XdgToplevelSurfaceData},
};

use crate::{focus::KeyboardFocusTarget, layout::Rect};

pub trait WindowExt {
    /// Whether this window owns `surface` (its root wl_surface).
    fn has_surface(&self, surface: &WlSurface) -> bool;
    /// Ask the client to take `rect` (logical, global coordinates).
    fn configure_rect(&self, rect: Rect, tiled: bool);
    /// Push pending activated/state changes (xdg batches them; X11 applies at once).
    fn set_active(&self, active: bool);
    /// The keyboard focus target, once the client is ready to receive focus.
    fn focus_target(&self) -> Option<KeyboardFocusTarget>;
    fn close(&self);
    /// (app_id / WM_CLASS, title)
    fn info(&self) -> (String, String);
}

impl WindowExt for Window {
    fn has_surface(&self, surface: &WlSurface) -> bool {
        self.wl_surface().is_some_and(|s| *s == *surface)
    }

    fn configure_rect(&self, rect: Rect, tiled: bool) {
        if let Some(toplevel) = self.toplevel() {
            toplevel.with_pending_state(|s| {
                s.size = Some((rect.w, rect.h).into());
                s.decoration_mode = Some(crate::handlers::decoration_mode(tiled));
                for st in [
                    xdg_toplevel::State::TiledLeft,
                    xdg_toplevel::State::TiledRight,
                    xdg_toplevel::State::TiledTop,
                    xdg_toplevel::State::TiledBottom,
                ] {
                    if tiled {
                        s.states.set(st);
                    } else {
                        s.states.unset(st);
                    }
                }
            });
            if toplevel.is_initial_configure_sent() {
                toplevel.send_pending_configure();
            }
        } else if let Some(x11) = self.x11_surface() {
            let r: Rectangle<i32, Logical> =
                Rectangle::new((rect.x, rect.y).into(), (rect.w, rect.h).into());
            if let Err(err) = x11.configure(r) {
                tracing::debug!(?err, "x11 configure failed");
            }
        }
    }

    fn set_active(&self, active: bool) {
        self.set_activated(active);
        if let Some(t) = self.toplevel() {
            if t.is_initial_configure_sent() {
                t.send_pending_configure();
            }
        }
    }

    fn focus_target(&self) -> Option<KeyboardFocusTarget> {
        if let Some(t) = self.toplevel() {
            // Never focus before the first configure: clients may not be ready
            // (foot 1.16 crashes on wl_keyboard.enter then).
            return t
                .is_initial_configure_sent()
                .then(|| t.wl_surface().clone().into());
        }
        let x11 = self.x11_surface()?;
        // Xwayland needs the wl_surface associated before it can take focus.
        x11.wl_surface()
            .is_some()
            .then(|| KeyboardFocusTarget::X11(x11.clone()))
    }

    fn close(&self) {
        if let Some(t) = self.toplevel() {
            t.send_close();
        } else if let Some(x11) = self.x11_surface() {
            if let Err(err) = x11.close() {
                tracing::debug!(?err, "x11 close failed");
            }
        }
    }

    fn info(&self) -> (String, String) {
        if let Some(t) = self.toplevel() {
            return with_states(t.wl_surface(), |states| {
                states
                    .data_map
                    .get::<XdgToplevelSurfaceData>()
                    .map(|d| {
                        let d = d.lock().unwrap();
                        (
                            d.app_id.clone().unwrap_or_default(),
                            d.title.clone().unwrap_or_default(),
                        )
                    })
                    .unwrap_or_default()
            });
        }
        self.x11_surface()
            .map(|x| (x.class(), x.title()))
            .unwrap_or_default()
    }
}

//! Interactive move and resize of floating windows: client-initiated (xdg or
//! X11 move/resize requests on a client-drawn border) and mod + drag
//! (left = move, right = resize from the nearest corner, as in Omarchy/Hyprland).
//!
//! Tiled windows are placed by the layout, so both are refused for them.

use smithay::{
    desktop::Window,
    input::pointer::{Focus, GrabStartData},
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Logical, Point, Rectangle, Serial},
    xwayland::xwm::ResizeEdge as X11Edge,
};

use crate::{
    grabs::{MoveGrab, ResizeGrab, BTN_LEFT, BTN_RIGHT},
    layout::{anchored_position, Edges, Rect},
    state::Skew,
};

/// A resize between its first step and the client's last commit.
pub struct Resizing {
    pub window: Window,
    pub initial: Rect,
    pub edges: Edges,
    /// The grab ended; the next commit is the final size.
    pub finished: bool,
}

pub fn edges_from_xdg(e: xdg_toplevel::ResizeEdge) -> Edges {
    use xdg_toplevel::ResizeEdge as R;
    Edges {
        left: matches!(e, R::Left | R::TopLeft | R::BottomLeft),
        right: matches!(e, R::Right | R::TopRight | R::BottomRight),
        top: matches!(e, R::Top | R::TopLeft | R::TopRight),
        bottom: matches!(e, R::Bottom | R::BottomLeft | R::BottomRight),
    }
}

pub fn edges_from_x11(e: X11Edge) -> Edges {
    use X11Edge as R;
    Edges {
        left: matches!(e, R::Left | R::TopLeft | R::BottomLeft),
        right: matches!(e, R::Right | R::TopRight | R::BottomRight),
        top: matches!(e, R::Top | R::TopLeft | R::TopRight),
        bottom: matches!(e, R::Bottom | R::BottomLeft | R::BottomRight),
    }
}

impl Skew {
    /// Whether `window` is a floating window on the visible workspace.
    pub fn can_drag(&self, window: &Window) -> bool {
        self.ws().contains(window) && self.ws().is_floating(window)
    }

    fn window_rect(&self, window: &Window) -> Option<Rect> {
        let g = self.space.element_geometry(window)?;
        Some(Rect::new(g.loc.x, g.loc.y, g.size.w, g.size.h))
    }

    pub fn start_move(
        &mut self,
        window: Window,
        start_data: GrabStartData<Skew>,
        button: u32,
        serial: Serial,
    ) {
        if !self.can_drag(&window) {
            return;
        }
        let Some(initial) = self.space.element_location(&window) else {
            return;
        };
        let pointer = self.seat.get_pointer().expect("seat has pointer");
        let last = start_data.location;
        let grab = MoveGrab {
            start_data,
            window,
            initial,
            button,
            tile: false,
            last,
        };
        pointer.set_grab(self, grab, serial, Focus::Clear);
    }

    pub fn start_resize(
        &mut self,
        window: Window,
        start_data: GrabStartData<Skew>,
        edges: Edges,
        button: u32,
        serial: Serial,
    ) {
        if !self.can_drag(&window) || edges == Edges::default() {
            return;
        }
        let Some(initial) = self.window_rect(&window) else {
            return;
        };
        self.resizing = Some(Resizing {
            window: window.clone(),
            initial,
            edges,
            finished: false,
        });
        let pointer = self.seat.get_pointer().expect("seat has pointer");
        let grab = ResizeGrab {
            start_data,
            window,
            initial,
            edges,
            button,
        };
        pointer.set_grab(self, grab, serial, Focus::Clear);
    }

    /// Ask the client for `rect`'s size. xdg clients answer with a commit
    /// (handled in `resize_commit`); X11 windows are placed directly.
    pub fn resize_step(&mut self, window: &Window, rect: Rect) {
        if let Some(toplevel) = window.toplevel() {
            toplevel.with_pending_state(|s| {
                s.size = Some((rect.w, rect.h).into());
                s.states.set(xdg_toplevel::State::Resizing);
            });
            toplevel.send_pending_configure();
        } else if let Some(x11) = window.x11_surface() {
            let r: Rectangle<i32, Logical> =
                Rectangle::new((rect.x, rect.y).into(), (rect.w, rect.h).into());
            if let Err(err) = x11.configure(r) {
                tracing::debug!(?err, "x11 configure failed");
            }
            self.space
                .map_element(window.clone(), (rect.x, rect.y), false);
        }
    }

    pub fn resize_end(&mut self, window: &Window) {
        if let Some(toplevel) = window.toplevel() {
            toplevel.with_pending_state(|s| s.states.unset(xdg_toplevel::State::Resizing));
            toplevel.send_pending_configure();
            if let Some(r) = self.resizing.as_mut().filter(|r| &r.window == window) {
                r.finished = true;
            }
        } else {
            self.resizing = None;
            self.remember_floating_geometry(window);
        }
    }

    /// Keep the anchored edges in place for whatever size the client committed.
    pub fn resize_commit(&mut self, window: &Window) {
        let Some(r) = self.resizing.as_ref().filter(|r| &r.window == window) else {
            return;
        };
        let size = window.geometry().size;
        let (x, y) = anchored_position(r.initial, r.edges, (size.w, size.h));
        let finished = r.finished;
        self.space.map_element(window.clone(), (x, y), false);
        if finished {
            self.resizing = None;
            self.remember_floating_geometry(window);
        }
    }

    /// End of a tile drag: swap with the tiled window whose layout slot
    /// holds the pointer (if any), then snap everything back into the layout.
    pub fn drop_tile(&mut self, window: &Window, pos: Point<f64, Logical>) {
        let p = pos.to_i32_round::<i32>();
        let target = self
            .targets
            .iter()
            .find(|(w, r)| {
                w != window
                    && !self.ws().is_floating(w)
                    && p.x >= r.x
                    && p.x < r.x + r.w
                    && p.y >= r.y
                    && p.y < r.y + r.h
            })
            .map(|(w, _)| w.clone());
        if let Some(target) = target {
            self.ws_mut().swap_windows(window, &target);
        }
        self.apply_layout();
    }

    /// Mod + button pressed at `pos`: start a move (left) or resize (right)
    /// of the floating window under the pointer. Returns whether a grab began,
    /// in which case the click is not sent to the client.
    pub fn mod_drag(&mut self, button: u32, pos: Point<f64, Logical>, serial: Serial) -> bool {
        let Some(window) = self.space.element_under(pos).map(|(w, _)| w.clone()) else {
            return false;
        };
        if !self.ws().contains(&window) {
            return false;
        }
        self.ws_mut().focus(&window);
        self.update_focus();
        let start_data = GrabStartData {
            focus: None,
            button,
            location: pos,
        };
        if button == BTN_LEFT && !self.ws().is_floating(&window) {
            // Tiled: drag the window over another tile to swap them.
            let Some(initial) = self.space.element_location(&window) else {
                return false;
            };
            self.space.raise_element(&window, true);
            let pointer = self.seat.get_pointer().expect("seat has pointer");
            let grab = MoveGrab {
                start_data,
                window,
                initial,
                button,
                tile: true,
                last: pos,
            };
            pointer.set_grab(self, grab, serial, Focus::Clear);
            return true;
        }
        if !self.can_drag(&window) || (button != BTN_LEFT && button != BTN_RIGHT) {
            return false;
        }
        if button == BTN_LEFT {
            self.start_move(window, start_data, button, serial);
        } else {
            let Some(rect) = self.window_rect(&window) else {
                return false;
            };
            let p = pos.to_i32_round::<i32>();
            let edges = Edges::nearest(rect, p.x, p.y);
            self.start_resize(window, start_data, edges, button, serial);
        }
        true
    }
}

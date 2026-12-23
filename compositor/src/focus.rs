//! Keyboard focus target: a Wayland surface or an X11 window.
//!
//! X11 windows need more than `wl_keyboard.enter` on their Xwayland surface:
//! the X server must also be told (SetInputFocus / WM_TAKE_FOCUS), which
//! Smithay's `X11Surface` keyboard target does. Hence an enum, not WlSurface.

use std::borrow::Cow;

use smithay::{
    backend::input::KeyState,
    input::{
        keyboard::{KeyboardTarget, KeysymHandle, ModifiersState},
        Seat,
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{IsAlive, Serial},
    wayland::seat::WaylandFocus,
    xwayland::X11Surface,
};

use crate::state::Veyra;

#[derive(Debug, Clone, PartialEq)]
pub enum KeyboardFocusTarget {
    Wayland(WlSurface),
    X11(X11Surface),
}

impl IsAlive for KeyboardFocusTarget {
    fn alive(&self) -> bool {
        match self {
            Self::Wayland(s) => s.alive(),
            Self::X11(w) => w.alive(),
        }
    }
}

impl WaylandFocus for KeyboardFocusTarget {
    fn wl_surface(&self) -> Option<Cow<'_, WlSurface>> {
        match self {
            Self::Wayland(s) => Some(Cow::Borrowed(s)),
            Self::X11(w) => w.wl_surface().map(Cow::Owned),
        }
    }
}

impl From<WlSurface> for KeyboardFocusTarget {
    fn from(s: WlSurface) -> Self {
        Self::Wayland(s)
    }
}

macro_rules! delegate {
    ($self:ident, $t:ident => $e:expr) => {
        match $self {
            KeyboardFocusTarget::Wayland($t) => $e,
            KeyboardFocusTarget::X11($t) => $e,
        }
    };
}

impl KeyboardTarget<Veyra> for KeyboardFocusTarget {
    fn enter(
        &self,
        seat: &Seat<Veyra>,
        data: &mut Veyra,
        keys: Vec<KeysymHandle<'_>>,
        serial: Serial,
    ) {
        delegate!(self, t => KeyboardTarget::enter(t, seat, data, keys, serial))
    }
    fn leave(&self, seat: &Seat<Veyra>, data: &mut Veyra, serial: Serial) {
        delegate!(self, t => KeyboardTarget::leave(t, seat, data, serial))
    }
    fn key(
        &self,
        seat: &Seat<Veyra>,
        data: &mut Veyra,
        key: KeysymHandle<'_>,
        state: KeyState,
        serial: Serial,
        time: u32,
    ) {
        delegate!(self, t => KeyboardTarget::key(t, seat, data, key, state, serial, time))
    }
    fn modifiers(
        &self,
        seat: &Seat<Veyra>,
        data: &mut Veyra,
        modifiers: ModifiersState,
        serial: Serial,
    ) {
        delegate!(self, t => KeyboardTarget::modifiers(t, seat, data, modifiers, serial))
    }
}

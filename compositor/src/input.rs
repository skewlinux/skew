use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent,
        KeyState, KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent,
    },
    input::{
        keyboard::{keysyms as ks, FilterResult, ModifiersState},
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    utils::SERIAL_COUNTER,
};

use crate::{
    config::Modifier,
    layout::LayoutKind,
    state::{Action, Veyra},
};

/// Map a key press to a compositor action. `sym` is the unmodified
/// (level-1) keysym so Shift+1 still reads as `1`.
pub fn binding(
    modifier: Modifier,
    terminal: &str,
    mods: &ModifiersState,
    sym: u32,
) -> Option<Action> {
    let held = match modifier {
        Modifier::Super => mods.logo,
        Modifier::Alt => mods.alt,
        Modifier::Ctrl => mods.ctrl,
    };
    if !held {
        return None;
    }
    let shift = mods.shift;
    Some(match sym {
        ks::KEY_Return => Action::Spawn(terminal.to_string()),
        ks::KEY_t => Action::SetLayout(Some(LayoutKind::Tiling)),
        ks::KEY_f => Action::SetLayout(Some(LayoutKind::Floating)),
        ks::KEY_space if shift => Action::ToggleFloating,
        ks::KEY_space => Action::SetLayout(None),
        ks::KEY_j if shift => Action::SwapStep(1),
        ks::KEY_k if shift => Action::SwapStep(-1),
        ks::KEY_j => Action::FocusStep(1),
        ks::KEY_k => Action::FocusStep(-1),
        ks::KEY_h => Action::MasterRatio(-0.05),
        ks::KEY_l => Action::MasterRatio(0.05),
        ks::KEY_q => Action::Close,
        ks::KEY_e if shift => Action::Quit,
        ks::KEY_1..=ks::KEY_9 => {
            let n = (sym - ks::KEY_1 + 1) as usize;
            if shift {
                Action::MoveToWorkspace(n)
            } else {
                Action::Workspace(n)
            }
        }
        _ => return None,
    })
}

impl Veyra {
    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        match event {
            InputEvent::Keyboard { event, .. } => {
                let serial = SERIAL_COUNTER.next_serial();
                let time = Event::time_msec(&event);
                let pressed = event.state() == KeyState::Pressed;
                let (modifier, terminal) = (self.config.modifier, self.config.terminal.clone());
                let keyboard = self.seat.get_keyboard().expect("seat has keyboard");
                let action = keyboard.input::<Option<Action>, _>(
                    self,
                    event.key_code(),
                    event.state(),
                    serial,
                    time,
                    |_, mods, handle| {
                        let sym = handle.raw_latin_sym_or_raw_current_sym().map(|s| s.raw());
                        match sym.and_then(|s| binding(modifier, &terminal, mods, s)) {
                            Some(action) if pressed => FilterResult::Intercept(Some(action)),
                            Some(_) => FilterResult::Intercept(None),
                            None => FilterResult::Forward,
                        }
                    },
                );
                if let Some(action) = action.flatten() {
                    if let Err(err) = self.run(action) {
                        tracing::warn!(%err, "key binding failed");
                    }
                }
            }
            InputEvent::PointerMotionAbsolute { event, .. } => {
                let Some(output) = self.space.outputs().next() else {
                    return;
                };
                let Some(geo) = self.space.output_geometry(output) else {
                    return;
                };
                let pos = event.position_transformed(geo.size) + geo.loc.to_f64();
                let pointer = self.seat.get_pointer().expect("seat has pointer");
                let under = self.surface_under(pos);
                pointer.motion(
                    self,
                    under,
                    &MotionEvent {
                        location: pos,
                        serial: SERIAL_COUNTER.next_serial(),
                        time: event.time_msec(),
                    },
                );
                pointer.frame(self);
            }
            InputEvent::PointerButton { event, .. } => {
                let pointer = self.seat.get_pointer().expect("seat has pointer");
                let serial = SERIAL_COUNTER.next_serial();
                if event.state() == ButtonState::Pressed && !pointer.is_grabbed() {
                    // Click to focus.
                    let clicked = self
                        .space
                        .element_under(pointer.current_location())
                        .map(|(w, _)| w.clone());
                    if let Some(w) = clicked {
                        self.ws_mut().focus(&w);
                        self.update_focus();
                    }
                }
                pointer.button(
                    self,
                    &ButtonEvent {
                        button: event.button_code(),
                        state: event.state(),
                        serial,
                        time: event.time_msec(),
                    },
                );
                pointer.frame(self);
            }
            InputEvent::PointerAxis { event, .. } => {
                let source = event.source();
                let mut frame = AxisFrame::new(event.time_msec()).source(source);
                for axis in [Axis::Horizontal, Axis::Vertical] {
                    let v120 = event.amount_v120(axis);
                    let amount = event
                        .amount(axis)
                        .unwrap_or_else(|| v120.unwrap_or(0.0) * 15.0 / 120.0);
                    if amount != 0.0 {
                        frame = frame.value(axis, amount);
                        if let Some(d) = v120 {
                            frame = frame.v120(axis, d as i32);
                        }
                    }
                    if source == AxisSource::Finger && event.amount(axis) == Some(0.0) {
                        frame = frame.stop(axis);
                    }
                }
                let pointer = self.seat.get_pointer().expect("seat has pointer");
                pointer.axis(self, frame);
                pointer.frame(self);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods(logo: bool, shift: bool) -> ModifiersState {
        ModifiersState {
            logo,
            shift,
            ..Default::default()
        }
    }

    #[test]
    fn bindings_require_modifier() {
        assert_eq!(
            binding(Modifier::Super, "foot", &mods(false, false), ks::KEY_t),
            None
        );
        assert_eq!(
            binding(Modifier::Super, "foot", &mods(true, false), ks::KEY_t),
            Some(Action::SetLayout(Some(LayoutKind::Tiling)))
        );
    }

    #[test]
    fn workspace_bindings() {
        assert_eq!(
            binding(Modifier::Super, "foot", &mods(true, false), ks::KEY_3),
            Some(Action::Workspace(3))
        );
        assert_eq!(
            binding(Modifier::Super, "foot", &mods(true, true), ks::KEY_9),
            Some(Action::MoveToWorkspace(9))
        );
    }
}

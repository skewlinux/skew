use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent,
        KeyState, KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent,
    },
    input::{
        keyboard::FilterResult,
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    utils::{Logical, Point, SERIAL_COUNTER},
    wayland::shell::wlr_layer::Layer,
};

use crate::{
    config::Modifier,
    keymap::{lower_latin, Mods},
    layout::LayoutKind,
    state::{Action, Skew},
};

impl Skew {
    /// The binding modifier (Super, or its `--modifier` replacement) is held.
    fn drag_modifier_held(&self) -> bool {
        let keyboard = self.seat.get_keyboard().expect("seat has keyboard");
        let m = keyboard.modifier_state();
        match self.config.modifier {
            Modifier::Super => m.logo,
            Modifier::Alt => m.alt,
            Modifier::Ctrl => m.ctrl,
        }
    }

    /// Tiling layout: the window under the pointer gets keyboard focus.
    /// Floating layouts keep click-to-focus (clicks also raise), so moving
    /// the mouse across overlapping windows doesn't reshuffle them.
    fn focus_follows_mouse(&mut self, pos: Point<f64, Logical>) {
        if self.ws().layout != LayoutKind::Tiling || self.layer_focus.is_some() {
            return;
        }
        if self
            .layer_surface_under(pos, &[Layer::Overlay, Layer::Top])
            .is_some()
        {
            return;
        }
        let Some(window) = self.space.element_under(pos).map(|(w, _)| w.clone()) else {
            return;
        };
        if self.ws().contains(&window) && self.ws().focused() != Some(&window) {
            self.ws_mut().focus(&window);
            self.update_focus();
        }
    }

    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        match event {
            InputEvent::Keyboard { event, .. } => {
                let serial = SERIAL_COUNTER.next_serial();
                let time = Event::time_msec(&event);
                let pressed = event.state() == KeyState::Pressed;
                let keyboard = self.seat.get_keyboard().expect("seat has keyboard");
                let action = keyboard.input::<Option<Action>, _>(
                    self,
                    event.key_code(),
                    event.state(),
                    serial,
                    time,
                    |state, mods, handle| {
                        // Level-1 keysym so Shift+1 still reads as `1` (layout-aware for latin keys).
                        let sym = handle
                            .raw_latin_sym_or_raw_current_sym()
                            .map(|s| lower_latin(s.raw()));
                        match sym.and_then(|s| state.keymap.lookup(Mods::from(mods), s)) {
                            Some(action) if pressed => {
                                FilterResult::Intercept(Some(action.clone()))
                            }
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
                if !pointer.is_grabbed() {
                    self.focus_follows_mouse(pos);
                }
            }
            InputEvent::PointerButton { event, .. } => {
                let pointer = self.seat.get_pointer().expect("seat has pointer");
                let serial = SERIAL_COUNTER.next_serial();
                if event.state() == ButtonState::Pressed
                    && !pointer.is_grabbed()
                    && self.drag_modifier_held()
                    && self.mod_drag(event.button_code(), pointer.current_location(), serial)
                {
                    // Mod + drag started a move/resize grab; the press stays
                    // with the compositor (the grab gets the release).
                    pointer.frame(self);
                    return;
                }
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

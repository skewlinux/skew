use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent,
        KeyState, KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
    },
    input::{
        keyboard::FilterResult,
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    utils::{Logical, Point, SERIAL_COUNTER},
    wayland::shell::wlr_layer::Layer,
};

/// `XF86Switch_VT_1`; VT 1..=12 are consecutive keysyms.
const XF86_SWITCH_VT_1: u32 = 0x1008_FE01;

use crate::{
    config::Modifier,
    decor::{Button, Part},
    grabs::BTN_LEFT,
    keymap::{lower_latin, Mods},
    layout::LayoutKind,
    state::{Action, Skew},
    window::WindowExt,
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
    fn pointer_moved(&mut self, pos: Point<f64, Logical>, time: u32) {
        let pointer = self.seat.get_pointer().expect("seat has pointer");
        let under = self.surface_under(pos);
        pointer.motion(
            self,
            under,
            &MotionEvent {
                location: pos,
                serial: SERIAL_COUNTER.next_serial(),
                time,
            },
        );
        pointer.frame(self);
        if !pointer.is_grabbed() {
            self.decor_hover(pos);
            self.focus_output_at(pos);
            self.focus_follows_mouse(pos);
        }
    }

    /// Hover feedback over title bars: button state layers and resize cursors.
    fn decor_hover(&mut self, pos: Point<f64, Logical>) {
        use smithay::input::pointer::{CursorIcon, CursorImageStatus};
        let under = if self.top_layer_hit(pos).is_some() {
            None
        } else {
            self.decor_under(pos)
        };
        self.decor.hover = match &under {
            Some((w, Part::Button(b))) => Some((w.clone(), *b)),
            _ => None,
        };
        let icon = match &under {
            Some((_, Part::Edge(e))) => Some(match (e.top, e.bottom, e.left, e.right) {
                (true, _, true, _) => CursorIcon::NwResize,
                (true, _, _, true) => CursorIcon::NeResize,
                (_, true, true, _) => CursorIcon::SwResize,
                (_, true, _, true) => CursorIcon::SeResize,
                (true, ..) => CursorIcon::NResize,
                (_, true, ..) => CursorIcon::SResize,
                (_, _, true, _) => CursorIcon::WResize,
                _ => CursorIcon::EResize,
            }),
            Some(_) => Some(CursorIcon::Default),
            None => None,
        };
        match icon {
            Some(icon) => {
                self.cursor.status = CursorImageStatus::Named(icon);
                self.decor_cursor = true;
            }
            // Leaving a bar onto nothing: no client will set a cursor.
            None if self.decor_cursor => {
                self.decor_cursor = false;
                let pointer = self.seat.get_pointer().expect("seat has pointer");
                if pointer.current_focus().is_none() {
                    self.cursor.status = CursorImageStatus::default_named();
                }
            }
            None => {}
        }
    }

    /// Clicks on title bars: drag to move, double-click to maximize, buttons
    /// act on release over the same button, edges resize. Returns whether the
    /// event was the compositor's.
    fn decor_button(
        &mut self,
        button: u32,
        state: ButtonState,
        pos: Point<f64, Logical>,
        serial: smithay::utils::Serial,
    ) -> bool {
        use smithay::input::pointer::GrabStartData;
        if state == ButtonState::Released {
            let Some((window, pressed)) = self.decor.pressed.take() else {
                return false;
            };
            if matches!(self.decor_under(pos), Some((w, Part::Button(b))) if w == window && b == pressed)
            {
                match pressed {
                    Button::Close => window.close(),
                    Button::Maximize => self.toggle_maximize(&window),
                    Button::Minimize => self.minimize_window(&window),
                }
            }
            return true;
        }
        if button != BTN_LEFT || self.top_layer_hit(pos).is_some() {
            return false;
        }
        let Some((window, part)) = self.decor_under(pos) else {
            return false;
        };
        self.ws_mut().focus(&window);
        self.update_focus();
        let start_data = GrabStartData {
            focus: None,
            button,
            location: pos,
        };
        match part {
            Part::Button(b) => self.decor.pressed = Some((window, b)),
            Part::Title => {
                if self.decor.title_click(&window) {
                    self.toggle_maximize(&window);
                } else {
                    self.start_move(window, start_data, button, serial);
                }
            }
            Part::Edge(edges) => self.start_resize(window, start_data, edges, button, serial),
        }
        true
    }

    /// Keep the pointer on some output: if `pos` is outside all of them,
    /// clamp it into the nearest output's rectangle.
    fn clamp_to_outputs(&self, pos: Point<f64, Logical>) -> Point<f64, Logical> {
        let clamp = |g: smithay::utils::Rectangle<i32, Logical>| -> Point<f64, Logical> {
            let x = pos
                .x
                .clamp(f64::from(g.loc.x), f64::from(g.loc.x + g.size.w) - 1.0);
            let y = pos
                .y
                .clamp(f64::from(g.loc.y), f64::from(g.loc.y + g.size.h) - 1.0);
            (x, y).into()
        };
        let dist = |p: Point<f64, Logical>| (p.x - pos.x).powi(2) + (p.y - pos.y).powi(2);
        self.space
            .outputs()
            .filter_map(|o| self.space.output_geometry(o))
            .map(clamp)
            .min_by(|a, b| dist(*a).total_cmp(&dist(*b)))
            .unwrap_or(pos)
    }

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
                        // Ctrl+Alt+Fn: xkb maps it to XF86Switch_VT_n. Only a real
                        // session (DRM backend) can switch; nested, it is ignored.
                        let vt = handle.modified_sym().raw().wrapping_sub(XF86_SWITCH_VT_1);
                        if pressed && vt < 12 {
                            if let Some(session) = state.session.as_mut() {
                                use smithay::backend::session::Session as _;
                                if let Err(err) = session.change_vt(vt as i32 + 1) {
                                    tracing::warn!(?err, "VT switch failed");
                                }
                                return FilterResult::Intercept(None);
                            }
                        }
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
            // Real mice (libinput): relative deltas, kept inside the outputs.
            InputEvent::PointerMotion { event, .. } => {
                let pointer = self.seat.get_pointer().expect("seat has pointer");
                let pos = self.clamp_to_outputs(
                    pointer.current_location()
                        + Point::<f64, Logical>::from((event.delta_x(), event.delta_y())),
                );
                self.pointer_moved(pos, event.time_msec());
            }
            InputEvent::PointerMotionAbsolute { event, .. } => {
                let Some(output) = self.space.outputs().next() else {
                    return;
                };
                let Some(geo) = self.space.output_geometry(output) else {
                    return;
                };
                let pos = event.position_transformed(geo.size) + geo.loc.to_f64();
                self.pointer_moved(pos, event.time_msec());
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
                if !pointer.is_grabbed()
                    && self.decor_button(
                        event.button_code(),
                        event.state(),
                        pointer.current_location(),
                        serial,
                    )
                {
                    pointer.frame(self);
                    return;
                }
                if event.state() == ButtonState::Pressed && !pointer.is_grabbed() {
                    let loc = pointer.current_location();
                    if let Some((layer_root, interactivity)) = self.top_layer_hit(loc) {
                        use smithay::wayland::shell::wlr_layer::KeyboardInteractivity;
                        if matches!(
                            interactivity,
                            KeyboardInteractivity::Exclusive | KeyboardInteractivity::OnDemand
                        ) {
                            self.layer_focus = Some(layer_root);
                            self.update_focus();
                        }
                    } else {
                        if let Some(focused_layer) = &self.layer_focus {
                            if !self.layer_is_exclusive(focused_layer) {
                                self.layer_focus = None;
                            }
                        }
                        // Click to focus.
                        let clicked = self.space.element_under(loc).map(|(w, _)| w.clone());
                        if let Some(w) = clicked {
                            self.ws_mut().focus(&w);
                            self.update_focus();
                        } else {
                            self.update_focus();
                        }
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

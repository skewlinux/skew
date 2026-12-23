use smithay::{
    desktop::Window,
    input::pointer::{
        AxisFrame, ButtonEvent, GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent,
        GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent,
        GestureSwipeEndEvent, GestureSwipeUpdateEvent, GrabStartData, MotionEvent, PointerGrab,
        PointerInnerHandle, RelativeMotionEvent,
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point},
};

use crate::state::Veyra;

const BTN_LEFT: u32 = 0x110;

/// Interactive move of a floating window, started by the client (xdg move request).
pub struct MoveGrab {
    pub start_data: GrabStartData<Veyra>,
    pub window: Window,
    pub initial: Point<i32, Logical>,
}

type Handle<'a> = PointerInnerHandle<'a, Veyra>;

impl PointerGrab<Veyra> for MoveGrab {
    fn motion(
        &mut self,
        data: &mut Veyra,
        handle: &mut Handle<'_>,
        _f: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, None, event);
        let delta = event.location - self.start_data.location;
        let loc = (self.initial.to_f64() + delta).to_i32_round();
        data.space.map_element(self.window.clone(), loc, true);
    }

    fn relative_motion(
        &mut self,
        data: &mut Veyra,
        handle: &mut Handle<'_>,
        focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(data, focus, event);
    }

    fn button(&mut self, data: &mut Veyra, handle: &mut Handle<'_>, event: &ButtonEvent) {
        handle.button(data, event);
        if !handle.current_pressed().contains(&BTN_LEFT) {
            handle.unset_grab(self, data, event.serial, event.time, true);
        }
    }

    fn axis(&mut self, data: &mut Veyra, handle: &mut Handle<'_>, details: AxisFrame) {
        handle.axis(data, details)
    }
    fn frame(&mut self, data: &mut Veyra, handle: &mut Handle<'_>) {
        handle.frame(data)
    }
    fn gesture_swipe_begin(
        &mut self,
        data: &mut Veyra,
        handle: &mut Handle<'_>,
        e: &GestureSwipeBeginEvent,
    ) {
        handle.gesture_swipe_begin(data, e)
    }
    fn gesture_swipe_update(
        &mut self,
        data: &mut Veyra,
        handle: &mut Handle<'_>,
        e: &GestureSwipeUpdateEvent,
    ) {
        handle.gesture_swipe_update(data, e)
    }
    fn gesture_swipe_end(
        &mut self,
        data: &mut Veyra,
        handle: &mut Handle<'_>,
        e: &GestureSwipeEndEvent,
    ) {
        handle.gesture_swipe_end(data, e)
    }
    fn gesture_pinch_begin(
        &mut self,
        data: &mut Veyra,
        handle: &mut Handle<'_>,
        e: &GesturePinchBeginEvent,
    ) {
        handle.gesture_pinch_begin(data, e)
    }
    fn gesture_pinch_update(
        &mut self,
        data: &mut Veyra,
        handle: &mut Handle<'_>,
        e: &GesturePinchUpdateEvent,
    ) {
        handle.gesture_pinch_update(data, e)
    }
    fn gesture_pinch_end(
        &mut self,
        data: &mut Veyra,
        handle: &mut Handle<'_>,
        e: &GesturePinchEndEvent,
    ) {
        handle.gesture_pinch_end(data, e)
    }
    fn gesture_hold_begin(
        &mut self,
        data: &mut Veyra,
        handle: &mut Handle<'_>,
        e: &GestureHoldBeginEvent,
    ) {
        handle.gesture_hold_begin(data, e)
    }
    fn gesture_hold_end(
        &mut self,
        data: &mut Veyra,
        handle: &mut Handle<'_>,
        e: &GestureHoldEndEvent,
    ) {
        handle.gesture_hold_end(data, e)
    }

    fn start_data(&self) -> &GrabStartData<Veyra> {
        &self.start_data
    }

    fn unset(&mut self, data: &mut Veyra) {
        data.remember_floating_geometry(&self.window);
    }
}

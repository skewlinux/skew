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

use crate::{
    layout::{resize_rect, Edges, Rect},
    state::Skew,
};

pub const BTN_LEFT: u32 = 0x110;
pub const BTN_RIGHT: u32 = 0x111;

/// Pointer-grab methods both grabs pass straight through to the client.
macro_rules! forward_rest {
    () => {
        fn relative_motion(
            &mut self,
            data: &mut Skew,
            handle: &mut Handle<'_>,
            focus: Option<(WlSurface, Point<f64, Logical>)>,
            event: &RelativeMotionEvent,
        ) {
            handle.relative_motion(data, focus, event);
        }
        fn axis(&mut self, data: &mut Skew, handle: &mut Handle<'_>, details: AxisFrame) {
            handle.axis(data, details)
        }
        fn frame(&mut self, data: &mut Skew, handle: &mut Handle<'_>) {
            handle.frame(data)
        }
        fn gesture_swipe_begin(
            &mut self,
            d: &mut Skew,
            h: &mut Handle<'_>,
            e: &GestureSwipeBeginEvent,
        ) {
            h.gesture_swipe_begin(d, e)
        }
        fn gesture_swipe_update(
            &mut self,
            d: &mut Skew,
            h: &mut Handle<'_>,
            e: &GestureSwipeUpdateEvent,
        ) {
            h.gesture_swipe_update(d, e)
        }
        fn gesture_swipe_end(
            &mut self,
            d: &mut Skew,
            h: &mut Handle<'_>,
            e: &GestureSwipeEndEvent,
        ) {
            h.gesture_swipe_end(d, e)
        }
        fn gesture_pinch_begin(
            &mut self,
            d: &mut Skew,
            h: &mut Handle<'_>,
            e: &GesturePinchBeginEvent,
        ) {
            h.gesture_pinch_begin(d, e)
        }
        fn gesture_pinch_update(
            &mut self,
            d: &mut Skew,
            h: &mut Handle<'_>,
            e: &GesturePinchUpdateEvent,
        ) {
            h.gesture_pinch_update(d, e)
        }
        fn gesture_pinch_end(
            &mut self,
            d: &mut Skew,
            h: &mut Handle<'_>,
            e: &GesturePinchEndEvent,
        ) {
            h.gesture_pinch_end(d, e)
        }
        fn gesture_hold_begin(
            &mut self,
            d: &mut Skew,
            h: &mut Handle<'_>,
            e: &GestureHoldBeginEvent,
        ) {
            h.gesture_hold_begin(d, e)
        }
        fn gesture_hold_end(&mut self, d: &mut Skew, h: &mut Handle<'_>, e: &GestureHoldEndEvent) {
            h.gesture_hold_end(d, e)
        }
    };
}

/// Interactive move of a floating window: started by the client (xdg/X11 move
/// request, left button) or by mod + left-drag. Ends when `button` is released.
pub struct MoveGrab {
    pub start_data: GrabStartData<Skew>,
    pub window: Window,
    pub initial: Point<i32, Logical>,
    pub button: u32,
    /// Dragging a tiled window: it follows the pointer and, on release,
    /// swaps places with the tile under the pointer.
    pub tile: bool,
    pub last: Point<f64, Logical>,
}

type Handle<'a> = PointerInnerHandle<'a, Skew>;

impl PointerGrab<Skew> for MoveGrab {
    fn motion(
        &mut self,
        data: &mut Skew,
        handle: &mut Handle<'_>,
        _f: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, None, event);
        let delta = event.location - self.start_data.location;
        let loc = (self.initial.to_f64() + delta).to_i32_round();
        // The window may have been minimized mid-drag: keep it hidden.
        if data.space.element_location(&self.window).is_some() {
            data.space.map_element(self.window.clone(), loc, true);
        }
        self.last = event.location;
    }

    fn button(&mut self, data: &mut Skew, handle: &mut Handle<'_>, event: &ButtonEvent) {
        handle.button(data, event);
        if !handle.current_pressed().contains(&self.button) {
            handle.unset_grab(self, data, event.serial, event.time, true);
        }
    }

    forward_rest!();

    fn start_data(&self) -> &GrabStartData<Skew> {
        &self.start_data
    }

    fn unset(&mut self, data: &mut Skew) {
        if self.tile {
            data.drop_tile(&self.window, self.last);
        } else {
            data.remember_floating_geometry(&self.window);
        }
    }
}

/// Interactive resize of a floating window: started by the client (xdg/X11
/// resize request on a border) or by mod + right-drag (nearest corner).
pub struct ResizeGrab {
    pub start_data: GrabStartData<Skew>,
    pub window: Window,
    pub initial: Rect,
    pub edges: Edges,
    pub button: u32,
}

impl PointerGrab<Skew> for ResizeGrab {
    fn motion(
        &mut self,
        data: &mut Skew,
        handle: &mut Handle<'_>,
        _f: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, None, event);
        let d = (event.location - self.start_data.location).to_i32_round::<i32>();
        let rect = resize_rect(self.initial, self.edges, d.x, d.y);
        data.resize_step(&self.window, rect);
    }

    fn button(&mut self, data: &mut Skew, handle: &mut Handle<'_>, event: &ButtonEvent) {
        handle.button(data, event);
        if !handle.current_pressed().contains(&self.button) {
            handle.unset_grab(self, data, event.serial, event.time, true);
        }
    }

    forward_rest!();

    fn start_data(&self) -> &GrabStartData<Skew> {
        &self.start_data
    }

    fn unset(&mut self, data: &mut Skew) {
        data.resize_end(&self.window);
    }
}

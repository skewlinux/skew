//! Window motion (M4): tiled windows glide to their new place with Forma
//! springs when the layout changes (a window opens or closes, a split moves,
//! swaps, gaps), instead of jumping; new windows fade in and closed ones fade
//! out (from a snapshot of their last frame, since the client's buffers are gone).
//!
//! Only the on-screen position animates. Clients are configured with their
//! final size at once, so nothing waits on an animation and input follows what
//! is drawn. Springs keep their velocity when retargeted, so a layout change in
//! the middle of an animation continues smoothly (AGENTS.md: animations are
//! interruptible). The theme's motion level picks the spring, and `off`
//! disables motion entirely.
//!
//! Only tiled windows animate: floating windows are moved by the user's
//! pointer, which must not lag behind a spring. If something else moves an
//! animating window (a drag), its animation is dropped.

use std::time::Instant;

use crate::shaders::SurfaceShot;
use forma::{MotionLevel, Spring, SpringParams};
use smithay::{
    backend::renderer::gles::GlesTexProgram,
    desktop::Window,
    utils::{Physical, Point, Rectangle},
};

/// Layout moves are small and frequent: the snappy preset.
const LAYOUT_SPRING: SpringParams = SpringParams::SNAPPY;
/// Opening windows fade in on the same preset; opacity is clamped, so its
/// slight overshoot never shows.
const OPEN_SPRING: SpringParams = SpringParams::SNAPPY;

/// Closing windows fade out on the same preset.
const CLOSE_SPRING: SpringParams = SpringParams::SNAPPY;

/// Workspace switches move the whole screen: the same snappy preset keeps
/// them brief, and reduced motion removes the overshoot.
const SLIDE_SPRING: SpringParams = SpringParams::SNAPPY;

/// A snapshot older than this is not what's on screen (the window was hidden).
const SNAPSHOT_MAX_AGE: std::time::Duration = std::time::Duration::from_millis(250);

/// The elements a window was last drawn with, on one output.
pub struct Snapshot {
    pub output: String,
    pub elements: Vec<SurfaceShot>,
    pub clip: Option<(GlesTexProgram, Rectangle<i32, Physical>, f64)>,
    /// The window's title bar, if it had one, so it fades and slides too.
    pub decor: Option<crate::decor::DecorShot>,
    taken: Instant,
}

impl Snapshot {
    pub fn new(
        output: String,
        elements: Vec<SurfaceShot>,
        clip: Option<(GlesTexProgram, Rectangle<i32, Physical>, f64)>,
    ) -> Self {
        Self {
            output,
            elements,
            clip,
            decor: None,
            taken: Instant::now(),
        }
    }

    pub fn with_decor(mut self, decor: Option<crate::decor::DecorShot>) -> Self {
        self.decor = decor;
        self
    }
}

/// Workspace switch on one output: the new workspace slides in from one
/// side while a snapshot of the old one slides out the other.
struct Slide {
    output: String,
    /// Offset of the incoming workspace, from ±width to 0.
    offset: Spring,
    /// +1 when the new workspace comes from the right.
    dir: f64,
    width: f64,
    leaving: Vec<Snapshot>,
}

struct Closing {
    snapshot: Snapshot,
    opacity: Spring,
}

/// Longest step taken at once; after a stall (VT switch, suspend) the
/// animation resumes instead of jumping several seconds ahead in one frame.
const MAX_STEP: f64 = 0.05;

struct Moving {
    window: Window,
    x: Spring,
    y: Spring,
    /// Where it was last mapped, to notice when something else moved it.
    mapped: Point<i32, smithay::utils::Logical>,
}

struct Fading {
    window: Window,
    opacity: Spring,
}

#[derive(Default)]
pub struct Animator {
    moving: Vec<Moving>,
    fading: Vec<Fading>,
    snapshots: Vec<(Window, Snapshot)>,
    closing: Vec<Closing>,
    slides: Vec<Slide>,
    last_tick: Option<Instant>,
}

impl Animator {
    /// Fade a newly opened window in.
    pub fn appear(&mut self, window: &Window, motion: MotionLevel) {
        let Some(params) = motion.apply(OPEN_SPRING) else {
            return;
        };
        if !self.is_animating() {
            self.last_tick = None;
        }
        let mut opacity = Spring::new(0.0, Some(params));
        opacity.set_target(1.0);
        self.fading.push(Fading {
            window: window.clone(),
            opacity,
        });
    }

    /// Record what a window was just drawn with, in case it closes.
    pub fn remember(&mut self, window: &Window, snapshot: Snapshot) {
        // Drop snapshots of windows no longer drawn (hidden workspaces), so
        // their buffers are not kept alive.
        self.snapshots
            .retain(|(_, s)| s.taken.elapsed() <= SNAPSHOT_MAX_AGE);
        match self.snapshots.iter_mut().find(|(w, _)| w == window) {
            Some(slot) => slot.1 = snapshot,
            None => self.snapshots.push((window.clone(), snapshot)),
        }
    }

    /// A window closed: fade its last frame out if it was on screen just now.
    pub fn close(&mut self, window: &Window, motion: MotionLevel) {
        let snapshot = self
            .snapshots
            .iter()
            .position(|(w, _)| w == window)
            .map(|i| self.snapshots.swap_remove(i).1);
        let start = f64::from(self.opacity(window));
        self.forget(window);
        let (Some(snapshot), Some(params)) = (snapshot, motion.apply(CLOSE_SPRING)) else {
            return;
        };
        if snapshot.taken.elapsed() > SNAPSHOT_MAX_AGE {
            return;
        }
        if !self.is_animating() {
            self.last_tick = None;
        }
        let mut opacity = Spring::new(start, Some(params));
        opacity.set_target(0.0);
        self.closing.push(Closing { snapshot, opacity });
    }

    /// Slide `output` (logical `width`) to another workspace; `leaving` are the
    /// windows of the workspace being hidden. `forward` = to a higher number,
    /// which comes in from the right.
    pub fn slide(
        &mut self,
        output: &str,
        width: f64,
        forward: bool,
        leaving: &[Window],
        motion: MotionLevel,
    ) {
        let Some(params) = motion.apply(SLIDE_SPRING) else {
            return;
        };
        let leaving = leaving
            .iter()
            .filter_map(|w| {
                let i = self.snapshots.iter().position(|(s, _)| s == w)?;
                let snap = self.snapshots.swap_remove(i).1;
                (snap.taken.elapsed() <= SNAPSHOT_MAX_AGE && snap.output == output).then_some(snap)
            })
            .collect();
        if !self.is_animating() {
            self.last_tick = None;
        }
        let dir = if forward { 1.0 } else { -1.0 };
        let mut offset = Spring::new(dir * width, Some(params));
        offset.set_target(0.0);
        self.slides.retain(|s| s.output != output);
        self.slides.push(Slide {
            output: output.to_string(),
            offset,
            dir,
            width,
            leaving,
        });
    }

    /// The slide on an output: logical x offset of the incoming workspace,
    /// x offset of the leaving one, and the leaving workspace's snapshots.
    pub fn slide_on(&self, output: &str) -> Option<(i32, i32, &[Snapshot])> {
        let s = self.slides.iter().find(|s| s.output == output)?;
        let incoming = s.offset.value;
        let leaving = incoming - s.dir * s.width;
        Some((incoming.round() as i32, leaving.round() as i32, &s.leaving))
    }

    /// Closing windows on an output, with their opacity, topmost first.
    pub fn closing_on<'a>(&'a self, output: &'a str) -> impl Iterator<Item = (&'a Snapshot, f32)> {
        self.closing
            .iter()
            .rev()
            .filter(move |c| c.snapshot.output == output)
            .map(|c| (&c.snapshot, c.opacity.value.clamp(0.0, 1.0) as f32))
    }

    /// Current opacity of a window, 0..=1.
    pub fn opacity(&self, window: &Window) -> f32 {
        self.fading
            .iter()
            .find(|f| &f.window == window)
            .map_or(1.0, |f| f.opacity.value.clamp(0.0, 1.0) as f32)
    }

    /// The position to map `window` at now, for a layout that puts it at
    /// `target`. `current` is where it is on screen now (`None` if it wasn't
    /// mapped, which starts it at the target).
    pub fn place(
        &mut self,
        window: &Window,
        current: Option<Point<i32, smithay::utils::Logical>>,
        target: Point<i32, smithay::utils::Logical>,
        motion: MotionLevel,
    ) -> Point<i32, smithay::utils::Logical> {
        let params = motion.apply(LAYOUT_SPRING);
        if let Some(m) = self.moving.iter_mut().find(|m| &m.window == window) {
            m.x.params = params;
            m.y.params = params;
            m.x.set_target(target.x as f64);
            m.y.set_target(target.y as f64);
            return m.mapped;
        }
        let Some(from) = current.filter(|c| *c != target && params.is_some()) else {
            return target;
        };
        let mut x = Spring::new(from.x as f64, params);
        let mut y = Spring::new(from.y as f64, params);
        x.set_target(target.x as f64);
        y.set_target(target.y as f64);
        if !self.is_animating() {
            // Don't count the idle time before this animation as a step.
            self.last_tick = None;
        }
        self.moving.push(Moving {
            window: window.clone(),
            x,
            y,
            mapped: from,
        });
        from
    }

    /// Stop moving a window (it is placed without a spring, e.g. floating).
    pub fn stop_moving(&mut self, window: &Window) {
        self.moving.retain(|m| &m.window != window);
    }

    /// Drop every animation of a window that was unmapped.
    pub fn forget(&mut self, window: &Window) {
        self.moving.retain(|m| &m.window != window);
        self.fading.retain(|f| &f.window != window);
        self.snapshots.retain(|(w, _)| w != window);
    }

    pub fn is_animating(&self) -> bool {
        !self.moving.is_empty()
            || !self.fading.is_empty()
            || !self.closing.is_empty()
            || !self.slides.is_empty()
    }

    /// Advance every animation to `now`. `location` reports where a window is
    /// mapped now; returns the windows to move and their new positions.
    pub fn tick(
        &mut self,
        now: Instant,
        location: impl Fn(&Window) -> Option<Point<i32, smithay::utils::Logical>>,
    ) -> Vec<(Window, Point<i32, smithay::utils::Logical>)> {
        let dt = self
            .last_tick
            .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f64())
            .min(MAX_STEP);
        self.last_tick = Some(now);
        // Windows are added before their first buffer arrives; hold the fade
        // at 0 until there is something to show, or it would finish unseen.
        self.fading.retain_mut(|f| {
            if f.window.bbox().is_empty() {
                return true;
            }
            f.opacity.step(dt)
        });
        self.slides.retain_mut(|s| s.offset.step(dt));
        self.closing
            .retain_mut(|c| c.opacity.step(dt) && c.opacity.value > 0.005);
        let mut moves = Vec::new();
        self.moving.retain_mut(|m| {
            if location(&m.window) != Some(m.mapped) {
                return false;
            }
            let moving_x = m.x.step(dt);
            let moving_y = m.y.step(dt);
            let pos = Point::from((m.x.value.round() as i32, m.y.value.round() as i32));
            if pos != m.mapped {
                m.mapped = pos;
                moves.push((m.window.clone(), pos));
            }
            moving_x || moving_y
        });
        moves
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_reaches_target_and_motion_off_snaps() {
        let mut x = Spring::new(0.0, MotionLevel::Default.apply(LAYOUT_SPRING));
        x.set_target(100.0);
        let mut t = 0.0;
        while x.step(1.0 / 60.0) {
            t += 1.0 / 60.0;
            assert!(t < 2.0, "never settled");
        }
        assert!((x.value - 100.0).abs() < 0.01);
        assert_eq!(MotionLevel::Off.apply(LAYOUT_SPRING), None);
    }
}

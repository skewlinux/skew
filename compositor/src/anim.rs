//! Window motion (M4): tiled windows glide to their new place with Forma
//! springs when the layout changes (a window opens or closes, master ratio,
//! swaps, gaps), instead of jumping, and new windows fade in.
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

use forma::{MotionLevel, Spring, SpringParams};
use smithay::{desktop::Window, utils::Point};

/// Layout moves are small and frequent: the snappy preset.
const LAYOUT_SPRING: SpringParams = SpringParams::SNAPPY;
/// Opening windows fade in on the same preset; opacity is clamped, so its
/// slight overshoot never shows.
const OPEN_SPRING: SpringParams = SpringParams::SNAPPY;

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
    }

    pub fn is_animating(&self) -> bool {
        !self.moving.is_empty() || !self.fading.is_empty()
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

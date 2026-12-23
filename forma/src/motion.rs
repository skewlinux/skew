//! Interruptible springs (docs/DESIGN.md §4).
//!
//! Springs are solved analytically per step instead of integrated numerically, so a
//! long frame (or a dropped one) can't make them explode or overshoot more than the
//! parameters say.

use std::f64::consts::TAU;

/// Spring parameters: damping ratio ζ and response (the undamped period).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringParams {
    /// ζ: < 1 overshoots, 1 is critically damped, > 1 is sluggish.
    pub damping_ratio: f64,
    /// Undamped period in seconds; stiffness = (2π / response)².
    pub response: f64,
}

impl SpringParams {
    /// Window operations (default).
    pub const SNAPPY: Self = Self {
        damping_ratio: 0.9,
        response: 0.25,
    };
    /// Dock and tiles: a little overshoot.
    pub const EXPRESSIVE: Self = Self {
        damping_ratio: 0.75,
        response: 0.3,
    };
    /// Colour and scheme changes.
    pub const GENTLE: Self = Self {
        damping_ratio: 1.0,
        response: 0.4,
    };

    fn omega(self) -> f64 {
        TAU / self.response.max(1e-3)
    }
}

/// The Motion setting (DESIGN §4, §7). Also follows the system reduced-motion flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MotionLevel {
    /// No animation: values jump to their target.
    Off,
    /// Short, critically damped: no overshoot.
    Reduced,
    #[default]
    Default,
    /// More overshoot.
    Playful,
}

impl MotionLevel {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "off" => Self::Off,
            "reduced" => Self::Reduced,
            "default" => Self::Default,
            "playful" => Self::Playful,
            _ => return None,
        })
    }

    /// The name used in theme files (inverse of [`MotionLevel::parse`]).
    pub fn as_str(self) -> &'static str {
        match self {
            MotionLevel::Off => "off",
            MotionLevel::Reduced => "reduced",
            MotionLevel::Default => "default",
            MotionLevel::Playful => "playful",
        }
    }

    /// Adjusts a preset for this level. `None` means "don't animate".
    pub fn apply(self, p: SpringParams) -> Option<SpringParams> {
        match self {
            MotionLevel::Off => None,
            MotionLevel::Reduced => Some(SpringParams {
                damping_ratio: p.damping_ratio.max(1.0),
                response: p.response * 0.6,
            }),
            MotionLevel::Default => Some(p),
            MotionLevel::Playful => Some(SpringParams {
                damping_ratio: (p.damping_ratio * 0.75).max(0.45),
                response: p.response * 1.15,
            }),
        }
    }
}

/// A scalar spring. Retargeting keeps position and velocity, so animations can be
/// interrupted mid-flight without a jump.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    pub value: f64,
    pub velocity: f64,
    pub target: f64,
    /// `None` = motion off: [`Spring::set_target`] jumps.
    pub params: Option<SpringParams>,
}

/// Distance and speed below which a spring counts as settled (in the animated unit).
pub const SETTLE_EPSILON: f64 = 0.01;

impl Spring {
    pub fn new(value: f64, params: Option<SpringParams>) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
            params,
        }
    }

    pub fn set_target(&mut self, target: f64) {
        self.target = target;
        if self.params.is_none() {
            self.snap();
        }
    }

    pub fn snap(&mut self) {
        self.value = self.target;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < SETTLE_EPSILON && self.velocity.abs() < SETTLE_EPSILON
    }

    /// Advances by `dt` seconds. Returns true while still moving.
    pub fn step(&mut self, dt: f64) -> bool {
        let Some(p) = self.params else {
            self.snap();
            return false;
        };
        if dt <= 0.0 {
            return !self.is_settled();
        }
        let w = p.omega();
        let z = p.damping_ratio;
        let x0 = self.value - self.target;
        let v0 = self.velocity;
        let (x, v) = if (z - 1.0).abs() < 1e-6 {
            let e = (-w * dt).exp();
            let c = v0 + w * x0;
            ((x0 + c * dt) * e, (v0 - w * c * dt) * e)
        } else if z < 1.0 {
            let wd = w * (1.0 - z * z).sqrt();
            let e = (-z * w * dt).exp();
            let (s, c) = (wd * dt).sin_cos();
            (
                e * (x0 * c + (v0 + z * w * x0) / wd * s),
                e * (v0 * c - (z * w * v0 + w * w * x0) / wd * s),
            )
        } else {
            let r = (z * z - 1.0).sqrt();
            let (r1, r2) = (-w * (z - r), -w * (z + r));
            let c2 = (v0 - r1 * x0) / (r2 - r1);
            let c1 = x0 - c2;
            let (e1, e2) = ((r1 * dt).exp(), (r2 * dt).exp());
            (c1 * e1 + c2 * e2, r1 * c1 * e1 + r2 * c2 * e2)
        };
        self.value = self.target + x;
        self.velocity = v;
        if self.is_settled() {
            self.snap();
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mut s: Spring, secs: f64) -> (Spring, f64) {
        let mut peak = s.value;
        let mut t = 0.0;
        while t < secs {
            s.step(1.0 / 120.0);
            peak = peak.max(s.value);
            t += 1.0 / 120.0;
        }
        (s, peak)
    }

    #[test]
    fn presets_settle_without_or_with_bounded_overshoot() {
        for (p, max_peak) in [
            (SpringParams::SNAPPY, 1.01),
            (SpringParams::GENTLE, 1.0 + 1e-9),
            (SpringParams::EXPRESSIVE, 1.10),
        ] {
            let mut s = Spring::new(0.0, Some(p));
            s.set_target(1.0);
            let (s, peak) = run(s, 2.0);
            assert!(s.is_settled() && s.value == 1.0, "{p:?}");
            assert!(peak <= max_peak, "{p:?} peak {peak}");
        }
    }

    #[test]
    fn overdamped_and_critical_never_overshoot() {
        for z in [1.0, 1.5, 3.0] {
            let mut s = Spring::new(
                0.0,
                Some(SpringParams {
                    damping_ratio: z,
                    response: 0.3,
                }),
            );
            s.set_target(100.0);
            let (_, peak) = run(s, 3.0);
            assert!(peak <= 100.0 + 1e-9, "ζ={z} peak {peak}");
        }
    }

    #[test]
    fn retarget_keeps_position_and_velocity() {
        let mut s = Spring::new(0.0, Some(SpringParams::SNAPPY));
        s.set_target(1.0);
        for _ in 0..6 {
            s.step(1.0 / 60.0);
        }
        let (pos, vel) = (s.value, s.velocity);
        assert!(vel > 0.0);
        s.set_target(-1.0);
        assert_eq!((s.value, s.velocity), (pos, vel), "no jump on interruption");
        s.step(1.0 / 60.0);
        assert!(s.value > pos - 0.2, "momentum carries through the reversal");
    }

    #[test]
    fn long_frames_stay_stable() {
        let mut s = Spring::new(0.0, Some(SpringParams::EXPRESSIVE));
        s.set_target(1.0);
        s.step(5.0);
        assert!(s.is_settled() && s.value == 1.0);
    }

    #[test]
    fn motion_levels() {
        assert_eq!(MotionLevel::Off.apply(SpringParams::SNAPPY), None);
        let r = MotionLevel::Reduced
            .apply(SpringParams::EXPRESSIVE)
            .unwrap();
        assert!(r.damping_ratio >= 1.0 && r.response < SpringParams::EXPRESSIVE.response);
        let mut s = Spring::new(0.0, MotionLevel::Off.apply(SpringParams::SNAPPY));
        s.set_target(5.0);
        assert_eq!(s.value, 5.0, "motion off jumps");
        assert_eq!(MotionLevel::parse("playful"), Some(MotionLevel::Playful));
    }
}

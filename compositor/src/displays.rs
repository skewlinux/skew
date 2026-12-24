//! Per-monitor settings: mode, scale, position, on/off (M12 Displays).
//!
//! Stored in `$XDG_CONFIG_HOME/skew/displays.toml`, keyed by connector name
//! (`eDP-1`, `HDMI-A-1`, `Virtual-1`), which stays the same for a port:
//!
//! ```toml
//! [output."HDMI-A-1"]
//! enabled = true
//! mode = "2560x1440@143.912"   # width x height @ refresh in Hz
//! scale = 1.25
//! position = [1920, 0]         # logical pixels
//! ```
//!
//! Anything left out falls back to the default: the monitor's preferred
//! mode, `general.scale` from compositor.toml, and left-to-right placement.
//! The compositor writes this file itself, only when a change is confirmed
//! (`displays-confirm` over IPC), never while a change is on trial: a
//! change is applied at once and reverted after `REVERT_AFTER` unless
//! confirmed, so a mode the monitor cannot show fixes itself.

use std::{collections::BTreeMap, path::PathBuf, time::Duration};

use serde::Deserialize;

/// How long a change stays on trial before it is reverted.
pub const REVERT_AFTER: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeSpec {
    pub width: i32,
    pub height: i32,
    /// Refresh rate in mHz (as DRM and Smithay's `Mode` report it).
    pub refresh: i32,
}

impl ModeSpec {
    /// "1920x1080@60" or "1920x1080@59.951" (Hz).
    pub fn parse(s: &str) -> Result<Self, String> {
        let bad = || format!("mode '{s}': expected WIDTHxHEIGHT@HZ, e.g. 1920x1080@60");
        let (size, hz) = s.split_once('@').ok_or_else(bad)?;
        let (w, h) = size.split_once('x').ok_or_else(bad)?;
        let width: i32 = w.trim().parse().map_err(|_| bad())?;
        let height: i32 = h.trim().parse().map_err(|_| bad())?;
        let hz: f64 = hz.trim().parse().map_err(|_| bad())?;
        if !(1..=16384).contains(&width)
            || !(1..=16384).contains(&height)
            || !(1.0..=1000.0).contains(&hz)
        {
            return Err(bad());
        }
        Ok(Self {
            width,
            height,
            refresh: (hz * 1000.0).round() as i32,
        })
    }

    pub fn to_string_hz(self) -> String {
        format!(
            "{}x{}@{:.3}",
            self.width,
            self.height,
            f64::from(self.refresh) / 1000.0
        )
    }

    /// Same size and a refresh within 0.5 Hz: EDID rates such as 59.94 and
    /// 59.95 name the same mode on different cables/drivers.
    pub fn matches(self, width: i32, height: i32, refresh: i32) -> bool {
        self.width == width && self.height == height && (self.refresh - refresh).abs() <= 500
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputSettings {
    pub enabled: bool,
    pub mode: Option<ModeSpec>,
    pub scale: Option<f64>,
    pub position: Option<(i32, i32)>,
}

impl Default for OutputSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: None,
            scale: None,
            position: None,
        }
    }
}

pub type Settings = BTreeMap<String, OutputSettings>;

pub const SCALE_RANGE: std::ops::RangeInclusive<f64> = 0.5..=4.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    #[serde(default)]
    output: BTreeMap<String, RawOutput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOutput {
    enabled: Option<bool>,
    mode: Option<String>,
    scale: Option<f64>,
    position: Option<[i32; 2]>,
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn from_raw(name: &str, raw: RawOutput) -> Result<OutputSettings, String> {
    if !valid_name(name) {
        return Err(format!("output name '{name}' is not a connector name"));
    }
    let scale = match raw.scale {
        Some(s) if !SCALE_RANGE.contains(&s) => {
            return Err(format!("{name}: scale {s} outside 0.5..=4.0"))
        }
        s => s,
    };
    let position = match raw.position {
        Some([x, y]) if x.abs() > 100_000 || y.abs() > 100_000 => {
            return Err(format!("{name}: position out of range"))
        }
        p => p.map(|[x, y]| (x, y)),
    };
    Ok(OutputSettings {
        enabled: raw.enabled.unwrap_or(true),
        mode: raw.mode.as_deref().map(ModeSpec::parse).transpose()?,
        scale,
        position,
    })
}

pub fn parse(text: &str) -> Result<Settings, String> {
    let raw: RawFile = toml::from_str(text).map_err(|e| e.to_string())?;
    raw.output
        .into_iter()
        .map(|(name, o)| from_raw(&name, o).map(|s| (name, s)))
        .collect()
}

pub fn format(settings: &Settings) -> String {
    let mut out = String::from(
        "# Monitor settings, written by skew-compositor when a change in Skew Control\n\
         # (Displays) is kept. Keys left out use the defaults: preferred mode,\n\
         # general.scale, left-to-right placement.\n",
    );
    for (name, s) in settings {
        out += &format!("\n[output.\"{name}\"]\nenabled = {}\n", s.enabled);
        if let Some(m) = s.mode {
            out += &format!("mode = \"{}\"\n", m.to_string_hz());
        }
        if let Some(scale) = s.scale {
            out += &format!("scale = {scale}\n");
        }
        if let Some((x, y)) = s.position {
            out += &format!("position = [{x}, {y}]\n");
        }
    }
    out
}

/// A change requested over IPC, as JSON:
/// `{"HDMI-A-1": {"enabled": true, "mode": "1920x1080@60", "scale": 1.25, "x": 0, "y": 0}}`.
/// Outputs left out keep their settings.
pub fn parse_request(json: &str, current: &Settings) -> Result<Settings, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Req {
        enabled: Option<bool>,
        mode: Option<String>,
        scale: Option<f64>,
        x: Option<i32>,
        y: Option<i32>,
    }
    let req: BTreeMap<String, Req> =
        serde_json::from_str(json).map_err(|e| format!("bad displays request: {e}"))?;
    let mut next = current.clone();
    for (name, r) in req {
        let entry = next.entry(name.clone()).or_default();
        let position = match (r.x, r.y) {
            (Some(x), Some(y)) => Some([x, y]),
            (None, None) => entry.position.map(|(x, y)| [x, y]),
            _ => return Err(format!("{name}: give both x and y")),
        };
        *entry = from_raw(
            &name,
            RawOutput {
                enabled: Some(r.enabled.unwrap_or(entry.enabled)),
                mode: r.mode.or(entry.mode.map(ModeSpec::to_string_hz)),
                scale: r.scale.or(entry.scale),
                position,
            },
        )?;
    }
    Ok(next)
}

pub fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("skew").join("displays.toml"))
}

/// The saved settings; a missing file is no settings, a broken one is
/// reported and ignored (monitors then use their defaults).
pub fn load() -> Settings {
    let Some(path) = path() else {
        return Settings::new();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text).unwrap_or_else(|e| {
            tracing::warn!(path = %path.display(), error = %e, "displays.toml ignored");
            Settings::new()
        }),
        Err(_) => Settings::new(),
    }
}

pub fn save(settings: &Settings) -> Result<(), String> {
    let path = path().ok_or("no config directory: set HOME")?;
    let dir = path.parent().expect("has a parent");
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, format(settings)).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Human name for a connector: "Built-in display" for laptop panels.
pub fn label(name: &str) -> String {
    let builtin = ["eDP", "LVDS", "DSI"].iter().any(|p| name.starts_with(p));
    if builtin {
        "Built-in display".into()
    } else if name.starts_with("Virtual") {
        "Virtual display".into()
    } else {
        format!("{} display", name.split('-').next().unwrap_or(name))
    }
}

impl crate::state::Skew {
    /// Puts a Displays change on trial: applied now, saved only when kept
    /// (`displays_keep`), and undone after `REVERT_AFTER` otherwise, so a
    /// mode the monitor cannot show fixes itself.
    pub fn displays_try(&mut self, json: &str) -> Result<(), String> {
        let next = parse_request(json, &self.displays)?;
        // A second change during a trial still reverts to the last kept state.
        let previous = match self.displays_trial.take() {
            Some((prev, token)) => {
                self.loop_handle.remove(token);
                prev
            }
            None => self.displays.clone(),
        };
        if let Err(e) = crate::drm::apply_displays(self, next) {
            if previous != self.displays {
                self.displays_trial = Some((previous, self.arm_revert()));
            }
            return Err(e);
        }
        let token = self.arm_revert();
        self.displays_trial = Some((previous, token));
        Ok(())
    }

    fn arm_revert(&mut self) -> smithay::reexports::calloop::RegistrationToken {
        use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
        self.loop_handle
            .insert_source(Timer::from_duration(REVERT_AFTER), |_, _, state| {
                tracing::info!("display change not kept: reverting");
                // This timer drops itself (TimeoutAction::Drop), so its token
                // is not removed again.
                if let Some((prev, _)) = state.displays_trial.take() {
                    if let Err(e) = crate::drm::apply_displays(state, prev) {
                        tracing::warn!(error = %e, "display revert failed");
                    }
                }
                TimeoutAction::Drop
            })
            .expect("timer source")
    }

    /// Keeps the change on trial and writes it to displays.toml.
    pub fn displays_keep(&mut self) -> Result<(), String> {
        if let Some((_, token)) = self.displays_trial.take() {
            self.loop_handle.remove(token);
        }
        save(&self.displays)
    }

    /// Undoes the change on trial now.
    pub fn displays_revert(&mut self) -> Result<(), String> {
        match self.displays_trial.take() {
            Some((prev, token)) => {
                self.loop_handle.remove(token);
                crate::drm::apply_displays(self, prev)
            }
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_parse_and_match() {
        let m = ModeSpec::parse("2560x1440@143.912").unwrap();
        assert_eq!((m.width, m.height, m.refresh), (2560, 1440, 143_912));
        assert!(m.matches(2560, 1440, 144_000));
        assert!(!m.matches(2560, 1440, 120_000));
        assert_eq!(ModeSpec::parse("1920x1080@60").unwrap().refresh, 60_000);
        assert!(ModeSpec::parse("1920x1080").is_err());
        assert!(ModeSpec::parse("0x1080@60").is_err());
    }

    #[test]
    fn file_round_trips() {
        let text = "[output.\"HDMI-A-1\"]\nmode = \"1920x1080@60\"\nscale = 1.25\nposition = [1920, 0]\n\n[output.\"eDP-1\"]\nenabled = false\n";
        let s = parse(text).unwrap();
        assert_eq!(s["HDMI-A-1"].scale, Some(1.25));
        assert_eq!(s["HDMI-A-1"].position, Some((1920, 0)));
        assert!(!s["eDP-1"].enabled);
        assert_eq!(parse(&format(&s)).unwrap(), s);
    }

    #[test]
    fn rejects_bad_values() {
        assert!(parse("[output.\"X-1\"]\nscale = 9.0\n").is_err());
        assert!(parse("[output.\"a b\"]\nscale = 1.0\n").is_err());
        assert!(parse("[output.\"X-1\"]\nbogus = 1\n").is_err());
    }

    #[test]
    fn requests_merge_into_current() {
        let cur = parse("[output.\"HDMI-A-1\"]\nscale = 2.0\n").unwrap();
        let next = parse_request(
            r#"{"HDMI-A-1": {"mode": "1280x720@60"}, "eDP-1": {"enabled": false}}"#,
            &cur,
        )
        .unwrap();
        assert_eq!(next["HDMI-A-1"].scale, Some(2.0));
        assert_eq!(next["HDMI-A-1"].mode.unwrap().width, 1280);
        assert!(!next["eDP-1"].enabled);
        assert!(parse_request(r#"{"X-1": {"x": 1}}"#, &cur).is_err());
    }

    #[test]
    fn labels() {
        assert_eq!(label("eDP-1"), "Built-in display");
        assert_eq!(label("HDMI-A-1"), "HDMI display");
        assert_eq!(label("Virtual-1"), "Virtual display");
    }
}

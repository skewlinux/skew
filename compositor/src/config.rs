//! Compositor configuration.
//!
//! Precedence: built-in defaults < `compositor.toml` < command-line flags.
//! The file is `$XDG_CONFIG_HOME/skew/compositor.toml` (else
//! `~/.config/skew/compositor.toml`), falling back to `/etc/skew/compositor.toml`.
//! Unknown keys and invalid values are errors, so typos are reported instead
//! of silently ignored. See docs/CONFIGURATION.md.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{
    keymap::{Keymap, Preset},
    layout::{DesktopMode, LayoutKind, TilingParams},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modifier {
    #[serde(alias = "logo")]
    Super,
    Alt,
    Ctrl,
}

impl Modifier {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "super" | "logo" => Some(Self::Super),
            "alt" => Some(Self::Alt),
            "ctrl" => Some(Self::Ctrl),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyboardConfig {
    pub layout: String,
    pub variant: String,
    pub options: Option<String>,
    pub model: String,
    pub repeat_rate: i32,
    pub repeat_delay: i32,
}

/// Mouse and touchpad settings (`[input.mouse]`, `[input.touchpad]`), applied
/// to every libinput device that supports them (see `drm::apply_pointer_config`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerConfig {
    /// libinput acceleration speed, -1.0 (slow) ..= 1.0 (fast).
    pub mouse_speed: f64,
    pub mouse_natural_scroll: bool,
    pub touchpad_speed: f64,
    pub touchpad_natural_scroll: bool,
    pub tap_to_click: bool,
    pub disable_while_typing: bool,
}

impl Default for PointerConfig {
    fn default() -> Self {
        Self {
            mouse_speed: 0.0,
            mouse_natural_scroll: false,
            touchpad_speed: 0.0,
            touchpad_natural_scroll: true,
            tap_to_click: true,
            disable_while_typing: true,
        }
    }
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            layout: String::new(),
            variant: String::new(),
            options: None,
            model: String::new(),
            repeat_rate: 25,
            repeat_delay: 200,
        }
    }
}

/// Fully resolved configuration.
#[derive(Debug, Clone)]
pub struct Config {
    pub keymap: Preset,
    /// Replaces Super in every binding (for nested sessions whose host grabs Super).
    pub modifier: Modifier,
    /// Custom bindings layered over the preset; an empty command unbinds.
    pub binds: Vec<(String, String)>,
    pub terminal: String,
    /// Command for `spawn-browser` (Super+Shift+Return in the Skew preset).
    pub browser: String,
    /// Command for `spawn-launcher` (Super+Space): app/settings search. When
    /// Skew Shell is connected and the user has not overridden `launcher`,
    /// Super+Space toggles the shell's search overlay instead.
    pub launcher: String,
    /// True when `general.launcher` was explicitly configured in the file.
    pub launcher_custom: bool,
    /// Desktop mode: classic, modern, or tiling.
    pub mode: DesktopMode,
    /// Commands spawned once at startup (not on reload).
    pub startup: Vec<String>,
    pub default_layout: LayoutKind,
    pub tiling: TilingParams,
    /// Width of the compositor-drawn border around tiled windows, 0..=32
    /// logical pixels (0 disables it). Drawn inside the tile, so gaps and
    /// window positions do not depend on it.
    pub border_width: i32,
    pub keyboard: KeyboardConfig,
    pub pointer: PointerConfig,
    /// Start Xwayland for X11 apps (read at startup only).
    pub xwayland: bool,
    /// Output scale factor, 0.5..=4.0 (fractional values allowed). Applied live.
    pub scale: f64,
    /// File the config was loaded from, if any.
    pub path: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            keymap: Preset::Skew,
            modifier: Modifier::Super,
            binds: Vec::new(),
            terminal: "foot".into(),
            browser: "chromium".into(),
            launcher: "fuzzel".into(),
            launcher_custom: false,
            mode: DesktopMode::Classic,
            startup: Vec::new(),
            default_layout: LayoutKind::Floating,
            tiling: TilingParams::default(),
            border_width: crate::border::DEFAULT_WIDTH,
            keyboard: KeyboardConfig::default(),
            pointer: PointerConfig::default(),
            xwayland: true,
            scale: 1.0,
            path: None,
        }
    }
}

// ---- file schema ---------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    #[serde(default)]
    general: General,
    #[serde(default)]
    layout: LayoutSection,
    #[serde(default)]
    keybindings: KeybindingsSection,
    #[serde(default)]
    input: InputSection,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct General {
    terminal: Option<String>,
    browser: Option<String>,
    launcher: Option<String>,
    mode: Option<DesktopMode>,
    startup: Option<Vec<String>>,
    xwayland: Option<bool>,
    scale: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayoutSection {
    default: Option<LayoutKind>,
    outer_gap: Option<i32>,
    inner_gap: Option<i32>,
    /// `master_ratio` was its name with the master/stack layout.
    #[serde(alias = "master_ratio")]
    split_ratio: Option<f32>,
    border_width: Option<i32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeybindingsSection {
    preset: Option<String>,
    modifier: Option<Modifier>,
    #[serde(default)]
    bind: toml::Table,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct InputSection {
    #[serde(default)]
    keyboard: KeyboardSection,
    #[serde(default)]
    mouse: MouseSection,
    #[serde(default)]
    touchpad: TouchpadSection,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct MouseSection {
    speed: Option<f64>,
    natural_scroll: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct TouchpadSection {
    speed: Option<f64>,
    natural_scroll: Option<bool>,
    tap_to_click: Option<bool>,
    disable_while_typing: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyboardSection {
    layout: Option<String>,
    variant: Option<String>,
    options: Option<String>,
    model: Option<String>,
    repeat_rate: Option<i32>,
    repeat_delay: Option<i32>,
}

// ---- command line ---------------------------------------------------------

/// Flags given on the command line; they override the file on every (re)load.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CliArgs {
    pub config: Option<PathBuf>,
    pub keymap: Option<Preset>,
    pub modifier: Option<Modifier>,
    pub mode: Option<DesktopMode>,
    pub terminal: Option<String>,
    pub commands: Vec<String>,
    /// Explicit `--backend`; without it, `main` picks winit inside another
    /// session (WAYLAND_DISPLAY or DISPLAY set) and DRM on a bare console.
    pub backend: Backend,
    pub backend_given: bool,
    /// Output sizes for the headless backend, in physical pixels.
    pub outputs: Vec<(i32, i32)>,
}

/// Where the compositor draws. `Headless` has no renderer and no input; it
/// exists for CI and multi-output tests (DRM/KMS is M3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Backend {
    #[default]
    Winit,
    Headless,
    /// Real session on DRM/KMS + libinput (from a TTY or display manager).
    Drm,
}

/// Parse `WIDTHxHEIGHT`, e.g. `1920x1080` (16..=16384 per side).
pub fn parse_output_size(s: &str) -> Result<(i32, i32), String> {
    let bad = || format!("invalid output size '{s}', expected WIDTHxHEIGHT like 1920x1080");
    let (w, h) = s.split_once('x').ok_or_else(bad)?;
    let (w, h): (i32, i32) = (w.parse().map_err(|_| bad())?, h.parse().map_err(|_| bad())?);
    if !(16..=16384).contains(&w) || !(16..=16384).contains(&h) {
        return Err(bad());
    }
    Ok((w, h))
}

impl CliArgs {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut cli = Self::default();
        let mut it = args.into_iter();
        while let Some(arg) = it.next() {
            let mut val = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
            match arg.as_str() {
                "--config" => cli.config = Some(val("--config")?.into()),
                "--modifier" => {
                    let v = val("--modifier")?;
                    cli.modifier =
                        Some(Modifier::parse(&v).ok_or_else(|| format!("unknown modifier '{v}'"))?);
                }
                "--keymap" => {
                    let v = val("--keymap")?;
                    cli.keymap =
                        Some(Preset::parse(&v).ok_or_else(|| format!("unknown keymap '{v}'"))?);
                }
                "--mode" => {
                    let v = val("--mode")?;
                    cli.mode =
                        Some(DesktopMode::parse(&v).ok_or_else(|| {
                            format!("unknown mode '{v}' (classic|modern|tiling)")
                        })?);
                }
                "--terminal" => cli.terminal = Some(val("--terminal")?),
                "-c" | "--command" => cli.commands.push(val("--command")?),
                "--backend" => {
                    cli.backend_given = true;
                    cli.backend = match val("--backend")?.as_str() {
                        "winit" => Backend::Winit,
                        "headless" => Backend::Headless,
                        "drm" | "tty" => Backend::Drm,
                        v => return Err(format!("unknown backend '{v}' (winit|headless|drm)")),
                    }
                }
                "--output" => cli.outputs.push(parse_output_size(&val("--output")?)?),
                other => return Err(format!("unknown argument '{other}'")),
            }
        }
        if !cli.outputs.is_empty() && cli.backend != Backend::Headless {
            return Err("--output is only supported with --backend headless".into());
        }
        Ok(cli)
    }
}

// ---- resolution -----------------------------------------------------------

/// Accepted output scale range (inclusive), matching docs/CONFIGURATION.md.
pub const SCALE_RANGE: (f64, f64) = (0.5, 4.0);

/// Config directory names, newest first. `veyra` is the project's former
/// name; its files are still read so existing setups keep working.
const CONFIG_DIRS: [&str; 2] = ["skew", "veyra"];

/// Where to look for the config file, in order.
pub fn default_paths() -> Vec<PathBuf> {
    let user_base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    let mut paths = Vec::new();
    for dir in CONFIG_DIRS {
        if let Some(base) = &user_base {
            paths.push(base.join(dir).join("compositor.toml"));
        }
    }
    for dir in CONFIG_DIRS {
        paths.push(PathBuf::from("/etc").join(dir).join("compositor.toml"));
    }
    paths
}

/// Whether `path` is under a pre-rename (`veyra`) config directory.
pub fn is_legacy_path(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == "veyra")
}

/// The file `load` would read: the `--config` path, else the first default that exists.
pub fn config_path(cli: &CliArgs) -> Option<PathBuf> {
    cli.config
        .clone()
        .or_else(|| default_paths().into_iter().find(|p| p.exists()))
}

/// Load and validate the configuration.
pub fn load(cli: &CliArgs) -> Result<Config, String> {
    let path = config_path(cli);
    if let Some(p) = path.as_ref().filter(|p| is_legacy_path(p)) {
        tracing::warn!(
            path = %p.display(),
            "reading config from the old 'veyra' directory; move it to ~/.config/skew/compositor.toml"
        );
    }
    let text = match &path {
        Some(p) => Some(std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?),
        None => None,
    };
    resolve(text.as_deref(), path.as_deref(), cli)
}

/// Pure resolution step (unit-tested): file text + CLI flags -> Config.
pub fn resolve(text: Option<&str>, path: Option<&Path>, cli: &CliArgs) -> Result<Config, String> {
    let where_ = path
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "config".into());
    let file: FileConfig = match text {
        Some(t) => toml::from_str(t).map_err(|e| format!("{where_}: {e}"))?,
        None => FileConfig::default(),
    };
    let mut c = Config {
        path: path.map(Path::to_path_buf),
        ..Config::default()
    };

    if let Some(t) = file.general.terminal {
        c.terminal = t;
    }
    if let Some(b) = file.general.browser {
        c.browser = b;
    }
    if let Some(l) = file.general.launcher {
        c.launcher = l;
        c.launcher_custom = true;
    }
    let file_mode = file.general.mode;
    c.startup = file.general.startup.unwrap_or_default();
    c.xwayland = file.general.xwayland.unwrap_or(c.xwayland);
    if let Some(s) = file.general.scale {
        if !(SCALE_RANGE.0..=SCALE_RANGE.1).contains(&s) {
            return Err(format!(
                "{where_}: general.scale must be {}..={}, got {s}",
                SCALE_RANGE.0, SCALE_RANGE.1
            ));
        }
        c.scale = s;
    }

    let l = file.layout;
    let explicit_mode = cli.mode.or(file_mode);
    c.mode = explicit_mode.unwrap_or(match l.default {
        Some(LayoutKind::Tiling) => DesktopMode::Tiling,
        _ => DesktopMode::Classic,
    });
    c.default_layout = l.default.unwrap_or_else(|| c.mode.default_layout());
    for (name, v) in [("outer_gap", l.outer_gap), ("inner_gap", l.inner_gap)] {
        if let Some(v) = v {
            if !(0..=200).contains(&v) {
                return Err(format!("{where_}: layout.{name} must be 0..=200, got {v}"));
            }
        }
    }
    c.tiling.outer_gap = l.outer_gap.unwrap_or(c.tiling.outer_gap);
    c.tiling.inner_gap = l.inner_gap.unwrap_or(c.tiling.inner_gap);
    if let Some(r) = l.split_ratio {
        if !(0.1..=0.9).contains(&r) {
            return Err(format!(
                "{where_}: layout.split_ratio must be 0.1..=0.9, got {r}"
            ));
        }
        c.tiling.split_ratio = r;
    }

    if let Some(bw) = l.border_width {
        if !(0..=32).contains(&bw) {
            return Err(format!(
                "{where_}: layout.border_width must be 0..=32, got {bw}"
            ));
        }
        c.border_width = bw;
    }

    let kb = file.keybindings;
    if let Some(p) = kb.preset {
        c.keymap = Preset::parse(&p).ok_or_else(|| {
            format!("{where_}: keybindings.preset '{p}' is not one of skew, omarchy, hyprland, windows, macos")
        })?;
    }
    c.modifier = kb.modifier.unwrap_or(c.modifier);
    for (combo, cmd) in kb.bind {
        let cmd = cmd.as_str().ok_or_else(|| {
            format!("{where_}: keybindings.bind.\"{combo}\" must be a string command")
        })?;
        c.binds.push((combo, cmd.to_string()));
    }

    let (m, t, dp) = (
        &file.input.mouse,
        &file.input.touchpad,
        PointerConfig::default(),
    );
    c.pointer = PointerConfig {
        mouse_speed: m.speed.unwrap_or(dp.mouse_speed),
        mouse_natural_scroll: m.natural_scroll.unwrap_or(dp.mouse_natural_scroll),
        touchpad_speed: t.speed.unwrap_or(dp.touchpad_speed),
        touchpad_natural_scroll: t.natural_scroll.unwrap_or(dp.touchpad_natural_scroll),
        tap_to_click: t.tap_to_click.unwrap_or(dp.tap_to_click),
        disable_while_typing: t.disable_while_typing.unwrap_or(dp.disable_while_typing),
    };
    if !(-1.0..=1.0).contains(&c.pointer.mouse_speed)
        || !(-1.0..=1.0).contains(&c.pointer.touchpad_speed)
    {
        return Err(format!(
            "{where_}: input.mouse/touchpad speed must be -1.0..=1.0"
        ));
    }

    let k = file.input.keyboard;
    let d = KeyboardConfig::default();
    c.keyboard = KeyboardConfig {
        layout: k.layout.unwrap_or(d.layout),
        variant: k.variant.unwrap_or(d.variant),
        options: k.options.filter(|o| !o.is_empty()).or(d.options),
        model: k.model.unwrap_or(d.model),
        repeat_rate: k.repeat_rate.unwrap_or(d.repeat_rate),
        repeat_delay: k.repeat_delay.unwrap_or(d.repeat_delay),
    };
    if !(1..=100).contains(&c.keyboard.repeat_rate)
        || !(100..=2000).contains(&c.keyboard.repeat_delay)
    {
        return Err(format!(
            "{where_}: input.keyboard repeat_rate must be 1..=100 and repeat_delay 100..=2000"
        ));
    }

    // Command-line flags win.
    if let Some(p) = cli.keymap {
        c.keymap = p;
    }
    if let Some(m) = cli.modifier {
        c.modifier = m;
    }
    if let Some(t) = &cli.terminal {
        c.terminal = t.clone();
    }
    c.startup.extend(cli.commands.iter().cloned());

    // Validate bindings now so a bad file never replaces a working keymap.
    c.build_keymap().map_err(|e| format!("{where_}: {e}"))?;
    Ok(c)
}

impl Config {
    pub fn build_keymap(&self) -> Result<Keymap, String> {
        let mut km = Keymap::preset(self.keymap)?;
        km.apply_overrides(self.binds.iter().map(|(k, c)| (k.as_str(), c.as_str())))?;
        km.remap_super(self.modifier);
        Ok(km)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cli(a: &[&str]) -> Result<CliArgs, String> {
        CliArgs::parse(a.iter().map(|s| s.to_string()))
    }

    #[test]
    fn pointer_settings() {
        let none = CliArgs::default();
        let d = resolve(None, None, &none).unwrap().pointer;
        assert!(d.tap_to_click && d.touchpad_natural_scroll && !d.mouse_natural_scroll);
        let text = "[input.mouse]\nspeed = -0.5\nnatural_scroll = true\n[input.touchpad]\ntap_to_click = false\n";
        let p = resolve(Some(text), None, &none).unwrap().pointer;
        assert_eq!(p.mouse_speed, -0.5);
        assert!(p.mouse_natural_scroll && !p.tap_to_click && p.disable_while_typing);
        assert!(resolve(Some("[input.mouse]\nspeed = 2.0\n"), None, &none).is_err());
    }

    #[test]
    fn parses_backend_and_outputs() {
        let c = cli(&[
            "--backend",
            "headless",
            "--output",
            "1920x1080",
            "--output",
            "800x600",
        ])
        .unwrap();
        assert_eq!(c.backend, Backend::Headless);
        assert_eq!(c.outputs, vec![(1920, 1080), (800, 600)]);
        assert_eq!(cli(&[]).unwrap().backend, Backend::Winit);
        for bad in [
            &["--backend", "kms"][..],
            &["--backend", "headless", "--output", "1920"],
            &["--backend", "headless", "--output", "0x600"],
            &["--output", "800x600"],
        ] {
            assert!(cli(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn parses_flags() {
        let c = cli(&[
            "--modifier",
            "alt",
            "--keymap",
            "macos",
            "-c",
            "foot",
            "--command",
            "weston-terminal",
        ])
        .unwrap();
        assert_eq!(c.modifier, Some(Modifier::Alt));
        assert_eq!(c.keymap, Some(Preset::MacOs));
        assert_eq!(c.commands, vec!["foot", "weston-terminal"]);
    }

    #[test]
    fn rejects_bad_flags() {
        assert!(cli(&["--modifier", "hyper"]).is_err());
        assert!(cli(&["--keymap", "amiga"]).is_err());
        assert!(cli(&["--terminal"]).is_err());
        assert!(cli(&["--bogus"]).is_err());
    }

    #[test]
    fn defaults_without_file() {
        let c = resolve(None, None, &CliArgs::default()).unwrap();
        assert_eq!(c.keymap, Preset::Skew);
        assert_eq!(c.default_layout, LayoutKind::Floating);
    }

    #[test]
    fn full_file_and_cli_precedence() {
        let text = r#"
            [general]
            terminal = "alacritty"
            startup = ["waybar"]
            [layout]
            default = "tiling"
            outer_gap = 12
            master_ratio = 0.6
            border_width = 3
            [keybindings]
            preset = "hyprland"
            [keybindings.bind]
            "Super+B" = "spawn firefox"
            "Super+C" = ""
            [input.keyboard]
            layout = "us,de"
            options = "grp:alt_shift_toggle"
        "#;
        let flags = cli(&["--terminal", "foot", "-c", "foot"]).unwrap();
        let c = resolve(Some(text), None, &flags).unwrap();
        assert_eq!(c.terminal, "foot", "CLI overrides file");
        assert_eq!(c.startup, vec!["waybar", "foot"]);
        assert_eq!(c.default_layout, LayoutKind::Tiling);
        assert_eq!(
            (c.tiling.outer_gap, c.tiling.inner_gap, c.tiling.split_ratio),
            (12, 8, 0.6)
        );
        assert_eq!(c.border_width, 3);
        assert_eq!(c.keymap, Preset::Hyprland);
        assert_eq!(c.keyboard.layout, "us,de");
        assert_eq!(c.keyboard.options.as_deref(), Some("grp:alt_shift_toggle"));
        assert_eq!(c.binds.len(), 2);
    }

    #[test]
    fn legacy_paths_are_searched_after_new_ones() {
        let paths = default_paths();
        let first_legacy = paths.iter().position(|p| is_legacy_path(p)).unwrap();
        assert!(paths[..first_legacy]
            .iter()
            .all(|p| p.to_string_lossy().contains("/skew/")));
        assert!(!is_legacy_path(Path::new(
            "/home/u/.config/skew/compositor.toml"
        )));
    }

    #[test]
    fn scale_defaults_and_accepts_range() {
        let none = CliArgs::default();
        assert_eq!(resolve(None, None, &none).unwrap().scale, 1.0);
        for good in ["0.5", "1.5", "2", "4.0"] {
            let text = format!("[general]\nscale = {good}");
            let c = resolve(Some(&text), None, &none)
                .unwrap_or_else(|e| panic!("rejected scale {good}: {e}"));
            assert_eq!(c.scale, good.parse::<f64>().unwrap());
        }
    }

    #[test]
    fn rejects_out_of_range_scale() {
        let none = CliArgs::default();
        for bad in ["0.4", "0", "-1", "4.01", "10", "nan", "inf"] {
            let text = format!("[general]\nscale = {bad}");
            let err =
                resolve(Some(&text), None, &none).expect_err(&format!("accepted scale {bad}"));
            assert!(err.contains("general.scale"), "unclear error: {err}");
        }
    }

    #[test]
    fn rejects_invalid_files() {
        let none = CliArgs::default();
        for bad in [
            "[general]\nterminl = \"foot\"",                 // typo
            "[layout]\nouter_gap = -3",                      // range
            "[layout]\nborder_width = 40",                   // range
            "[layout]\nmaster_ratio = 2.0",                  // range (old name)
            "[layout]\nsplit_ratio = 0.05",                  // range
            "[layout]\ndefault = \"spiral\"",                // enum
            "[keybindings]\npreset = \"amiga\"",             // preset
            "[keybindings.bind]\n\"Super+X\" = 3",           // type
            "[keybindings.bind]\n\"Hyper+X\" = \"close\"",   // combo
            "[keybindings.bind]\n\"Super+X\" = \"explode\"", // command
            "[input.keyboard]\nrepeat_rate = 0",
            "[general]\nscale = \"1.5\"", // type
            "[general]\nmode = \"gaming\"",
            "not toml",
        ] {
            assert!(resolve(Some(bad), None, &none).is_err(), "accepted: {bad}");
        }
    }

    #[test]
    fn mode_precedence_and_launcher_custom() {
        let none = CliArgs::default();
        let d = resolve(None, None, &none).unwrap();
        assert_eq!(d.mode, DesktopMode::Classic);
        assert_eq!(d.default_layout, LayoutKind::Floating);
        assert!(!d.launcher_custom);

        let inferred = resolve(Some("[layout]\ndefault = \"tiling\""), None, &none).unwrap();
        assert_eq!(inferred.mode, DesktopMode::Tiling);
        assert_eq!(inferred.default_layout, LayoutKind::Tiling);

        let file_mode = resolve(Some("[general]\nmode = \"modern\""), None, &none).unwrap();
        assert_eq!(file_mode.mode, DesktopMode::Modern);
        assert_eq!(file_mode.default_layout, LayoutKind::Floating);

        let file_tiling = resolve(Some("[general]\nmode = \"tiling\""), None, &none).unwrap();
        assert_eq!(file_tiling.mode, DesktopMode::Tiling);
        assert_eq!(file_tiling.default_layout, LayoutKind::Tiling);

        let flags = cli(&["--mode", "tiling"]).unwrap();
        let override_c = resolve(Some("[general]\nmode = \"modern\""), None, &flags).unwrap();
        assert_eq!(override_c.mode, DesktopMode::Tiling);
        assert_eq!(override_c.default_layout, LayoutKind::Tiling);

        let custom_l = resolve(Some("[general]\nlauncher = \"fuzzel\""), None, &none).unwrap();
        assert!(custom_l.launcher_custom);
    }
}

#[cfg(test)]
mod example_file {
    #[test]
    fn shipped_example_is_valid() {
        let text = include_str!("../../data/compositor.toml");
        super::resolve(Some(text), None, &super::CliArgs::default()).unwrap();
    }
}

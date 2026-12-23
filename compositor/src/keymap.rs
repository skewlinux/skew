//! Keyboard shortcut presets.
//!
//! A binding is `"Mods+Key" => "command"`, where the command uses the same
//! grammar as the IPC socket (ipc::parse_command). Presets are plain data
//! tables, so a user's custom bindings (TOML, M2) use exactly the same format.
//!
//! Only commands the compositor implements are bound. Shortcuts from the
//! source OS that need missing features (launcher, fullscreen, mouse
//! move/resize, screenshots...) are listed in docs/KEYBINDINGS.md as gaps
//! rather than bound to something that does a different thing.

use smithay::input::keyboard::{xkb, ModifiersState};

use crate::{
    config::Modifier,
    ipc::{parse_command, Command},
    state::Action,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub logo: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl From<&ModifiersState> for Mods {
    fn from(m: &ModifiersState) -> Self {
        Self {
            logo: m.logo,
            ctrl: m.ctrl,
            alt: m.alt,
            shift: m.shift,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Combo {
    pub mods: Mods,
    /// Lower-case, level-1 keysym.
    pub key: u32,
}

/// Parse `"Super+Shift+Return"`. Modifier names: Super/Cmd/Win/Logo, Ctrl,
/// Alt/Option, Shift. The key is any xkb keysym name, case-insensitive.
pub fn parse_combo(s: &str) -> Result<Combo, String> {
    let mut mods = Mods::default();
    let parts: Vec<&str> = s.split('+').map(str::trim).collect();
    let (key, mod_names) = parts.split_last().ok_or("empty key combo")?;
    for m in mod_names {
        match m.to_ascii_lowercase().as_str() {
            "super" | "cmd" | "win" | "logo" => mods.logo = true,
            "ctrl" | "control" => mods.ctrl = true,
            "alt" | "option" => mods.alt = true,
            "shift" => mods.shift = true,
            other => return Err(format!("unknown modifier '{other}' in '{s}'")),
        }
    }
    let key_name = if key.eq_ignore_ascii_case("esc") {
        "Escape"
    } else {
        key
    };
    let sym = xkb::keysym_from_name(key_name, xkb::KEYSYM_CASE_INSENSITIVE);
    if sym.raw() == xkb::keysyms::KEY_NoSymbol {
        return Err(format!("unknown key '{key}' in '{s}'"));
    }
    Ok(Combo {
        mods,
        key: lower_latin(sym.raw()),
    })
}

/// Fold upper-case latin letter keysyms (A-Z share values with ASCII) to lower case.
pub fn lower_latin(sym: u32) -> u32 {
    if (0x41..=0x5a).contains(&sym) {
        sym + 0x20
    } else {
        sym
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// Skew defaults: Omarchy's bindings plus Skew-only extras on free keys.
    Skew,
    Omarchy,
    Hyprland,
    Windows,
    MacOs,
}

impl Preset {
    #[cfg(test)]
    pub const ALL: [Preset; 5] = [
        Self::Skew,
        Self::Omarchy,
        Self::Hyprland,
        Self::Windows,
        Self::MacOs,
    ];

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            // "veyra" is the pre-rename name of the default preset.
            "skew" | "veyra" => Some(Self::Skew),
            "omarchy" => Some(Self::Omarchy),
            "hyprland" => Some(Self::Hyprland),
            "windows" => Some(Self::Windows),
            "macos" => Some(Self::MacOs),
            _ => None,
        }
    }

    pub fn table(self) -> Vec<(&'static str, &'static str)> {
        match self {
            Self::Skew => [OMARCHY, SKEW_EXTRAS, COMMON].concat(),
            Self::Omarchy => [OMARCHY, COMMON].concat(),
            Self::Hyprland => [HYPRLAND, COMMON].concat(),
            Self::Windows => [WINDOWS, COMMON].concat(),
            Self::MacOs => [MACOS, COMMON].concat(),
        }
    }
}

/// Workspace 1..=10 bindings for a modifier prefix, generated to avoid typos.
/// Workspace 10 is on the `0` key.
fn numbered(prefix: &str, command: &str) -> Vec<(String, String)> {
    (1..=crate::state::WORKSPACE_COUNT)
        .map(|n| (format!("{prefix}+{}", n % 10), format!("{command} {n}")))
        .collect()
}

/// Omarchy (basecamp/omarchy, default/hypr/bindings/tiling.conf and
/// config/hypr/bindings.conf, checked 2026-12-23). Workspaces 1-10 added in `Keymap::preset`.
const OMARCHY: &[(&str, &str)] = &[
    ("Super+Return", "spawn-terminal"),
    ("Super+Shift+Return", "spawn-browser"),
    // Omarchy opens its Walker launcher here; Skew uses Skew Shell search (or configured launcher).
    ("Super+Space", "spawn-launcher"),
    // System menu: power, Skew Control, desktop modes, and Switch to Gaming Mode.
    ("Super+Escape", "system-menu"),
    ("Super+W", "close"),
    ("Super+Shift+V", "toggle-floating"),
    ("Super+Left", "focus left"),
    ("Super+Right", "focus right"),
    ("Super+Up", "focus up"),
    ("Super+Down", "focus down"),
    ("Super+Shift+Left", "swap left"),
    ("Super+Shift+Right", "swap right"),
    ("Super+Shift+Up", "swap up"),
    ("Super+Shift+Down", "swap down"),
    ("Super+Tab", "workspace next"),
    ("Super+Shift+Tab", "workspace prev"),
    ("Super+Ctrl+Tab", "workspace back"),
    ("Alt+Tab", "focus next"),
    ("Alt+Shift+Tab", "focus prev"),
    // Omarchy resizes the active window with Super+Minus/Equal; in a
    // master/stack layout the equivalent is moving the split.
    ("Super+Minus", "master-ratio -0.05"),
    ("Super+Equal", "master-ratio 0.05"),
];

/// Skew-only additions, all on keys Omarchy leaves unbound.
const SKEW_EXTRAS: &[(&str, &str)] = &[
    // Omarchy's newer tiling bindings use Super+L for "toggle layout".
    ("Super+L", "layout toggle"),
    ("Super+Ctrl+Alt+T", "layout tiling"),
    ("Super+Ctrl+Alt+F", "layout floating"),
];

/// Hyprland's example config (mainMod = Super).
const HYPRLAND: &[(&str, &str)] = &[
    ("Super+Q", "spawn-terminal"),
    ("Super+R", "spawn-launcher"),
    ("Super+C", "close"),
    ("Super+M", "quit"),
    ("Super+V", "toggle-floating"),
    ("Super+Left", "focus left"),
    ("Super+Right", "focus right"),
    ("Super+Up", "focus up"),
    ("Super+Down", "focus down"),
];

/// Windows 11 conventions. Ctrl+Alt+T (terminal) is a Linux convention, added
/// because Windows has no global terminal shortcut.
const WINDOWS: &[(&str, &str)] = &[
    ("Ctrl+Alt+T", "spawn-terminal"),
    ("Alt+F4", "close"),
    ("Alt+Tab", "focus next"),
    ("Alt+Shift+Tab", "focus prev"),
    ("Super+Ctrl+Right", "workspace next"),
    ("Super+Ctrl+Left", "workspace prev"),
];

/// macOS conventions with Cmd = Super. Cmd+Return (terminal) is an addition.
const MACOS: &[(&str, &str)] = &[
    ("Super+Return", "spawn-terminal"),
    ("Super+Space", "spawn-launcher"),
    ("Super+W", "close"),
    ("Super+Tab", "focus next"),
    ("Super+Shift+Tab", "focus prev"),
    ("Super+Grave", "focus next"),
    ("Ctrl+Right", "workspace next"),
    ("Ctrl+Left", "workspace prev"),
];

/// In every preset: an emergency exit that no preset uses for anything else.
const COMMON: &[(&str, &str)] = &[("Ctrl+Alt+BackSpace", "quit")];

#[derive(Debug, Clone)]
pub struct Keymap {
    bindings: Vec<(Combo, Action)>,
}

impl Keymap {
    pub fn preset(preset: Preset) -> Result<Self, String> {
        let mut table: Vec<(String, String)> = preset
            .table()
            .into_iter()
            .map(|(k, c)| (k.to_string(), c.to_string()))
            .collect();
        match preset {
            Preset::Skew | Preset::Omarchy | Preset::Hyprland => {
                table.extend(numbered("Super", "workspace"));
                table.extend(numbered("Super+Shift", "move-to-workspace"));
            }
            // macOS: Ctrl+1..0 switches Spaces (once enabled in System Settings).
            Preset::MacOs => table.extend(numbered("Ctrl", "workspace")),
            Preset::Windows => {}
        }
        Self::from_table(table.iter().map(|(k, c)| (k.as_str(), c.as_str())))
    }

    /// Build from `(combo, command)` pairs; later entries override earlier ones
    /// with the same combo, which is how custom overrides layer on a preset.
    pub fn from_table<'a>(
        table: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, String> {
        let mut bindings: Vec<(Combo, Action)> = Vec::new();
        for (combo, command) in table {
            let combo = parse_combo(combo)?;
            let action =
                match parse_command(command).map_err(|e| format!("binding '{command}': {e}"))? {
                    Command::Action(a) => a,
                    Command::State => return Err("'state' cannot be bound to a key".into()),
                };
            bindings.retain(|(c, _)| *c != combo);
            bindings.push((combo, action));
        }
        Ok(Self { bindings })
    }

    /// Layer custom bindings over this keymap. An empty command unbinds the combo.
    pub fn apply_overrides<'a>(
        &mut self,
        table: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<(), String> {
        for (combo, command) in table {
            let parsed = parse_combo(combo)?;
            self.bindings.retain(|(c, _)| *c != parsed);
            if command.trim().is_empty() {
                continue;
            }
            let action =
                match parse_command(command).map_err(|e| format!("binding '{combo}': {e}"))? {
                    Command::Action(a) => a,
                    Command::State => {
                        return Err(format!("binding '{combo}': 'state' cannot be bound"))
                    }
                };
            self.bindings.push((parsed, action));
        }
        Ok(())
    }

    /// Rewrite every Super binding to use `to` instead, e.g. when the host
    /// desktop grabs Super in a nested session.
    pub fn remap_super(&mut self, to: Modifier) {
        if to == Modifier::Super {
            return;
        }
        for (combo, _) in &mut self.bindings {
            if combo.mods.logo {
                combo.mods.logo = false;
                match to {
                    Modifier::Alt => combo.mods.alt = true,
                    Modifier::Ctrl => combo.mods.ctrl = true,
                    Modifier::Super => unreachable!(),
                }
            }
        }
    }

    pub fn lookup(&self, mods: Mods, keysym: u32) -> Option<&Action> {
        self.bindings
            .iter()
            .find(|(c, _)| c.mods == mods && c.key == keysym)
            .map(|(_, a)| a)
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Direction;
    use xkb::keysyms as ks;

    const SUPER: Mods = Mods {
        logo: true,
        ctrl: false,
        alt: false,
        shift: false,
    };

    #[test]
    fn every_preset_parses_without_duplicates() {
        for p in Preset::ALL {
            let km = Keymap::preset(p).unwrap_or_else(|e| panic!("{p:?}: {e}"));
            // from_table dedups, so compare against the raw table length.
            let raw = p.table().len()
                + match p {
                    Preset::Windows => 0,
                    Preset::MacOs => 10,
                    _ => 20,
                };
            assert_eq!(km.len(), raw, "{p:?} has a duplicated combo");
        }
    }

    #[test]
    fn skew_is_omarchy_plus_extras() {
        let skew = Keymap::preset(Preset::Skew).unwrap();
        let omarchy = Keymap::preset(Preset::Omarchy).unwrap();
        for (combo, action) in &omarchy.bindings {
            assert_eq!(
                skew.lookup(combo.mods, combo.key),
                Some(action),
                "{combo:?}"
            );
        }
        assert_eq!(
            skew.lookup(SUPER, ks::KEY_l),
            Some(&Action::SetLayout(None))
        );
    }

    #[test]
    fn omarchy_core_bindings() {
        let km = Keymap::preset(Preset::Omarchy).unwrap();
        assert_eq!(
            km.lookup(SUPER, ks::KEY_Return),
            Some(&Action::SpawnTerminal)
        );
        assert_eq!(km.lookup(SUPER, ks::KEY_w), Some(&Action::Close));
        assert_eq!(
            km.lookup(SUPER, ks::KEY_space),
            Some(&Action::SpawnLauncher)
        );
        assert_eq!(
            km.lookup(
                Mods {
                    shift: true,
                    ..SUPER
                },
                ks::KEY_Return
            ),
            Some(&Action::SpawnBrowser)
        );
        assert_eq!(
            km.lookup(SUPER, ks::KEY_Left),
            Some(&Action::FocusDir(Direction::Left))
        );
        assert_eq!(
            km.lookup(
                Mods {
                    shift: true,
                    ..SUPER
                },
                ks::KEY_3
            ),
            Some(&Action::MoveToWorkspace(3))
        );
        assert_eq!(km.lookup(Mods::default(), ks::KEY_w), None);
    }

    #[test]
    fn digit_keys_reach_ten_workspaces() {
        let digits = [
            ks::KEY_1,
            ks::KEY_2,
            ks::KEY_3,
            ks::KEY_4,
            ks::KEY_5,
            ks::KEY_6,
            ks::KEY_7,
            ks::KEY_8,
            ks::KEY_9,
            ks::KEY_0,
        ];
        let shift = Mods {
            shift: true,
            ..SUPER
        };
        for p in [Preset::Skew, Preset::Omarchy, Preset::Hyprland] {
            let km = Keymap::preset(p).unwrap();
            for (i, key) in digits.into_iter().enumerate() {
                assert_eq!(km.lookup(SUPER, key), Some(&Action::Workspace(i + 1)));
                assert_eq!(km.lookup(shift, key), Some(&Action::MoveToWorkspace(i + 1)));
            }
        }
        let ctrl = Mods {
            ctrl: true,
            ..Mods::default()
        };
        let mac = Keymap::preset(Preset::MacOs).unwrap();
        assert_eq!(mac.lookup(ctrl, ks::KEY_0), Some(&Action::Workspace(10)));
    }

    #[test]
    fn parse_combo_cases() {
        assert_eq!(
            parse_combo("super+SHIFT+return").unwrap(),
            parse_combo("Super+Shift+Return").unwrap()
        );
        assert_eq!(parse_combo("Cmd+W").unwrap().key, ks::KEY_w);
        assert!(parse_combo("Hyper+W").is_err());
        assert!(parse_combo("Super+NotAKey").is_err());
        assert!(parse_combo("").is_err());
    }

    #[test]
    fn custom_overrides_and_remap() {
        let mut km =
            Keymap::from_table([("Super+W", "close"), ("Super+W", "layout toggle")]).unwrap();
        assert_eq!(km.lookup(SUPER, ks::KEY_w), Some(&Action::SetLayout(None)));
        km.remap_super(Modifier::Alt);
        let alt = Mods {
            alt: true,
            ..Default::default()
        };
        assert_eq!(km.lookup(alt, ks::KEY_w), Some(&Action::SetLayout(None)));
        assert!(Keymap::from_table([("Super+W", "state")]).is_err());
        assert!(Keymap::from_table([("Super+W", "explode")]).is_err());
        km.apply_overrides([("Alt+W", "")]).unwrap();
        assert_eq!(km.lookup(alt, ks::KEY_w), None, "empty command unbinds");
    }

    #[test]
    fn system_menu_and_no_gaming_shortcut() {
        let esc = parse_combo("Super+Esc").unwrap();
        let escape = parse_combo("Super+Escape").unwrap();
        assert_eq!(esc, escape);
        for p in [Preset::Skew, Preset::Omarchy] {
            let km = Keymap::preset(p).unwrap();
            assert_eq!(
                km.lookup(SUPER, escape.key),
                Some(&Action::ToggleSystemMenu),
                "{p:?} must bind Super+Escape (sym=0x{:x}, ks=0x{:x}) to system-menu",
                escape.key,
                ks::KEY_Escape
            );
        }
        // Gaming mode deliberately has no direct keyboard shortcut.
        for p in Preset::ALL {
            for (combo, cmd) in p.table() {
                assert!(
                    !cmd.to_ascii_lowercase().contains("gaming"),
                    "{p:?} {combo} must not bind gaming mode: {cmd}"
                );
            }
        }
    }
}

//! Command-line configuration. A TOML config file replaces this in M2
//! (see docs/ROADMAP.md); until then flags keep the surface small.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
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

use crate::keymap::Preset;

#[derive(Debug, Clone)]
pub struct Config {
    pub keymap: Preset,
    /// Replaces Super in every binding (for nested sessions whose host grabs Super).
    pub modifier: Modifier,
    pub terminal: String,
    /// Commands spawned once the compositor is ready.
    pub startup: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            keymap: Preset::Veyra,
            modifier: Modifier::Super,
            terminal: "foot".into(),
            startup: Vec::new(),
        }
    }
}

impl Config {
    pub fn from_args(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut cfg = Self::default();
        let mut it = args.into_iter();
        while let Some(arg) = it.next() {
            let mut val = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
            match arg.as_str() {
                "--modifier" => {
                    let v = val("--modifier")?;
                    cfg.modifier =
                        Modifier::parse(&v).ok_or_else(|| format!("unknown modifier '{v}'"))?;
                }
                "--keymap" => {
                    let v = val("--keymap")?;
                    cfg.keymap =
                        Preset::parse(&v).ok_or_else(|| format!("unknown keymap '{v}'"))?;
                }
                "--terminal" => cfg.terminal = val("--terminal")?,
                "-c" | "--command" => cfg.startup.push(val("--command")?),
                other => return Err(format!("unknown argument '{other}'")),
            }
        }
        Ok(cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(a: &[&str]) -> Result<Config, String> {
        Config::from_args(a.iter().map(|s| s.to_string()))
    }

    #[test]
    fn parses_flags() {
        let c = parse(&[
            "--modifier",
            "alt",
            "-c",
            "foot",
            "--command",
            "weston-terminal",
        ])
        .unwrap();
        assert_eq!(c.modifier, Modifier::Alt);
        assert_eq!(c.startup, vec!["foot", "weston-terminal"]);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse(&["--modifier", "hyper"]).is_err());
        assert!(parse(&["--keymap", "amiga"]).is_err());
        assert!(parse(&["--terminal"]).is_err());
        assert!(parse(&["--bogus"]).is_err());
    }
}

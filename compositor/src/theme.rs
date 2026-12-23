//! The active Skew Forma theme (D-015).
//!
//! Read from `$SKEW_THEME`, else `$XDG_CONFIG_HOME/skew/theme.forma.toml`, and
//! polled for changes with the config file. Every Skew component reads the same
//! file (D-007: files are the source of truth); `skew-themed` will write it and
//! announce changes over D-Bus (planned). A missing file means the built-in amber
//! theme; an invalid one keeps the previous theme and logs why.

use crate::state::Skew;
use forma::{Scheme, Theme};
use std::{path::PathBuf, time::SystemTime};

pub struct ThemeState {
    pub theme: Theme,
    pub scheme: Scheme,
    /// (path, mtime) of the file the theme came from; `None` = built-in default.
    stamp: Option<(PathBuf, SystemTime)>,
    pub error: Option<String>,
}

pub fn theme_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("SKEW_THEME") {
        return Some(PathBuf::from(p));
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("skew/theme.forma.toml"))
}

fn stamp() -> Option<(PathBuf, SystemTime)> {
    let p = theme_path()?;
    let m = std::fs::metadata(&p).ok()?.modified().ok()?;
    Some((p, m))
}

impl ThemeState {
    pub fn load() -> Self {
        let mut s = ThemeState::from_theme(Theme::default());
        s.stamp = None;
        s.reload();
        s
    }

    fn from_theme(theme: Theme) -> Self {
        let scheme = theme.scheme();
        ThemeState {
            theme,
            scheme,
            stamp: None,
            error: None,
        }
    }

    /// Re-reads the theme if its file changed. Returns true if the scheme changed.
    pub fn reload(&mut self) -> bool {
        let new_stamp = stamp();
        if new_stamp == self.stamp {
            return false;
        }
        let result = match &new_stamp {
            None => Ok(Theme::default()),
            Some((p, _)) => Theme::load(p).map_err(|e| format!("{}: {e}", p.display())),
        };
        self.stamp = new_stamp;
        match result {
            Ok(theme) => {
                let old = self.scheme;
                self.scheme = theme.scheme();
                tracing::info!(
                    source = ?self.stamp.as_ref().map(|(p, _)| p),
                    name = ?theme.name,
                    "theme loaded"
                );
                self.theme = theme;
                self.error = None;
                old != self.scheme
            }
            Err(e) => {
                tracing::warn!(error = %e, "theme invalid; keeping the previous theme");
                self.error = Some(e);
                false
            }
        }
    }

    /// Output clear colour.
    pub fn background(&self) -> [f32; 4] {
        self.scheme.surface.to_f32()
    }
}

impl Skew {
    /// Called from the 1 s config poll timer.
    pub fn poll_theme(&mut self) {
        if self.theme.reload() {
            // Border colours are part of the layout's decorations.
            self.apply_layout();
            self.sync_shell();
        }
    }
}

//! Theme exports for third-party apps (DESIGN.md §3: terminal, GTK/libadwaita).
//!
//! Generated files live in `$XDG_CONFIG_HOME/skew/exports/` and are rewritten on
//! every theme change. The apps' own config files belong to the user, so they
//! are never edited: a hook (an `@import` line) is only created where no file
//! exists yet; otherwise the user is told which line to add.
//!
//! - foot: `exports/foot.ini`, a `[colors]` section. Debian 13 ships foot 1.21,
//!   which only knows `[colors]` (newer foot renamed it `[colors-dark]` but still
//!   reads the old name). Skew's system `/etc/xdg/skew/foot/foot.ini` includes it.
//!   foot reads colours at start, so new terminals pick up changes.
//! - GTK 4 / libadwaita: `exports/gtk-4.css` overriding libadwaita's CSS colour
//!   variables (libadwaita ≥ 1.6, Debian 13 has 1.7), imported from
//!   `~/.config/gtk-4.0/gtk.css`. GTK 3: `exports/gtk-3.css` with the classic
//!   `@define-color` names. GTK loads user CSS at app start.

use forma::{Appearance, Scheme, Theme};
use std::path::{Path, PathBuf};

pub struct Report {
    pub written: Vec<PathBuf>,
    pub hints: Vec<String>,
}

pub fn export_all(theme: &Theme, config_home: &Path) -> Result<Report, String> {
    let scheme = theme.scheme();
    let dark = theme.appearance == Appearance::Dark;
    let dir = config_home.join("skew/exports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut report = Report {
        written: vec![],
        hints: vec![],
    };
    for (name, text) in [
        ("foot.ini", foot(theme, &scheme, dark)),
        ("gtk-4.css", gtk4(&scheme)),
        ("gtk-3.css", gtk3(&scheme)),
    ] {
        let path = dir.join(name);
        write_atomic(&path, &text)?;
        report.written.push(path);
    }
    for gtk in ["gtk-4.0", "gtk-3.0"] {
        let export = dir.join(format!("{}.css", &gtk[..5]));
        let import = format!("@import url(\"file://{}\");", export.display());
        let user_css = config_home.join(gtk).join("gtk.css");
        match std::fs::read_to_string(&user_css) {
            Ok(text) if text.contains(&import) => {}
            Ok(_) => report.hints.push(format!(
                "{} exists, so it was left alone; add this line to theme {gtk} apps:\n  {import}",
                user_css.display()
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let parent = user_css.parent().expect("has a parent");
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("{}: {e}", parent.display()))?;
                let text = format!("/* Added by skew-themed: Skew theme colours. */\n{import}\n");
                write_atomic(&user_css, &text)?;
                report.written.push(user_css);
            }
            Err(e) => return Err(format!("{}: {e}", user_css.display())),
        }
    }
    Ok(report)
}

fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("skew-tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// A user-local freedesktop theme. Only the Skew directory is managed.
pub fn export_icons(s: &Scheme, data_home: &Path, config_home: &Path) -> Result<(), String> {
    let dir = data_home.join("icons/Skew");
    let scalable = dir.join("scalable");
    std::fs::create_dir_all(&scalable).map_err(|e| format!("{}: {e}", scalable.display()))?;
    let bg = h(s.primary_container);
    let fg = h(s.on_primary_container);
    let accent = h(s.primary);
    for (name, path) in [
        (
            "preferences-desktop",
            "M6 8h4m4 0h4M6 16h7m4 0h1M10 6v4h4V6zM13 14v4h4v-4z",
        ),
        (
            "applications-development",
            "M9 8l-4 4 4 4m6-8 4 4-4 4M13 6l-2 12",
        ),
        (
            "system-software-install",
            "M6 9l6-3 6 3v7l-6 3-6-3zM6 9l6 3 6-3m-6 3v7",
        ),
        ("utilities-terminal", "M6 8l4 4-4 4m6 0h6"),
        ("foot", "M6 8l4 4-4 4m6 0h6"),
        ("folder", "M5 8h5l2 2h7v7H5z"),
        ("text-x-generic", "M8 5h6l3 3v11H8zM11 12h3m-3 3h3"),
        ("application-x-executable", "M6 7h12v10H6zM6 10h12"),
        ("folder-symbolic", "M3 6h7l2 2h9v11H3z"),
        ("window-close-symbolic", "M6 6l12 12M6 18L18 6"),
    ] {
        let tile = if name.ends_with("-symbolic") {
            String::new()
        } else {
            format!(
                r##"<rect x="1" y="1" width="22" height="22" rx="6" fill="#{bg}"/><path d="M5 21h4" stroke="#{accent}" stroke-width="1.2" stroke-linecap="round"/>"##
            )
        };
        let ink = if tile.is_empty() {
            h(s.on_surface)
        } else {
            fg.clone()
        };
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 24 24">{tile}<path d="{path}" fill="none" stroke="#{ink}" stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round"/></svg>"##
        );
        write_atomic(&scalable.join(format!("{name}.svg")), &svg)?;
    }
    // Like the GTK CSS hook, preserve user settings, even on a later export.
    for gtk in ["gtk-3.0", "gtk-4.0"] {
        let parent = config_home.join(gtk);
        std::fs::create_dir_all(&parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        let path = parent.join("settings.ini");
        match std::fs::File::create_new(&path) {
            Ok(mut file) => {
                use std::io::Write;
                file.write_all(b"[Settings]\ngtk-icon-theme-name=Skew\n")
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    // Publish the refresh marker only after both the icons and settings exist.
    write_atomic(
        &dir.join("index.theme"),
        "[Icon Theme]\nName=Skew\nInherits=Adwaita,hicolor\nDirectories=scalable\n\n[scalable]\nSize=48\nType=Scalable\nMinSize=8\nMaxSize=512\n",
    )
}

/// foot wants hex without '#'.
fn h(c: forma::Color) -> String {
    format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

fn foot(theme: &Theme, s: &Scheme, dark: bool) -> String {
    let ansi = forma::terminal::ansi(theme.seed, s, dark);
    let mut out =
        String::from("# Generated by skew-themed from the Skew theme. Do not edit.\n[colors]\n");
    out += &format!(
        "background={}\nforeground={}\n",
        h(s.surface),
        h(s.on_surface)
    );
    for (i, c) in ansi.iter().enumerate() {
        let key = if i < 8 {
            format!("regular{i}")
        } else {
            format!("bright{}", i - 8)
        };
        out += &format!("{key}={}\n", h(*c));
    }
    out += &format!(
        "selection-foreground={}\nselection-background={}\nurls={}\n",
        h(s.on_primary_container),
        h(s.primary_container),
        h(s.primary)
    );
    // foot 1.21 (Debian 13) keeps the cursor colour in [cursor], not [colors].
    out += &format!("\n[cursor]\ncolor={} {}\n", h(s.surface), h(s.primary));
    out
}

fn gtk4(s: &Scheme) -> String {
    let vars = [
        ("window-bg-color", s.surface),
        ("window-fg-color", s.on_surface),
        ("view-bg-color", s.surface_container_low),
        ("view-fg-color", s.on_surface),
        ("headerbar-bg-color", s.surface_container),
        ("headerbar-fg-color", s.on_surface),
        ("headerbar-backdrop-color", s.surface),
        ("sidebar-bg-color", s.surface_container_low),
        ("sidebar-fg-color", s.on_surface),
        ("sidebar-backdrop-color", s.surface),
        ("secondary-sidebar-bg-color", s.surface_container_lowest),
        ("secondary-sidebar-fg-color", s.on_surface),
        ("card-bg-color", s.surface_container),
        ("card-fg-color", s.on_surface),
        ("dialog-bg-color", s.surface_container_high),
        ("dialog-fg-color", s.on_surface),
        ("popover-bg-color", s.surface_container_high),
        ("popover-fg-color", s.on_surface),
        ("accent-bg-color", s.primary),
        ("accent-fg-color", s.on_primary),
        ("accent-color", s.primary),
        ("destructive-bg-color", s.error),
        ("destructive-fg-color", s.on_error),
        ("destructive-color", s.error),
        ("error-bg-color", s.error),
        ("error-fg-color", s.on_error),
        ("error-color", s.error),
    ];
    let mut out =
        String::from("/* Generated by skew-themed from the Skew theme. Do not edit. */\n:root {\n");
    for (name, c) in vars {
        out += &format!("  --{name}: {c};\n");
    }
    out + "}\n"
}

fn gtk3(s: &Scheme) -> String {
    let names = [
        ("theme_bg_color", s.surface),
        ("theme_fg_color", s.on_surface),
        ("theme_base_color", s.surface_container_low),
        ("theme_text_color", s.on_surface),
        ("theme_selected_bg_color", s.primary),
        ("theme_selected_fg_color", s.on_primary),
        // adw-gtk3 names (libadwaita look for GTK 3 apps).
        ("window_bg_color", s.surface),
        ("window_fg_color", s.on_surface),
        ("view_bg_color", s.surface_container_low),
        ("view_fg_color", s.on_surface),
        ("headerbar_bg_color", s.surface_container),
        ("headerbar_fg_color", s.on_surface),
        ("card_bg_color", s.surface_container),
        ("popover_bg_color", s.surface_container_high),
        ("dialog_bg_color", s.surface_container_high),
        ("accent_bg_color", s.primary),
        ("accent_fg_color", s.on_primary),
        ("accent_color", s.primary),
    ];
    let mut out =
        String::from("/* Generated by skew-themed from the Skew theme. Do not edit. */\n");
    for (name, c) in names {
        out += &format!("@define-color {name} {c};\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_export_creates_gtk_settings_on_a_fresh_config() {
        let home = std::env::temp_dir().join(format!("skew-icons-fresh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        export_icons(
            &Theme::default().scheme(),
            &home.join("data"),
            &home.join("config"),
        )
        .unwrap();
        for gtk in ["gtk-3.0", "gtk-4.0"] {
            let settings =
                std::fs::read_to_string(home.join("config").join(gtk).join("settings.ini"))
                    .unwrap();
            assert!(settings.contains("gtk-icon-theme-name=Skew"));
        }
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn icon_export_does_not_publish_index_if_gtk_settings_fail() {
        let home = std::env::temp_dir().join(format!("skew-icons-blocked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let config = home.join("config");
        let data = home.join("data");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("gtk-3.0"), "not a directory").unwrap();
        let result = export_icons(&Theme::default().scheme(), &data, &config);
        let published = data.join("icons/Skew/index.theme").exists();
        std::fs::remove_dir_all(&home).unwrap();
        assert!(result.is_err());
        assert!(!published, "the refresh marker must be published last");
    }

    #[test]
    fn exports_hook_new_files_but_never_touch_existing_ones() {
        let home = std::env::temp_dir().join(format!("skew-export-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("gtk-3.0")).unwrap();
        std::fs::write(home.join("gtk-3.0/gtk.css"), "/* mine */\n").unwrap();

        let r = export_all(&Theme::default(), &home).unwrap();
        let settings = home.join("gtk-3.0/settings.ini");
        std::fs::write(&settings, "[Settings]\ngtk-icon-theme-name=Mine\n").unwrap();
        export_icons(&Theme::default().scheme(), &home, &home).unwrap();
        let tile = home.join("icons/Skew/scalable/preferences-desktop.svg");
        let first = std::fs::read_to_string(&tile).unwrap();
        assert!(
            first.contains("M5 21h4"),
            "accent must sit below the glyph: {first}"
        );
        let light = Theme {
            appearance: Appearance::Light,
            ..Theme::default()
        };
        export_icons(&light.scheme(), &home, &home).unwrap();
        assert!(std::fs::read_to_string(settings).unwrap().contains("Mine"));
        assert_ne!(first, std::fs::read_to_string(tile).unwrap());
        let foot = std::fs::read_to_string(home.join("skew/exports/foot.ini")).unwrap();
        assert!(foot.contains("[colors]\nbackground=0e0e10\n"), "{foot}");
        assert_eq!(
            foot.matches("regular").count() + foot.matches("bright").count(),
            16
        );
        let gtk4 = std::fs::read_to_string(home.join("gtk-4.0/gtk.css")).unwrap();
        assert!(
            gtk4.contains("skew/exports/gtk-4.css"),
            "new file gets the hook"
        );
        assert_eq!(
            std::fs::read_to_string(home.join("gtk-3.0/gtk.css")).unwrap(),
            "/* mine */\n",
            "existing user CSS untouched"
        );
        assert_eq!(r.hints.len(), 1);
        // Second run: hook already present, no new hints for gtk-4.
        let r = export_all(&Theme::default(), &home).unwrap();
        assert_eq!(r.hints.len(), 1);
        std::fs::remove_dir_all(&home).unwrap();
    }
}

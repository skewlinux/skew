//! Theme changes shared by the CLI and the D-Bus service: each takes the theme
//! in effect and returns the new one, so both front ends behave identically.

use crate::{export, extract};
use forma::{theme::user_theme_path, Appearance, MotionLevel, Theme, ThemeMode, Variant};
use std::path::{Path, PathBuf};

/// Where the theme lives (`$SKEW_THEME` or `~/.config/skew/theme.forma.toml`).
pub fn theme_path() -> Result<PathBuf, String> {
    user_theme_path().ok_or_else(|| "no theme path: set HOME or SKEW_THEME".into())
}

/// The theme the desktop is using now: the user's file, or the built-in default.
pub fn current(path: &Path) -> Result<Theme, String> {
    if !path.exists() {
        return Ok(Theme::default());
    }
    Theme::load(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// `auto` (wallpapers only) is `None`; anything else must be dark or light.
pub fn parse_appearance(a: &str, allow_auto: bool) -> Result<Option<Appearance>, String> {
    match a {
        "dark" => Ok(Some(Appearance::Dark)),
        "light" => Ok(Some(Appearance::Light)),
        "auto" | "" if allow_auto => Ok(None),
        _ if allow_auto => Err(format!("appearance {a:?}: expected auto, dark or light")),
        _ => Err(format!("appearance {a:?}: expected dark or light")),
    }
}

pub fn parse_variant(v: &str) -> Result<Variant, String> {
    Variant::parse(v).ok_or_else(|| format!("unknown variant {v:?}"))
}

pub fn appearance_str(a: Appearance) -> &'static str {
    match a {
        Appearance::Dark => "dark",
        Appearance::Light => "light",
    }
}

pub fn mode_str(m: ThemeMode) -> &'static str {
    match m {
        ThemeMode::Wallpaper => "wallpaper",
        ThemeMode::Palette => "palette",
        ThemeMode::Colors => "colors",
    }
}

/// Builds the theme for a wallpaper. An official wallpaper ships a handcrafted
/// palette next to it (`dusk.png` → `dusk.forma.toml`, D-015 mode 3) and uses it
/// as-is; any other image gets a seed extracted from its pixels (mode 1).
/// Roundness and motion are the user's, so they carry over either way.
/// `appearance: None` means automatic (from the image or its palette).
pub fn wallpaper_theme(
    current: &Theme,
    image: &Path,
    appearance: Option<Appearance>,
    variant: Option<Variant>,
) -> Result<Theme, String> {
    let image = std::fs::canonicalize(image).map_err(|e| format!("{}: {e}", image.display()))?;
    if !image.is_file() {
        return Err(format!("{}: not a file", image.display()));
    }
    let wallpaper = Some(
        image
            .to_str()
            .ok_or("wallpaper path is not valid UTF-8")?
            .to_owned(),
    );
    let mut theme = match handcrafted_palette(&image) {
        Some(p) => Theme::load(&p).map_err(|e| format!("{}: {e}", p.display()))?,
        None => {
            let pixels = extract::load_pixels(&image)?;
            let mut t = current.clone();
            t.name = None;
            t.mode = ThemeMode::Wallpaper;
            t.palette_dark.clear();
            t.palette_light.clear();
            match forma::wallpaper::extract_seed(&pixels) {
                Some(seed) => {
                    t.seed = seed;
                    t.variant = colorful(t.variant);
                }
                // A greyscale wallpaper has no hue to follow: go neutral rather
                // than invent one.
                None => t.variant = Variant::Monochrome,
            }
            t.appearance = extract::appearance_for(&pixels);
            t
        }
    };
    if let Some(a) = appearance {
        theme.appearance = a;
    }
    if let Some(v) = variant {
        theme.variant = v;
    }
    theme.wallpaper = wallpaper;
    theme.roundness = current.roundness;
    theme.motion = current.motion;
    Ok(theme)
}

/// A picked seed colour (D-015 mode 2). The wallpaper stays: it is still drawn,
/// it just no longer decides the colours.
pub fn color_theme(
    current: &Theme,
    hex: &str,
    appearance: Option<Appearance>,
    variant: Option<Variant>,
) -> Result<Theme, String> {
    let mut theme = current.clone();
    theme.name = None;
    theme.mode = ThemeMode::Colors;
    theme.seed = hex.parse().map_err(|e| format!("colour: {e}"))?;
    theme.variant = colorful(theme.variant);
    theme.palette_dark.clear();
    theme.palette_light.clear();
    if let Some(a) = appearance {
        theme.appearance = a;
    }
    if let Some(v) = variant {
        theme.variant = v;
    }
    Ok(theme)
}

pub fn with_roundness(current: &Theme, roundness: f64) -> Result<Theme, String> {
    let range = forma::shape::ROUNDNESS_RANGE;
    if !range.contains(&roundness) {
        return Err(format!(
            "roundness {roundness}: expected {} to {}",
            range.start(),
            range.end()
        ));
    }
    Ok(Theme {
        roundness,
        ..current.clone()
    })
}

pub fn with_motion(current: &Theme, motion: &str) -> Result<Theme, String> {
    let motion = MotionLevel::parse(motion)
        .ok_or_else(|| format!("motion {motion:?}: expected off, reduced, default or playful"))?;
    Ok(Theme {
        motion,
        ..current.clone()
    })
}

/// Monochrome ignores the seed's hue, so a newly picked colour or colourful
/// wallpaper would have no visible effect: switch back to the default variant.
/// An explicit variant still wins (applied afterwards).
fn colorful(v: Variant) -> Variant {
    if v == Variant::Monochrome {
        Variant::default()
    } else {
        v
    }
}

fn handcrafted_palette(image: &Path) -> Option<PathBuf> {
    let p = image.with_extension("forma.toml");
    p.is_file().then_some(p)
}

/// Writes the theme atomically and validates it first, so a bad write can never
/// replace a working theme.
pub fn save(path: &Path, theme: &Theme) -> Result<(), String> {
    let text = theme.to_toml();
    Theme::parse(&text).map_err(|e| format!("internal error, refusing to write: {e}"))?;
    let dir = path.parent().ok_or("theme path has no parent directory")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Removes the user's theme so the built-in default applies.
pub fn reset(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

/// Rewrites the app exports (foot, GTK) and the Skew icon theme from the theme
/// now in effect.
pub fn exports() -> Result<Vec<String>, String> {
    let path = theme_path()?;
    let home = config_home().ok_or("no config directory: set HOME")?;
    let theme = current(&path)?;
    let hints = export::export_all(&theme, &home)?.hints;
    let data = data_home().ok_or("no data directory: set HOME")?;
    crate::icons::write_theme(&theme, &data)?;
    Ok(hints)
}

/// Sort key that puts a base image before its numbered variants
/// (`dusk`, `dusk-2`, `dusk-bird`, `dusk-bird-2`) instead of plain byte order
/// (`dusk-2`, `dusk-bird-2`, `dusk-bird`, `dusk`).
fn display_order(p: &Path) -> (String, u32) {
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    match stem.rsplit_once('-') {
        Some((base, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
            (base.to_owned(), n.parse().unwrap_or(u32::MAX))
        }
        _ => (stem.to_owned(), 1),
    }
}

/// An installed wallpaper offered in the picker.
#[derive(Debug, Clone, PartialEq)]
pub struct Wallpaper {
    pub path: String,
    /// The palette's `name`, or the file stem for images without one.
    pub name: String,
    /// The appearance its palette was made for; "" without a palette.
    pub appearance: String,
}

/// Directories searched for wallpapers, in order: `$SKEW_WALLPAPER_DIRS`
/// (colon-separated) if set, else the user's own folder then the official set.
pub fn wallpaper_dirs() -> Vec<PathBuf> {
    if let Some(dirs) = std::env::var_os("SKEW_WALLPAPER_DIRS") {
        return std::env::split_paths(&dirs).collect();
    }
    let mut dirs = vec![];
    if let Some(home) = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    {
        dirs.push(home.join("backgrounds/skew"));
    }
    dirs.push(PathBuf::from("/usr/share/backgrounds/skew"));
    dirs
}

/// Images in `dirs`, sorted by name within each directory. Missing directories
/// are skipped; a palette that fails to parse still lists its image (by stem).
pub fn list_wallpapers(dirs: &[PathBuf]) -> Vec<Wallpaper> {
    let mut out = vec![];
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut images: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                    matches!(
                        e.to_ascii_lowercase().as_str(),
                        "png" | "jpg" | "jpeg" | "webp"
                    )
                })
            })
            .collect();
        images.sort_by_key(|p| display_order(p));
        for image in images {
            let Some(path) = image.to_str().map(str::to_owned) else {
                continue;
            };
            let stem = image
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_owned();
            let palette = handcrafted_palette(&image).and_then(|p| Theme::load(&p).ok());
            out.push(Wallpaper {
                path,
                name: palette
                    .as_ref()
                    .and_then(|t| t.name.clone())
                    .unwrap_or(stem),
                appearance: palette
                    .map(|t| appearance_str(t.appearance).to_owned())
                    .unwrap_or_default(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_values_without_touching_the_theme() {
        let t = Theme::default();
        assert!(with_roundness(&t, 2.0).is_err());
        assert_eq!(with_roundness(&t, 0.5).unwrap().roundness, 0.5);
        assert!(with_motion(&t, "fast").is_err());
        assert!(color_theme(&t, "amber", None, None).is_err());
        assert!(parse_appearance("auto", false).is_err());
        assert_eq!(parse_appearance("auto", true).unwrap(), None);
    }

    #[test]
    fn picked_colour_keeps_wallpaper_and_leaves_monochrome() {
        let t = Theme {
            wallpaper: Some("/w.png".into()),
            variant: Variant::Monochrome,
            name: Some("Dusk".into()),
            ..Default::default()
        };
        let c = color_theme(&t, "#3366CC", None, None).unwrap();
        assert_eq!(c.mode, ThemeMode::Colors);
        assert_eq!(c.wallpaper.as_deref(), Some("/w.png"));
        assert_eq!(c.variant, Variant::default());
        assert_eq!(c.name, None);
    }

    #[test]
    fn lists_images_with_palette_names() {
        let dir = std::env::temp_dir().join(format!("skew-themed-list-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in [
            "b.png",
            "a.jpg",
            "notes.txt",
            "a-2.jpg",
            "a-bird.jpg",
            "a-bird-2.jpg",
        ] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        std::fs::write(
            dir.join("b.forma.toml"),
            "name = \"Bee\"\nappearance = \"light\"\nseed = \"#FFB547\"",
        )
        .unwrap();
        let list = list_wallpapers(&[dir.clone(), dir.join("missing")]);
        let names: Vec<_> = list
            .iter()
            .map(|w| (w.name.as_str(), w.appearance.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("a", ""),
                ("a-2", ""),
                ("a-bird", ""),
                ("a-bird-2", ""),
                ("Bee", "light")
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

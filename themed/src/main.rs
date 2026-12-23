//! `skew-themed`: writes the user's Forma theme (D-015, docs/DESIGN.md §3).
//!
//! The theme file is the source of truth (D-007). The compositor watches it and
//! forwards the tokens to the shell, so writing it is enough for a live change.
//! Writes are atomic (temp file + rename): a reader never sees half a theme.
//!
//! ```text
//! skew-themed wallpaper <image> [--appearance auto|dark|light] [--variant <v>]
//! skew-themed colors <#RRGGBB> [--appearance dark|light] [--variant <v>]
//! skew-themed show
//! skew-themed reset
//! skew-themed export        # rewrite app exports (run at session start)
//! ```
//!
//! Every change also rewrites the exports for foot and GTK (`export.rs`).

mod export;
mod extract;

use forma::{theme::user_theme_path, Appearance, Theme, ThemeMode, Variant};
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

const USAGE: &str = "usage:
  skew-themed wallpaper <image> [--appearance auto|dark|light] [--variant <variant>]
  skew-themed colors <#RRGGBB> [--appearance dark|light] [--variant <variant>]
  skew-themed show
  skew-themed reset
  skew-themed export
variants: tonal-spot (default), vibrant, expressive, monochrome, fidelity";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(msg) => {
            println!("{msg}");
            // The desktop already follows the theme file; exports only style other
            // apps, so a failure there is reported but does not fail the change.
            match exports() {
                Ok(hints) => hints.iter().for_each(|h| println!("{h}")),
                Err(e) => {
                    eprintln!("skew-themed: theme saved, but exporting app colours failed: {e}")
                }
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("skew-themed: {err}");
            ExitCode::FAILURE
        }
    }
}

struct Options {
    positional: Vec<String>,
    appearance: Option<String>,
    variant: Option<Variant>,
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        positional: vec![],
        appearance: None,
        variant: None,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |flag: &str| it.next().cloned().ok_or(format!("{flag} needs a value"));
        match a.as_str() {
            "--appearance" => o.appearance = Some(value("--appearance")?),
            "--variant" => {
                let v = value("--variant")?;
                o.variant = Some(Variant::parse(&v).ok_or(format!("unknown variant {v:?}"))?);
            }
            "-h" | "--help" => return Err(USAGE.into()),
            f if f.starts_with("--") => return Err(format!("unknown option {f}\n{USAGE}")),
            p => o.positional.push(p.to_owned()),
        }
    }
    Ok(o)
}

fn fixed_appearance(a: &str) -> Result<Appearance, String> {
    match a {
        "dark" => Ok(Appearance::Dark),
        "light" => Ok(Appearance::Light),
        _ => Err(format!("appearance {a:?}: expected dark or light")),
    }
}

fn run(args: &[String]) -> Result<String, String> {
    let (cmd, rest) = args.split_first().ok_or(USAGE)?;
    let opts = parse_options(rest)?;
    let path = user_theme_path().ok_or("no theme path: set HOME or SKEW_THEME")?;
    match (cmd.as_str(), opts.positional.as_slice()) {
        ("wallpaper", [image]) => {
            let theme = wallpaper_theme(&current(&path)?, Path::new(image), &opts)?;
            save(&path, &theme)?;
            Ok(summary(&theme, &path))
        }
        ("colors", [hex]) => {
            let mut theme = current(&path)?;
            theme.mode = ThemeMode::Colors;
            theme.seed = hex.parse().map_err(|e| format!("colour: {e}"))?;
            theme.variant = colorful(theme.variant);
            theme.palette_dark.clear();
            theme.palette_light.clear();
            if let Some(a) = &opts.appearance {
                theme.appearance = fixed_appearance(a)?;
            }
            if let Some(v) = opts.variant {
                theme.variant = v;
            }
            save(&path, &theme)?;
            Ok(summary(&theme, &path))
        }
        ("export", []) => Ok("exported the theme to foot and GTK".into()),
        ("show", []) => Ok(format!("{}\n{}", path.display(), current(&path)?.to_toml())),
        ("reset", []) => {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", path.display())),
            }
            Ok("restored the default theme (Skew Amber, dark)".into())
        }
        _ => Err(USAGE.into()),
    }
}

fn config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

/// Rewrites the app exports from the theme now in effect.
fn exports() -> Result<Vec<String>, String> {
    let path = user_theme_path().ok_or("no theme path")?;
    let home = config_home().ok_or("no config directory: set HOME")?;
    Ok(export::export_all(&current(&path)?, &home)?.hints)
}

/// The theme the desktop is using now: the user's file, or the built-in default.
fn current(path: &Path) -> Result<Theme, String> {
    if !path.exists() {
        return Ok(Theme::default());
    }
    Theme::load(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Builds the theme for a wallpaper. An official wallpaper ships a handcrafted
/// palette next to it (`dusk.png` → `dusk.forma.toml`, D-015 mode 3) and uses it
/// as-is; any other image gets a seed extracted from its pixels (mode 1).
/// Roundness and motion are the user's, so they carry over either way.
fn wallpaper_theme(current: &Theme, image: &Path, opts: &Options) -> Result<Theme, String> {
    let image = std::fs::canonicalize(image).map_err(|e| format!("{}: {e}", image.display()))?;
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
            if opts.appearance.as_deref().unwrap_or("auto") == "auto" {
                t.appearance = extract::appearance_for(&pixels);
            }
            t
        }
    };
    if let Some(a) = opts.appearance.as_deref().filter(|a| *a != "auto") {
        theme.appearance = fixed_appearance(a)?;
    }
    if let Some(v) = opts.variant {
        theme.variant = v;
    }
    theme.wallpaper = wallpaper;
    theme.roundness = current.roundness;
    theme.motion = current.motion;
    Ok(theme)
}

/// Monochrome ignores the seed's hue, so a newly picked colour or colourful
/// wallpaper would have no visible effect: switch back to the default variant.
/// An explicit `--variant monochrome` still wins (applied afterwards).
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
fn save(path: &Path, theme: &Theme) -> Result<(), String> {
    let text = theme.to_toml();
    Theme::parse(&text).map_err(|e| format!("internal error, refusing to write: {e}"))?;
    let dir = path.parent().ok_or("theme path has no parent directory")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

fn summary(theme: &Theme, path: &Path) -> String {
    let appearance = match theme.appearance {
        Appearance::Dark => "dark",
        Appearance::Light => "light",
    };
    let source = match theme.mode {
        ThemeMode::Wallpaper => "extracted from the wallpaper",
        ThemeMode::Palette => "handcrafted palette",
        ThemeMode::Colors => "picked colour",
    };
    format!(
        "seed {} ({source}), {appearance}, {} → {}",
        theme.seed,
        theme.variant.as_str(),
        path.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Options {
        Options {
            positional: vec![],
            appearance: None,
            variant: None,
        }
    }

    fn write_png(path: &Path, color: [u8; 3]) {
        image::RgbImage::from_pixel(64, 36, image::Rgb(color))
            .save(path)
            .unwrap();
    }

    #[test]
    fn wallpaper_extracts_seed_and_keeps_user_shape_settings() {
        let dir = std::env::temp_dir().join(format!("skew-themed-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let img = dir.join("teal.png");
        write_png(&img, [0x10, 0x80, 0x90]);
        let current = Theme {
            roundness: 0.3,
            ..Default::default()
        };
        let t = wallpaper_theme(&current, &img, &opts()).unwrap();
        assert_eq!(t.mode, ThemeMode::Wallpaper);
        assert!(
            t.seed.g > t.seed.r && t.seed.b > t.seed.r,
            "teal seed: {}",
            t.seed
        );
        assert_eq!(t.roundness, 0.3);
        assert!(t.wallpaper.as_deref().unwrap().ends_with("teal.png"));
        assert!(
            t.palette_dark.is_empty(),
            "default palette must not leak in"
        );
        // Saved file round-trips.
        let theme_file = dir.join("theme.forma.toml");
        save(&theme_file, &t).unwrap();
        assert_eq!(Theme::load(&theme_file).unwrap(), t);

        // A handcrafted palette next to an official wallpaper wins.
        let official = dir.join("dusk.png");
        write_png(&official, [0x20, 0x20, 0x20]);
        std::fs::write(
            dir.join("dusk.forma.toml"),
            "name = \"Dusk\"\nmode = \"palette\"\nseed = \"#FFB547\"\n[palette.dark]\nsurface = \"#101012\"",
        )
        .unwrap();
        let t = wallpaper_theme(&current, &official, &opts()).unwrap();
        assert_eq!(t.name.as_deref(), Some("Dusk"));
        assert_eq!(t.mode, ThemeMode::Palette);
        assert_eq!(t.roundness, 0.3);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

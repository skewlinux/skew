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
//! skew-themed wallpapers    # list installed wallpapers
//! skew-themed serve         # org.skewlinux.Theme1 on the session bus (service.rs)
//! ```
//!
//! Every change also rewrites the exports for foot and GTK (`export.rs`).

mod export;
mod extract;
mod icons;
mod ops;
mod portal;
mod service;

use forma::{Appearance, Theme, ThemeMode, Variant};
use std::{path::Path, process::ExitCode};

const USAGE: &str = "usage:
  skew-themed wallpaper <image> [--appearance auto|dark|light] [--variant <variant>]
  skew-themed colors <#RRGGBB> [--appearance dark|light] [--variant <variant>]
  skew-themed show
  skew-themed reset
  skew-themed export
  skew-themed wallpapers
  skew-themed serve
variants: tonal-spot (default), vibrant, expressive, monochrome, fidelity";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("serve") {
        return match service::serve() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("skew-themed: {e}");
                ExitCode::FAILURE
            }
        };
    }
    match run(&args) {
        Ok(Outcome::Changed(msg)) => {
            println!("{msg}");
            // The desktop already follows the theme file; exports only style other
            // apps, so a failure there is reported but does not fail the change.
            match ops::exports() {
                Ok(hints) => hints.iter().for_each(|h| println!("{h}")),
                Err(e) => {
                    eprintln!("skew-themed: theme saved, but exporting app colours failed: {e}")
                }
            }
            ExitCode::SUCCESS
        }
        Ok(Outcome::Info(msg)) => {
            println!("{msg}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("skew-themed: {err}");
            ExitCode::FAILURE
        }
    }
}

enum Outcome {
    /// The theme (or its exports) changed: refresh the exports.
    Changed(String),
    /// Read-only command.
    Info(String),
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
            "--variant" => o.variant = Some(ops::parse_variant(&value("--variant")?)?),
            "-h" | "--help" => return Err(USAGE.into()),
            f if f.starts_with("--") => return Err(format!("unknown option {f}\n{USAGE}")),
            p => o.positional.push(p.to_owned()),
        }
    }
    Ok(o)
}

fn run(args: &[String]) -> Result<Outcome, String> {
    let (cmd, rest) = args.split_first().ok_or(USAGE)?;
    let opts = parse_options(rest)?;
    let path = ops::theme_path()?;
    let changed = |theme: Theme| -> Result<Outcome, String> {
        ops::save(&path, &theme)?;
        Ok(Outcome::Changed(summary(&theme, &path)))
    };
    match (cmd.as_str(), opts.positional.as_slice()) {
        ("wallpaper", [image]) => {
            let a = match &opts.appearance {
                Some(a) => ops::parse_appearance(a, true)?,
                None => None,
            };
            changed(ops::wallpaper_theme(
                &ops::current(&path)?,
                Path::new(image),
                a,
                opts.variant,
            )?)
        }
        ("colors", [hex]) => {
            let a = match &opts.appearance {
                Some(a) => ops::parse_appearance(a, false)?,
                None => None,
            };
            changed(ops::color_theme(
                &ops::current(&path)?,
                hex,
                a,
                opts.variant,
            )?)
        }
        ("export", []) => Ok(Outcome::Changed(
            "exported the theme to foot, GTK and Skew icons".into(),
        )),
        ("show", []) => Ok(Outcome::Info(format!(
            "{}\n{}",
            path.display(),
            ops::current(&path)?.to_toml()
        ))),
        ("wallpapers", []) => Ok(Outcome::Info(
            ops::list_wallpapers(&ops::wallpaper_dirs())
                .iter()
                .map(|w| format!("{}\t{}", w.name, w.path))
                .collect::<Vec<_>>()
                .join("\n"),
        )),
        ("reset", []) => {
            ops::reset(&path)?;
            Ok(Outcome::Changed(
                "restored the default theme (Skew Amber, dark)".into(),
            ))
        }
        _ => Err(USAGE.into()),
    }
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
        let t = ops::wallpaper_theme(&current, &img, None, None).unwrap();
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
        ops::save(&theme_file, &t).unwrap();
        assert_eq!(Theme::load(&theme_file).unwrap(), t);

        // A handcrafted palette next to an official wallpaper wins.
        let official = dir.join("dusk.png");
        write_png(&official, [0x20, 0x20, 0x20]);
        std::fs::write(
            dir.join("dusk.forma.toml"),
            "name = \"Dusk\"\nmode = \"palette\"\nseed = \"#FFB547\"\n[palette.dark]\nsurface = \"#101012\"",
        )
        .unwrap();
        let t = ops::wallpaper_theme(&current, &official, None, None).unwrap();
        assert_eq!(t.name.as_deref(), Some("Dusk"));
        assert_eq!(t.mode, ThemeMode::Palette);
        assert_eq!(t.roundness, 0.3);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

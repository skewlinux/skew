//! `skew-themed serve`: the `org.skewlinux.Theme1` session D-Bus service
//! (docs/ARCHITECTURE.md §2). Skew Control and the shell use it to change the
//! theme without spawning the CLI; both go through `ops`, so they can't drift.
//!
//! The theme file stays the source of truth (D-007): properties are read from it
//! on every call, and the file is polled so a change made with the CLI or an
//! editor is announced too. Every change emits one
//! `org.freedesktop.DBus.Properties.PropertiesChanged` carrying all properties.
//!
//! Started on demand by D-Bus activation
//! (`distro/session/dbus/org.skewlinux.Theme1.service`).

use crate::{ops, portal};
use forma::Theme;
use std::{borrow::Cow, collections::HashMap, path::PathBuf, time::Duration};
use zbus::{fdo, names::InterfaceName, object_server::SignalEmitter, zvariant::Value};

pub const BUS_NAME: &str = "org.skewlinux.Theme1";
pub const OBJECT_PATH: &str = "/org/skewlinux/Theme1";

pub struct ThemeService {
    path: PathBuf,
}

/// Property names and values of a theme, as sent in `PropertiesChanged`.
fn properties(t: &Theme) -> HashMap<&'static str, Value<'static>> {
    HashMap::from([
        ("Name", Value::from(t.name.clone().unwrap_or_default())),
        ("Mode", Value::from(ops::mode_str(t.mode))),
        ("Appearance", Value::from(ops::appearance_str(t.appearance))),
        ("Variant", Value::from(t.variant.as_str())),
        ("Seed", Value::from(t.seed.to_string())),
        (
            "Wallpaper",
            Value::from(t.wallpaper.clone().unwrap_or_default()),
        ),
        ("Roundness", Value::from(t.roundness)),
        ("Motion", Value::from(t.motion.as_str())),
        ("Colors", Value::from(colors(t))),
    ])
}

/// The resolved colour roles (`surface`, `on-primary`, …) for the current
/// appearance: apps outside the compositor's shell protocol (Skew Control)
/// draw with exactly the desktop's colours without reimplementing the scheme.
fn colors(t: &Theme) -> HashMap<String, String> {
    t.scheme()
        .roles()
        .into_iter()
        .map(|(role, c)| (role.to_owned(), c.to_string()))
        .collect()
}

async fn announce(emitter: &SignalEmitter<'_>, theme: &Theme) -> zbus::Result<()> {
    fdo::Properties::properties_changed(
        emitter,
        InterfaceName::from_static_str_unchecked(BUS_NAME),
        properties(theme),
        Cow::Borrowed(&[]),
    )
    .await
}

fn invalid(e: String) -> fdo::Error {
    fdo::Error::InvalidArgs(e)
}

fn failed(e: String) -> fdo::Error {
    fdo::Error::Failed(e)
}

impl ThemeService {
    fn theme(&self) -> fdo::Result<Theme> {
        ops::current(&self.path).map_err(failed)
    }

    /// Validates `change` against the current theme, saves it and announces it.
    /// Exports for foot/GTK follow; their failure only affects other apps, so it
    /// is logged rather than returned (as in the CLI).
    async fn commit(
        &self,
        emitter: &SignalEmitter<'_>,
        change: impl FnOnce(&Theme) -> Result<Theme, String>,
    ) -> fdo::Result<()> {
        let theme = change(&self.theme()?).map_err(invalid)?;
        ops::save(&self.path, &theme).map_err(failed)?;
        if let Err(e) = ops::exports() {
            eprintln!("skew-themed: theme saved, but exporting app colours failed: {e}");
        }
        announce(emitter, &theme)
            .await
            .map_err(|e| failed(e.to_string()))
    }
}

#[zbus::interface(name = "org.skewlinux.Theme1")]
impl ThemeService {
    /// Uses an image as the wallpaper. Official wallpapers bring their palette;
    /// others have a seed extracted. `appearance`: auto, dark or light.
    async fn set_wallpaper(
        &self,
        path: &str,
        appearance: &str,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let appearance = ops::parse_appearance(appearance, true).map_err(invalid)?;
        self.commit(&emitter, |t| {
            ops::wallpaper_theme(t, path.as_ref(), appearance, None)
        })
        .await
    }

    /// Picks a seed colour (`#RRGGBB`); the wallpaper keeps being drawn.
    async fn set_color(
        &self,
        color: &str,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        self.commit(&emitter, |t| ops::color_theme(t, color, None, None))
            .await
    }

    /// dark or light.
    async fn set_appearance(
        &self,
        appearance: &str,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let a = ops::parse_appearance(appearance, false)
            .map_err(invalid)?
            .expect("auto is rejected");
        self.commit(&emitter, |t| {
            Ok(Theme {
                appearance: a,
                ..t.clone()
            })
        })
        .await
    }

    /// tonal-spot, vibrant, expressive, monochrome or fidelity.
    async fn set_variant(
        &self,
        variant: &str,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let variant = ops::parse_variant(variant).map_err(invalid)?;
        self.commit(&emitter, |t| {
            Ok(Theme {
                variant,
                ..t.clone()
            })
        })
        .await
    }

    /// 0.0 (square) to 1.5; 1.0 is the default.
    async fn set_roundness(
        &self,
        roundness: f64,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        self.commit(&emitter, |t| ops::with_roundness(t, roundness))
            .await
    }

    /// off, reduced, default or playful.
    async fn set_motion(
        &self,
        motion: &str,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        self.commit(&emitter, |t| ops::with_motion(t, motion)).await
    }

    /// Back to the built-in default (Skew Amber, dark).
    async fn reset(&self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> fdo::Result<()> {
        ops::reset(&self.path).map_err(failed)?;
        if let Err(e) = ops::exports() {
            eprintln!("skew-themed: theme reset, but exporting app colours failed: {e}");
        }
        announce(&emitter, &Theme::default())
            .await
            .map_err(|e| failed(e.to_string()))
    }

    /// Installed wallpapers: (path, name, appearance), user's folder first, then
    /// the official set. `appearance` is "" for images without a palette.
    fn wallpapers(&self) -> Vec<(String, String, String)> {
        ops::list_wallpapers(&ops::wallpaper_dirs())
            .into_iter()
            .map(|w| (w.path, w.name, w.appearance))
            .collect()
    }

    #[zbus(property)]
    fn name(&self) -> fdo::Result<String> {
        Ok(self.theme()?.name.unwrap_or_default())
    }

    /// wallpaper, colors or palette (D-015).
    #[zbus(property)]
    fn mode(&self) -> fdo::Result<String> {
        Ok(ops::mode_str(self.theme()?.mode).into())
    }

    #[zbus(property)]
    fn appearance(&self) -> fdo::Result<String> {
        Ok(ops::appearance_str(self.theme()?.appearance).into())
    }

    #[zbus(property)]
    fn variant(&self) -> fdo::Result<String> {
        Ok(self.theme()?.variant.as_str().into())
    }

    /// `#RRGGBB`.
    #[zbus(property)]
    fn seed(&self) -> fdo::Result<String> {
        Ok(self.theme()?.seed.to_string())
    }

    /// Absolute image path, "" for none.
    #[zbus(property)]
    fn wallpaper(&self) -> fdo::Result<String> {
        Ok(self.theme()?.wallpaper.unwrap_or_default())
    }

    #[zbus(property)]
    fn roundness(&self) -> fdo::Result<f64> {
        Ok(self.theme()?.roundness)
    }

    /// Resolved colour roles for the current appearance: role → `#RRGGBB`.
    #[zbus(property)]
    fn colors(&self) -> fdo::Result<HashMap<String, String>> {
        Ok(colors(&self.theme()?))
    }

    #[zbus(property)]
    fn motion(&self) -> fdo::Result<String> {
        Ok(self.theme()?.motion.as_str().into())
    }
}

fn stamp(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

/// Runs the service until the bus connection closes. The main thread polls the
/// theme file (as the compositor does, `compositor/src/main.rs`): simple, and a
/// once-a-second `stat` is free compared with any redraw it triggers.
pub fn serve() -> Result<(), String> {
    let path = ops::theme_path()?;
    let conn = zbus::blocking::connection::Builder::session()
        .and_then(|b| b.name(BUS_NAME))
        .and_then(|b| b.serve_at(OBJECT_PATH, ThemeService { path: path.clone() }))
        .and_then(|b| {
            b.serve_at(
                portal::OBJECT_PATH,
                portal::PortalSettings { path: path.clone() },
            )
        })
        .and_then(|b| b.build())
        .map_err(|e| format!("cannot own {BUS_NAME} on the session bus: {e}"))?;
    // The portal backend name is secondary: without it the theme service still
    // works (xdg-desktop-portal then falls back to the gtk backend's settings).
    if let Err(e) = conn.request_name(portal::BUS_NAME) {
        eprintln!("skew-themed: not serving {}: {e}", portal::BUS_NAME);
    }
    let portal_iface = conn
        .object_server()
        .interface::<_, portal::PortalSettings>(portal::OBJECT_PATH)
        .map_err(|e| e.to_string())?;
    let mut portal_last = ops::current(&path)
        .map(|t| portal::appearance(&t))
        .unwrap_or_default();
    let iface = conn
        .object_server()
        .interface::<_, ThemeService>(OBJECT_PATH)
        .map_err(|e| e.to_string())?;
    eprintln!("skew-themed: serving {BUS_NAME} for {}", path.display());
    let bus = zbus::blocking::fdo::DBusProxy::new(&conn).map_err(|e| e.to_string())?;
    let mut last = stamp(&path);
    for tick in 1u64.. {
        std::thread::sleep(Duration::from_secs(1));
        // Without systemd the bus can vanish under us (dbus-run-session ends);
        // a ping every 10 s notices, so no orphaned daemon outlives the session.
        if tick % 10 == 0 && bus.get_id().is_err() {
            return Err("session bus went away".into());
        }
        let now = stamp(&path);
        if now == last {
            continue;
        }
        last = now;
        // Our own saves land here too; the duplicate announcement is harmless.
        match ops::current(&path) {
            Ok(theme) => {
                if let Err(e) = zbus::block_on(announce(iface.signal_emitter(), &theme)) {
                    return Err(format!("bus connection lost: {e}"));
                }
                let now = portal::appearance(&theme);
                let sent =
                    portal::announce_changes(portal_iface.signal_emitter(), &portal_last, &now);
                if let Err(e) = zbus::block_on(sent) {
                    return Err(format!("bus connection lost: {e}"));
                }
                portal_last = now;
            }
            // A half-edited file: keep the last announcement until it parses.
            Err(e) => eprintln!("skew-themed: {e}"),
        }
    }
    Ok(())
}

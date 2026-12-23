//! `org.freedesktop.impl.portal.Settings` backend, served by `skew-themed serve`
//! next to `org.skewlinux.Theme1` (D-020). xdg-desktop-portal forwards
//! `org.freedesktop.portal.Settings` here, so GTK/libadwaita, Qt, Firefox,
//! Chromium and Flatpak apps follow Skew's dark/light setting, accent colour
//! and reduced motion without knowing about Skew.
//!
//! Served namespaces: `org.freedesktop.appearance`, and from
//! `org.gnome.desktop.wm.preferences` only `button-layout`, which GTK 4 reads
//! through this portal as `gtk-decoration-layout` (gdkdisplay-wayland.c). Its
//! fallback is "menu:close", so GTK/libadwaita apps drawing their own title
//! bar would show no minimize button in Skew. Any other namespace is unknown
//! here and the portal falls back to the next backend (gtk) for it.

use crate::ops;
use forma::{Appearance, MotionLevel, Theme};
use std::{collections::HashMap, path::PathBuf};
use zbus::{
    fdo,
    object_server::SignalEmitter,
    zvariant::{OwnedValue, Value},
};

pub const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.skew";
pub const OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";
const NAMESPACE: &str = "org.freedesktop.appearance";
const WM_NAMESPACE: &str = "org.gnome.desktop.wm.preferences";
/// Same buttons as Skew's own title bars: app icon left; minimize, maximize,
/// close right (D-026). In Tiling mode the compositor ignores minimize
/// requests, so the button does nothing there.
const BUTTON_LAYOUT: &str = "icon:minimize,maximize,close";

/// The `org.gnome.desktop.wm.preferences` keys served here.
pub fn wm_preferences() -> HashMap<String, OwnedValue> {
    HashMap::from([(
        "button-layout".to_owned(),
        OwnedValue::from(zbus::zvariant::Str::from_static(BUTTON_LAYOUT)),
    )])
}

pub struct PortalSettings {
    pub path: PathBuf,
}

/// The appearance keys of a theme, as the portal spec defines them.
pub fn appearance(t: &Theme) -> HashMap<String, OwnedValue> {
    let scheme: u32 = match t.appearance {
        Appearance::Dark => 1,
        Appearance::Light => 2,
    };
    // The accent is the resolved primary role (what Skew's own UI draws with),
    // not the seed: in wallpaper mode the seed can be a muddy extracted colour.
    let p = t.scheme().primary;
    let accent = (
        f64::from(p.r) / 255.0,
        f64::from(p.g) / 255.0,
        f64::from(p.b) / 255.0,
    );
    let reduced: u32 = match t.motion {
        MotionLevel::Off | MotionLevel::Reduced => 1,
        _ => 0,
    };
    let owned = |v: Value<'_>| OwnedValue::try_from(v).expect("plain values have no fds");
    HashMap::from([
        ("color-scheme".to_owned(), owned(Value::from(scheme))),
        ("accent-color".to_owned(), owned(Value::from(accent))),
        ("contrast".to_owned(), owned(Value::from(0u32))),
        ("reduced-motion".to_owned(), owned(Value::from(reduced))),
    ])
}

/// Spec: an empty list or "" matches everything; a trailing `*` globs.
fn matches(patterns: &[String], namespace: &str) -> bool {
    patterns.is_empty()
        || patterns.iter().any(|p| {
            p.is_empty()
                || p == namespace
                || p.strip_suffix('*')
                    .is_some_and(|pre| namespace.starts_with(pre))
        })
}

impl PortalSettings {
    fn values(&self) -> fdo::Result<HashMap<String, OwnedValue>> {
        ops::current(&self.path)
            .map(|t| appearance(&t))
            .map_err(fdo::Error::Failed)
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Settings")]
impl PortalSettings {
    fn read_all(
        &self,
        namespaces: Vec<String>,
    ) -> fdo::Result<HashMap<String, HashMap<String, OwnedValue>>> {
        let mut out = HashMap::new();
        if matches(&namespaces, NAMESPACE) {
            out.insert(NAMESPACE.to_owned(), self.values()?);
        }
        if matches(&namespaces, WM_NAMESPACE) {
            out.insert(WM_NAMESPACE.to_owned(), wm_preferences());
        }
        Ok(out)
    }

    fn read(&self, namespace: &str, key: &str) -> fdo::Result<OwnedValue> {
        let unknown = || fdo::Error::Failed(format!("unknown setting {namespace} {key}"));
        match namespace {
            NAMESPACE => self.values()?.remove(key).ok_or_else(unknown),
            WM_NAMESPACE => wm_preferences().remove(key).ok_or_else(unknown),
            _ => Err(unknown()),
        }
    }

    #[zbus(signal)]
    pub async fn setting_changed(
        emitter: &SignalEmitter<'_>,
        namespace: &str,
        key: &str,
        value: Value<'_>,
    ) -> zbus::Result<()>;

    // The spec names it `version`; zbus would export `Version` by default.
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }
}

/// Emits `SettingChanged` for each key whose value differs from `before`.
pub async fn announce_changes(
    emitter: &SignalEmitter<'_>,
    before: &HashMap<String, OwnedValue>,
    after: &HashMap<String, OwnedValue>,
) -> zbus::Result<()> {
    for (key, value) in after {
        if before.get(key) != Some(value) {
            let value: &Value<'static> = value;
            PortalSettings::setting_changed(emitter, NAMESPACE, key, value.try_clone()?).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_layout_has_minimize() {
        let wm = wm_preferences();
        let layout = <&str>::try_from(&wm["button-layout"]).unwrap();
        assert_eq!(layout, "icon:minimize,maximize,close");
        assert!(matches(
            &["org.gnome.desktop.wm.*".to_owned()],
            WM_NAMESPACE
        ));
    }

    #[test]
    fn appearance_keys_follow_the_theme() {
        let dark = Theme::default();
        let light = Theme {
            appearance: Appearance::Light,
            motion: MotionLevel::Off,
            ..Theme::default()
        };
        let d = appearance(&dark);
        let l = appearance(&light);
        assert_eq!(u32::try_from(&d["color-scheme"]).unwrap(), 1);
        assert_eq!(u32::try_from(&l["color-scheme"]).unwrap(), 2);
        assert_eq!(u32::try_from(&d["reduced-motion"]).unwrap(), 0);
        assert_eq!(u32::try_from(&l["reduced-motion"]).unwrap(), 1);
        let (r, g, b) = <(f64, f64, f64)>::try_from(d["accent-color"].clone()).unwrap();
        for c in [r, g, b] {
            assert!((0.0..=1.0).contains(&c));
        }
    }

    #[test]
    fn namespace_patterns() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(matches(&[], NAMESPACE));
        assert!(matches(&s(&[""]), NAMESPACE));
        assert!(matches(&s(&["org.freedesktop.*"]), NAMESPACE));
        assert!(matches(&s(&[NAMESPACE]), NAMESPACE));
        assert!(!matches(&s(&["org.gnome.*"]), NAMESPACE));
    }
}

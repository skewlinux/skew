//! Application icons for title bars: `app_id` → desktop file → `Icon=` →
//! icon theme file → pixels.
//!
//! Follows the freedesktop desktop-entry and icon-theme specifications as far
//! as a title bar needs them. The shell resolves names the same way
//! (`shell/src/AppIconProvider.cpp`); keep the matching order in step.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use resvg::{tiny_skia, usvg};

/// Larger icon or desktop files are ignored: they are decoded on the render
/// thread.
const MAX_FILE: u64 = 4 * 1024 * 1024;

/// The icon theme skew-themed generates from the Skew theme (M11).
pub const SKEW_ICON_THEME: &str = "Skew";

/// Modification time of the generated Skew icon theme's `index.theme`, written
/// last on every regeneration: a change means the icons were recoloured.
pub fn skew_theme_stamp() -> Option<std::time::SystemTime> {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let data = var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))?;
    std::fs::metadata(data.join("icons").join(SKEW_ICON_THEME).join("index.theme"))
        .and_then(|m| m.modified())
        .ok()
}

/// Where desktop files and icons are searched.
#[derive(Debug, Clone, Default)]
pub struct Lookup {
    /// `XDG_DATA_HOME` first, then `XDG_DATA_DIRS`, in priority order.
    pub data_dirs: Vec<PathBuf>,
    /// Extra icon base directory searched after `XDG_DATA_HOME` (`~/.icons`).
    pub home_icons: Option<PathBuf>,
    /// The user's icon theme; `hicolor` and Adwaita are searched after it.
    pub theme: Option<String>,
}

impl Lookup {
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let home = var("HOME").map(PathBuf::from);
        let mut data_dirs: Vec<PathBuf> = var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(".local/share")))
            .into_iter()
            .collect();
        let dirs = var("XDG_DATA_DIRS")
            .unwrap_or_else(|| "/usr/local/share:/usr/share:/var/lib/flatpak/exports/share".into());
        data_dirs.extend(dirs.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
        let config = var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(".config")));
        // Without a GTK setting, Skew's own icon theme (M11, written by
        // skew-themed under XDG_DATA_HOME/icons/Skew); missing, the lookup falls
        // through to hicolor and Adwaita as before.
        let theme = config
            .into_iter()
            .chain([PathBuf::from("/etc/xdg/skew"), PathBuf::from("/etc")])
            .find_map(|dir| gtk_icon_theme(&dir.join("gtk-3.0/settings.ini")))
            .or_else(|| Some(SKEW_ICON_THEME.to_owned()));
        Self {
            data_dirs,
            home_icons: home.map(|h| h.join(".icons")),
            theme,
        }
    }

    /// The icon file for a window's `app_id`, best suited to `px` pixels.
    pub fn resolve(&self, app_id: &str, px: i32) -> Option<PathBuf> {
        if app_id.is_empty() {
            return None;
        }
        // Without a desktop file, the app_id itself is often the icon name.
        let name = self.desktop_icon(app_id).unwrap_or_else(|| app_id.into());
        self.icon_file(&name, px).or_else(|| {
            let lower = name.to_lowercase();
            (lower != name)
                .then(|| self.icon_file(&lower, px))
                .flatten()
        })
    }

    /// `Icon=` of the desktop file that belongs to `app_id`: by file id, by id
    /// ignoring case, by `StartupWMClass`, then by the last part of a
    /// reverse-DNS id (`foot` → `org.codeberg.dnkl.foot`).
    pub fn desktop_icon(&self, app_id: &str) -> Option<String> {
        let wanted = app_id.to_lowercase();
        let mut best: Option<(u8, String)> = None;
        let mut seen = std::collections::HashSet::new();
        for dir in &self.data_dirs {
            let root = dir.join("applications");
            for (id, path) in desktop_files(&root) {
                // The first directory with an id shadows the others.
                if !seen.insert(id.clone()) {
                    continue;
                }
                let Some(entry) = read_limited(&path).map(|b| parse_entry(&b)) else {
                    continue;
                };
                let Some(icon) = entry.icon else { continue };
                let lower = id.to_lowercase();
                let rank = if id == app_id {
                    0
                } else if lower == wanted {
                    1
                } else if entry.wm_class.is_some_and(|c| c.to_lowercase() == wanted) {
                    2
                } else if lower.rsplit('.').next() == Some(wanted.as_str()) {
                    3
                } else {
                    continue;
                };
                if best.as_ref().is_none_or(|(r, _)| rank < *r) {
                    best = Some((rank, icon));
                }
            }
        }
        best.map(|(_, icon)| icon)
    }

    fn icon_bases(&self) -> Vec<PathBuf> {
        let mut bases: Vec<PathBuf> = self.data_dirs.iter().map(|d| d.join("icons")).collect();
        if let Some(home) = &self.home_icons {
            bases.insert(bases.len().min(1), home.clone());
        }
        bases
    }

    /// An icon by name (or absolute path): the theme, what it inherits,
    /// `hicolor`, Adwaita, then `pixmaps`. PNG and SVG only.
    pub fn icon_file(&self, name: &str, px: i32) -> Option<PathBuf> {
        let path = Path::new(name);
        if path.is_absolute() {
            return (supported(path) && path.is_file()).then(|| path.to_path_buf());
        }
        if name.contains('/') || name.starts_with('.') {
            return None;
        }
        // `Icon=foo.png` is against the spec but common.
        let name = name
            .strip_suffix(".png")
            .or_else(|| name.strip_suffix(".svg"))
            .unwrap_or(name);
        let bases = self.icon_bases();
        let mut themes: Vec<String> = self.theme.iter().cloned().collect();
        let mut i = 0;
        while i < themes.len() && themes.len() < 16 {
            for parent in theme_index(&bases, &themes[i]).inherits {
                if !themes.contains(&parent) && parent != "hicolor" {
                    themes.push(parent);
                }
            }
            i += 1;
        }
        // hicolor is where applications install; Adwaita has the standard
        // names desktop files expect when no theme is configured (the shell
        // falls back to it too).
        for base in ["hicolor", "Adwaita"] {
            if !themes.iter().any(|t| t == base) {
                themes.push(base.into());
            }
        }
        for theme in themes {
            if let Some(found) = in_theme(&bases, &theme, name, px) {
                return Some(found);
            }
        }
        self.data_dirs.iter().find_map(|d| {
            ["png", "svg"]
                .iter()
                .map(|ext| d.join("pixmaps").join(format!("{name}.{ext}")))
                .find(|p| p.is_file())
        })
    }
}

fn supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ["png", "svg", "svgz"].contains(&e))
}

fn read_limited(path: &Path) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    std::fs::read(path).ok()
}

fn gtk_icon_theme(settings: &Path) -> Option<String> {
    let text = String::from_utf8(read_limited(settings)?).ok()?;
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == "gtk-icon-theme-name")
        .map(|(_, v)| v.trim().trim_matches('"').to_owned())
        .filter(|v| !v.is_empty() && !v.contains('/') && !v.starts_with('.'))
}

/// `(desktop file id, path)` under an `applications` directory; a subdirectory
/// becomes a `-` in the id.
fn desktop_files(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut dirs = vec![(root.to_path_buf(), String::new(), 0u8)];
    while let Some((dir, prefix, depth)) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let path = e.path();
            let Some(name) = e.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if path.is_dir() {
                // Bounded, so a symlink loop can't spin.
                if depth < 4 {
                    dirs.push((path, format!("{prefix}{name}-"), depth + 1));
                }
            } else if let Some(stem) = name.strip_suffix(".desktop") {
                out.push((format!("{prefix}{stem}"), path));
            }
        }
    }
    out.sort();
    out
}

#[derive(Default)]
struct Entry {
    icon: Option<String>,
    wm_class: Option<String>,
}

/// The two keys needed from the `[Desktop Entry]` group.
fn parse_entry(bytes: &[u8]) -> Entry {
    let mut entry = Entry::default();
    let mut inside = false;
    for line in String::from_utf8_lossy(bytes).lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| inside) else {
            continue;
        };
        let value = Some(value.trim().to_owned()).filter(|v| !v.is_empty());
        match key.trim() {
            "Icon" => entry.icon = value,
            "StartupWMClass" => entry.wm_class = value,
            _ => {}
        }
    }
    entry
}

struct ThemeDir {
    path: String,
    /// Smallest and largest pixel size the directory serves.
    min: i32,
    max: i32,
}

#[derive(Default)]
struct ThemeIndex {
    dirs: Vec<ThemeDir>,
    inherits: Vec<String>,
}

fn theme_index(bases: &[PathBuf], theme: &str) -> ThemeIndex {
    let Some(text) = bases
        .iter()
        .find_map(|b| read_limited(&b.join(theme).join("index.theme")))
    else {
        return ThemeIndex::default();
    };
    let text = String::from_utf8_lossy(&text);
    let mut sections: HashMap<&str, HashMap<&str, &str>> = HashMap::new();
    let mut current = "";
    for line in text.lines() {
        let line = line.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = name;
        } else if let Some((k, v)) = line.split_once('=') {
            sections
                .entry(current)
                .or_default()
                .insert(k.trim(), v.trim());
        }
    }
    let list = |key: &str| -> Vec<String> {
        sections
            .get("Icon Theme")
            .and_then(|s| s.get(key))
            .map(|v| {
                v.split(',')
                    .map(str::trim)
                    .filter(|p| !p.is_empty() && !p.contains(".."))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let dirs = list("Directories")
        .into_iter()
        .filter_map(|path| {
            let s = sections.get(path.as_str())?;
            let num = |k: &str| s.get(k).and_then(|v| v.parse::<i32>().ok());
            let size = num("Size")?;
            let scale = num("Scale").unwrap_or(1).clamp(1, 8);
            let (min, max) = match s.get("Type").copied() {
                Some("Scalable") => (
                    num("MinSize").unwrap_or(size),
                    num("MaxSize").unwrap_or(size),
                ),
                _ => (size, size),
            };
            Some(ThemeDir {
                path,
                min: min.saturating_mul(scale),
                max: max.saturating_mul(scale),
            })
        })
        .collect();
    ThemeIndex {
        dirs,
        inherits: list("Inherits"),
    }
}

/// How badly a directory serving `min..=max` fits `px`: scaling down is far
/// better than scaling up.
fn misfit(min: i32, max: i32, px: i32) -> i64 {
    if px > max {
        1000 + i64::from(px - max)
    } else if px < min {
        i64::from(min - px)
    } else {
        0
    }
}

fn in_theme(bases: &[PathBuf], theme: &str, name: &str, px: i32) -> Option<PathBuf> {
    let index = theme_index(bases, theme);
    let mut best: Option<(i64, PathBuf)> = None;
    for dir in &index.dirs {
        let score = misfit(dir.min, dir.max, px);
        if best.as_ref().is_some_and(|(s, _)| *s <= score) {
            continue;
        }
        let found = bases.iter().find_map(|b| {
            ["png", "svg"]
                .iter()
                .map(|ext| b.join(theme).join(&dir.path).join(format!("{name}.{ext}")))
                .find(|p| p.is_file())
        });
        if let Some(path) = found {
            best = Some((score, path));
        }
    }
    best.map(|(_, p)| p)
}

/// Draws an icon file into a `px`×`px` square, centred, keeping its shape.
/// Returns premultiplied ARGB8888 (little-endian: B, G, R, A).
pub fn rasterise(path: &Path, px: i32) -> Option<Vec<u8>> {
    let side = u32::try_from(px).ok().filter(|p| (1..=512).contains(p))?;
    let data = read_limited(path)?;
    let mut out = tiny_skia::Pixmap::new(side, side)?;
    if path.extension().is_some_and(|e| e == "png") {
        let source = tiny_skia::Pixmap::decode_png(&data).ok()?;
        downscale_into(&source, &mut out);
    } else {
        let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).ok()?;
        let size = tree.size();
        let k = side as f32 / size.width().max(size.height());
        let transform = tiny_skia::Transform::from_row(
            k,
            0.0,
            0.0,
            k,
            (side as f32 - size.width() * k) / 2.0,
            (side as f32 - size.height() * k) / 2.0,
        );
        resvg::render(&tree, transform, &mut out.as_mut());
    }
    let mut data = out.take();
    for p in data.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Some(data)
}

/// Area-averaging resample (also fine for the rare upscale): bilinear alone
/// aliases badly from 48 px to a title bar's size.
fn downscale_into(source: &tiny_skia::Pixmap, out: &mut tiny_skia::Pixmap) {
    let (sw, sh) = (source.width() as f32, source.height() as f32);
    let (ow, oh) = (out.width(), out.height());
    let k = (ow as f32 / sw).min(oh as f32 / sh);
    let (left, top) = ((ow as f32 - sw * k) / 2.0, (oh as f32 - sh * k) / 2.0);
    let src = source.data();
    let dst = out.data_mut();
    // How much of source pixel `i` lies in `lo..hi`.
    let cover = |i: u32, lo: f32, hi: f32| (hi.min(i as f32 + 1.0) - lo.max(i as f32)).max(0.0);
    for y in 0..oh {
        let (y0, y1) = ((y as f32 - top) / k, (y as f32 + 1.0 - top) / k);
        for x in 0..ow {
            let (x0, x1) = ((x as f32 - left) / k, (x as f32 + 1.0 - left) / k);
            let mut sum = [0.0f32; 4];
            for sy in y0.max(0.0) as u32..(y1.ceil().max(0.0) as u32).min(source.height()) {
                for sx in x0.max(0.0) as u32..(x1.ceil().max(0.0) as u32).min(source.width()) {
                    let w = cover(sx, x0, x1) * cover(sy, y0, y1);
                    let i = ((sy * source.width() + sx) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += f32::from(src[i + c]) * w;
                    }
                }
            }
            let area = (x1 - x0) * (y1 - y0);
            let o = ((y * ow + x) * 4) as usize;
            for c in 0..4 {
                dst[o + c] = (sum[c] / area).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A throwaway XDG data tree, removed on drop.
    struct Tree(PathBuf);

    impl Tree {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("skew-icons-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn write(&self, rel: &str, text: &[u8]) -> PathBuf {
            let path = self.0.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }

        fn app(&self, id: &str, body: &str) {
            self.write(
                &format!("applications/{id}.desktop"),
                format!("[Desktop Entry]\nType=Application\n{body}\n").as_bytes(),
            );
        }

        fn lookup(&self, theme: Option<&str>) -> Lookup {
            Lookup {
                data_dirs: vec![self.0.clone()],
                home_icons: None,
                theme: theme.map(Into::into),
            }
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const INDEX: &[u8] = b"[Icon Theme]\nDirectories=16x16/apps,48x48/apps,scalable/apps\n\
        [16x16/apps]\nSize=16\n[48x48/apps]\nSize=48\n\
        [scalable/apps]\nSize=128\nMinSize=8\nMaxSize=512\nType=Scalable\n";

    #[test]
    fn desktop_files_match_by_id_case_wm_class_and_last_part() {
        let t = Tree::new("match");
        t.app("Exact", "Icon=exact");
        t.app("org.example.Editor", "Icon=editor");
        t.app("vendor-tool", "Icon=tool\nStartupWMClass=ToolWindow");
        t.app(
            "sub/nested",
            "Icon=nested\n[Desktop Action x]\nIcon=not-this",
        );
        let l = t.lookup(None);
        assert_eq!(l.desktop_icon("Exact").as_deref(), Some("exact"));
        assert_eq!(l.desktop_icon("exact").as_deref(), Some("exact"));
        assert_eq!(l.desktop_icon("toolwindow").as_deref(), Some("tool"));
        assert_eq!(l.desktop_icon("editor").as_deref(), Some("editor"));
        assert_eq!(l.desktop_icon("sub-nested").as_deref(), Some("nested"));
        assert_eq!(l.desktop_icon("missing"), None);
    }

    #[test]
    fn earlier_data_dirs_shadow_later_ones() {
        let (a, b) = (Tree::new("shadow-a"), Tree::new("shadow-b"));
        a.app("x", "Icon=mine");
        b.app("x", "Icon=system");
        let mut l = a.lookup(None);
        l.data_dirs.push(b.0.clone());
        assert_eq!(l.desktop_icon("x").as_deref(), Some("mine"));
    }

    #[test]
    fn theme_then_hicolor_then_pixmaps_and_best_size() {
        let t = Tree::new("theme");
        t.write("icons/hicolor/index.theme", INDEX);
        t.write("icons/Mine/index.theme", INDEX);
        let small = t.write("icons/hicolor/16x16/apps/app.png", b"x");
        let big = t.write("icons/hicolor/48x48/apps/app.png", b"x");
        let themed = t.write("icons/Mine/48x48/apps/app.png", b"x");
        let pix = t.write("pixmaps/only.png", b"x");
        let plain = t.lookup(None);
        assert_eq!(plain.icon_file("app", 32), Some(big.clone()), "scale down");
        assert_eq!(plain.icon_file("app", 16), Some(small));
        assert_eq!(plain.icon_file("app.png", 48), Some(big));
        assert_eq!(t.lookup(Some("Mine")).icon_file("app", 16), Some(themed));
        assert_eq!(plain.icon_file("only", 32), Some(pix.clone()));
        assert_eq!(plain.icon_file(pix.to_str().unwrap(), 32), Some(pix));
        assert_eq!(plain.icon_file("../../etc/passwd", 32), None);
        assert_eq!(plain.icon_file("nothing", 32), None);
    }

    #[test]
    fn resolves_app_id_to_a_file_and_rasterises_it() {
        let t = Tree::new("raster");
        t.write("icons/hicolor/index.theme", INDEX);
        t.app("demo", "Icon=demo-icon");
        let svg = t.write(
            "icons/hicolor/scalable/apps/demo-icon.svg",
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
                <rect width="10" height="10" fill="#ff0000"/></svg>"##,
        );
        let l = t.lookup(None);
        assert_eq!(l.resolve("demo", 18), Some(svg.clone()));
        assert_eq!(l.resolve("", 18), None);
        assert_eq!(l.resolve("unknown", 18), None);
        let data = rasterise(&svg, 18).unwrap();
        assert_eq!(data.len(), 18 * 18 * 4);
        assert_eq!(&data[..4], &[0, 0, 255, 255], "BGRA red");

        // PNG: a 48px source averaged down.
        let mut source = tiny_skia::Pixmap::new(48, 48).unwrap();
        source.fill(tiny_skia::Color::from_rgba8(0, 0, 255, 255));
        let png = t.write("big.png", &source.encode_png().unwrap());
        let data = rasterise(&png, 18).unwrap();
        assert_eq!(&data[..4], &[255, 0, 0, 255], "BGRA blue");
        assert!(rasterise(&t.write("bad.png", b"not a png"), 18).is_none());
        assert!(rasterise(&svg, 0).is_none());
    }

    #[test]
    fn reads_the_gtk_icon_theme() {
        let t = Tree::new("gtk");
        let p = t.write(
            "settings.ini",
            b"[Settings]\ngtk-icon-theme-name = Papirus\n",
        );
        assert_eq!(gtk_icon_theme(&p).as_deref(), Some("Papirus"));
    }
}

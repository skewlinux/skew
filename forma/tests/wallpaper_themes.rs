//! Every official wallpaper ships a theme file that must parse and pass the
//! contrast checks, or choosing that wallpaper would be refused at runtime.

use forma::Theme;
use std::path::Path;

#[test]
fn official_wallpaper_themes_are_valid() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../distro/wallpapers/images");
    let mut count = 0;
    for entry in std::fs::read_dir(&dir).expect("distro/wallpapers/images exists") {
        let path = entry.unwrap().path();
        if !path.to_string_lossy().ends_with(".forma.toml") {
            continue;
        }
        let theme = Theme::load(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            theme.name.is_some(),
            "{}: needs a display name",
            path.display()
        );
        let issues = theme.scheme().contrast_issues();
        assert!(issues.is_empty(), "{}: {issues:?}", path.display());
        count += 1;
    }
    assert!(count > 0, "no wallpaper themes found in {}", dir.display());
}

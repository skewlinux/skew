//! Checks that `shell/src/forma_defaults.h` stays in exact lockstep with
//! `forma`'s Rust defaults (dark & light Skew Amber schemes, corners,
//! elevations, and spring presets).

use std::collections::BTreeMap;

use forma::{Corner, Elevation, SpringParams, Theme};

fn parse_string_map(src: &str, marker: &str) -> BTreeMap<String, String> {
    let start = src
        .find(marker)
        .unwrap_or_else(|| panic!("missing marker {marker}"));
    let rest = &src[start..];
    let brace_open = rest.find('{').expect("missing '{'");
    let brace_close = rest.find("};").expect("missing '};'");
    let body = &rest[brace_open + 1..brace_close];
    let mut map = BTreeMap::new();
    for line in body.lines() {
        let line = line.trim();
        if !line.starts_with('{') {
            continue;
        }
        let quoted: Vec<&str> = line.split('"').collect();
        if quoted.len() >= 4 {
            map.insert(quoted[1].to_string(), quoted[3].to_string());
        }
    }
    map
}

#[test]
fn forma_defaults_header_matches_rust() {
    let header = include_str!("../../shell/src/forma_defaults.h");

    // Dark scheme (default Skew Amber theme).
    let dark_theme = Theme::default();
    let dark_scheme = dark_theme.scheme();
    let header_dark = parse_string_map(header, "DARK_ROLES");
    assert_eq!(header_dark.len(), dark_scheme.roles().len());
    for (role, color) in dark_scheme.roles() {
        let got = header_dark
            .get(role)
            .unwrap_or_else(|| panic!("DARK_ROLES missing '{role}'"));
        assert_eq!(
            got,
            &color.to_string(),
            "DARK_ROLES['{role}'] mismatch: header={got}, rust={color}"
        );
    }

    // Light scheme (Skew Amber with appearance = "light").
    let light_toml =
        forma::theme::DEFAULT_THEME.replace("appearance = \"dark\"", "appearance = \"light\"");
    let light_theme = Theme::parse(&light_toml).expect("light default theme parses");
    let light_scheme = light_theme.scheme();
    let header_light = parse_string_map(header, "LIGHT_ROLES");
    assert_eq!(header_light.len(), light_scheme.roles().len());
    for (role, color) in light_scheme.roles() {
        let got = header_light
            .get(role)
            .unwrap_or_else(|| panic!("LIGHT_ROLES missing '{role}'"));
        assert_eq!(
            got,
            &color.to_string(),
            "LIGHT_ROLES['{role}'] mismatch: header={got}, rust={color}"
        );
    }

    // Corners.
    for (name, c) in [
        ("CORNER_NONE_BASE", Corner::None),
        ("CORNER_XS_BASE", Corner::Xs),
        ("CORNER_SM_BASE", Corner::Sm),
        ("CORNER_MD_BASE", Corner::Md),
        ("CORNER_LG_BASE", Corner::Lg),
        ("CORNER_XL_BASE", Corner::Xl),
    ] {
        let expected = format!("{name} = {:.1}", c.base());
        assert!(header.contains(&expected), "header missing '{expected}'");
    }

    // Elevations.
    for (idx, level) in [
        Elevation::Level0,
        Elevation::Level1,
        Elevation::Level2,
        Elevation::Level3,
        Elevation::Level4,
        Elevation::Level5,
    ]
    .iter()
    .enumerate()
    {
        let expected = match level.shadow() {
            None => "{0.0, 0.0, 0.0}".to_string(),
            Some(s) => format!("{{{:.1}, {:.1}, {:.2}}}", s.offset_y, s.blur, s.opacity),
        };
        assert!(
            header.contains(&expected),
            "header missing elevation level {idx} entry {expected}"
        );
    }

    // Springs.
    for (name, p) in [
        ("SPRING_SNAPPY", SpringParams::SNAPPY),
        ("SPRING_EXPRESSIVE", SpringParams::EXPRESSIVE),
        ("SPRING_GENTLE", SpringParams::GENTLE),
    ] {
        let expected = format!("{name} = {{{:.2}, {:.2}}}", p.damping_ratio, p.response);
        assert!(header.contains(&expected), "header missing '{expected}'");
    }
}

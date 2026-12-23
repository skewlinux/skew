//! Terminal (ANSI) palette that follows the theme (DESIGN.md §3: "exported to the
//! terminal").
//!
//! The eight hues keep their meaning (red is still red for errors, green for
//! success) but are harmonised toward the seed, the same way Material harmonises
//! fixed semantic colours, so the terminal sits in the theme instead of clashing.
//! Tones are picked per appearance so text stays readable: light on dark
//! backgrounds, dark on light ones.

use crate::{color::Color, scheme::Scheme};
use material_colors::{blend::harmonize, color::Rgb, hct::Hct};

/// Reference hues for ANSI 1–6: red, green, yellow, blue, magenta, cyan.
const BASE: [[u8; 3]; 6] = [
    [0xE0, 0x4A, 0x4A],
    [0x4C, 0xB0, 0x5C],
    [0xE0, 0xB0, 0x3A],
    [0x4A, 0x80, 0xE0],
    [0xC0, 0x5C, 0xD0],
    [0x3A, 0xB8, 0xC8],
];

/// Chroma for the hues: vivid enough to tell apart, calm enough for long reading.
const CHROMA: f64 = 48.0;

/// The 16 ANSI colours: 0–7 regular, 8–15 bright. 0/8 and 7/15 are the neutrals
/// of `scheme`; 1–6 and 9–14 are harmonised hues.
pub fn ansi(seed: Color, scheme: &Scheme, dark: bool) -> [Color; 16] {
    let (regular, bright) = if dark { (72.0, 82.0) } else { (40.0, 30.0) };
    let source = Rgb::new(seed.r, seed.g, seed.b);
    let hue_at = |base: [u8; 3], tone: f64| {
        let h: Hct = harmonize(Rgb::new(base[0], base[1], base[2]), source).into();
        let rgb: Rgb = Hct::from(h.get_hue(), CHROMA, tone).into();
        Color::rgb(rgb.red, rgb.green, rgb.blue)
    };
    let mut out = [Color::rgb(0, 0, 0); 16];
    out[0] = scheme.surface_container_highest;
    out[7] = scheme.on_surface_variant;
    out[8] = scheme.outline;
    out[15] = scheme.on_surface;
    for (i, base) in BASE.iter().enumerate() {
        out[1 + i] = hue_at(*base, regular);
        out[9 + i] = hue_at(*base, bright);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheme::Variant;

    #[test]
    fn hues_are_readable_on_the_background() {
        for dark in [true, false] {
            let seed = Color::rgb(0xFF, 0xB5, 0x47);
            let scheme = Scheme::from_seed(seed, Variant::TonalSpot, dark);
            let pal = ansi(seed, &scheme, dark);
            for (i, c) in pal.iter().enumerate().filter(|(i, _)| *i != 0 && *i != 8) {
                assert!(
                    c.contrast(scheme.surface) >= 3.0,
                    "dark={dark} colour {i} {c} on {}",
                    scheme.surface
                );
            }
            // Red stays red-ish after harmonising.
            assert!(pal[1].r > pal[1].g && pal[1].r > pal[1].b, "{}", pal[1]);
        }
    }
}

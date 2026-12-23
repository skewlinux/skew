//! Seed colour extraction for wallpaper mode (D-015, docs/DESIGN.md §3 step 1).
//!
//! Uses Material colour science (Celebi quantiser + the Material You scorer) so a
//! wallpaper yields the same kind of seed Android's wallpaper theming would pick.
//! Decoding images is the caller's job (`skew-themed`), so this stays pure.

use crate::color::Color;
use material_colors::{
    color::Rgb,
    quantize::{Quantizer, QuantizerCelebi},
    score::Score,
};

/// Colours the quantiser reduces the image to before scoring.
const MAX_COLORS: usize = 128;

/// Picks the seed colour for a wallpaper from its pixels (downscale large images
/// first; ~128×128 is plenty). Returns `None` when the image has no usable chroma
/// (greyscale or nearly so): there is no colour to follow, and the caller should
/// fall back to a neutral (monochrome) scheme instead of inventing a hue.
pub fn extract_seed(pixels: &[[u8; 3]]) -> Option<Color> {
    if pixels.is_empty() {
        return None;
    }
    let rgb: Vec<Rgb> = pixels.iter().map(|&[r, g, b]| Rgb::new(r, g, b)).collect();
    let quantized = QuantizerCelebi::quantize(&rgb, MAX_COLORS);
    // The scorer filters out low-chroma candidates and then returns the fallback.
    // Give it a sentinel that is not one of the image's colours so "nothing
    // usable" can be told apart from a real pick.
    let sentinel = (0..=255u8)
        .map(|v| Rgb::new(v, 0, 255 - v))
        .find(|c| !quantized.color_to_count.contains_key(c))?;
    let best = *Score::score(
        &quantized.color_to_count,
        Some(1),
        Some(sentinel),
        Some(true),
    )
    .first()?;
    (best != sentinel).then(|| Color::rgb(best.red, best.green, best.blue))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(colors: &[([u8; 3], usize)]) -> Vec<[u8; 3]> {
        colors
            .iter()
            .flat_map(|&(c, n)| std::iter::repeat_n(c, n))
            .collect()
    }

    #[test]
    fn picks_the_accent_of_a_dark_amber_wallpaper() {
        // Mostly near-black with a warm amber glow, like the default wallpaper.
        let px = image(&[([0x0E, 0x0E, 0x10], 9000), ([0xFF, 0xB5, 0x47], 1000)]);
        let seed = extract_seed(&px).expect("amber is chromatic");
        assert!(seed.r > seed.b + 80 && seed.g > seed.b, "{seed:?}");
    }

    #[test]
    fn greyscale_has_no_seed() {
        let px = image(&[
            ([0x10, 0x10, 0x10], 5000),
            ([0x80, 0x80, 0x80], 3000),
            ([0xEE; 3], 2000),
        ]);
        assert_eq!(extract_seed(&px), None);
        assert_eq!(extract_seed(&[]), None);
    }
}

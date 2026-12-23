//! Image decoding for wallpaper mode. Kept here, not in `forma`, so the token
//! crate (used by the compositor) carries no image codecs.

use forma::Appearance;
use image::imageops::FilterType;
use std::path::Path;

/// Plenty for colour extraction, and keeps quantising a 4K image cheap.
const SAMPLE_SIZE: u32 = 128;

pub fn load_pixels(path: &Path) -> Result<Vec<[u8; 3]>, String> {
    let img = image::ImageReader::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .with_guessed_format()
        .map_err(|e| format!("{}: {e}", path.display()))?
        .decode()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let small = img
        .resize(SAMPLE_SIZE, SAMPLE_SIZE, FilterType::Triangle)
        .into_rgb8();
    Ok(small.pixels().map(|p| p.0).collect())
}

/// Light UI for bright wallpapers, dark for the rest. Relative luminance is
/// non-linear (mid-grey #777 is only 0.18), so the mean must pass 0.4 (about
/// #AAA): only clearly bright images, like pastel or cream ones, go light.
pub fn appearance_for(pixels: &[[u8; 3]]) -> Appearance {
    if pixels.is_empty() {
        return Appearance::Dark;
    }
    let sum: f64 = pixels
        .iter()
        .map(|&[r, g, b]| forma::Color::rgb(r, g, b).luminance())
        .sum();
    if sum / pixels.len() as f64 > 0.4 {
        Appearance::Light
    } else {
        Appearance::Dark
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bright_wallpapers_get_light_ui() {
        assert_eq!(appearance_for(&[[0xFF, 0xF4, 0xDF]; 10]), Appearance::Light);
        assert_eq!(appearance_for(&[[0x0E, 0x0E, 0x10]; 10]), Appearance::Dark);
        assert_eq!(appearance_for(&[[0x77; 3]; 10]), Appearance::Dark);
    }
}

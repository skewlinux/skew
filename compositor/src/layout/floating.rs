use super::Rect;

/// Default size for a floating window that has no remembered geometry.
pub const DEFAULT_FLOATING_SIZE: (i32, i32) = (800, 520);
const CASCADE_STEP: i32 = 32;

/// Initial geometry for the `index`-th new floating window inside `area`.
///
/// Windows cascade diagonally from the top-left so none fully covers the
/// previous one; the cascade wraps before leaving the area.
pub fn cascade_position(area: Rect, index: usize) -> Rect {
    let w = DEFAULT_FLOATING_SIZE.0.min(area.w);
    let h = DEFAULT_FLOATING_SIZE.1.min(area.h);
    let max_steps = (((area.w - w).min(area.h - h)) / CASCADE_STEP).max(1) as usize;
    let step = (index % max_steps) as i32 * CASCADE_STEP;
    // Clamp the offset too: a fixed default size can be taller than an area
    // that is not 1280x800 (e.g. a 1.5x output), and must still fit.
    let x = area.x + (CASCADE_STEP + step).min(area.w - w);
    let y = area.y + (CASCADE_STEP + step).min(area.h - h);
    Rect::new(x, y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cascade_stays_inside_area() {
        let area = Rect::new(0, 0, 1280, 800);
        for i in 0..100 {
            let r = cascade_position(area, i);
            assert!(r.x >= area.x && r.y >= area.y, "{r:?}");
            assert!(r.x + r.w <= area.x + area.w, "{r:?}");
            assert!(r.y + r.h <= area.y + area.h, "{r:?}");
        }
    }

    #[test]
    fn cascade_fits_area_smaller_than_default_size() {
        // 1280x800 logical at scale 1.5 leaves about 853x533 for windows.
        let area = Rect::new(0, 0, 853, 533);
        for i in 0..100 {
            let r = cascade_position(area, i);
            assert!(r.x >= 0 && r.y >= 0, "{r:?}");
            assert!(r.x + r.w <= area.w && r.y + r.h <= area.h, "{r:?}");
        }
    }

    #[test]
    fn cascade_clamps_to_small_area() {
        let r = cascade_position(Rect::new(0, 0, 400, 300), 0);
        assert_eq!((r.w, r.h), (400, 300));
    }
}

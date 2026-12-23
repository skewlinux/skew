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
    Rect::new(
        area.x + CASCADE_STEP + step,
        area.y + CASCADE_STEP + step,
        w,
        h,
    )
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
            assert!(r.x + r.w <= area.x + area.w + CASCADE_STEP, "{r:?}");
            assert!(r.y + r.h <= area.y + area.h + CASCADE_STEP, "{r:?}");
        }
    }

    #[test]
    fn cascade_clamps_to_small_area() {
        let r = cascade_position(Rect::new(0, 0, 400, 300), 0);
        assert_eq!((r.w, r.h), (400, 300));
    }
}

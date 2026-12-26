use super::Rect;

/// Default size for a floating window that has no remembered geometry.
pub const DEFAULT_FLOATING_SIZE: (i32, i32) = (800, 520);
const CASCADE_STEP: i32 = 32;

/// Size of a new floating window in `area`: about half the width and 60 %
/// of the height (960x648 on 1920x1080), never below the default size, never
/// larger than the area.
fn default_size(area: Rect) -> (i32, i32) {
    let w = (area.w / 2).max(DEFAULT_FLOATING_SIZE.0).min(area.w);
    let h = (area.h * 3 / 5).max(DEFAULT_FLOATING_SIZE.1).min(area.h);
    (w, h)
}

/// Initial geometry for a new floating window when `index` floating windows
/// are already open in `area`.
///
/// The first opens centred (like GNOME); each further one steps down-right
/// from the centre so none fully covers the previous one, wrapping before it
/// leaves the area. Counting open windows, not every window ever opened,
/// means a lone new window is centred again once the others are closed.
pub fn cascade_position(area: Rect, index: usize) -> Rect {
    let (w, h) = default_size(area);
    let (cx, cy) = (area.x + (area.w - w) / 2, area.y + (area.h - h) / 2);
    let room =
        ((area.x + area.w - w - cx).min(area.y + area.h - h - cy) / CASCADE_STEP).max(0) as usize;
    let step = (index % (room + 1)) as i32 * CASCADE_STEP;
    Rect::new(cx + step, cy + step, w, h)
}

/// Grow a new floating window's rect to the client's minimum size
/// (xdg_toplevel.set_min_size; 0 = no minimum), at most `area`, centred where
/// it was. A compositor must not configure a toplevel below its minimum: the
/// client draws at its minimum anyway and the rest is cut off (Calamares'
/// pages at the default 800x520).
pub fn fit_min_size(rect: Rect, min: (i32, i32), area: Rect) -> Rect {
    let w = rect.w.max(min.0).min(area.w).max(1);
    let h = rect.h.max(min.1).min(area.h).max(1);
    if (w, h) == (rect.w, rect.h) {
        return rect;
    }
    let cx = rect.x + rect.w / 2;
    let cy = rect.y + rect.h / 2;
    let x = (cx - w / 2).clamp(area.x, area.x + area.w - w);
    let y = (cy - h / 2).clamp(area.y, area.y + area.h - h);
    Rect::new(x, y, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_size_grows_and_stays_inside() {
        let area = Rect::new(0, 40, 1280, 760);
        let r = cascade_position(area, 0);
        // No minimum, or a smaller one: unchanged.
        assert_eq!(fit_min_size(r, (0, 0), area), r);
        assert_eq!(fit_min_size(r, (300, 200), area), r);
        // Larger: grown, centred, inside.
        let g = fit_min_size(r, (960, 640), area);
        assert_eq!((g.w, g.h), (960, 640));
        assert!(g.x >= area.x && g.y >= area.y);
        assert!(g.x + g.w <= area.x + area.w && g.y + g.h <= area.y + area.h);
        // Larger than the area: capped to it.
        let c = fit_min_size(r, (4000, 3000), area);
        assert_eq!(c, area);
    }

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
    fn first_window_is_centred_and_scaled() {
        let area = Rect::new(0, 40, 1920, 1000);
        let r = cascade_position(area, 0);
        assert_eq!((r.w, r.h), (960, 600));
        assert_eq!((r.x, r.y), (480, 240));
        let next = cascade_position(area, 1);
        assert_eq!((next.x, next.y), (480 + CASCADE_STEP, 240 + CASCADE_STEP));
    }

    #[test]
    fn cascade_clamps_to_small_area() {
        let r = cascade_position(Rect::new(0, 0, 400, 300), 0);
        assert_eq!((r.w, r.h), (400, 300));
    }
}

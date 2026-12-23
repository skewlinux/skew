use super::Rect;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TilingParams {
    /// Gap between the area edge and windows.
    pub outer_gap: i32,
    /// Gap between adjacent windows.
    pub inner_gap: i32,
    /// Fraction of the width given to the master column, clamped to 0.1..=0.9.
    pub master_ratio: f32,
}

impl Default for TilingParams {
    fn default() -> Self {
        Self {
            outer_gap: 8,
            inner_gap: 8,
            master_ratio: 0.55,
        }
    }
}

/// Master/stack layout: the first window takes the left column, the rest
/// split the right column vertically. Returns one rect per window, in order.
pub fn master_stack(count: usize, area: Rect, p: &TilingParams) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let area = area.inset(p.outer_gap);
    if count == 1 {
        return vec![area];
    }
    let gap = p.inner_gap;
    let ratio = p.master_ratio.clamp(0.1, 0.9);
    let master_w = (((area.w - gap) as f32) * ratio).round() as i32;
    let stack_x = area.x + master_w + gap;
    let stack_w = (area.w - master_w - gap).max(1);

    let mut out = Vec::with_capacity(count);
    out.push(Rect::new(area.x, area.y, master_w.max(1), area.h));

    let n = (count - 1) as i32;
    let total_h = area.h - gap * (n - 1);
    let mut y = area.y;
    for i in 0..n {
        // Distribute the remainder to the last windows so heights sum exactly.
        let h = total_h / n + i32::from(i >= n - total_h % n);
        out.push(Rect::new(stack_x, y, stack_w, h.max(1)));
        y += h + gap;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 1000, 600);

    fn overlaps(a: &Rect, b: &Rect) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    #[test]
    fn empty_and_single() {
        let p = TilingParams::default();
        assert!(master_stack(0, AREA, &p).is_empty());
        assert_eq!(master_stack(1, AREA, &p), vec![AREA.inset(8)]);
    }

    #[test]
    fn no_overlap_and_fills_area() {
        let p = TilingParams::default();
        for n in 2..12 {
            let rects = master_stack(n, AREA, &p);
            assert_eq!(rects.len(), n);
            for (i, a) in rects.iter().enumerate() {
                assert!(a.w > 0 && a.h > 0);
                for b in &rects[i + 1..] {
                    assert!(!overlaps(a, b), "n={n} {a:?} {b:?}");
                }
            }
            // Stack column reaches the bottom inner edge exactly.
            let last = rects.last().unwrap();
            assert_eq!(last.y + last.h, AREA.h - p.outer_gap, "n={n}");
            assert_eq!(last.x + last.w, AREA.w - p.outer_gap, "n={n}");
        }
    }

    #[test]
    fn ratio_is_clamped() {
        let p = TilingParams {
            master_ratio: 5.0,
            ..Default::default()
        };
        let r = master_stack(2, AREA, &p);
        assert!(r[1].w > 0);
    }
}

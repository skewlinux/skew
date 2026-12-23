//! Workspace model: an ordered window set plus the policy that arranges it.
//!
//! Generic over the window handle so it can be unit-tested without a Wayland
//! display. Switching the layout policy only changes the computed target
//! rectangles; window identity, order, focus and remembered floating
//! geometry are kept, which is what lets a running application survive a
//! floating <-> tiling switch untouched.

use crate::layout::{
    cascade_position, master_stack, neighbor, Direction, LayoutKind, Rect, TilingParams,
};

#[derive(Debug, Clone)]
struct Entry<W> {
    window: W,
    /// Last floating geometry; restored when returning to floating.
    floating_rect: Option<Rect>,
    /// Floating exception: stays floating even under a tiling policy.
    force_floating: bool,
}

/// Where the shell should put one window after arranging.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement<W> {
    pub window: W,
    pub rect: Rect,
    /// True if the window is laid out by the tiling policy (gets tiled
    /// states, no free moving).
    pub tiled: bool,
}

#[derive(Debug, Clone)]
pub struct Workspace<W> {
    entries: Vec<Entry<W>>,
    focused: Option<usize>,
    pub layout: LayoutKind,
    pub tiling: TilingParams,
    spawned: usize,
}

impl<W> Default for Workspace<W> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            focused: None,
            layout: LayoutKind::default(),
            tiling: TilingParams::default(),
            spawned: 0,
        }
    }
}

impl<W: Clone + PartialEq> Workspace<W> {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn windows(&self) -> impl Iterator<Item = &W> {
        self.entries.iter().map(|e| &e.window)
    }

    pub fn contains(&self, w: &W) -> bool {
        self.index_of(w).is_some()
    }

    fn index_of(&self, w: &W) -> Option<usize> {
        self.entries.iter().position(|e| &e.window == w)
    }

    pub fn focused(&self) -> Option<&W> {
        self.focused.map(|i| &self.entries[i].window)
    }

    pub fn is_floating(&self, w: &W) -> bool {
        match self.layout {
            LayoutKind::Floating => true,
            LayoutKind::Tiling => self
                .index_of(w)
                .is_some_and(|i| self.entries[i].force_floating),
        }
    }

    pub fn clear_force_floating(&mut self, w: &W) {
        if let Some(i) = self.index_of(w) {
            self.entries[i].force_floating = false;
        }
    }

    /// Add a window and focus it. New windows go to the end of the stack.
    pub fn add(&mut self, window: W) {
        if self.contains(&window) {
            return;
        }
        self.entries.push(Entry {
            window,
            floating_rect: None,
            force_floating: false,
        });
        self.focused = Some(self.entries.len() - 1);
    }

    /// Remove a window; focus moves to its neighbour. Returns whether it was present.
    pub fn remove(&mut self, w: &W) -> bool {
        let Some(i) = self.index_of(w) else {
            return false;
        };
        self.entries.remove(i);
        self.focused = match self.focused {
            _ if self.entries.is_empty() => None,
            Some(f) if f > i => Some(f - 1),
            Some(f) => Some(f.min(self.entries.len() - 1)),
            None => None,
        };
        true
    }

    pub fn focus(&mut self, w: &W) {
        if let Some(i) = self.index_of(w) {
            self.focused = Some(i);
        }
    }

    /// Move focus by `delta` positions, wrapping.
    pub fn focus_step(&mut self, delta: isize) {
        let n = self.entries.len() as isize;
        if n == 0 {
            return;
        }
        let cur = self.focused.unwrap_or(0) as isize;
        self.focused = Some((cur + delta).rem_euclid(n) as usize);
    }

    /// Swap the focused window with its neighbour, keeping focus on it.
    pub fn swap_step(&mut self, delta: isize) {
        let n = self.entries.len() as isize;
        let Some(cur) = self.focused else { return };
        if n < 2 {
            return;
        }
        let other = (cur as isize + delta).rem_euclid(n) as usize;
        self.entries.swap(cur, other);
        self.focused = Some(other);
    }

    /// Focus the window nearest in `dir`, using the on-screen `placed` rects.
    pub fn focus_direction(&mut self, placed: &[(W, Rect)], dir: Direction) {
        if let Some(target) = self.directional_target(placed, dir) {
            self.focus(&target);
        }
    }

    /// Swap the focused window with the one nearest in `dir`; focus follows it.
    pub fn swap_direction(&mut self, placed: &[(W, Rect)], dir: Direction) {
        let (Some(cur), Some(target)) = (self.focused, self.directional_target(placed, dir)) else {
            return;
        };
        if let Some(other) = self.index_of(&target) {
            self.entries.swap(cur, other);
            self.focused = Some(other);
        }
    }

    fn directional_target(&self, placed: &[(W, Rect)], dir: Direction) -> Option<W> {
        let focused = self.focused()?;
        let from = placed.iter().position(|(w, _)| w == focused)?;
        let rects: Vec<Rect> = placed.iter().map(|(_, r)| *r).collect();
        neighbor(&rects, from, dir).map(|i| placed[i].0.clone())
    }

    /// Swap the positions of `a` and `b` in the layout order (drag-and-drop
    /// in tiling); focus stays on `a`, now in `b`'s old slot.
    pub fn swap_windows(&mut self, a: &W, b: &W) {
        let (Some(i), Some(j)) = (self.index_of(a), self.index_of(b)) else {
            return;
        };
        self.entries.swap(i, j);
        self.focused = Some(j);
    }

    /// Toggle a floating exception. Only meaningful under a tiling policy;
    /// under floating every window already floats, so this is a no-op
    /// rather than a hidden flag that surprises the user later.
    pub fn toggle_force_floating(&mut self, w: &W) {
        if self.layout != LayoutKind::Tiling {
            return;
        }
        if let Some(i) = self.index_of(w) {
            self.entries[i].force_floating = !self.entries[i].force_floating;
        }
    }

    /// Record a floating window's geometry (e.g. after the user moved it).
    pub fn set_floating_rect(&mut self, w: &W, rect: Rect) {
        if let Some(i) = self.index_of(w) {
            self.entries[i].floating_rect = Some(rect);
        }
    }

    pub fn adjust_master_ratio(&mut self, delta: f32) {
        self.tiling.master_ratio = (self.tiling.master_ratio + delta).clamp(0.1, 0.9);
    }

    /// Compute placements for every window in `area`.
    ///
    /// Tiled windows come first; floating windows follow, so a renderer that
    /// stacks in order shows floating exceptions on top.
    pub fn arrange(&mut self, area: Rect) -> Vec<Placement<W>> {
        // Give every window without a floating rect a stable cascade slot now,
        // so the geometry survives later policy switches.
        for e in &mut self.entries {
            if e.floating_rect.is_none() {
                e.floating_rect = Some(cascade_position(area, self.spawned));
                self.spawned += 1;
            }
        }

        let floating = |e: &Entry<W>| Placement {
            window: e.window.clone(),
            rect: e.floating_rect.expect("assigned above"),
            tiled: false,
        };

        match self.layout {
            LayoutKind::Floating => self.entries.iter().map(floating).collect(),
            LayoutKind::Tiling => {
                let tiled: Vec<&Entry<W>> =
                    self.entries.iter().filter(|e| !e.force_floating).collect();
                let rects = master_stack(tiled.len(), area, &self.tiling);
                let mut out: Vec<Placement<W>> = tiled
                    .into_iter()
                    .zip(rects)
                    .map(|(e, rect)| Placement {
                        window: e.window.clone(),
                        rect,
                        tiled: true,
                    })
                    .collect();
                out.extend(
                    self.entries
                        .iter()
                        .filter(|e| e.force_floating)
                        .map(floating),
                );
                out
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 1280, 800);

    #[test]
    fn swap_windows_exchanges_slots_and_keeps_focus_on_dragged() {
        let mut w = ws(3);
        w.layout = LayoutKind::Tiling;
        let before: Vec<Rect> = w.arrange(AREA).iter().map(|p| p.rect).collect();
        w.swap_windows(&3, &1);
        assert_eq!(w.windows().copied().collect::<Vec<_>>(), vec![3, 2, 1]);
        assert_eq!(w.focused(), Some(&3));
        let after = w.arrange(AREA);
        assert_eq!(
            after.iter().find(|p| p.window == 3).unwrap().rect,
            before[0]
        );
        w.swap_windows(&3, &99); // unknown window: no change
        assert_eq!(w.windows().copied().collect::<Vec<_>>(), vec![3, 2, 1]);
    }

    fn ws(n: u32) -> Workspace<u32> {
        let mut w = Workspace::default();
        (1..=n).for_each(|i| w.add(i));
        w
    }

    #[test]
    fn switching_layout_preserves_windows_order_and_focus() {
        let mut w = ws(3);
        w.focus(&2);
        let floating = w.arrange(AREA);
        w.layout = LayoutKind::Tiling;
        let tiled = w.arrange(AREA);
        assert_eq!(
            tiled.iter().map(|p| p.window).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert!(tiled.iter().all(|p| p.tiled));
        assert_eq!(w.focused(), Some(&2));

        // Back to floating: identical geometry to before the switch.
        w.layout = LayoutKind::Floating;
        assert_eq!(w.arrange(AREA), floating);
    }

    #[test]
    fn moved_floating_geometry_survives_tiling_round_trip() {
        let mut w = ws(2);
        w.arrange(AREA);
        let moved = Rect::new(300, 200, 640, 480);
        w.set_floating_rect(&1, moved);
        w.layout = LayoutKind::Tiling;
        w.arrange(AREA);
        w.layout = LayoutKind::Floating;
        let p = w.arrange(AREA);
        assert_eq!(p[0].rect, moved);
    }

    #[test]
    fn floating_exception_in_tiling_is_stacked_last() {
        let mut w = ws(3);
        w.layout = LayoutKind::Tiling;
        w.toggle_force_floating(&1);
        let p = w.arrange(AREA);
        assert_eq!(
            p.iter().map(|p| (p.window, p.tiled)).collect::<Vec<_>>(),
            vec![(2, true), (3, true), (1, false)]
        );
        assert!(w.is_floating(&1) && !w.is_floating(&2));
    }

    #[test]
    fn toggle_floating_is_noop_under_floating_layout() {
        let mut w = ws(2);
        w.toggle_force_floating(&1);
        w.layout = LayoutKind::Tiling;
        assert!(!w.is_floating(&1));
    }

    #[test]
    fn directional_focus_and_swap() {
        let mut w = ws(3);
        w.layout = LayoutKind::Tiling;
        let placed: Vec<(u32, Rect)> = w
            .arrange(AREA)
            .into_iter()
            .map(|p| (p.window, p.rect))
            .collect();
        w.focus(&1);
        w.focus_direction(&placed, Direction::Right);
        assert_eq!(w.focused(), Some(&2));
        w.swap_direction(&placed, Direction::Left);
        assert_eq!(w.windows().copied().collect::<Vec<_>>(), vec![2, 1, 3]);
        assert_eq!(w.focused(), Some(&2));
    }

    #[test]
    fn remove_keeps_focus_sensible() {
        let mut w = ws(3);
        w.focus(&3);
        assert!(w.remove(&3));
        assert_eq!(w.focused(), Some(&2));
        w.focus(&1);
        w.remove(&2);
        assert_eq!(w.focused(), Some(&1));
        w.remove(&1);
        assert_eq!(w.focused(), None);
        assert!(!w.remove(&9));
    }

    #[test]
    fn focus_and_swap_wrap() {
        let mut w = ws(3);
        w.focus_step(1);
        assert_eq!(w.focused(), Some(&1));
        w.swap_step(-1);
        assert_eq!(w.windows().copied().collect::<Vec<_>>(), vec![3, 2, 1]);
        assert_eq!(w.focused(), Some(&1));
    }
}

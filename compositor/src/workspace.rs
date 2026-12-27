//! Workspace model: an ordered window set plus the policy that arranges it.
//!
//! Generic over the window handle so it can be unit-tested without a Wayland
//! display. Switching the layout policy only changes the computed target
//! rectangles; window identity, order, focus and remembered floating
//! geometry are kept, which is what lets a running application survive a
//! floating <-> tiling switch untouched.

use crate::layout::{
    cascade_position, neighbor, Direction, Dwindle, LayoutKind, Rect, TilingParams,
};

#[derive(Debug, Clone)]
struct Entry<W> {
    window: W,
    /// Last floating geometry; restored when returning to floating.
    floating_rect: Option<Rect>,
    /// Floating exception: stays floating even under a tiling policy.
    force_floating: bool,
    /// Hidden from the screen: not arranged and never focused until restored.
    minimized: bool,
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
    /// Tiled windows as Hyprland's dwindle tree. Kept in step with
    /// `entries` in [`Self::arrange`], so floating, minimized and layout
    /// switches only take windows out of it and put new ones back.
    tree: Dwindle<W>,
    /// The tiled window that had focus when a window was last added: the
    /// new window splits it at the next arrange, as in Hyprland.
    split_target: Option<W>,
}

impl<W> Default for Workspace<W> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            focused: None,
            layout: LayoutKind::default(),
            tiling: TilingParams::default(),
            tree: Dwindle::default(),
            split_target: None,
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
        // Several windows added before one arrange chain off each other.
        if let Some(f) = self.focused().filter(|f| self.tree.contains(f)) {
            self.split_target = Some(f.clone());
        }
        self.entries.push(Entry {
            window,
            floating_rect: None,
            force_floating: false,
            minimized: false,
        });
        self.focused = Some(self.entries.len() - 1);
    }

    /// Remove a window; focus moves to its neighbour. Returns whether it was present.
    pub fn remove(&mut self, w: &W) -> bool {
        let Some(i) = self.index_of(w) else {
            return false;
        };
        // Tiled: focus goes to the window that takes the space, as in
        // Hyprland, not to the next one in the list order.
        let heir = (self.focused == Some(i) && self.layout == LayoutKind::Tiling)
            .then(|| self.tree.heir(w).cloned())
            .flatten();
        self.tree.remove(w);
        self.entries.remove(i);
        if let Some(h) = heir.and_then(|h| self.index_of(&h)) {
            self.focused = Some(h);
            return true;
        }
        self.focused = match self.focused {
            _ if self.entries.is_empty() => None,
            Some(f) if f > i => Some(f - 1),
            Some(f) => self.next_shown(f.min(self.entries.len() - 1), 1),
            None => None,
        };
        true
    }

    /// Focus `w`. A minimized window can't take focus; [`Self::restore`] it.
    pub fn focus(&mut self, w: &W) {
        if let Some(i) = self.index_of(w) {
            if !self.entries[i].minimized {
                self.focused = Some(i);
            }
        }
    }

    /// The first window that is not minimized, looking from `from` (inclusive)
    /// in steps of `dir` (±1), wrapping.
    fn next_shown(&self, from: usize, dir: isize) -> Option<usize> {
        let n = self.entries.len() as isize;
        (0..n)
            .map(|k| (from as isize + k * dir).rem_euclid(n) as usize)
            .find(|&i| !self.entries[i].minimized)
    }

    pub fn is_minimized(&self, w: &W) -> bool {
        self.index_of(w).is_some_and(|i| self.entries[i].minimized)
    }

    /// Hide `w`. If it had focus, the next shown window gets it. Returns
    /// whether anything changed.
    pub fn minimize(&mut self, w: &W) -> bool {
        let Some(i) = self.index_of(w) else {
            return false;
        };
        if std::mem::replace(&mut self.entries[i].minimized, true) {
            return false;
        }
        if self.focused == Some(i) {
            self.focused = self.next_shown(i, 1);
        }
        true
    }

    /// Show `w` again and focus it. Returns whether it was minimized.
    pub fn restore(&mut self, w: &W) -> bool {
        let Some(i) = self.index_of(w) else {
            return false;
        };
        if !std::mem::replace(&mut self.entries[i].minimized, false) {
            return false;
        }
        self.focused = Some(i);
        true
    }

    /// Show every window again, keeping the focus where it is (if anywhere).
    pub fn restore_all(&mut self) {
        for e in &mut self.entries {
            e.minimized = false;
        }
        if self.focused.is_none() && !self.entries.is_empty() {
            self.focused = Some(self.entries.len() - 1);
        }
    }

    /// The position `delta` shown windows away from `from`, wrapping.
    fn step(&self, from: usize, delta: isize) -> usize {
        let shown: Vec<usize> = (0..self.entries.len())
            .filter(|&i| !self.entries[i].minimized)
            .collect();
        let Some(at) = shown.iter().position(|&i| i == from) else {
            return from;
        };
        shown[(at as isize + delta).rem_euclid(shown.len() as isize) as usize]
    }

    /// Move focus by `delta` positions, wrapping and skipping minimized ones.
    pub fn focus_step(&mut self, delta: isize) {
        let Some(cur) = self.focused.or_else(|| self.next_shown(0, 1)) else {
            return;
        };
        self.focused = Some(self.step(cur, delta));
    }

    /// Swap the focused window with its neighbour, keeping focus on it.
    pub fn swap_step(&mut self, delta: isize) {
        let Some(cur) = self.focused else { return };
        let other = self.step(cur, delta);
        if other == cur {
            return;
        }
        self.swap_entries(cur, other);
        self.focused = Some(other);
    }

    /// Swap two entries in the list order and in the tiling tree.
    fn swap_entries(&mut self, i: usize, j: usize) {
        self.tree
            .swap(&self.entries[i].window, &self.entries[j].window);
        self.entries.swap(i, j);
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
            self.swap_entries(cur, other);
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
        self.swap_entries(i, j);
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

    /// Grow the focused tiled window by `delta` of its split (shrink if
    /// negative), like Hyprland's `splitratio`.
    pub fn grow_focused(&mut self, delta: f32) {
        if let Some(w) = self.focused().cloned() {
            self.tree.grow(&w, delta);
        }
    }

    /// Compute placements for every window in `area`.
    ///
    /// Tiled windows come first; floating windows follow, so a renderer that
    /// stacks in order shows floating exceptions on top.
    pub fn arrange(&mut self, area: Rect) -> Vec<Placement<W>> {
        // Give every window without a floating rect a stable cascade slot now,
        // so the geometry survives later policy switches.
        // The slot is the number of windows already open here, so windows
        // opened after the others closed start centred again.
        let mut open = self
            .entries
            .iter()
            .filter(|e| !e.minimized && e.floating_rect.is_some())
            .count();
        for e in self.entries.iter_mut().filter(|e| !e.minimized) {
            if e.floating_rect.is_none() {
                e.floating_rect = Some(cascade_position(area, open));
                open += 1;
            }
        }

        let floating = |e: &Entry<W>| Placement {
            window: e.window.clone(),
            rect: e.floating_rect.expect("assigned above"),
            tiled: false,
        };

        match self.layout {
            LayoutKind::Floating => self
                .entries
                .iter()
                .filter(|e| !e.minimized)
                .map(floating)
                .collect(),
            LayoutKind::Tiling => {
                let tiled: Vec<&Entry<W>> = self
                    .entries
                    .iter()
                    .filter(|e| !e.force_floating && !e.minimized)
                    .collect();
                let tiled: Vec<W> = tiled.into_iter().map(|e| e.window.clone()).collect();
                self.tree
                    .reconcile(&tiled, self.split_target.as_ref(), self.tiling.split_ratio);
                let mut out: Vec<Placement<W>> = self
                    .tree
                    .layout(area, self.tiling.outer_gap, self.tiling.inner_gap)
                    .into_iter()
                    .map(|(window, rect)| Placement {
                        window,
                        rect,
                        tiled: true,
                    })
                    .collect();
                out.extend(
                    self.entries
                        .iter()
                        .filter(|e| e.force_floating && !e.minimized)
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

    fn tiles(w: &mut Workspace<u32>) -> Vec<(u32, Rect)> {
        let area = Rect::new(0, 0, 1000, 600);
        let mut p: Vec<(u32, Rect)> = w
            .arrange(area)
            .into_iter()
            .filter(|p| p.tiled)
            .map(|p| (p.window, p.rect.inset(-4)))
            .collect();
        p.sort_by_key(|(w, _)| *w);
        p
    }

    #[test]
    fn dwindle_splits_the_focused_window_and_heals_on_close() {
        let mut w = Workspace {
            layout: LayoutKind::Tiling,
            tiling: TilingParams {
                outer_gap: 4,
                inner_gap: 8,
                split_ratio: 0.5,
            },
            ..Default::default()
        };
        for i in 1..=3 {
            w.add(i);
            tiles(&mut w); // the shell arranges after every map
        }
        // 1 | (2 / 3)
        assert_eq!(tiles(&mut w)[0].1, Rect::new(0, 0, 500, 600));
        w.focus(&1);
        w.add(4);
        let t = tiles(&mut w);
        assert_eq!(t[0].1, Rect::new(0, 0, 500, 300), "4 split 1, not 3");
        assert_eq!(t[3].1, Rect::new(0, 300, 500, 300));
        // Super+Equal on 4 grows it into 1's half.
        w.grow_focused(0.1);
        // 584 px after the gap; 4 gets 60% = 350, plus the 8 px tiles() adds back.
        assert_eq!(tiles(&mut w)[3].1.h, 358);
        w.remove(&4);
        assert_eq!(
            tiles(&mut w)[0].1,
            Rect::new(0, 0, 500, 600),
            "1 takes its space back"
        );
        // Floating a window leaves the tree; un-floating puts it back.
        w.toggle_force_floating(&2);
        assert_eq!(tiles(&mut w).len(), 2);
        w.toggle_force_floating(&2);
        assert_eq!(tiles(&mut w).len(), 3);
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
    fn minimize_hides_and_moves_focus_to_the_next_window() {
        let mut w = ws(3);
        w.layout = LayoutKind::Tiling;
        w.focus(&2);
        assert!(w.minimize(&2));
        assert!(!w.minimize(&2), "already minimized");
        assert!(w.is_minimized(&2) && w.contains(&2));
        assert_eq!(w.focused(), Some(&3), "next window");
        let shown: Vec<u32> = w.arrange(AREA).iter().map(|p| p.window).collect();
        assert_eq!(shown, vec![1, 3], "excluded from the layout");
        w.focus(&2);
        assert_eq!(w.focused(), Some(&3), "not focusable");
        w.focus_step(1);
        assert_eq!(w.focused(), Some(&1), "skipped by cycling");
        w.focus_step(-1);
        assert_eq!(w.focused(), Some(&3));
        w.swap_step(1);
        assert_eq!(w.windows().copied().collect::<Vec<_>>(), vec![3, 2, 1]);

        assert!(w.restore(&2));
        assert_eq!(w.focused(), Some(&2));
        assert!(!w.restore(&2));
        assert_eq!(w.arrange(AREA).len(), 3);
    }

    #[test]
    fn minimizing_everything_leaves_no_focus() {
        let mut w = ws(2);
        w.minimize(&2);
        assert_eq!(w.focused(), Some(&1), "wraps");
        w.minimize(&1);
        assert_eq!(w.focused(), None);
        w.focus_step(1);
        w.swap_step(1);
        assert_eq!(w.focused(), None);
        assert!(w.arrange(AREA).is_empty());
        w.restore_all();
        assert!(w.focused().is_some());
        assert_eq!(w.arrange(AREA).len(), 2);
    }

    #[test]
    fn closing_the_focused_window_never_focuses_a_minimized_one() {
        let mut w = ws(3);
        w.minimize(&3);
        w.focus(&2);
        w.remove(&2);
        assert_eq!(w.focused(), Some(&1));
    }

    #[test]
    fn minimized_windows_keep_their_floating_geometry() {
        let mut w = ws(2);
        w.arrange(AREA);
        let rect = Rect::new(11, 22, 333, 244);
        w.set_floating_rect(&2, rect);
        w.minimize(&2);
        w.arrange(AREA);
        w.restore(&2);
        let placed = w.arrange(AREA);
        assert_eq!(placed.iter().find(|p| p.window == 2).unwrap().rect, rect);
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

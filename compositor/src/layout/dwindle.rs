//! Dwindle tiling, after Hyprland's layout of the same name: every tiled
//! window is a leaf of a binary tree. A new window splits the focused one;
//! a closed window's sibling takes the space of their parent.
//!
//! Like Hyprland with `preserve_split` off (its default), a split's
//! direction is not stored: it is worked out from the node's shape on every
//! layout, side by side when the node is wider than tall, stacked otherwise.
//! New windows go right/bottom, as with Hyprland's `force_split = 2`
//! (Omarchy's setting; the default "follow the mouse" means nothing for a
//! window opened from the keyboard).

use super::Rect;

/// Share of a split given to its first (left/top) child, by default and
/// within these bounds. Hyprland's split ratio 0.1..1.9 is this times two.
pub const DEFAULT_SPLIT: f32 = 0.5;
pub const MIN_SPLIT: f32 = 0.1;
pub const MAX_SPLIT: f32 = 0.9;

#[derive(Debug, Clone, PartialEq)]
enum Node<W> {
    Leaf(W),
    Split {
        ratio: f32,
        first: Box<Node<W>>,
        second: Box<Node<W>>,
    },
}

#[derive(Debug, Clone)]
pub struct Dwindle<W> {
    root: Option<Node<W>>,
}

impl<W> Default for Dwindle<W> {
    fn default() -> Self {
        Self { root: None }
    }
}

impl<W: Clone + PartialEq> Node<W> {
    fn contains(&self, w: &W) -> bool {
        match self {
            Node::Leaf(x) => x == w,
            Node::Split { first, second, .. } => first.contains(w) || second.contains(w),
        }
    }

    fn leaves<'a>(&'a self, out: &mut Vec<&'a W>) {
        match self {
            Node::Leaf(x) => out.push(x),
            Node::Split { first, second, .. } => {
                first.leaves(out);
                second.leaves(out);
            }
        }
    }

    /// Replace the leaf `target` with a split of it and `new`.
    fn split_leaf(&mut self, target: &W, new: &W, ratio: f32) -> bool {
        match self {
            Node::Leaf(x) if x == target => {
                let old = Node::Leaf(x.clone());
                *self = Node::Split {
                    ratio,
                    first: Box::new(old),
                    second: Box::new(Node::Leaf(new.clone())),
                };
                true
            }
            Node::Leaf(_) => false,
            Node::Split { first, second, .. } => {
                first.split_leaf(target, new, ratio) || second.split_leaf(target, new, ratio)
            }
        }
    }

    /// Remove leaf `w` below this split; its sibling takes the parent's place.
    fn remove_below(&mut self, w: &W) -> bool {
        let Node::Split { first, second, .. } = self else {
            return false;
        };
        if matches!(&**first, Node::Leaf(x) if x == w) {
            *self = std::mem::replace(&mut **second, Node::Leaf(w.clone()));
            return true;
        }
        if matches!(&**second, Node::Leaf(x) if x == w) {
            *self = std::mem::replace(&mut **first, Node::Leaf(w.clone()));
            return true;
        }
        first.remove_below(w) || second.remove_below(w)
    }

    /// The first leaf of `w`'s sibling: the window that takes `w`'s space
    /// when it closes.
    fn heir(&self, w: &W) -> Option<&W> {
        let Node::Split { first, second, .. } = self else {
            return None;
        };
        if matches!(&**first, Node::Leaf(x) if x == w) {
            return Some(second.first_leaf());
        }
        if matches!(&**second, Node::Leaf(x) if x == w) {
            return Some(first.first_leaf());
        }
        first.heir(w).or_else(|| second.heir(w))
    }

    fn first_leaf(&self) -> &W {
        match self {
            Node::Leaf(x) => x,
            Node::Split { first, .. } => first.first_leaf(),
        }
    }

    fn replace_leaf(&mut self, from: &W, to: &W) {
        match self {
            Node::Leaf(x) if x == from => *x = to.clone(),
            Node::Leaf(_) => {}
            Node::Split { first, second, .. } => {
                first.replace_leaf(from, to);
                second.replace_leaf(from, to);
            }
        }
    }

    /// Move the split directly above leaf `w` by `delta`, growing `w`.
    fn grow(&mut self, w: &W, delta: f32) -> bool {
        let Node::Split {
            ratio,
            first,
            second,
        } = self
        else {
            return false;
        };
        let sign = if matches!(&**first, Node::Leaf(x) if x == w) {
            1.0
        } else if matches!(&**second, Node::Leaf(x) if x == w) {
            -1.0
        } else {
            return first.grow(w, delta) || second.grow(w, delta);
        };
        *ratio = (*ratio + sign * delta).clamp(MIN_SPLIT, MAX_SPLIT);
        true
    }

    fn layout(&self, area: Rect, gap: i32, out: &mut Vec<(W, Rect)>) {
        match self {
            Node::Leaf(w) => out.push((w.clone(), area)),
            Node::Split {
                ratio,
                first,
                second,
            } => {
                let (a, b) = split_rect(area, *ratio, gap);
                first.layout(a, gap, out);
                second.layout(b, gap, out);
            }
        }
    }
}

/// Divide `area` in two with `gap` between, side by side if it is wider
/// than tall.
fn split_rect(area: Rect, ratio: f32, gap: i32) -> (Rect, Rect) {
    let ratio = ratio.clamp(MIN_SPLIT, MAX_SPLIT);
    if area.w >= area.h {
        let avail = (area.w - gap).max(2);
        let w1 = ((avail as f32 * ratio).round() as i32).clamp(1, avail - 1);
        (
            Rect::new(area.x, area.y, w1, area.h),
            Rect::new(area.x + w1 + gap, area.y, avail - w1, area.h),
        )
    } else {
        let avail = (area.h - gap).max(2);
        let h1 = ((avail as f32 * ratio).round() as i32).clamp(1, avail - 1);
        (
            Rect::new(area.x, area.y, area.w, h1),
            Rect::new(area.x, area.y + h1 + gap, area.w, avail - h1),
        )
    }
}

impl<W: Clone + PartialEq> Dwindle<W> {
    pub fn contains(&self, w: &W) -> bool {
        self.root.as_ref().is_some_and(|r| r.contains(w))
    }

    /// Tiled windows in tree order (left/top first).
    pub fn leaves(&self) -> Vec<&W> {
        let mut out = Vec::new();
        if let Some(r) = &self.root {
            r.leaves(&mut out);
        }
        out
    }

    /// Add `new` by splitting `target`, or the last leaf if `target` is not
    /// in the tree. The new split starts at `ratio`.
    pub fn insert(&mut self, new: &W, target: Option<&W>, ratio: f32) {
        if self.contains(new) {
            return;
        }
        let ratio = ratio.clamp(MIN_SPLIT, MAX_SPLIT);
        let Some(root) = &mut self.root else {
            self.root = Some(Node::Leaf(new.clone()));
            return;
        };
        let target = match target.filter(|t| root.contains(t)) {
            Some(t) => t.clone(),
            None => {
                let mut l = Vec::new();
                root.leaves(&mut l);
                l.last().copied().cloned().expect("a tree has a leaf")
            }
        };
        root.split_leaf(&target, new, ratio);
    }

    pub fn remove(&mut self, w: &W) {
        match &mut self.root {
            Some(Node::Leaf(x)) if x == w => self.root = None,
            Some(r) => {
                r.remove_below(w);
            }
            None => {}
        }
    }

    /// Exchange the places of two windows (either may be absent).
    pub fn swap(&mut self, a: &W, b: &W) {
        let (Some(root), true) = (&mut self.root, a != b) else {
            return;
        };
        match (root.contains(a), root.contains(b)) {
            (true, true) => {
                // Swap through a leaf no window equals: rename a -> b first
                // would merge them, so collect both positions by shape.
                let mut l = Vec::new();
                root.leaves(&mut l);
                let order: Vec<W> = l
                    .into_iter()
                    .map(|x| {
                        if x == a {
                            b.clone()
                        } else if x == b {
                            a.clone()
                        } else {
                            x.clone()
                        }
                    })
                    .collect();
                let mut i = 0;
                relabel(root, &order, &mut i);
            }
            (true, false) => root.replace_leaf(a, b),
            (false, true) => root.replace_leaf(b, a),
            (false, false) => {}
        }
    }

    /// The window that takes `w`'s space if `w` closes.
    pub fn heir(&self, w: &W) -> Option<&W> {
        self.root.as_ref().and_then(|r| r.heir(w))
    }

    /// Grow the window `w` by moving the split it shares with its sibling.
    pub fn grow(&mut self, w: &W, delta: f32) {
        if let Some(r) = &mut self.root {
            r.grow(w, delta);
        }
    }

    /// Make the leaves exactly `tiled`: drop the ones not in it and insert
    /// the new ones, each splitting `target` (then the one inserted before).
    pub fn reconcile(&mut self, tiled: &[W], target: Option<&W>, ratio: f32) {
        let gone: Vec<W> = self
            .leaves()
            .into_iter()
            .filter(|w| !tiled.contains(w))
            .cloned()
            .collect();
        for w in &gone {
            self.remove(w);
        }
        let mut target = target.cloned();
        for w in tiled {
            if !self.contains(w) {
                self.insert(w, target.as_ref(), ratio);
                target = Some(w.clone());
            }
        }
    }

    /// Rectangles for every leaf, inside `area` less `outer` gap.
    pub fn layout(&self, area: Rect, outer: i32, inner: i32) -> Vec<(W, Rect)> {
        let mut out = Vec::new();
        if let Some(r) = &self.root {
            r.layout(area.inset(outer), inner, &mut out);
        }
        out
    }
}

fn relabel<W: Clone>(node: &mut Node<W>, order: &[W], i: &mut usize) {
    match node {
        Node::Leaf(x) => {
            *x = order[*i].clone();
            *i += 1;
        }
        Node::Split { first, second, .. } => {
            relabel(first, order, i);
            relabel(second, order, i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 1000, 600);

    fn tree(n: u32) -> Dwindle<u32> {
        let mut t = Dwindle::default();
        // Like opening windows one after another, each focused when opened.
        for w in 0..n {
            t.insert(&w, w.checked_sub(1).as_ref(), DEFAULT_SPLIT);
        }
        t
    }

    fn rects(t: &Dwindle<u32>) -> Vec<(u32, Rect)> {
        t.layout(AREA, 0, 0)
    }

    fn overlaps(a: &Rect, b: &Rect) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    #[test]
    fn spirals_like_hyprland() {
        // 1000x600: side by side, then the right half (500x600) stacks,
        // then its bottom quarter (500x300) splits side by side again.
        let r = rects(&tree(4));
        assert_eq!(
            r,
            vec![
                (0, Rect::new(0, 0, 500, 600)),
                (1, Rect::new(500, 0, 500, 300)),
                (2, Rect::new(500, 300, 250, 300)),
                (3, Rect::new(750, 300, 250, 300)),
            ]
        );
    }

    #[test]
    fn new_window_splits_the_focused_one() {
        let mut t = tree(3); // 0 | (1 / 2)
        t.insert(&9, Some(&0), DEFAULT_SPLIT); // 0 is 500x600: stack it
        let r = rects(&t);
        assert_eq!(r[0], (0, Rect::new(0, 0, 500, 300)));
        assert_eq!(r[1], (9, Rect::new(0, 300, 500, 300)));
    }

    #[test]
    fn closing_gives_the_space_to_the_sibling() {
        let mut t = tree(3);
        assert_eq!(t.heir(&1), Some(&2));
        assert_eq!(t.heir(&0), Some(&1), "first leaf of the other half");
        t.remove(&1);
        assert_eq!(
            rects(&t),
            vec![
                (0, Rect::new(0, 0, 500, 600)),
                (2, Rect::new(500, 0, 500, 600))
            ]
        );
        t.remove(&0);
        assert_eq!(rects(&t), vec![(2, AREA)]);
        t.remove(&2);
        assert!(rects(&t).is_empty());
    }

    #[test]
    fn swap_exchanges_places() {
        let mut t = tree(3);
        let before = rects(&t);
        t.swap(&0, &2);
        let after = rects(&t);
        assert_eq!(after[0], (2, before[0].1));
        assert_eq!(after[2], (0, before[2].1));
    }

    #[test]
    fn grow_moves_the_shared_split_both_ways() {
        let mut t = tree(2);
        t.grow(&0, 0.1);
        assert_eq!(rects(&t)[0].1.w, 600);
        t.grow(&1, 0.2); // growing the second child shrinks the first
        assert_eq!(rects(&t)[0].1.w, 400);
        t.grow(&1, 5.0);
        assert_eq!(rects(&t)[0].1.w, 100, "clamped to MIN_SPLIT");
    }

    #[test]
    fn reconcile_keeps_places_and_inserts_after_target() {
        let mut t = tree(3);
        t.reconcile(&[0, 2, 7], Some(&2), DEFAULT_SPLIT);
        let ws: Vec<u32> = t.leaves().into_iter().copied().collect();
        assert_eq!(ws, vec![0, 2, 7]);
        let r = rects(&t);
        assert_eq!(r[0].1, Rect::new(0, 0, 500, 600), "0 kept its half");
        assert_eq!(r[1].1, Rect::new(500, 0, 500, 300), "7 split 2");
    }

    #[test]
    fn gaps_and_no_overlap() {
        for n in 1..14 {
            let t = tree(n);
            let r = t.layout(AREA, 8, 8);
            assert_eq!(r.len(), n as usize);
            for (i, (_, a)) in r.iter().enumerate() {
                assert!(a.w > 0 && a.h > 0, "n={n} {a:?}");
                assert!(a.x >= 8 && a.y >= 8 && a.x + a.w <= 992 && a.y + a.h <= 592);
                for (_, b) in &r[i + 1..] {
                    assert!(!overlaps(a, b), "n={n} {a:?} {b:?}");
                }
            }
        }
    }
}

// The selection, like in Total Commander: the right button adds and takes off, the left one chooses. The numbers are
// the places of the files in the list that is shown.

use std::collections::BTreeSet;

#[derive(Debug, Default, Clone)]
pub struct Pick {
    selected: BTreeSet<usize>,
    previous: BTreeSet<usize>,
    focus: Option<usize>,
    anchor: Option<usize>,
    painting: Option<Painting>,
}

#[derive(Debug, Clone)]
struct Painting {
    on: bool,
    base: BTreeSet<usize>,
    /// Rectangle: what stays selected whatever it touches.
    keep: BTreeSet<usize>,
}

impl Pick {
    pub fn selected(&self) -> &BTreeSet<usize> {
        &self.selected
    }

    pub fn is_selected(&self, i: usize) -> bool {
        self.selected.contains(&i)
    }

    pub fn focus(&self) -> Option<usize> {
        self.focus
    }

    /// What an action works on: the selected ones, or the current one when nothing is selected.
    pub fn targets(&self) -> Vec<usize> {
        if self.selected.is_empty() {
            self.focus.into_iter().collect()
        } else {
            self.selected.iter().copied().collect()
        }
    }

    fn change(&mut self, new: BTreeSet<usize>) {
        if new != self.selected {
            self.previous = std::mem::replace(&mut self.selected, new);
        }
    }

    fn focus_on(&mut self, i: usize) {
        self.focus = Some(i);
        self.anchor = Some(i);
    }

    /// Everything from the last click up to `to`, in addition to what is selected.
    fn with_range(&self, to: usize) -> BTreeSet<usize> {
        let from = self.anchor.or(self.focus).unwrap_or(to);
        let mut new = self.selected.clone();
        new.extend(from.min(to)..=from.max(to));
        new
    }

    fn toggled(&self, i: usize) -> BTreeSet<usize> {
        let mut new = self.selected.clone();
        if !new.remove(&i) {
            new.insert(i);
        }
        new
    }

    /// Left button.
    pub fn click(&mut self, i: usize, shift: bool, ctrl: bool) {
        if shift {
            self.change(self.with_range(i));
            self.focus = Some(i);
        } else {
            self.change(if ctrl { self.toggled(i) } else { BTreeSet::from([i]) });
            self.focus_on(i);
        }
    }

    /// Right button, without moving.
    pub fn right_click(&mut self, i: usize, shift: bool) {
        self.change(if shift { self.with_range(i) } else { self.toggled(i) });
        self.focus_on(i);
    }

    /// The right button goes down: from here on it selects what it crosses, or takes it off when the first one is
    /// selected already.
    pub fn paint_start(&mut self, i: usize) {
        let base = self.selected.clone();
        self.painting = Some(Painting { on: !self.is_selected(i), base, keep: BTreeSet::new() });
        self.paint_over(i);
    }

    pub fn paint_over(&mut self, i: usize) {
        let Some(painting) = &self.painting else { return };
        if painting.on {
            self.selected.insert(i);
        } else {
            self.selected.remove(&i);
        }
        self.focus_on(i);
    }

    pub fn paint_end(&mut self) {
        if let Some(painting) = self.painting.take() {
            if painting.base != self.selected {
                self.previous = painting.base;
            }
        }
    }

    /// Esc while painting: as it was before.
    pub fn paint_cancel(&mut self) {
        if let Some(painting) = self.painting.take() {
            self.selected = painting.base;
        }
    }

    /// A rectangle is drawn from an empty place; with `keep` (Ctrl or Shift) the selection so far stays. It ends like
    /// the painting: `paint_end` or `paint_cancel`.
    pub fn rectangle_start(&mut self, keep: bool) {
        let base = self.selected.clone();
        let keep = if keep { base.clone() } else { BTreeSet::new() };
        self.painting = Some(Painting { on: true, base, keep });
    }

    /// `hit`: what the rectangle touches now.
    pub fn rectangle(&mut self, hit: &[usize]) {
        if let Some(painting) = &self.painting {
            self.selected = painting.keep.iter().chain(hit).copied().collect();
        }
    }

    /// Keyboard: to another file; with Shift everything on the way is selected.
    pub fn step(&mut self, to: usize, shift: bool) {
        if shift {
            self.change(self.with_range(to));
            self.focus = Some(to);
        } else {
            self.focus_on(to);
        }
    }

    /// Insert and Space.
    pub fn toggle_focus(&mut self) {
        if let Some(i) = self.focus {
            self.change(self.toggled(i));
        }
    }

    pub fn all(&mut self, len: usize) {
        self.change((0..len).collect());
    }

    pub fn none(&mut self) {
        self.change(BTreeSet::new());
    }

    pub fn invert(&mut self, len: usize) {
        self.change((0..len).filter(|i| !self.selected.contains(i)).collect());
    }

    pub fn set(&mut self, new: impl IntoIterator<Item = usize>) {
        self.change(new.into_iter().collect());
    }

    /// Several patterns with spaces between them, `*` and `?`, upper and lower case are the same: `*.png IMG_21*`.
    pub fn pattern<S: AsRef<str>>(&mut self, names: &[S], patterns: &str, on: bool) {
        let patterns: Vec<Vec<char>> =
            patterns.split_whitespace().map(|p| p.to_lowercase().chars().collect()).collect();
        let mut new = self.selected.clone();
        for (i, name) in names.iter().enumerate() {
            let name: Vec<char> = name.as_ref().to_lowercase().chars().collect();
            if patterns.iter().any(|p| fits(p, &name)) {
                if on {
                    new.insert(i);
                } else {
                    new.remove(&i);
                }
            }
        }
        self.change(new);
    }

    /// Ctrl+Shift+Z, after a wrong click. Once more brings the other one back.
    pub fn restore_previous(&mut self) {
        std::mem::swap(&mut self.selected, &mut self.previous);
    }

    /// The files at the places `gone` left the list of `len` files. The one after them becomes the current one.
    pub fn remove(&mut self, gone: &BTreeSet<usize>, len: usize) {
        let new_place = |i: usize| i - gone.range(..i).count();
        let moved = |set: &BTreeSet<usize>| set.difference(gone).map(|i| new_place(*i)).collect();
        self.selected = moved(&self.selected);
        self.previous = moved(&self.previous);
        self.focus = self.focus.and_then(|focus| {
            let next = (focus..len).find(|i| !gone.contains(i));
            next.or_else(|| (0..focus).rev().find(|i| !gone.contains(i))).map(new_place)
        });
        self.anchor = self.focus;
        self.painting = None;
    }

    /// The same files at other places: another order, or new ones between them.
    pub fn renumber(&mut self, to: impl Fn(usize) -> usize) {
        let moved = |set: &BTreeSet<usize>| set.iter().map(|i| to(*i)).collect();
        self.selected = moved(&self.selected);
        self.previous = moved(&self.previous);
        self.focus = self.focus.map(&to);
        self.anchor = self.anchor.map(&to);
        self.painting = None;
    }
}

fn fits(pattern: &[char], name: &[char]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some(('*', rest)) => (0..=name.len()).any(|n| fits(rest, &name[n..])),
        Some(('?', rest)) => !name.is_empty() && fits(rest, &name[1..]),
        Some((c, rest)) => name.first() == Some(c) && fits(rest, &name[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(pick: &Pick) -> Vec<usize> {
        pick.selected().iter().copied().collect()
    }

    #[test]
    fn right_click_adds_and_takes_off() {
        let mut pick = Pick::default();
        pick.right_click(2, false);
        pick.right_click(5, false);
        assert_eq!(chosen(&pick), [2, 5]);
        pick.right_click(2, false);
        assert_eq!(chosen(&pick), [5]);
        pick.right_click(4, true);
        assert_eq!(chosen(&pick), [2, 3, 4, 5]);
    }

    #[test]
    fn painting_selects_and_from_a_selected_one_takes_off() {
        let mut pick = Pick::default();
        pick.paint_start(1);
        pick.paint_over(2);
        pick.paint_over(3);
        pick.paint_end();
        assert_eq!(chosen(&pick), [1, 2, 3]);
        pick.paint_start(3);
        pick.paint_over(2);
        pick.paint_end();
        assert_eq!(chosen(&pick), [1]);
        pick.restore_previous();
        assert_eq!(chosen(&pick), [1, 2, 3]);
        pick.paint_start(7);
        pick.paint_cancel();
        assert_eq!(chosen(&pick), [1, 2, 3]);
    }

    #[test]
    fn shift_click_keeps_the_others_and_a_plain_click_leaves_only_one() {
        let mut pick = Pick::default();
        pick.click(9, false, true);
        pick.click(2, false, true);
        pick.click(4, true, false);
        assert_eq!(chosen(&pick), [2, 3, 4, 9]);
        // The range always starts at the last click without Shift.
        pick.click(1, true, false);
        assert_eq!(chosen(&pick), [1, 2, 3, 4, 9]);
        pick.click(3, false, false);
        assert_eq!(chosen(&pick), [3]);
    }

    #[test]
    fn previous_comes_back_after_a_wrong_click() {
        let mut pick = Pick::default();
        pick.all(4);
        pick.click(2, false, false);
        pick.restore_previous();
        assert_eq!(chosen(&pick), [0, 1, 2, 3]);
        pick.restore_previous();
        assert_eq!(chosen(&pick), [2]);
    }

    #[test]
    fn keys() {
        let mut pick = Pick::default();
        pick.step(3, false);
        assert!(pick.selected().is_empty());
        assert_eq!(pick.targets(), [3]);
        pick.step(5, true);
        assert_eq!(chosen(&pick), [3, 4, 5]);
        pick.toggle_focus();
        assert_eq!(chosen(&pick), [3, 4]);
        pick.invert(6);
        assert_eq!(chosen(&pick), [0, 1, 2, 5]);
    }

    #[test]
    fn a_rectangle_is_one_change() {
        let mut pick = Pick::default();
        pick.click(8, false, false);
        pick.rectangle_start(true);
        pick.rectangle(&[1, 2, 3]);
        pick.rectangle(&[1, 2]);
        pick.paint_end();
        assert_eq!(chosen(&pick), [1, 2, 8]);
        pick.restore_previous();
        assert_eq!(chosen(&pick), [8]);
        pick.rectangle_start(false);
        pick.rectangle(&[5]);
        assert_eq!(chosen(&pick), [5]);
        pick.paint_cancel();
        assert_eq!(chosen(&pick), [8]);
    }

    #[test]
    fn another_order_keeps_the_selection() {
        let mut pick = Pick::default();
        pick.click(0, false, false);
        pick.click(2, false, true);
        pick.renumber(|i| 4 - i);
        assert_eq!(chosen(&pick), [2, 4]);
        assert_eq!(pick.focus(), Some(2));
    }

    #[test]
    fn patterns() {
        let names = ["IMG_2101.jpg", "img_2201.jpg", "shot.PNG", "a.png.txt"];
        let mut pick = Pick::default();
        pick.pattern(&names, "*.png IMG_21*", true);
        assert_eq!(chosen(&pick), [0, 2]);
        pick.pattern(&names, "img_?101.*", false);
        assert_eq!(chosen(&pick), [2]);
    }

    #[test]
    fn focus_moves_to_the_next_after_a_move() {
        let mut pick = Pick::default();
        pick.click(1, false, false);
        pick.click(2, true, false);
        pick.click(4, false, true);
        pick.step(1, false);
        // 0 [1 2] 3 4: the old 3 is the next one, now at place 1.
        pick.remove(&BTreeSet::from([1, 2]), 5);
        assert_eq!(pick.focus(), Some(1));
        assert_eq!(chosen(&pick), [2]);
        // The last ones went: back to what is now the last.
        pick.step(2, false);
        pick.remove(&BTreeSet::from([2]), 3);
        assert_eq!(pick.focus(), Some(1));
        pick.remove(&BTreeSet::from([0, 1]), 2);
        assert_eq!(pick.focus(), None);
    }
}

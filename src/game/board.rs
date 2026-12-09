//! The grid of cells and how a fresh one is filled.

use nomnum_builders::{Dealer, Value};
use nomnum_tuning::Tuning;
use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

use super::walls::Walls;
use super::{Cell, Mark, Pos, Rule};

/// A cell that still holds a value, with the value behind its label and
/// any cross on it. A fresh value starts with no cross.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub cell: Cell,
    pub value: Value,
    pub mark: Option<Mark>,
}

impl Slot {
    pub(crate) fn new(rule: &Rule, value: Value) -> Slot {
        Slot {
            cell: Cell {
                label: value.label(),
                correct: rule.fits(&value),
            },
            value,
            mark: None,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Board {
    pub w: i32,
    pub h: i32,
    slots: Vec<Option<Slot>>,
    /// The right answer eaten from each cell, kept as a faint ghost until
    /// the level clears. A ghost cell is empty (`slots` holds `None`);
    /// the whole slot is kept so a Reviver can restore it later.
    ghosts: Vec<Option<Slot>>,
    /// Walls between cells. A fresh board has none; the game deals them
    /// from a stream of their own, so the cells come out the same.
    pub walls: Walls,
}

/// How many cells of `n` fit the rule: the tuning's share, never fewer
/// than its minimum.
pub(crate) fn correct_count(n: usize, tuning: &Tuning, rng: &mut StdRng) -> usize {
    let floor = tuning.min_correct(n);
    let share = (n as f64 * rng.random_range(tuning.board.correct_share.range())).round() as usize;
    share.max(floor).min(n)
}

impl Board {
    /// A fresh board: the builders deal each cell from the level's recipe.
    /// A bare-number rule with fewer distinct right answers than the
    /// share asks for gets fewer right cells, down to the minimum, rather
    /// than more repeats.
    pub(crate) fn generate(
        rule: &Rule,
        level: u32,
        w: i32,
        h: i32,
        tuning: &Tuning,
        rng: &mut StdRng,
    ) -> Board {
        let n = (w * h) as usize;
        let mut dealer = Dealer::new(rule, level, tuning, rng);
        let mut count = correct_count(n, tuning, rng);
        dealer.stretch_to(tuning.min_correct(n));
        if let Some(distinct) = dealer.distinct_correct() {
            count = count.min(distinct.max(tuning.min_correct(n)));
        }
        let mut flags = vec![false; n];
        for f in flags.iter_mut().take(count) {
            *f = true;
        }
        flags.shuffle(rng);

        let slots = flags
            .into_iter()
            .map(|correct| Some(Slot::new(rule, dealer.cell(correct, rng))))
            .collect();
        Board {
            w,
            h,
            slots,
            ghosts: vec![None; n],
            walls: Walls::none(w, h),
        }
    }

    /// A new value for a cell a Scrambler leaves, preferring ones not on
    /// the board already.
    pub(crate) fn fresh_value(
        &self,
        rule: &Rule,
        level: u32,
        correct: bool,
        tuning: &Tuning,
        rng: &mut StdRng,
    ) -> Value {
        let mut dealer = Dealer::new(rule, level, tuning, rng);
        for (_, slot) in self.slots() {
            dealer.seen(&slot.value);
        }
        dealer.cell(correct, rng)
    }

    pub(crate) fn in_bounds(&self, p: Pos) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.w && p.y < self.h
    }

    fn index(&self, p: Pos) -> Option<usize> {
        self.in_bounds(p).then(|| (p.y * self.w + p.x) as usize)
    }

    pub(crate) fn get(&self, p: Pos) -> Option<&Slot> {
        self.index(p).and_then(|i| self.slots[i].as_ref())
    }

    pub(crate) fn take(&mut self, p: Pos) -> Option<Slot> {
        self.index(p).and_then(|i| self.slots[i].take())
    }

    /// Eat the right answer at `p`: the cell empties and leaves a ghost.
    pub(crate) fn eat_correct(&mut self, p: Pos) {
        if let Some(i) = self.index(p)
            && let Some(slot) = self.slots[i].take()
        {
            self.ghosts[i] = Some(slot);
        }
    }

    pub(crate) fn set(&mut self, p: Pos, slot: Slot) {
        if let Some(i) = self.index(p) {
            self.slots[i] = Some(slot);
            self.ghosts[i] = None;
        }
    }

    /// The ghost at `p`: the label of a right answer eaten from this cell.
    pub(crate) fn ghost_at(&self, p: Pos) -> Option<&str> {
        self.ghost_slot(p).map(|s| s.cell.label.as_str())
    }

    /// The whole slot behind the ghost at `p`, enough to restore it.
    pub(crate) fn ghost_slot(&self, p: Pos) -> Option<&Slot> {
        self.index(p).and_then(|i| self.ghosts[i].as_ref())
    }

    pub(crate) fn clear_ghosts(&mut self) {
        self.ghosts.fill(None);
    }

    /// Cross out the value at `p`, or clear its cross; ignored on an
    /// empty cell.
    pub(crate) fn set_mark(&mut self, p: Pos, mark: Option<Mark>) {
        if let Some(slot) = self.index(p).and_then(|i| self.slots[i].as_mut()) {
            slot.mark = mark;
        }
    }

    pub(crate) fn clear_marks(&mut self) {
        for slot in self.slots.iter_mut().flatten() {
            slot.mark = None;
        }
    }

    /// Correct cells still on the board.
    pub(crate) fn remaining(&self) -> usize {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.cell.correct)
            .count()
    }

    pub(crate) fn slots(&self) -> impl Iterator<Item = (Pos, &Slot)> {
        let w = self.w;
        self.slots.iter().enumerate().filter_map(move |(i, s)| {
            s.as_ref().map(|s| {
                let i = i as i32;
                (Pos { x: i % w, y: i / w }, s)
            })
        })
    }
}

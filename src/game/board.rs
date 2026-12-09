//! The grid of cells and how a fresh one is filled.

use std::collections::HashSet;

use nomnum_tuning::Tuning;
use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

use super::rules::Value;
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
}

/// How many cells of `n` fit the rule: the tuning's share, never fewer
/// than its minimum.
pub(crate) fn correct_count(n: usize, tuning: &Tuning, rng: &mut StdRng) -> usize {
    let floor = tuning.min_correct(n);
    let share = (n as f64 * rng.random_range(tuning.board.correct_share.range())).round() as usize;
    share.max(floor).min(n)
}

impl Board {
    pub(crate) fn generate(
        rule: &Rule,
        level: u32,
        w: i32,
        h: i32,
        tuning: &Tuning,
        rng: &mut StdRng,
    ) -> Board {
        let n = (w * h) as usize;
        let mut flags = vec![false; n];
        for f in flags.iter_mut().take(correct_count(n, tuning, rng)) {
            *f = true;
        }
        flags.shuffle(rng);

        let mut used = HashSet::new();
        let slots = flags
            .into_iter()
            .map(|correct| {
                // Prefer labels not already on the board.
                let mut value = rule.gen_value(level, correct, tuning, rng);
                for _ in 0..8 {
                    if !used.contains(&value.label()) {
                        break;
                    }
                    value = rule.gen_value(level, correct, tuning, rng);
                }
                used.insert(value.label());
                Some(Slot::new(rule, value))
            })
            .collect();
        Board { w, h, slots }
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

    pub(crate) fn set(&mut self, p: Pos, slot: Slot) {
        if let Some(i) = self.index(p) {
            self.slots[i] = Some(slot);
        }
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

//! The grid of cells and how a fresh one is filled.

use nomnum_builders::{Dealer, Value};
use nomnum_tuning::Tuning;
use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

use super::rules::Rules;
use super::walls::Walls;
use super::{Cell, Mark, Pos, Rule};

/// A cell that still holds a value, with the value behind its label, the
/// rule it must fit and any cross on it. A fresh value starts with no
/// cross.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub cell: Cell,
    pub value: Value,
    /// The rule this cell must fit: the board's own, or on a Mixed board
    /// the one its badge shows.
    pub rule: Rule,
    pub mark: Option<Mark>,
}

impl Slot {
    /// A cell of a board with one rule, which it shows no badge for.
    pub(crate) fn new(rule: &Rule, value: Value) -> Slot {
        Slot::dealt(rule, value, false)
    }

    /// A cell holding `value` under `rule`, wearing a badge for the rule
    /// if `badged`.
    pub(crate) fn dealt(rule: &Rule, value: Value, badged: bool) -> Slot {
        Slot {
            cell: Cell {
                label: value.label(),
                correct: rule.fits(&value),
                badge: badged.then_some(*rule),
            },
            value,
            rule: *rule,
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
    let share = rng.random_range(tuning.board.correct_share.range());
    share_of(n, share, tuning)
}

/// `share` of `n` cells, rounded, never fewer than the tuning's minimum
/// for `n` cells.
fn share_of(n: usize, share: f64, tuning: &Tuning) -> usize {
    ((n as f64 * share).round() as usize)
        .max(tuning.min_correct(n))
        .min(n)
}

/// How many of `n` cells `dealer` deals right: `wanted`, but a
/// bare-number rule with fewer distinct right answers gets fewer right
/// cells, down to the minimum for `n`, rather than more repeats.
fn right_cells(dealer: &mut Dealer, n: usize, wanted: usize, tuning: &Tuning) -> usize {
    let floor = tuning.min_correct(n);
    dealer.stretch_to(floor);
    match dealer.distinct_correct() {
        Some(distinct) => wanted.min(distinct.max(floor)),
        None => wanted,
    }
}

/// `n` flags, `count` of them true, in a random order.
fn shuffled_flags(n: usize, count: usize, rng: &mut StdRng) -> Vec<bool> {
    let mut flags = vec![false; n];
    for f in flags.iter_mut().take(count) {
        *f = true;
    }
    flags.shuffle(rng);
    flags
}

/// The cells of a board with one rule.
fn deal_one(rule: &Rule, level: u32, n: usize, tuning: &Tuning, rng: &mut StdRng) -> Vec<Slot> {
    let mut dealer = Dealer::new(rule, level, tuning, rng);
    let wanted = correct_count(n, tuning, rng);
    let count = right_cells(&mut dealer, n, wanted, tuning);
    dealer.plan(count);
    shuffled_flags(n, count, rng)
        .into_iter()
        .map(|correct| Slot::new(rule, dealer.cell(correct, rng)))
        .collect()
}

/// The cells of a Mixed board: each wears the badge of one of `rules`,
/// as even a share of the board each as it divides, in a random order.
/// Each rule's cells come from its own dealer, as on a board of that
/// rule alone: the same share of right answers, drawn once for the
/// board, and the same minimum, for the cells it has.
fn deal_badges(
    rules: &[Rule],
    level: u32,
    n: usize,
    tuning: &Tuning,
    rng: &mut StdRng,
) -> Vec<Slot> {
    debug_assert!(!rules.is_empty(), "a Mixed board needs rules");
    let mut kinds: Vec<usize> = (0..n).map(|i| i % rules.len()).collect();
    kinds.shuffle(rng);
    let share = rng.random_range(tuning.board.correct_share.range());
    let mut deals: Vec<_> = rules
        .iter()
        .enumerate()
        .map(|(k, rule)| {
            let cells = kinds.iter().filter(|&&j| j == k).count();
            let mut dealer = Dealer::new(rule, level, tuning, rng);
            let wanted = share_of(cells, share, tuning);
            let count = right_cells(&mut dealer, cells, wanted, tuning);
            dealer.plan(count);
            (dealer, shuffled_flags(cells, count, rng).into_iter())
        })
        .collect();
    kinds
        .into_iter()
        .map(|k| {
            let (dealer, flags) = &mut deals[k];
            let correct = flags.next().unwrap_or(false);
            Slot::dealt(&rules[k], dealer.cell(correct, rng), true)
        })
        .collect()
}

impl Board {
    /// A fresh board: the builders deal each cell from the level's recipe
    /// for its rule.
    pub(crate) fn generate(
        rules: &Rules,
        level: u32,
        w: i32,
        h: i32,
        tuning: &Tuning,
        rng: &mut StdRng,
    ) -> Board {
        let n = (w * h) as usize;
        let slots = match rules {
            Rules::One(rule) => deal_one(rule, level, n, tuning, rng),
            Rules::Badges(rules) => deal_badges(rules, level, n, tuning, rng),
        };
        Board {
            w,
            h,
            slots: slots.into_iter().map(Some).collect(),
            ghosts: vec![None; n],
            walls: Walls::none(w, h),
        }
    }

    /// A new value under `rule` for a cell a Scrambler leaves, preferring
    /// ones not on the board already among the cells of that rule.
    pub(crate) fn fresh_value(
        &self,
        rule: &Rule,
        level: u32,
        correct: bool,
        tuning: &Tuning,
        rng: &mut StdRng,
    ) -> Value {
        let mut dealer = Dealer::new(rule, level, tuning, rng);
        for (_, slot) in self.slots().filter(|(_, s)| s.rule == *rule) {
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

    /// Bring the ghost at `p` back as the live right answer it was, with
    /// its label and any badge, and no cross. False if `p` has no ghost.
    pub(crate) fn revive(&mut self, p: Pos) -> bool {
        let Some(i) = self.index(p) else {
            return false;
        };
        match self.ghosts[i].take() {
            Some(slot) => {
                self.slots[i] = Some(Slot { mark: None, ..slot });
                true
            }
            None => false,
        }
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

    /// The player's own crosses ([`Mark::Guess`]) on the board, and how
    /// many of them sit on wrong numbers. A proven cross is the game's,
    /// not the player's, so neither count holds it. A wrong cell at one
    /// of `eaten` was found by eating it, not by deducing it: it counts
    /// among the crosses but not among the wrong ones.
    pub(crate) fn guesses(&self, eaten: &[Pos]) -> (u32, u32) {
        let mut own = 0;
        let mut wrong = 0;
        for (p, slot) in self.slots() {
            if slot.mark == Some(Mark::Guess) {
                own += 1;
                wrong += u32::from(!slot.cell.correct && !eaten.contains(&p));
            }
        }
        (own, wrong)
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

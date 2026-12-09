//! Hatching, on Extra hard: a wrong eat arms its cell, and a while after
//! the Nommer leaves it the wrong number hatches into a Snark.

use rand::seq::IndexedRandom;

use super::snark::{self, Snark};
use super::{Game, GameEvent, Pos, SnarkKind};

/// An armed cell: it still holds the wrong number the Nommer ate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hatch {
    pub cell: Pos,
    /// Seconds left until it hatches, drawn when it was armed. It counts
    /// down only once the Nommer has left the cell, and goes below 0 while
    /// a hatch waits for the Nommer to step off or for room on the board.
    pub secs: f32,
    /// Whether the Nommer has left the cell, which starts the clock.
    pub started: bool,
}

impl Hatch {
    /// A cell armed by a wrong eat, to hatch `secs` after the Nommer
    /// leaves it.
    pub(crate) fn arm(cell: Pos, secs: f32) -> Hatch {
        Hatch {
            cell,
            secs,
            started: false,
        }
    }

    /// `dt` seconds of play with the Nommer at `nommer`: the clock starts
    /// the first time it is elsewhere, and runs from then on wherever the
    /// Nommer goes.
    pub(crate) fn tick(&mut self, dt: f32, nommer: Pos) {
        if self.started {
            self.secs -= dt;
        } else if nommer != self.cell {
            self.started = true;
        }
    }

    /// Whether its label wobbles: within `wobble_secs` of hatching, and on
    /// while a due hatch waits.
    pub(crate) fn wobbling(&self, wobble_secs: f32) -> bool {
        self.started && self.secs <= wobble_secs
    }

    /// Whether its time is up. It hatches once the Nommer is off the cell
    /// and the board has room for one more Snark.
    pub(crate) fn due(&self) -> bool {
        self.started && self.secs <= 0.0
    }
}

impl Game {
    /// Runs the armed cells' clocks, and hatches each that is due, oldest
    /// first, unless the Nommer stands on or is moving into its cell, a
    /// Snark stands on it, an entry warning is pending on it, or the
    /// board has no room for another Snark: then that one waits, and the
    /// next due one may still go.
    pub(super) fn tick_hatches(&mut self, dt: f32) {
        let nommer = self.nommer_pos();
        for h in &mut self.hatches {
            h.tick(dt, nommer);
        }
        let mut i = 0;
        while i < self.hatches.len() {
            let cell = self.hatches[i].cell;
            let room =
                self.snarks.len() + self.warnings.len() < self.cfg.tuning.max_snarks(self.level);
            if self.hatches[i].due()
                && room
                && cell != nommer
                && self.snarks.iter().all(|s| s.pos != cell)
                && self.warnings.iter().all(|w| w.cell != cell)
            {
                self.hatches.remove(i);
                self.hatch(cell);
            } else {
                i += 1;
            }
        }
    }

    /// The wrong number at `cell` hatches: it is gone, and a Snark of a
    /// kind this level has stands there, facing a random way, with the
    /// level's extras.
    fn hatch(&mut self, cell: Pos) {
        self.board.take(cell);
        let tuning = &self.cfg.tuning;
        let unlocked: Vec<SnarkKind> = SnarkKind::ALL
            .into_iter()
            .filter(|k| k.first_level(tuning) <= self.level)
            .collect();
        let Some(&kind) = unlocked.choose(&mut self.rng) else {
            return;
        };
        let Some(&heading) = snark::DIRS.choose(&mut self.rng) else {
            return;
        };
        let base_step = tuning.step_secs(self.level);
        let snark = Snark::hatch(kind, cell, heading, base_step, tuning, &mut self.rng);
        let snark = snark.with_extras(self.draw_extras(kind));
        self.snarks.push(snark);
        self.events.push(GameEvent::Hatched);
    }
}

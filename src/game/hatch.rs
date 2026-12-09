//! Hatching, on Extra hard: a wrong eat arms its cell, and a while after
//! the Nommer leaves it the wrong number hatches into a Snark.

use super::Pos;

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

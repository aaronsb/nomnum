//! Hint mode: when the Nommer stands still for a while near a right
//! answer, its eyes look toward it. Near means a few moves away along
//! the shortest path round walls; the eyes still look straight toward
//! the cell, along the axis where it is farther.
//!
//! The wait is drawn from a random stream of its own, seeded from the
//! game seed, so hint mode never shifts the board's or the Snarks'
//! randomness, on or off.

use nomnum_tuning::Tuning;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use super::board::Board;
use super::{Dir, Pos};

/// Mixed into the game seed for the hint stream.
const STREAM: u64 = 0x6869_6e74_735f_7267;

/// Where the Nommer's eyes are pointed, and the wait before they move.
#[derive(Debug)]
pub(crate) struct Gaze {
    rng: StdRng,
    /// Seconds the Nommer has stood still since the wait restarted.
    pub still_secs: f32,
    /// Seconds it must stand still before it peeks.
    pub delay: f32,
    /// The correct cell it is looking at, if any.
    pub target: Option<Pos>,
}

impl Gaze {
    pub(crate) fn new(seed: u64, tuning: &Tuning) -> Gaze {
        let mut gaze = Gaze {
            rng: StdRng::seed_from_u64(seed ^ STREAM),
            still_secs: 0.0,
            delay: 0.0,
            target: None,
        };
        gaze.restart(tuning);
        gaze
    }

    /// The Nommer moved, ate or started a level: look ahead again and
    /// draw a new wait.
    pub(crate) fn restart(&mut self, tuning: &Tuning) {
        self.still_secs = 0.0;
        self.delay = self.rng.random_range(tuning.hints.delay_secs.range());
        self.target = None;
    }

    /// `dt` seconds pass with the Nommer standing on `at`. Once the wait
    /// is over, keep the target pointed at the nearest correct cell.
    pub(crate) fn tick(&mut self, dt: f32, at: Pos, board: &Board, tuning: &Tuning) {
        self.still_secs += dt;
        if self.still_secs >= self.delay {
            self.target = nearest(board, at, tuning.hints.radius, self.target);
        }
    }

    /// Which way the eyes look from `at`, or `None` for straight ahead.
    /// A target that is no longer a right answer (a Scrambler rewrote it,
    /// possibly in the step that cleared the level) is never looked at.
    pub(crate) fn dir(&self, at: Pos, board: &Board) -> Option<Dir> {
        self.target
            .filter(|t| board.get(*t).is_some_and(|s| s.cell.correct))
            .map(|t| look(at, t))
    }
}

/// The nearest correct cell within `radius` moves of `at`, counting moves
/// along the shortest path round walls. On a tie it keeps `current` if
/// that is still among the nearest, else takes the first in reading order.
fn nearest(board: &Board, at: Pos, radius: u32, current: Option<Pos>) -> Option<Pos> {
    let moves = board.walls.distances(at);
    let cells: Vec<(Pos, u32)> = board
        .slots()
        .filter(|(_, s)| s.cell.correct)
        .filter_map(|(p, _)| Some((p, moves[(p.y * board.w + p.x) as usize]?)))
        .filter(|(_, d)| *d <= radius)
        .collect();
    let best = cells.iter().map(|(_, d)| *d).min()?;
    let mut nearest = cells.iter().filter(|(_, d)| *d == best).map(|(p, _)| *p);
    match current {
        Some(c) if cells.contains(&(c, best)) => Some(c),
        _ => nearest.next(),
    }
}

/// The way to look from `from` to `to`: along the axis where it is
/// farther, sideways on a true diagonal, and down at the cell underfoot.
pub(crate) fn look(from: Pos, to: Pos) -> Dir {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    if dx == 0 && dy == 0 {
        Dir::Down
    } else if dx.abs() >= dy.abs() {
        if dx > 0 { Dir::Right } else { Dir::Left }
    } else if dy > 0 {
        Dir::Down
    } else {
        Dir::Up
    }
}

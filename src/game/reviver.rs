//! The Reviver: a harmless Snark that is not bound to the grid. It floats
//! in a straight line from off the board to the ghost nearest where it
//! came in, over cells and walls, makes that ghost a live right answer
//! again, then floats off in a random direction and is gone.

use std::f32::consts::TAU;

use rand::RngExt;
use rand::rngs::StdRng;

use super::board::Board;
use super::{Pos, ReviverView};

/// How far off the board, in cells, a Reviver starts and ends: one cell,
/// so its sprite is wholly off the board at both ends.
const MARGIN: f32 = 1.0;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reviver {
    /// Where it is, in cells (see [`ReviverView`]).
    x: f32,
    y: f32,
    /// The ghost it flies to; `None` once it has restored it and is
    /// leaving.
    target: Option<Pos>,
    /// Its direction of travel, a unit vector.
    dx: f32,
    dy: f32,
}

impl Reviver {
    /// A Reviver at a random point one cell off the board, flying toward
    /// the ghost nearest that point (the first in reading order on a
    /// tie), or `None`, drawing nothing from `rng`, when the board has
    /// no ghost.
    pub(crate) fn enter(board: &Board, rng: &mut StdRng) -> Option<Reviver> {
        let ghosts: Vec<Pos> = (0..board.h)
            .flat_map(|y| (0..board.w).map(move |x| Pos { x, y }))
            .filter(|p| board.ghost_slot(*p).is_some())
            .collect();
        if ghosts.is_empty() {
            return None;
        }
        // A point on the rectangle one cell outside the board's cells,
        // drawn evenly along its length.
        let span = |cells: i32| (cells - 1) as f32 + 2.0 * MARGIN;
        let (w, h) = (span(board.w), span(board.h));
        let t = rng.random_range(0.0..2.0 * (w + h));
        let (x, y) = if t < w {
            (t, 0.0)
        } else if t < w + h {
            (w, t - w)
        } else if t < 2.0 * w + h {
            (t - w - h, h)
        } else {
            (0.0, t - 2.0 * w - h)
        };
        let (x, y) = (x - MARGIN, y - MARGIN);
        let dist = |p: &Pos| (p.x as f32 - x).hypot(p.y as f32 - y);
        let target = ghosts
            .iter()
            .copied()
            .reduce(|best, p| if dist(&p) < dist(&best) { p } else { best })?;
        let mut r = Reviver {
            x,
            y,
            target: Some(target),
            dx: 0.0,
            dy: 0.0,
        };
        r.aim(target.x as f32 - x, target.y as f32 - y);
        Some(r)
    }

    pub(crate) fn view(&self) -> ReviverView {
        ReviverView {
            x: self.x,
            y: self.y,
        }
    }

    /// The ghost it is flying to, if it has not reached it yet.
    pub(crate) fn target(&self) -> Option<Pos> {
        self.target
    }

    fn aim(&mut self, dx: f32, dy: f32) {
        let len = dx.hypot(dy);
        if len > 0.0 {
            (self.dx, self.dy) = (dx / len, dy / len);
        }
    }

    /// Floats `dist` cells on. Returns the ghost's cell when it arrives
    /// there; it stops on it, and the caller restores it and calls
    /// [`Reviver::leave`].
    pub(crate) fn fly(&mut self, dist: f32) -> Option<Pos> {
        let Some(t) = self.target else {
            self.x += self.dx * dist;
            self.y += self.dy * dist;
            return None;
        };
        let (tx, ty) = (t.x as f32, t.y as f32);
        if (tx - self.x).hypot(ty - self.y) <= dist {
            (self.x, self.y) = (tx, ty);
            self.target = None;
            return Some(t);
        }
        self.x += self.dx * dist;
        self.y += self.dy * dist;
        None
    }

    /// Turns to a random direction to float off the board.
    pub(crate) fn leave(&mut self, rng: &mut StdRng) {
        let a = rng.random_range(0.0..TAU);
        self.aim(a.cos(), a.sin());
    }

    /// Whether it has left a `w × h` board: on its way out and a cell off
    /// every edge it crossed.
    pub(crate) fn gone(&self, w: i32, h: i32) -> bool {
        self.target.is_none()
            && (self.x <= -MARGIN
                || self.y <= -MARGIN
                || self.x >= w as f32 - 1.0 + MARGIN
                || self.y >= h as f32 - 1.0 + MARGIN)
    }
}

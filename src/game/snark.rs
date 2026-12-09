//! Snarks: where each kind steps next.

use nomnum_tuning::Tuning;
use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;

use super::{Dir, Motion, Pos, SnarkKind, SnarkView};

pub(crate) const DIRS: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

impl Dir {
    pub(crate) fn delta(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }

    pub(crate) fn opposite(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }
}

impl Pos {
    pub(crate) fn step(self, d: Dir) -> Pos {
        let (dx, dy) = d.delta();
        Pos {
            x: self.x + dx,
            y: self.y + dy,
        }
    }
}

impl SnarkKind {
    /// The level at which this kind first appears.
    pub(crate) fn first_level(self, tuning: &Tuning) -> u32 {
        let t = &tuning.snarks;
        match self {
            SnarkKind::Drifter => t.drifter_level,
            SnarkKind::Hopper => t.hopper_level,
            SnarkKind::Stalker => t.stalker_level,
            SnarkKind::Scrambler => t.scrambler_level,
        }
    }

    pub(crate) const ALL: [SnarkKind; 4] = [
        SnarkKind::Drifter,
        SnarkKind::Hopper,
        SnarkKind::Stalker,
        SnarkKind::Scrambler,
    ];
}

/// The board a Snark moves on and what else is on it.
pub(crate) struct Surroundings<'a> {
    pub w: i32,
    pub h: i32,
    pub nommer: Pos,
    pub others: &'a [Pos],
    pub tuning: &'a Tuning,
}

impl Surroundings<'_> {
    fn in_bounds(&self, p: Pos) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.w && p.y < self.h
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Snark {
    pub kind: SnarkKind,
    /// The cell it occupies, or an off-board cell while leaving.
    pub pos: Pos,
    pub motion: Motion,
    /// Seconds since its last step.
    pub elapsed: f32,
    /// Seconds per step.
    pub step_secs: f32,
    pub frame: u8,
    /// Drifter's direction of travel.
    heading: Dir,
    /// Steps left before heading for the nearest edge (not Drifters).
    moves_left: u32,
    /// Stepped off the board; removed when that step ends.
    pub leaving: bool,
}

impl Snark {
    /// A Snark stepping in from just off the board onto `cell`, which is
    /// on the `edge` side.
    pub(crate) fn enter(
        kind: SnarkKind,
        cell: Pos,
        edge: Dir,
        base_step: f32,
        tuning: &Tuning,
        rng: &mut StdRng,
    ) -> Snark {
        let t = &tuning.snarks;
        let step_secs = match kind {
            SnarkKind::Stalker => base_step * t.stalker_step_factor,
            _ => base_step,
        };
        let moves_left = match kind {
            SnarkKind::Drifter => 0,
            SnarkKind::Hopper => rng.random_range(t.hopper_moves.range()),
            SnarkKind::Stalker => rng.random_range(t.stalker_moves.range()),
            SnarkKind::Scrambler => rng.random_range(t.scrambler_moves.range()),
        };
        Snark {
            kind,
            pos: cell,
            motion: Motion {
                from: cell.step(edge),
                to: cell,
                progress: 0.0,
            },
            elapsed: 0.0,
            step_secs,
            frame: 0,
            heading: edge.opposite(),
            moves_left,
            leaving: false,
        }
    }

    pub(crate) fn view(&self) -> SnarkView {
        SnarkView {
            kind: self.kind,
            motion: self.motion,
            frame: self.frame,
        }
    }

    /// Takes one step: picks the next cell and starts the motion to it.
    /// Returns the cell it left.
    pub(crate) fn step(&mut self, s: &Surroundings, rng: &mut StdRng) -> Pos {
        let from = self.pos;
        let to = self.next(s, rng);
        self.pos = to;
        self.motion = Motion {
            from,
            to,
            progress: 0.0,
        };
        self.frame ^= 1;
        self.leaving = !s.in_bounds(to);
        from
    }

    fn next(&mut self, s: &Surroundings, rng: &mut StdRng) -> Pos {
        if self.kind == SnarkKind::Drifter {
            return self.pos.step(self.heading);
        }
        if self.moves_left == 0 {
            return self.pos.step(self.nearest_edge(s));
        }
        self.moves_left -= 1;
        if self.kind == SnarkKind::Stalker
            && rng.random_bool(s.tuning.snarks.stalker_chase_chance)
            && let Some(p) = self.toward(s.nommer, rng)
        {
            return p;
        }
        self.wander(s, rng)
    }

    /// The side of the board closest to this Snark.
    fn nearest_edge(&self, s: &Surroundings) -> Dir {
        let p = self.pos;
        [
            (p.y, Dir::Up),
            (s.h - 1 - p.y, Dir::Down),
            (p.x, Dir::Left),
            (s.w - 1 - p.x, Dir::Right),
        ]
        .into_iter()
        .min_by_key(|(d, _)| *d)
        .map(|(_, dir)| dir)
        .unwrap_or(Dir::Up)
    }

    /// One step closer to `target` along the longer axis (either on a tie).
    fn toward(&self, target: Pos, rng: &mut StdRng) -> Option<Pos> {
        let dx = target.x - self.pos.x;
        let dy = target.y - self.pos.y;
        let horiz = if dx > 0 { Dir::Right } else { Dir::Left };
        let vert = if dy > 0 { Dir::Down } else { Dir::Up };
        let dir = match (dx.abs(), dy.abs()) {
            (0, 0) => return None,
            (_, 0) => horiz,
            (0, _) => vert,
            (ax, ay) if ax > ay => horiz,
            (ax, ay) if ay > ax => vert,
            _ => *[horiz, vert].choose(rng)?,
        };
        Some(self.pos.step(dir))
    }

    /// A random neighbouring cell on the board, preferring ones with no
    /// other Snark and not the cell it just came from.
    fn wander(&self, s: &Surroundings, rng: &mut StdRng) -> Pos {
        let all: Vec<Pos> = DIRS
            .iter()
            .map(|d| self.pos.step(*d))
            .filter(|p| s.in_bounds(*p))
            .collect();
        let free: Vec<Pos> = all
            .iter()
            .copied()
            .filter(|p| *p != self.motion.from && !s.others.contains(p))
            .collect();
        let pool = if free.is_empty() { &all } else { &free };
        *pool.choose(rng).unwrap_or(&self.pos)
    }
}

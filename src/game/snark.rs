//! Snarks: where each kind steps next.

use nomnum_tuning::Tuning;
use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;

use super::walls::Walls;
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

    /// A quarter turn clockwise: right of the way it faces.
    pub(crate) fn right(self) -> Dir {
        match self {
            Dir::Up => Dir::Right,
            Dir::Right => Dir::Down,
            Dir::Down => Dir::Left,
            Dir::Left => Dir::Up,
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
    /// The board's size and its walls.
    pub walls: &'a Walls,
    pub nommer: Pos,
    pub others: &'a [Pos],
    pub tuning: &'a Tuning,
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
    /// Steps left before heading for the nearest edge. A Drifter's count
    /// starts at its first turn at a wall.
    moves_left: u32,
    /// A Drifter that has met a wall and is counting its steps down.
    turned: bool,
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
            turned: false,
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
        self.leaving = !s.walls.in_bounds(to);
        from
    }

    fn next(&mut self, s: &Surroundings, rng: &mut StdRng) -> Pos {
        if self.kind == SnarkKind::Drifter {
            return self.drift(s);
        }
        if self.moves_left == 0 {
            return self.pos.step(self.exit_dir(s));
        }
        self.moves_left -= 1;
        if self.kind == SnarkKind::Stalker
            && rng.random_bool(s.tuning.snarks.stalker_chase_chance)
            && let Some(p) = self.toward(s, rng)
        {
            return p;
        }
        self.wander(s, rng)
    }

    /// A Drifter goes straight on, off the board at its edge. At a wall
    /// it turns right if that way is open, else left, else back the way
    /// it came. From its first turn it counts its steps down, then heads
    /// for the nearest edge.
    fn drift(&mut self, s: &Surroundings) -> Pos {
        if self.turned {
            if self.moves_left == 0 {
                return self.pos.step(self.exit_dir(s));
            }
            self.moves_left -= 1;
        }
        if !s.walls.blocked(self.pos, self.heading) {
            return self.pos.step(self.heading);
        }
        if !self.turned {
            self.turned = true;
            self.moves_left = s.tuning.snarks.drifter_wall_steps;
        }
        // Back is the way it came, so never walled.
        let (right, left) = (self.heading.right(), self.heading.right().opposite());
        self.heading = [right, left]
            .into_iter()
            .find(|&d| s.walls.open(self.pos, d))
            .unwrap_or(self.heading.opposite());
        self.pos.step(self.heading)
    }

    /// The first step of a shortest way off the board, going round walls.
    /// With a choice, toward the nearest side of the board, as Snarks left
    /// before walls.
    fn exit_dir(&self, s: &Surroundings) -> Dir {
        let nearest = self.nearest_edge(s);
        let steps = s.walls.exit_steps(self.pos);
        if steps.contains(&nearest) {
            nearest
        } else {
            steps.first().copied().unwrap_or(nearest)
        }
    }

    /// The side of the board closest to this Snark.
    fn nearest_edge(&self, s: &Surroundings) -> Dir {
        let p = self.pos;
        let (w, h) = s.walls.size();
        [
            (p.y, Dir::Up),
            (h - 1 - p.y, Dir::Down),
            (p.x, Dir::Left),
            (w - 1 - p.x, Dir::Right),
        ]
        .into_iter()
        .min_by_key(|(d, _)| *d)
        .map(|(_, dir)| dir)
        .unwrap_or(Dir::Up)
    }

    /// One step closer to the Nommer along a shortest path round the walls.
    /// Of the steps that start one, the one along the longer axis toward
    /// it (either on a tie), as a Stalker chased before walls.
    fn toward(&self, s: &Surroundings, rng: &mut StdRng) -> Option<Pos> {
        let steps = s.walls.first_steps(self.pos, s.nommer);
        let dx = s.nommer.x - self.pos.x;
        let dy = s.nommer.y - self.pos.y;
        let horiz = if dx > 0 { Dir::Right } else { Dir::Left };
        let vert = if dy > 0 { Dir::Down } else { Dir::Up };
        let h_ok = dx != 0 && steps.contains(&horiz);
        let v_ok = dy != 0 && steps.contains(&vert);
        let dir = match (h_ok, v_ok) {
            (true, true) if dx.abs() > dy.abs() => horiz,
            (true, true) if dy.abs() > dx.abs() => vert,
            (true, true) => *[horiz, vert].choose(rng)?,
            (true, false) => horiz,
            (false, true) => vert,
            (false, false) => *steps.first()?,
        };
        Some(self.pos.step(dir))
    }

    /// A random neighbouring cell with no wall in the way, preferring ones
    /// with no other Snark and not the cell it just came from.
    fn wander(&self, s: &Surroundings, rng: &mut StdRng) -> Pos {
        let all: Vec<Pos> = DIRS
            .iter()
            .filter(|d| s.walls.open(self.pos, **d))
            .map(|d| self.pos.step(*d))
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

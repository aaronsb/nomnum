//! Snarks: where each kind steps next, and the extra abilities that
//! change a step.

use nomnum_tuning::{Challenge, Tuning};
use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;

use super::walls::Walls;
use super::{Ability, Dir, Extras, Motion, Pos, SnarkKind, SnarkView};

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

    /// Whether this kind can carry `ability` as an extra: never what it
    /// does already. A Stalker chases and a Scrambler scrambles by nature;
    /// a Hopper's and a Scrambler's steps are random open moves anyway, so
    /// a Wanderer's would change nothing.
    pub(crate) fn takes(self, ability: Ability) -> bool {
        !matches!(
            (self, ability),
            (SnarkKind::Stalker, Ability::Chaser)
                | (SnarkKind::Scrambler, Ability::Scrambling)
                | (SnarkKind::Hopper | SnarkKind::Scrambler, Ability::Wanderer)
        )
    }
}

/// The extras a `kind` entering at `level` gets, from the level's stage
/// in the `difficulty`'s ability table. Draws from `rng` only where the
/// stage offers the kind an extra it can take, so a level with none plays
/// as before.
pub(crate) fn draw_extras(
    kind: SnarkKind,
    level: u32,
    difficulty: Challenge,
    tuning: &Tuning,
    rng: &mut StdRng,
) -> Extras {
    let table = tuning.abilities.table(difficulty);
    let Some(stage) = Tuning::ability_stage(table, level) else {
        return Extras::NONE;
    };
    let pool: Vec<Ability> = stage
        .abilities
        .iter()
        .copied()
        .filter(|a| kind.takes(*a))
        .collect();
    if pool.is_empty() || stage.chance <= 0.0 || !rng.random_bool(stage.chance) {
        return Extras::NONE;
    }
    let most = (stage.most as usize).clamp(1, pool.len());
    let count = rng.random_range(1..=most);
    pool.sample(rng, count).copied().collect()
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
    /// Extra abilities on top of its kind's.
    pub extras: Extras,
    /// A Jumper crouching: the way it leaps on its next step.
    pub(crate) crouch: Option<Dir>,
    /// The way it last moved, and a Drifter's direction of travel.
    heading: Dir,
    /// Steps left before heading for the nearest edge. A Drifter's count
    /// starts at its first turn at a wall.
    pub(crate) moves_left: u32,
    /// A Drifter that has met a wall and is counting its steps down.
    turned: bool,
    /// Stepped off the board; removed when that step ends.
    pub leaving: bool,
}

impl Snark {
    /// A Snark stepping in from just off the board onto `cell`, which is
    /// on the `edge` side, with no extras.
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
            extras: Extras::NONE,
            crouch: None,
            heading: edge.opposite(),
            moves_left,
            turned: false,
            leaving: false,
        }
    }

    /// A Snark hatched from the number at `cell`: it stands there, facing
    /// `heading`, with no extras, and takes its first step after a step's
    /// time.
    pub(crate) fn hatch(
        kind: SnarkKind,
        cell: Pos,
        heading: Dir,
        base_step: f32,
        tuning: &Tuning,
        rng: &mut StdRng,
    ) -> Snark {
        let snark = Snark::enter(kind, cell, heading.opposite(), base_step, tuning, rng);
        Snark {
            motion: Motion {
                from: cell,
                to: cell,
                progress: 1.0,
            },
            ..snark
        }
    }

    /// Turns it to face back the way it came, so a Drifter goes straight
    /// on the other way: in the Meet the Snarks pen it bounces off the
    /// edge instead of leaving the board.
    pub(crate) fn turn_around(&mut self) {
        self.heading = self.heading.opposite();
    }

    /// The same Snark with `extras`.
    pub(crate) fn with_extras(self, extras: Extras) -> Snark {
        Snark { extras, ..self }
    }

    pub(crate) fn view(&self) -> SnarkView {
        SnarkView {
            kind: self.kind,
            motion: self.motion,
            frame: self.frame,
            extras: self.extras,
            crouching: self.crouch.is_some(),
        }
    }

    /// Takes one step: picks the next cell and starts the motion to it.
    /// Returns the cell it left, which is the cell it is on if it
    /// crouched.
    pub(crate) fn step(&mut self, s: &Surroundings, rng: &mut StdRng) -> Pos {
        let from = self.pos;
        let to = self.next(s, rng);
        self.pos = to;
        self.motion = Motion {
            from,
            to,
            progress: 0.0,
        };
        // Remember the way it went, one cell or a leap of two.
        if let Some(dir) = DIRS
            .into_iter()
            .find(|d| from.step(*d) == to || from.step(*d).step(*d) == to)
        {
            self.heading = dir;
        }
        if self.crouch.is_none() {
            self.frame ^= 1;
        }
        self.leaving = !s.walls.in_bounds(to);
        from
    }

    fn next(&mut self, s: &Surroundings, rng: &mut StdRng) -> Pos {
        if let Some(p) = self.extra_step(s, rng) {
            return p;
        }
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

    /// Whether it has no steps left and is heading off the board. A
    /// Drifter counts its steps only from its first turn at a wall.
    fn exiting(&self) -> bool {
        match self.kind {
            SnarkKind::Drifter => self.turned && self.moves_left == 0,
            _ => self.moves_left == 0,
        }
    }

    /// Counts one step against the steps it has left.
    fn count_step(&mut self) {
        if self.kind != SnarkKind::Drifter || self.turned {
            self.moves_left = self.moves_left.saturating_sub(1);
        }
    }

    /// A step its extras take instead of its kind's own, or `None` to
    /// step as its kind does. Draws from `rng` only for the extras it
    /// has, and none at all on its way off the board.
    ///
    /// - Jumper: now and then a crouch, standing still; on the step
    ///   after, a leap two cells straight on the way it last moved, over
    ///   the cell between and any wall. It crouches only when that leap
    ///   lands on the board and on no other Snark, and if a Snark has
    ///   moved there meanwhile the leap is called off and it takes an
    ///   ordinary or extra step instead (its kind's own, or a chase or
    ///   wander step).
    /// - Chaser: at the tuning's chance, a step toward the Nommer along a
    ///   shortest path round the walls.
    /// - Wanderer: at the tuning's chance, a random open step.
    ///
    /// A crouch is not counted against its steps; a leap, a chase step
    /// and a wander step are, one each.
    fn extra_step(&mut self, s: &Surroundings, rng: &mut StdRng) -> Option<Pos> {
        if self.extras.is_empty() || self.exiting() {
            self.crouch = None;
            return None;
        }
        let a = &s.tuning.abilities;
        if let Some(dir) = self.crouch.take()
            && let Some(p) = self.landing(s, dir)
        {
            self.count_step();
            return Some(p);
        }
        if self.extras.has(Ability::Jumper)
            && self.landing(s, self.heading).is_some()
            && rng.random_bool(a.jump_chance)
        {
            self.crouch = Some(self.heading);
            return Some(self.pos);
        }
        if self.extras.has(Ability::Chaser)
            && rng.random_bool(a.chase_chance)
            && let Some(p) = self.toward(s, rng)
        {
            self.count_step();
            return Some(p);
        }
        if self.extras.has(Ability::Wanderer) && rng.random_bool(a.wander_chance) {
            self.count_step();
            return Some(self.wander(s, rng));
        }
        None
    }

    /// The cell its last step jumped over, if that step was a leap of two
    /// cells: the one between where it left and where it landed.
    pub(crate) fn leapt_over(&self) -> Option<Pos> {
        let (a, b) = (self.motion.from, self.motion.to);
        let straight =
            (a.x == b.x && (a.y - b.y).abs() == 2) || (a.y == b.y && (a.x - b.x).abs() == 2);
        straight.then_some(Pos {
            x: (a.x + b.x) / 2,
            y: (a.y + b.y) / 2,
        })
    }

    /// Where a leap toward `dir` lands: two cells on, if that is on the
    /// board, outside any pocket still shut away, and no other Snark is
    /// there. Walls, gates and the cell between do not matter.
    fn landing(&self, s: &Surroundings, dir: Dir) -> Option<Pos> {
        let p = self.pos.step(dir).step(dir);
        (s.walls.in_bounds(p) && !s.walls.cut_off(p) && !s.others.contains(&p)).then_some(p)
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

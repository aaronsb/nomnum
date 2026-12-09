//! The computer player, for the attract mode's demo games and
//! `--autoplay`.
//!
//! It plays like a decent player, not a perfect one: a step every
//! quarter to two fifths of a second, a shortest path round the walls to
//! the nearest right answer, a wide berth round Snarks most of the time,
//! now and then a pause on a cell before eating, and once in a while a
//! wrong eat, whose box it reads for a moment before closing it. When it
//! has waited a few steps in a row it moves anyway, so it never stands
//! still for long. A shut gate is a wall to it, so it meets no gate box;
//! if it is ever in one it reads it and backs off, and in the bonus dash
//! it walks to the nearest power-up and takes them all. It knows which cells are right; it is a demo, not a
//! student.
//!
//! Its choices draw from a random stream of its own, seeded from the game
//! seed, so a seed replays the same demo, and the bot never shifts the
//! game's own streams. The numbers are in `demo` in `nomnum-tuning`.
//!
//! The determinism tests script a simpler pair of players ([`Script`]),
//! which share the path step with the bot and must keep moving exactly as
//! they always have, since the recorded digests depend on every move.

use std::mem::{Discriminant, discriminant};
use std::time::Duration;

use nomnum_tuning::Demo;
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use rand::{RngExt, SeedableRng};

use super::snark::DIRS;
use super::{Action, Dir, Game, Phase, Pos};

/// Mixed into the game seed for the bot's stream.
const STREAM: u64 = 0x626f_745f_706c_6179;

/// Moves between two cells, walls aside.
fn manhattan(a: Pos, b: Pos) -> i32 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}

/// Every cell of the board, in reading order.
fn grid_cells(g: &Game) -> impl Iterator<Item = Pos> {
    let (w, h) = g.grid_size();
    (0..i32::from(h)).flat_map(move |y| (0..i32::from(w)).map(move |x| Pos { x, y }))
}

/// The nearest cell to `from` that satisfies `wanted`, in moves round
/// the walls, the first in reading order on a tie; `from` itself counts.
fn nearest(g: &Game, from: Pos, wanted: impl Fn(Pos) -> bool) -> Option<Pos> {
    let moves = g.board.walls.distances(from);
    grid_cells(g)
        .filter(|p| wanted(*p))
        .filter_map(|p| Some((p, moves[(p.y * g.board.w + p.x) as usize]?)))
        .min_by_key(|(_, d)| *d)
        .map(|(p, _)| p)
}

/// The first steps of every shortest path from `from` to `target` round
/// the walls, the preferred one first: across before down, then the rest
/// in [`DIRS`] order.
fn steps_toward(g: &Game, from: Pos, target: Pos) -> Vec<Dir> {
    let mut steps = g.board.walls.first_steps(from, target);
    let across = if target.x > from.x {
        Dir::Right
    } else {
        Dir::Left
    };
    let down = if target.y > from.y {
        Dir::Down
    } else {
        Dir::Up
    };
    if let Some(i) = [across, down]
        .into_iter()
        .find_map(|d| steps.iter().position(|s| *s == d))
    {
        let first = steps.remove(i);
        steps.insert(0, first);
    }
    steps
}

/// The cells Snarks stand on or are about to enter by.
fn snark_cells(g: &Game) -> Vec<Pos> {
    g.snarks()
        .iter()
        .map(|s| s.motion.to)
        .chain(g.warnings().iter().map(|w| w.cell))
        .collect()
}

/// Moves from `p` to the nearest of `snarks`, walls aside; 99 with none.
fn safety(snarks: &[Pos], p: Pos) -> i32 {
    snarks.iter().map(|s| manhattan(*s, p)).min().unwrap_or(99)
}

/// The scripted players of the determinism tests.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) enum Script {
    /// Walks to the nearest correct cell and eats it: clears levels.
    Seek,
    /// Steps to the neighbouring cell farthest from every Snark: lets
    /// the Snarks roam, chase and scramble.
    Dodge,
    /// Walks to a power-up it can reach and takes it; else to a shut
    /// gate and bumps it; else seeks as [`Script::Seek`]. In a gate box it
    /// takes the first answer showing at a gate it has not missed yet,
    /// right or wrong, and after that waits for the right one.
    Gates,
}

/// A scripted player's next move, if any. It never walks into a wall.
/// Ties go to the first candidate, so the script is deterministic; on a
/// board with no walls it moves as it did before walls.
#[cfg(test)]
pub(crate) fn scripted_move(g: &Game, script: Script) -> Option<Dir> {
    let here = g.nommer().to;
    match script {
        Script::Seek => {
            let target = nearest(g, here, |p| g.cell(p).is_some_and(|c| c.correct))
                .filter(|t| *t != here)?;
            steps_toward(g, here, target).first().copied()
        }
        Script::Gates => super::tests::gates::gates_move(g),
        Script::Dodge => {
            // Only where the Snarks stand: a Snark still to come is no
            // part of this script.
            let snarks: Vec<Pos> = g.snarks().iter().map(|s| s.motion.to).collect();
            let walls = &g.board.walls;
            [Dir::Up, Dir::Down, Dir::Left, Dir::Right]
                .into_iter()
                .filter(|d| walls.open(here, *d))
                .map(|d| (d, here.step(d)))
                .filter(|(_, p)| safety(&snarks, *p) > safety(&snarks, here))
                .max_by_key(|(_, p)| safety(&snarks, *p))
                .map(|(d, _)| d)
        }
    }
}

/// The computer player. The app asks it for an action every game step.
#[derive(Debug)]
pub struct Bot {
    rng: StdRng,
    /// Its numbers; public to the crate so a test can make it careless.
    pub(crate) tuning: Demo,
    /// Seconds until its next step in play.
    wait: f32,
    /// The phase it last saw, and seconds it has spent looking at it.
    seen: Option<Discriminant<Phase>>,
    seen_secs: f32,
    /// The cell it is stopped on before eating, if it chose to stop.
    lingering: Option<Pos>,
    /// Steps in a row it has waited without moving or eating.
    waited: u32,
}

impl Bot {
    pub fn new(seed: u64, tuning: &Demo) -> Bot {
        let mut rng = StdRng::seed_from_u64(seed ^ STREAM);
        let wait = rng.random_range(tuning.step_secs.range());
        Bot {
            rng,
            tuning: tuning.clone(),
            wait,
            seen: None,
            seen_secs: 0.0,
            lingering: None,
            waited: 0,
        }
    }

    /// What to do in the `dt` that is about to pass, if anything.
    pub fn act(&mut self, g: &Game, dt: Duration) -> Option<Action> {
        let dt = dt.as_secs_f32();
        let phase = g.phase();
        if self.seen != Some(discriminant(phase)) {
            self.seen = Some(discriminant(phase));
            self.seen_secs = 0.0;
        }
        self.seen_secs += dt;
        let read = self.seen_secs >= self.tuning.read_secs;
        match phase {
            Phase::Playing => {
                self.wait -= dt;
                if self.wait > 0.0 {
                    return None;
                }
                self.wait = self.rng.random_range(self.tuning.step_secs.range());
                self.step(g)
            }
            Phase::LevelIntro | Phase::Explaining(_) | Phase::Intermission if read => {
                Some(Action::Continue)
            }
            Phase::Paused if read => Some(Action::TogglePause),
            // A gate box it should not be in (a shut gate is a wall to
            // it): it reads the problem, then backs off with no try.
            Phase::Gate if read => Some(Action::Back),
            Phase::BonusDash => {
                self.wait -= dt;
                if self.wait > 0.0 {
                    return None;
                }
                self.wait = self.rng.random_range(self.tuning.step_secs.range());
                self.dash_step(g).map(Action::Move)
            }
            _ => None,
        }
    }

    /// One step of the bonus dash: toward the nearest power-up left, now
    /// the walls and gates are down; none left, it waits for the dash to
    /// end.
    fn dash_step(&self, g: &Game) -> Option<Dir> {
        let here = g.nommer().to;
        let items = g.power_ups();
        let target =
            nearest(g, here, |p| items.iter().any(|i| i.cell == p)).filter(|t| *t != here)?;
        steps_toward(g, here, target).first().copied()
    }

    /// One step of play: flee a Snark, eat, or head for a right answer.
    fn step(&mut self, g: &Game) -> Option<Action> {
        let action = self.choose(g);
        match action {
            Some(_) => self.waited = 0,
            None => {
                self.waited += 1;
                if self.waited >= self.tuning.stuck_steps {
                    self.waited = 0;
                    return self.wander(g).map(Action::Move);
                }
            }
        }
        action
    }

    fn choose(&mut self, g: &Game) -> Option<Action> {
        let here = g.nommer().to;
        let snarks = snark_cells(g);
        let radius = self.tuning.dodge_radius as i32;
        let near = |p: Pos| safety(&snarks, p) <= radius;
        let dodging = self.rng.random_bool(self.tuning.dodge_chance);

        // Too close to a Snark: step away if a neighbour is safer.
        if dodging && near(here) {
            self.lingering = None;
            if let Some(d) = self.safest_step(g, here, &snarks) {
                return Some(Action::Move(d));
            }
        }

        // Eat a right answer, after a moment's thought now and then; and
        // once in a while a wrong one.
        let live = g.cell(here).filter(|_| !g.marked(here));
        if let Some(cell) = live {
            if cell.correct {
                if self.lingering != Some(here) && self.rng.random_bool(self.tuning.linger_chance) {
                    self.lingering = Some(here);
                    self.wait = self.rng.random_range(self.tuning.linger_secs.range());
                    return None;
                }
                self.lingering = None;
                return Some(Action::Eat);
            }
            if self.lingering != Some(here) {
                // Each wrong cell stepped onto gets one roll.
                self.lingering = Some(here);
                if self.rng.random_bool(self.tuning.wrong_eat_chance) {
                    return Some(Action::Eat);
                }
            }
        }

        // Head for the nearest right answer, round the walls, by a step
        // that keeps clear of the Snarks when one does.
        let target = nearest(g, here, |p| {
            g.cell(p).is_some_and(|c| c.correct) && !g.marked(p)
        })
        .filter(|t| *t != here);
        let Some(target) = target else {
            return self.wander(g).map(Action::Move);
        };
        let steps = steps_toward(g, here, target);
        let safe = |d: &Dir| {
            let p = here.step(*d);
            !snarks.contains(&p) && !(dodging && near(p))
        };
        // When every way on is near a Snark, it waits for it to pass.
        steps.into_iter().find(safe).map(Action::Move)
    }

    /// The open neighbouring cell farthest from every Snark, if it is
    /// farther than `here`; the first such on a tie.
    fn safest_step(&self, g: &Game, here: Pos, snarks: &[Pos]) -> Option<Dir> {
        let mut best: Option<(Dir, i32)> = None;
        for d in DIRS {
            if !g.board.walls.open(here, d) {
                continue;
            }
            let s = safety(snarks, here.step(d));
            if s > safety(snarks, here) && best.is_none_or(|(_, b)| s > b) {
                best = Some((d, s));
            }
        }
        best.map(|(d, _)| d)
    }

    /// A random open step, off any Snark's cell when there is a choice.
    fn wander(&mut self, g: &Game) -> Option<Dir> {
        let here = g.nommer().to;
        let snarks = snark_cells(g);
        let open: Vec<Dir> = DIRS
            .into_iter()
            .filter(|d| g.board.walls.open(here, *d))
            .collect();
        let clear: Vec<Dir> = open
            .iter()
            .copied()
            .filter(|d| !snarks.contains(&here.step(*d)))
            .collect();
        let pool = if clear.is_empty() { &open } else { &clear };
        self.lingering = None;
        pool.choose(&mut self.rng).copied()
    }
}

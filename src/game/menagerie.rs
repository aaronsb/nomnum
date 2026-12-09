//! The Meet the Snarks screen's board: every creature in the game on an
//! empty board, with a magnifying glass the player moves over them.
//!
//! The Snarks walk with their own movement code ([`Snark::step`]) on a
//! pen of the board's top rows with no walls, kept gentle so none ever
//! leaves: a Drifter turns round at the edge where it would leave, the
//! others never run out of steps (so never head off), and a step onto
//! another creature is waited out. Below the pen, a shelf row holds one
//! of each power-up. The Helper's friend wanders the pen at its own pace
//! and the Reviver floats across the whole board now and then. Anything
//! under the glass holds still, so the player can study it; nothing here
//! harms anything.

use std::time::Duration;

use nomnum_tuning::Tuning;
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use rand::{RngExt, SeedableRng};

use super::snark::{DIRS, Snark, Surroundings};
use super::walls::Walls;
use super::{
    Ability, Dir, Extras, Footstep, HelperView, Motion, Pos, PowerUp, PowerUpView, ReviverView,
    SnarkKind, SnarkView,
};

/// The level whose pace the Snarks walk at.
pub const PACE_LEVEL: u32 = 1;

/// The number on the shelf Helper's badge and on its friend.
pub const HELPER_BADGE: u32 = 3;

/// Seconds the Reviver keeps away between crossings, and before its first.
const REVIVER_GAP: std::ops::Range<f32> = 3.0..6.0;
const REVIVER_FIRST: f32 = 1.5;

/// A Snark living in the pen: its kind, the extra it wears if any, its
/// first cell and the way it first faces.
struct Resident(SnarkKind, Option<Ability>, (i32, i32), Dir);

/// Who lives in the pen: each Snark kind plain, then one of each extra,
/// each on a kind that can take it.
const RESIDENTS: [Resident; 8] = [
    Resident(SnarkKind::Drifter, None, (0, 0), Dir::Right),
    Resident(SnarkKind::Hopper, None, (2, 1), Dir::Left),
    Resident(SnarkKind::Stalker, None, (5, 3), Dir::Left),
    Resident(SnarkKind::Scrambler, None, (1, 3), Dir::Up),
    Resident(
        SnarkKind::Scrambler,
        Some(Ability::Jumper),
        (4, 1),
        Dir::Left,
    ),
    Resident(SnarkKind::Hopper, Some(Ability::Chaser), (3, 3), Dir::Up),
    Resident(
        SnarkKind::Drifter,
        Some(Ability::Scrambling),
        (5, 2),
        Dir::Up,
    ),
    Resident(
        SnarkKind::Stalker,
        Some(Ability::Wanderer),
        (0, 2),
        Dir::Right,
    ),
];

/// The friend's first cell.
const FRIEND_HOME: (i32, i32) = (3, 0);

/// What the glass can show: a Snark kind, a Snark wearing an extra
/// ability (its badge is the thing to read about), the Reviver, a
/// power-up or the Helper's friend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Specimen {
    Snark(SnarkKind),
    Ability(Ability),
    Reviver,
    PowerUp(PowerUp),
    Friend,
}

/// The Helper's friend, wandering.
#[derive(Clone, Debug)]
struct Friend {
    pos: Pos,
    motion: Motion,
    elapsed: f32,
    frame: u8,
}

/// The Reviver, floating across in a straight line.
#[derive(Clone, Copy, Debug)]
struct Float {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
}

/// The creatures, the shelf and the glass.
pub struct Menagerie {
    tuning: Tuning,
    rng: StdRng,
    /// The whole board, in cells.
    w: i32,
    h: i32,
    /// The pen the walkers keep to: every row but the shelf, no walls.
    pen: Walls,
    snarks: Vec<Snark>,
    friend: Friend,
    shelf: Vec<PowerUpView>,
    reviver: Option<Float>,
    /// Seconds until the next Reviver, while none floats.
    reviver_wait: f32,
    glass: Motion,
    glass_secs: f32,
    /// The steps taken since they were last taken, for their sounds: the
    /// same [`Footstep`]s the game notes, so the same sounds play.
    footsteps: Vec<Footstep>,
}

impl Menagerie {
    /// Every creature in its place on a `w × h` board (at least 6×5),
    /// the glass on the plain Hopper.
    pub fn new(w: u16, h: u16, tuning: &Tuning, seed: u64) -> Menagerie {
        let (w, h) = (i32::from(w.max(6)), i32::from(h.max(5)));
        let mut rng = StdRng::seed_from_u64(seed);
        let base = tuning.step_secs(PACE_LEVEL);
        let snarks = RESIDENTS
            .iter()
            .map(|&Resident(kind, extra, (x, y), heading)| {
                let s = Snark::hatch(kind, Pos { x, y }, heading, base, tuning, &mut rng);
                s.with_extras(extra.map_or(Extras::NONE, |a| Extras::NONE.with(a)))
            })
            .collect();
        let shelf = PowerUp::ALL
            .iter()
            .enumerate()
            .map(|(x, &kind)| PowerUpView {
                cell: Pos {
                    x: x as i32,
                    y: h - 1,
                },
                kind,
                badge: (kind == PowerUp::Helper).then_some(HELPER_BADGE),
            })
            .collect();
        let home = Pos {
            x: FRIEND_HOME.0,
            y: FRIEND_HOME.1,
        };
        let start = Pos { x: 2, y: 1 };
        Menagerie {
            tuning: tuning.clone(),
            rng,
            w,
            h,
            pen: Walls::none(w, h - 1),
            snarks,
            friend: Friend {
                pos: home,
                motion: still(home),
                elapsed: 0.0,
                frame: 0,
            },
            shelf,
            reviver: None,
            reviver_wait: REVIVER_FIRST,
            glass: still(start),
            glass_secs: 0.0,
            footsteps: Vec::new(),
        }
    }

    /// The kind of Snark that wears `ability` on this board.
    pub fn wearer(ability: Ability) -> SnarkKind {
        RESIDENTS
            .iter()
            .find(|r| r.1 == Some(ability))
            .map_or(SnarkKind::Drifter, |r| r.0)
    }

    /// The cell under the glass's centre (or the one it is sliding to).
    pub fn glass(&self) -> Pos {
        self.glass.to
    }

    /// Where the glass is, for drawing: it slides between cells as the
    /// Nommer does.
    pub fn glass_motion(&self) -> Motion {
        self.glass
    }

    /// Moves the glass one cell, stopping at the board's edge.
    pub fn move_glass(&mut self, dir: Dir) {
        let to = self.glass.to.step(dir);
        if !(0..self.w).contains(&to.x) || !(0..self.h).contains(&to.y) {
            return;
        }
        self.glass = Motion {
            from: self.glass.to,
            to,
            progress: 0.0,
        };
        self.glass_secs = 0.0;
    }

    /// What the glass shows: the Reviver while it floats over the cell,
    /// else a Snark (a badged one as its ability) or the friend standing
    /// on it, else the power-up on the shelf there. `None` for an empty
    /// cell.
    pub fn under_glass(&self) -> Option<Specimen> {
        let at = self.glass.to;
        if let Some(r) = self.reviver
            && (r.x.round() as i32, r.y.round() as i32) == (at.x, at.y)
        {
            return Some(Specimen::Reviver);
        }
        if let Some(s) = self.snarks.iter().find(|s| s.pos == at) {
            return Some(match s.extras.badge() {
                Some(a) => Specimen::Ability(a),
                None => Specimen::Snark(s.kind),
            });
        }
        if self.friend.pos == at {
            return Some(Specimen::Friend);
        }
        self.shelf
            .iter()
            .find(|p| p.cell == at)
            .map(|p| Specimen::PowerUp(p.kind))
    }

    /// Advances everything by `dt`.
    pub fn tick(&mut self, dt: Duration) {
        let dt = dt.as_secs_f32();
        self.glass_secs += dt;
        let slide = self.tuning.timings.nommer_move_secs;
        self.glass.progress = if slide > 0.0 {
            (self.glass_secs / slide).min(1.0)
        } else {
            1.0
        };
        for i in 0..self.snarks.len() {
            self.tick_snark(i, dt);
        }
        self.tick_friend(dt);
        self.tick_reviver(dt);
    }

    /// The steps the creatures took since the last call, oldest first.
    pub fn take_footsteps(&mut self) -> Vec<Footstep> {
        std::mem::take(&mut self.footsteps)
    }

    pub fn snarks(&self) -> Vec<SnarkView> {
        self.snarks.iter().map(Snark::view).collect()
    }

    /// The Helper's friend, wearing the shelf Helper's badge.
    pub fn helpers(&self) -> Vec<HelperView> {
        vec![HelperView {
            motion: self.friend.motion,
            frame: self.friend.frame,
            left: HELPER_BADGE,
        }]
    }

    pub fn power_ups(&self) -> Vec<PowerUpView> {
        self.shelf.clone()
    }

    pub fn reviver(&self) -> Option<ReviverView> {
        self.reviver.map(|r| ReviverView { x: r.x, y: r.y })
    }

    /// The cells every walker stands on (or is stepping into), but the
    /// Snark `except`, if any.
    fn taken(&self, except: Option<usize>) -> Vec<Pos> {
        let mut cells: Vec<Pos> = self
            .snarks
            .iter()
            .enumerate()
            .filter(|(j, _)| Some(*j) != except)
            .map(|(_, s)| s.pos)
            .collect();
        if except.is_some() {
            cells.push(self.friend.pos);
        }
        cells
    }

    /// One Snark's clock, as the game runs it, except that it holds still
    /// under the glass once it has arrived.
    fn tick_snark(&mut self, i: usize, dt: f32) {
        let glass = self.glass.to;
        let s = &mut self.snarks[i];
        s.elapsed += dt;
        if s.pos == glass {
            s.elapsed = s.elapsed.min(s.step_secs);
        } else if s.elapsed >= s.step_secs {
            s.elapsed -= s.step_secs;
            let left = s.pos;
            self.step_snark(i);
            self.note_footstep(i, left);
        }
        let s = &mut self.snarks[i];
        s.motion.progress = (s.elapsed / s.step_secs).min(1.0);
    }

    /// Notes the sound of Snark `i`'s step, as the game does: a crouch, a
    /// leap, or a step onto another cell from `left`; a step not taken
    /// makes none.
    fn note_footstep(&mut self, i: usize, left: Pos) {
        let s = &self.snarks[i];
        let step = if s.crouch.is_some() {
            Some(Footstep::Crouch)
        } else if s.leapt_over().is_some() {
            Some(Footstep::Leap)
        } else {
            (s.pos != left).then_some(Footstep::Snark(s.kind))
        };
        self.footsteps.extend(step);
    }

    /// One step of Snark `i` by its own code, chasing the glass where it
    /// chases. A step off the pen or onto another creature is not taken:
    /// a Drifter turns round and tries the other way, any other waits.
    fn step_snark(&mut self, i: usize) {
        let others = self.taken(Some(i));
        // Chasers come for the glass, or the pen cell over the shelf it
        // looks at.
        let target = Pos {
            x: self.glass.to.x,
            y: self.glass.to.y.min(self.h - 2),
        };
        let around = Surroundings {
            walls: &self.pen,
            nommer: target,
            others: &others,
            tuning: &self.tuning,
        };
        let s = &mut self.snarks[i];
        if s.kind != SnarkKind::Drifter {
            // Never out of steps, so never on its way off the board.
            s.moves_left = s.moves_left.max(1000);
        }
        let before = s.clone();
        let ok = |s: &Snark| around.walls.in_bounds(s.pos) && !others.contains(&s.pos);
        s.step(&around, &mut self.rng);
        if ok(s) {
            return;
        }
        *s = before.clone();
        if s.kind == SnarkKind::Drifter && s.crouch.is_none() {
            s.turn_around();
            s.step(&around, &mut self.rng);
            if ok(s) {
                return;
            }
            *s = before;
            s.turn_around();
        }
        s.motion = still(s.pos);
    }

    /// The friend steps to a random free neighbour in the pen, not back
    /// where it came from if it can help it, at the Helper's pace; it too
    /// holds still under the glass.
    fn tick_friend(&mut self, dt: f32) {
        let step = self.tuning.power_ups.helper_step_secs;
        let glass = self.glass.to;
        let taken = self.taken(None);
        let f = &mut self.friend;
        f.elapsed += dt;
        if f.pos == glass {
            f.elapsed = f.elapsed.min(step);
        } else if f.elapsed >= step {
            f.elapsed -= step;
            let free: Vec<Pos> = DIRS
                .iter()
                .filter(|d| self.pen.open(f.pos, **d))
                .map(|d| f.pos.step(*d))
                .filter(|p| !taken.contains(p))
                .collect();
            let fresh: Vec<Pos> = free
                .iter()
                .copied()
                .filter(|p| *p != f.motion.from)
                .collect();
            let pool = if fresh.is_empty() { &free } else { &fresh };
            match pool.choose(&mut self.rng) {
                Some(&to) => {
                    f.motion = Motion {
                        from: f.pos,
                        to,
                        progress: 0.0,
                    };
                    f.pos = to;
                    f.frame ^= 1;
                    self.footsteps.push(Footstep::Friend);
                }
                None => f.motion = still(f.pos),
            }
        }
        f.motion.progress = if step > 0.0 {
            (f.elapsed / step).min(1.0)
        } else {
            1.0
        };
    }

    /// The Reviver floats across from one side, a cell off the board, to
    /// a random row on the other, at its speed in the game; then a pause.
    fn tick_reviver(&mut self, dt: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        if let Some(r) = &mut self.reviver {
            let speed = self.tuning.reviver.cells_per_sec;
            r.x += r.dx * speed * dt;
            r.y += r.dy * speed * dt;
            if r.x < -1.0 || r.x > w || r.y < -1.0 || r.y > h {
                self.reviver = None;
                self.reviver_wait = self.rng.random_range(REVIVER_GAP);
            }
            return;
        }
        self.reviver_wait -= dt;
        if self.reviver_wait > 0.0 {
            return;
        }
        let rows = 0..self.h;
        let (y0, y1) = (
            self.rng.random_range(rows.clone()) as f32,
            self.rng.random_range(rows) as f32,
        );
        let (x0, x1) = if self.rng.random_bool(0.5) {
            (-1.0, w)
        } else {
            (w, -1.0)
        };
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len = dx.hypot(dy);
        self.footsteps.push(Footstep::Reviver);
        self.reviver = Some(Float {
            x: x0,
            y: y0,
            dx: dx / len,
            dy: dy / len,
        });
    }
}

fn still(p: Pos) -> Motion {
    Motion {
        from: p,
        to: p,
        progress: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: Duration = Duration::from_nanos(1_000_000_000 / 60);

    fn field(seed: u64) -> Menagerie {
        Menagerie::new(6, 5, &Tuning::default(), seed)
    }

    fn run(m: &mut Menagerie, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            m.tick(TICK);
        }
    }

    fn on_board(m: &Menagerie, p: Pos) -> bool {
        (0..m.w).contains(&p.x) && (0..m.h).contains(&p.y)
    }

    /// The glass moves a cell a key and stops at every edge.
    #[test]
    fn the_glass_moves_and_stays_on_the_board() {
        let mut m = field(1);
        assert_eq!(m.glass(), Pos { x: 2, y: 1 });
        m.move_glass(Dir::Right);
        assert_eq!(m.glass(), Pos { x: 3, y: 1 });
        for _ in 0..10 {
            m.move_glass(Dir::Up);
            m.move_glass(Dir::Left);
        }
        assert_eq!(m.glass(), Pos { x: 0, y: 0 });
        for _ in 0..10 {
            m.move_glass(Dir::Down);
            m.move_glass(Dir::Right);
        }
        assert_eq!(m.glass(), Pos { x: 5, y: 4 });
        // It slides there, as the Nommer does.
        m.move_glass(Dir::Left);
        assert!(m.glass_motion().progress < 1.0);
        run(&mut m, 0.2);
        assert_eq!(m.glass_motion().progress, 1.0);
    }

    /// Every Snark kind is there plain, every extra once, each kind
    /// wearing only an extra it can take; every power-up sits on the
    /// shelf, the Helper with its badge.
    #[test]
    fn every_creature_and_power_up_is_on_show() {
        let m = field(2);
        let views = m.snarks();
        for kind in SnarkKind::ALL {
            assert!(
                views.iter().any(|s| s.kind == kind && s.extras.is_empty()),
                "{kind:?}"
            );
        }
        for a in Ability::ALL {
            let worn: Vec<&SnarkView> = views.iter().filter(|s| s.extras.has(a)).collect();
            assert_eq!(worn.len(), 1, "{a:?}");
            assert!(worn[0].kind.takes(a), "{a:?}");
        }
        let shelf = m.power_ups();
        assert_eq!(
            shelf.iter().map(|p| p.kind).collect::<Vec<_>>(),
            PowerUp::ALL
        );
        for p in &shelf {
            assert_eq!(p.cell.y, 4);
            assert_eq!(p.badge.is_some(), p.kind == PowerUp::Helper, "{p:?}");
        }
    }

    /// Over minutes of walking, on many seeds, every Snark and the friend
    /// stay in the pen, never two on one cell, and the Reviver comes and
    /// goes; every creature moves.
    #[test]
    fn the_creatures_stay_on_the_board() {
        for seed in 0..6 {
            let mut m = field(seed);
            // Park the glass on the empty end of the shelf.
            for _ in 0..6 {
                m.move_glass(Dir::Down);
                m.move_glass(Dir::Right);
            }
            let start: Vec<Pos> = m.snarks.iter().map(|s| s.pos).collect();
            let mut moved = vec![false; start.len()];
            let mut revived = false;
            let mut leapt = false;
            for _ in 0..(180 * 60) {
                m.tick(TICK);
                let cells = m.taken(None);
                for (i, s) in m.snarks.iter().enumerate() {
                    assert!(m.pen.in_bounds(s.pos), "seed {seed}: {:?}", s.view());
                    assert!(on_board(&m, s.motion.from), "seed {seed}");
                    moved[i] |= s.pos != start[i];
                    leapt |= s.leapt_over().is_some();
                }
                assert!(m.pen.in_bounds(m.friend.pos));
                let mut sorted = cells.clone();
                sorted.push(m.friend.pos);
                sorted.sort_by_key(|p| (p.y, p.x));
                sorted.dedup();
                assert_eq!(sorted.len(), cells.len() + 1, "seed {seed}: two on a cell");
                revived |= m.reviver.is_some();
            }
            assert!(moved.iter().all(|m| *m), "seed {seed}: {moved:?}");
            assert!(revived, "seed {seed}: no Reviver");
            assert!(leapt, "seed {seed}: the Jumper never leapt");
        }
    }

    /// The creatures make the game's own step sounds: over a few minutes
    /// every kind of step is noted, each taken once, and every Snark's
    /// step in the pen is a step it took.
    #[test]
    fn the_creatures_note_their_steps() {
        let mut m = field(4);
        for _ in 0..6 {
            m.move_glass(Dir::Down);
            m.move_glass(Dir::Right);
        }
        let mut heard: Vec<Footstep> = vec![];
        for _ in 0..(180 * 60) {
            m.tick(TICK);
            heard.extend(m.take_footsteps());
        }
        assert!(m.take_footsteps().is_empty(), "taken steps stay taken");
        let mut want = vec![
            Footstep::Snark(SnarkKind::Drifter),
            Footstep::Snark(SnarkKind::Hopper),
            Footstep::Snark(SnarkKind::Stalker),
            Footstep::Snark(SnarkKind::Scrambler),
            Footstep::Crouch,
            Footstep::Leap,
            Footstep::Friend,
            Footstep::Reviver,
        ];
        want.retain(|w| !heard.contains(w));
        assert!(want.is_empty(), "never heard {want:?}");
        // A creature held still under the glass makes no sound.
        m.glass = still(m.friend.pos);
        m.take_footsteps();
        for _ in 0..(3 * 60) {
            m.tick(TICK);
            assert!(!m.take_footsteps().contains(&Footstep::Friend));
        }
    }

    /// The glass shows what stands under it, and that holds still there.
    #[test]
    fn the_glass_shows_what_is_under_it() {
        let mut m = field(3);
        // The glass starts on the plain Hopper.
        assert_eq!(m.under_glass(), Some(Specimen::Snark(SnarkKind::Hopper)));
        run(&mut m, 10.0);
        assert_eq!(m.under_glass(), Some(Specimen::Snark(SnarkKind::Hopper)));
        // Each Snark and the friend, wherever they have walked to.
        for i in 0..m.snarks.len() {
            let want = match m.snarks[i].extras.badge() {
                Some(a) => Specimen::Ability(a),
                None => Specimen::Snark(m.snarks[i].kind),
            };
            m.glass = still(m.snarks[i].pos);
            assert_eq!(m.under_glass(), Some(want));
        }
        m.glass = still(m.friend.pos);
        assert_eq!(m.under_glass(), Some(Specimen::Friend));
        // Each power-up on the shelf, and nothing at its empty end.
        for (x, kind) in PowerUp::ALL.into_iter().enumerate() {
            m.glass = still(Pos { x: x as i32, y: 4 });
            assert_eq!(m.under_glass(), Some(Specimen::PowerUp(kind)));
        }
        m.glass = still(Pos { x: 5, y: 4 });
        assert_eq!(m.under_glass(), None);
        // The Reviver, while it floats over the cell, over anything else.
        m.reviver = Some(Float {
            x: 0.8,
            y: 3.7,
            dx: 1.0,
            dy: 0.0,
        });
        m.glass = still(Pos { x: 1, y: 4 });
        assert_eq!(m.under_glass(), Some(Specimen::Reviver));
        m.glass = still(Pos { x: 2, y: 4 });
        assert_eq!(m.under_glass(), Some(Specimen::PowerUp(PowerUp::Peek)));
    }
}

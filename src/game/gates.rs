//! Gates, pockets and power-ups: how a level's gates are dealt, and the
//! state each gate, power-up and effect keeps.
//!
//! A gate is a wall edge that holds a problem. From `gates.from_level`
//! a level deals its pockets first: a cell or two holding wrong numbers
//! only, away from the Nommer's starting cell, closed off by walls but
//! for one gate, with a power-up inside. Then shortcut gates, each on an
//! open edge between two cells the Nommer can reach anyway. Everything
//! is dealt so that every cell outside the pockets stays reachable from
//! the centre with every gate shut, so a level can always be cleared
//! without opening one; and since a pocket holds no right answer, no
//! right answer is ever behind a gate.
//!
//! The layout (pockets, gates, their first problems, the power-ups and
//! a Helper's badge) draws from the gate stream; the order a gate box
//! shows its answers in and each harder problem after a wrong try draw
//! from the gate play stream. Neither is touched on a level below
//! `gates.from_level`, so those levels play exactly as before gates.

use nomnum_builders::{GateProblem, gate_problem, pick_weighted};
use nomnum_tuning::{PowerUp, Tuning};
use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::{IndexedRandom, SliceRandom};

use super::board::Board;
use super::snark::DIRS;
use super::walls::Edge;
use super::{Dir, Game, GameEvent, Motion, Phase, Pos, centre};

/// Mixed into the game seed for the gate stream: where gates, pockets and
/// power-ups go.
pub(crate) const GATE_STREAM: u64 = 0x6761_7465_735f_7267;
/// Mixed into the game seed for the gate play stream: the answers' order
/// in a gate box, and the problems that follow wrong tries.
pub(crate) const GATE_PLAY_STREAM: u64 = 0x6761_7465_5f70_6c79;

/// Whether a gate is shut, open or sealed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GateState {
    /// Shut, with a problem to answer: bump it to open the gate box.
    Closed,
    /// Answered right: an open edge for the rest of the level.
    Open,
    /// Answered wrong too often: a wall for the rest of the level.
    Sealed,
}

/// One gate.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gate {
    pub edge: Edge,
    pub state: GateState,
    /// Wrong tries so far; each moves the problem up the ladder.
    pub wrong: u32,
    pub problem: GateProblem,
}

/// A power-up waiting in a pocket cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub cell: Pos,
    pub kind: PowerUp,
    /// A Helper's badge: how many right answers its friend eats.
    pub badge: Option<u32>,
}

/// The gate box: which gate, its answers in the order shown, and how
/// long it has been up.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GateBox {
    pub gate: usize,
    pub order: Vec<i64>,
    pub secs: f32,
}

impl GateBox {
    /// The answer a press of Enter takes after `secs`: the one showing,
    /// except that within `grace` seconds of an answer first showing
    /// (never the very first) it is the one before, the one the player
    /// most likely saw when they pressed.
    pub(crate) fn taken(&self, cycle: f32, grace: f32) -> i64 {
        let step = (self.secs / cycle) as usize;
        let since = self.secs - step as f32 * cycle;
        let step = if step > 0 && since < grace {
            step - 1
        } else {
            step
        };
        self.order[step % self.order.len().max(1)]
    }

    /// The index into `order` of the answer showing after `secs`, each
    /// showing for `cycle` seconds, round and round.
    pub(crate) fn showing(&self, cycle: f32) -> usize {
        ((self.secs / cycle) as usize) % self.order.len().max(1)
    }
}

/// The power-ups' effects in play.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Effects {
    /// Seconds the Snarks stay frozen.
    pub freeze_secs: f32,
    /// Seconds the right answers in reach stay marked.
    pub peek_secs: f32,
    /// The next catch costs no life.
    pub shield: bool,
}

impl Effects {
    pub(crate) fn tick(&mut self, dt: f32) {
        self.freeze_secs = (self.freeze_secs - dt).max(0.0);
        self.peek_secs = (self.peek_secs - dt).max(0.0);
    }

    pub(crate) fn any(&self) -> bool {
        *self != Effects::default()
    }
}

/// The friendly Snark a Helper brings: it walks to the nearest right
/// answer round the walls, eats it for no points, and after `left` of
/// them leaves by the nearest way off the board. It harms no one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Helper {
    pub pos: Pos,
    pub motion: Motion,
    pub elapsed: f32,
    pub frame: u8,
    /// Right answers still to eat.
    pub left: u32,
    /// Stepped off the board; gone when that step ends.
    pub leaving: bool,
}

/// The gates and power-ups for a fresh `board` at `level`, whose walls
/// are dealt already: pockets first, each closed by walls and one gate
/// with a power-up inside, then shortcut gates. Puts the new walls and
/// the shut gates on the board. Every cell outside the pockets stays
/// reachable from `main` (the Nommer's starting cell) with every gate
/// shut; a pocket or gate that would break that is skipped.
pub(crate) fn deal(
    board: &mut Board,
    main: Pos,
    level: u32,
    tuning: &Tuning,
    rng: &mut StdRng,
) -> (Vec<Gate>, Vec<Item>) {
    let (w, h) = (board.w, board.h);
    let cells = (w * h) as usize;
    let mut gates = Vec::new();
    let mut items = Vec::new();
    let mut pocket = vec![false; cells];
    let index = |p: Pos| (p.y * w + p.x) as usize;
    let first_problem =
        |rng: &mut StdRng| gate_problem(0, tuning.gate_choices(0), &tuning.gates.ladder, rng);

    // Pockets, in the corners and dead ends first: the fewer open sides
    // a cell has, the fewer walls its pocket needs.
    let wrong_cells: Vec<bool> = all_cells(w, h)
        .map(|p| board.get(p).is_some_and(|s| !s.cell.correct))
        .collect();
    let wrong = |p: Pos| wrong_cells[index(p)];
    let mut seeds: Vec<Pos> = all_cells(w, h)
        .filter(|p| *p != main && wrong(*p))
        .collect();
    seeds.shuffle(rng);
    seeds.sort_by_key(|p| open_sides(board, *p));
    let wanted = tuning.pocket_count(level, cells);
    for seed in seeds {
        if items.len() >= wanted {
            break;
        }
        let near_pocket = |p: Pos| {
            pocket[index(p)]
                || DIRS
                    .iter()
                    .any(|d| board.in_bounds(p.step(*d)) && pocket[index(p.step(*d))])
        };
        if near_pocket(seed) {
            continue;
        }
        // Grow it through open sides to the cells it draws.
        let size = rng.random_range(tuning.gates.pocket_cells.range()) as usize;
        let mut cells_in = vec![seed];
        while cells_in.len() < size {
            let grow: Vec<Pos> = cells_in
                .iter()
                .flat_map(|c| DIRS.map(|d| (*c, d)))
                .filter(|(c, d)| board.walls.open(*c, *d))
                .map(|(c, d)| c.step(d))
                .filter(|q| *q != main && wrong(*q) && !cells_in.contains(q) && !near_pocket(*q))
                .collect();
            let Some(&q) = grow.choose(rng) else { break };
            cells_in.push(q);
        }
        // Its open sides to the rest of the board: one becomes the gate,
        // the others walls.
        let sides: Vec<(Pos, Dir)> = cells_in
            .iter()
            .flat_map(|c| DIRS.map(|d| (*c, d)))
            .filter(|(c, d)| board.walls.open(*c, *d) && !cells_in.contains(&c.step(*d)))
            .collect();
        let Some(&(gc, gd)) = sides.choose(rng) else {
            continue;
        };
        for &(c, d) in &sides {
            if (c, d) != (gc, gd) {
                board.walls.add(c, d);
            }
        }
        board.walls.set_shut(Edge::of(gc, gd), true);
        for c in &cells_in {
            pocket[index(*c)] = true;
        }
        if !main_part_whole(board, main, &pocket) {
            for &(c, d) in &sides {
                board.walls.remove(c, d);
            }
            board.walls.set_shut(Edge::of(gc, gd), false);
            for c in &cells_in {
                pocket[index(*c)] = false;
            }
            continue;
        }
        let cell = *cells_in.choose(rng).unwrap_or(&seed);
        let kind = pick_weighted(&tuning.power_ups.weights, rng).unwrap_or(PowerUp::Heart);
        let badge = (kind == PowerUp::Helper)
            .then(|| pick_weighted(tuning.helper_primes(level), rng).unwrap_or(2));
        items.push(Item { cell, kind, badge });
        gates.push(Gate {
            edge: Edge::of(gc, gd),
            state: GateState::Closed,
            wrong: 0,
            problem: first_problem(rng),
        });
    }

    // Shortcut gates: open edges between two cells of the main part,
    // clear of every pocket, that leave the main part whole when shut.
    let mut edges: Vec<Edge> = board
        .walls
        .inner_edges()
        .into_iter()
        .filter(|e| {
            let (a, b) = (e.cell, e.cell.step(e.side));
            !board.walls.blocked(a, e.side) && !pocket[index(a)] && !pocket[index(b)]
        })
        .collect();
    edges.shuffle(rng);
    let wanted = tuning.shortcut_count(level, cells);
    let mut shortcuts = 0;
    for e in edges {
        if shortcuts >= wanted {
            break;
        }
        board.walls.set_shut(e, true);
        if main_part_whole(board, main, &pocket) {
            shortcuts += 1;
            gates.push(Gate {
                edge: e,
                state: GateState::Closed,
                wrong: 0,
                problem: first_problem(rng),
            });
        } else {
            board.walls.set_shut(e, false);
        }
    }
    board.walls.find_cut_off(main);
    (gates, items)
}

fn all_cells(w: i32, h: i32) -> impl Iterator<Item = Pos> {
    (0..h).flat_map(move |y| (0..w).map(move |x| Pos { x, y }))
}

/// How many of `p`'s sides open onto another cell.
fn open_sides(board: &Board, p: Pos) -> usize {
    DIRS.iter().filter(|d| board.walls.open(p, **d)).count()
}

/// Whether every cell outside the pockets is reachable from `main`, and
/// no pocket cell is, with every gate shut.
fn main_part_whole(board: &Board, main: Pos, pocket: &[bool]) -> bool {
    board
        .walls
        .distances(main)
        .iter()
        .zip(pocket)
        .all(|(d, in_pocket)| d.is_some() != *in_pocket)
}

impl Game {
    /// The Nommer bumped shut gate `i`: up comes its box, the answers in
    /// a fresh order.
    pub(super) fn knock(&mut self, i: usize) {
        let mut order = self.gates[i].problem.choices.clone();
        order.shuffle(&mut self.gate_play);
        self.gate_box = Some(GateBox {
            gate: i,
            order,
            secs: 0.0,
        });
        self.phase = Phase::Gate;
        self.events.push(GameEvent::GateKnock);
    }

    /// Enter in the gate box, once it has been up for `gates.input_guard_secs`
    /// (a press before that is ignored): the answer the player was looking
    /// at is taken ([`GateBox::taken`]). Right, and the gate opens for the
    /// rest of the level. Wrong, and a box says why; the gate's next
    /// problem is a step up the ladder with more answers to cycle through,
    /// or after the last try it seals. No life is lost.
    pub(super) fn answer_gate(&mut self) {
        let g = &self.cfg.tuning.gates;
        let Some(b) = &self.gate_box else {
            self.phase = Phase::Playing;
            return;
        };
        if b.secs < g.input_guard_secs {
            return;
        }
        let picked = b.taken(g.cycle_secs, g.answer_grace_secs);
        let b = self.gate_box.take().expect("the box was up");
        let tuning = &self.cfg.tuning;
        let gate = &mut self.gates[b.gate];
        if picked == gate.problem.answer {
            gate.state = GateState::Open;
            self.board.walls.set_shut(gate.edge, false);
            self.board.walls.find_cut_off(centre(&self.board));
            self.events.push(GameEvent::GateOpened);
            self.phase = Phase::Playing;
            return;
        }
        let why = gate.problem.explain(picked);
        gate.wrong += 1;
        let left = tuning.gates.tries.saturating_sub(gate.wrong);
        let text = if left == 0 {
            gate.state = GateState::Sealed;
            self.events.push(GameEvent::GateSealed);
            format!("{why} The gate is sealed for this level.")
        } else {
            gate.problem = gate_problem(
                gate.wrong,
                tuning.gate_choices(gate.wrong),
                &tuning.gates.ladder,
                &mut self.gate_play,
            );
            self.events.push(GameEvent::GateMissed);
            let tries = if left == 1 { "try" } else { "tries" };
            format!("{why} The gate's next problem is harder. {left} {tries} left.")
        };
        self.open_box(text);
    }
}

#[cfg(test)]
impl Game {
    /// Continue as a player who has read the box: in an explanation box
    /// the frames pass until its input guard is over (nothing else moves
    /// there), then the key goes in. In any other phase it is just the key.
    pub(crate) fn carry_on(&mut self) {
        if matches!(self.phase, Phase::Explaining(_)) {
            let guard = self.cfg.tuning.timings.box_guard_secs;
            while self.phase_secs < guard {
                self.tick(std::time::Duration::from_secs_f32(1.0 / 60.0));
            }
        }
        self.handle(crate::game::Action::Continue);
    }

    /// Knocks the first gate, if the board has one: for the app's tests,
    /// which cannot reach the gates themselves.
    pub(crate) fn knock_first_gate(&mut self) -> bool {
        if self.gates.is_empty() {
            return false;
        }
        self.knock(0);
        true
    }

    /// Clears the board into the bonus dash, if a power-up is left: for
    /// the app's tests.
    pub(crate) fn start_dash(&mut self) -> bool {
        if self.items.is_empty() {
            return false;
        }
        self.board_cleared();
        true
    }
}

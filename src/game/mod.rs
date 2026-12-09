//! Game rules and state. Pure logic: no terminal, rendering or audio code.
//!
//! The public items in this file are the contract that `gfx`, `ui` and
//! `app` code against. Keep their names and signatures; add private
//! submodules and fields freely.

#![allow(dead_code)]

mod board;
mod gates;
mod hatch;
mod hints;
mod reviver;
mod rules;
mod snark;
#[cfg(test)]
mod tests;
mod walls;

use std::time::Duration;

use nomnum_builders::gate_problem;
use nomnum_tuning::{RuleKind, Tuning};
use rand::rngs::StdRng;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{RngExt, SeedableRng};

use board::Board;
use gates::{Gate, GateBox, Helper, Item};
use hatch::Hatch;
use hints::Gaze;
use reviver::Reviver;
use rules::Rules;
use snark::Snark;
use walls::Walls;

/// Mixed into the game seed for the board stream (`Game::boards`).
const BOARD_STREAM: u64 = 0x626f_6172_6473_5f72;
/// Mixed into the game seed for the wall stream (`Game::walls`).
const WALL_STREAM: u64 = 0x7761_6c6c_735f_7267;

/// Which kind of rule the levels draw from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Multiples,
    Factors,
    Primes,
    Equals,
    Mixed,
}

impl Mode {
    pub const ALL: [Mode; 5] = [
        Mode::Multiples,
        Mode::Factors,
        Mode::Primes,
        Mode::Equals,
        Mode::Mixed,
    ];

    /// Display name, e.g. "Multiples".
    pub fn name(self) -> &'static str {
        match self {
            Mode::Multiples => "Multiples",
            Mode::Factors => "Factors",
            Mode::Primes => "Primes",
            Mode::Equals => "Equals",
            Mode::Mixed => "Mixed",
        }
    }

    /// The one kind of rule a single mode deals; `None` for Mixed, whose
    /// boards deal several, a badge on each cell.
    pub fn kind(self) -> Option<RuleKind> {
        match self {
            Mode::Multiples => Some(RuleKind::Multiples),
            Mode::Factors => Some(RuleKind::Factors),
            Mode::Primes => Some(RuleKind::Primes),
            Mode::Equals => Some(RuleKind::Equals),
            Mode::Mixed => None,
        }
    }
}

/// A grid position. (0, 0) is the top-left cell. Positions outside the
/// grid are used for Snarks entering or leaving the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// Player input, already mapped from keys by `ui`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Move(Dir),
    Eat,
    TogglePause,
    /// Closes an explanation box, skips a level intro or intermission.
    Continue,
    /// Crosses out the number the Nommer stands on, or clears the cross.
    ToggleMark,
    /// Closes the gate box without a try.
    Back,
}

/// A cross on a number the player should not eat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    /// The player crossed it out (X); X again clears it.
    Guess,
    /// A wrong eat proved it wrong; it stays until the value changes.
    Proven,
}

/// The rule for the current level, with its title, fit and explanations:
/// see the `nomnum-builders` crate.
pub use nomnum_builders::Rule;

/// One board cell that still holds a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    /// Text drawn in the cell, at most 9 columns: "21", "7+5", "36÷3".
    pub label: String,
    /// Whether the cell fits its rule: the board's, or its badge's.
    pub correct: bool,
    /// On a Mixed board, the rule this cell must fit, shown as a badge;
    /// `None` on a board with one rule for every cell.
    pub badge: Option<Rule>,
}

/// Where a sprite is, for smooth rendering: it is `progress` of the way
/// from `from` to `to` (0.0 = at `from`, 1.0 = at `to`). When standing
/// still, `from == to` and `progress == 1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub from: Pos,
    pub to: Pos,
    pub progress: f32,
}

/// The grid-bound Snarks. The Reviver, which floats free of the grid and
/// harms no one, is not among them (see [`ReviverView`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SnarkKind {
    Drifter,
    Hopper,
    Stalker,
    Scrambler,
}

/// An extra ability a Snark may carry on top of its kind's own ways.
pub use nomnum_tuning::Ability;

/// The difficulty setting: Normal, Hard or Extra hard.
pub use nomnum_tuning::Challenge;

/// A power-up waiting in a pocket: Freeze, Shield, Peek, Heart or Helper.
pub use nomnum_tuning::PowerUp;

/// The power-ups' effects in play, and whether a gate is shut, open or
/// sealed.
pub use gates::{Effects, GateState};

/// The extra abilities one Snark carries: none, or some of [`Ability::ALL`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Extras(u8);

impl Extras {
    pub const NONE: Extras = Extras(0);

    fn bit(a: Ability) -> u8 {
        1 << Ability::ALL.iter().position(|b| *b == a).unwrap_or(0)
    }

    /// These extras and `a`.
    pub fn with(self, a: Ability) -> Extras {
        Extras(self.0 | Extras::bit(a))
    }

    pub fn has(self, a: Ability) -> bool {
        self.0 & Extras::bit(a) != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Each extra, the most dangerous first.
    pub fn iter(self) -> impl Iterator<Item = Ability> {
        Ability::ALL.into_iter().filter(move |a| self.has(*a))
    }

    /// The one extra the Snark's badge shows: its most dangerous,
    /// `^` Jumper, then `!` Chaser, `~` Scrambling, `?` Wanderer. `None`
    /// with no extra, and then it wears no badge.
    pub fn badge(self) -> Option<Ability> {
        self.iter().next()
    }
}

/// The glyph a Snark's badge shows for `ability`.
pub fn badge_glyph(ability: Ability) -> char {
    match ability {
        Ability::Jumper => '^',
        Ability::Chaser => '!',
        Ability::Scrambling => '~',
        Ability::Wanderer => '?',
    }
}

/// The glyph the Reviver's badge always shows: one column everywhere,
/// since its East Asian Width is neutral, not ambiguous.
pub const REVIVER_GLYPH: char = '↺';

impl FromIterator<Ability> for Extras {
    fn from_iter<I: IntoIterator<Item = Ability>>(iter: I) -> Extras {
        iter.into_iter().fold(Extras::NONE, Extras::with)
    }
}

/// What the renderer needs to draw one Snark.
#[derive(Clone, Copy, PartialEq)]
pub struct SnarkView {
    pub kind: SnarkKind,
    pub motion: Motion,
    /// Walk animation frame, 0 or 1. Flips on each step.
    pub frame: u8,
    /// Its extra abilities; the badge shows the most dangerous.
    pub extras: Extras,
    /// A Jumper crouching: it stands still this step and leaps the next.
    pub crouching: bool,
}

impl SnarkView {
    /// A Snark with no extras, standing up.
    pub fn plain(kind: SnarkKind, motion: Motion, frame: u8) -> SnarkView {
        SnarkView {
            kind,
            motion,
            frame,
            extras: Extras::NONE,
            crouching: false,
        }
    }
}

/// Written as it was before Snarks had extras, with the extras and the
/// crouch added only when there are any, so the recorded digests of games
/// that never meet an extra stay as they were.
impl std::fmt::Debug for SnarkView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("SnarkView");
        d.field("kind", &self.kind)
            .field("motion", &self.motion)
            .field("frame", &self.frame);
        if !self.extras.is_empty() {
            d.field("extras", &self.extras.iter().collect::<Vec<_>>());
        }
        if self.crouching {
            d.field("crouching", &true);
        }
        d.finish()
    }
}

/// What the renderer needs to draw the Reviver. It floats free of the
/// grid: `x` and `y` are in cells, where whole numbers put it where a
/// Snark resting in cell (x, y) stands, and values outside `0..w` or
/// `0..h` put it off the board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReviverView {
    pub x: f32,
    pub y: f32,
}

/// What the renderer needs to draw a gate: the cell and side it stands
/// on (`Dir::Right` or `Dir::Down`), and whether it is shut, open or
/// sealed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateView {
    pub cell: Pos,
    pub side: Dir,
    pub state: GateState,
}

/// The gate box: the problem, the answer showing and where it is in the
/// cycle, and how many tries the gate has left.
#[derive(Clone, Debug, PartialEq)]
pub struct GateBoxView {
    /// The problem, e.g. `7×8`, at most 9 columns.
    pub problem: String,
    /// The answer showing now.
    pub showing: i64,
    /// Which of the answers is showing, 0-based, and how many there are.
    pub index: usize,
    pub count: usize,
    /// How far the answer showing is through its time, 0 to 1.
    pub progress: f32,
    /// Wrong tries the gate takes before it seals.
    pub tries_left: u32,
}

/// A power-up waiting in a cell; a Helper wears its badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerUpView {
    pub cell: Pos,
    pub kind: PowerUp,
    pub badge: Option<u32>,
}

/// The friendly Snark a Helper brings, with the right answers it has
/// still to eat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HelperView {
    pub motion: Motion,
    pub frame: u8,
    pub left: u32,
}

/// A pending Snark entry: draw a flashing marker at the board edge beside
/// `cell`, on the `edge` side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warning {
    pub cell: Pos,
    pub edge: Dir,
    pub kind: SnarkKind,
    /// Seconds until the Snark steps in.
    pub remaining: f32,
}

/// What the game is doing. `ui` chooses the overlay from this.
#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// Shows the level number and rule. `Continue` or the intro time
    /// (2.5 s by default) → `Playing`.
    LevelIntro,
    Playing,
    Paused,
    /// Play is frozen after a wrong eat or a Snark catch. The text is the
    /// explanation. `Continue` → `Playing`, or `GameOver` if no lives left.
    Explaining(String),
    /// The gate box is up over the gate the Nommer bumped: its problem
    /// and one answer at a time, each for `gates.cycle_secs`. `Continue`
    /// takes the answer showing; `Back` closes the box with no try. Play
    /// is frozen while it is up, as under an explanation box.
    Gate,
    /// The board is cleared with power-ups left: every wall and gate is
    /// down, the Snarks stand still and harm no one, and the Nommer has
    /// `power_ups.dash_secs` to grab what it can. Then `LevelClear`, or
    /// as soon as no power-up is left.
    BonusDash,
    /// Board cleared; lasts about 1.5 s, then `Intermission` (after every
    /// third level by default) or `LevelIntro` for the next level.
    LevelClear,
    /// `Continue` or about 6 s → `LevelIntro`.
    Intermission,
    GameOver,
}

/// Things that happened during `handle` or `tick`, for sound and UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameEvent {
    Moved,
    CorrectEat,
    WrongEat,
    SnarkWarning,
    Caught,
    LevelClear,
    ExtraLife,
    Intermission,
    GameOver,
    /// The player crossed a number out.
    Marked,
    /// The player cleared a cross.
    Unmarked,
    /// A wrong number hatched into a Snark (Extra hard).
    Hatched,
    /// The Nommer bumped a shut gate and its box came up.
    GateKnock,
    /// A gate's right answer: it opened.
    GateOpened,
    /// A wrong answer at a gate: its next problem is harder.
    GateMissed,
    /// The last wrong answer a gate takes: it sealed.
    GateSealed,
    /// The Nommer took a power-up.
    PowerUp(PowerUp),
    /// A shield took a Snark's catch: no life lost.
    Shielded,
    /// The Helper's friend ate a right answer.
    HelperAte,
    /// The board is cleared and the bonus dash began.
    BonusDash,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameConfig {
    pub mode: Mode,
    /// 1-based.
    pub start_level: u32,
    pub seed: u64,
    /// Grid size in cells, at least 6×5.
    pub grid_w: u16,
    pub grid_h: u16,
    /// Every game-rule number: scoring, lives, board generation, Snarks,
    /// difficulty and timings.
    pub tuning: Tuning,
    /// Hint mode: the Nommer, left standing still, may peek at a nearby
    /// right answer (see [`Game::nommer_gaze`]).
    pub hints: bool,
    /// Normal, Hard or Extra hard: which ability table the Snarks draw
    /// from, whether the Reviver comes, and whether wrong numbers hatch.
    pub difficulty: Challenge,
}

/// The whole game state.
pub struct Game {
    cfg: GameConfig,
    /// Snarks: spawns, steps and the gaps between them.
    rng: StdRng,
    /// Rules and boards, including the values a Scrambler leaves: a stream
    /// of its own, seeded from the game seed, so board generation never
    /// shifts the Snarks.
    boards: StdRng,
    /// Maze walls: a stream of their own too, so adding walls left every
    /// cell dealt as before.
    walls: StdRng,
    /// Gates, pockets and power-ups: a stream of their own (see the
    /// `gates` module), untouched below `gates.from_level`.
    gate_layout: StdRng,
    /// The order a gate box shows its answers in, and the problems after
    /// wrong tries.
    gate_play: StdRng,
    phase: Phase,
    /// Seconds spent in a timed phase (LevelIntro, LevelClear, Intermission).
    phase_secs: f32,
    level: u32,
    score: u64,
    lives: u8,
    /// Score at which the next extra life is due.
    next_life_at: u64,
    rules: Rules,
    board: Board,
    nommer: Motion,
    nommer_secs: f32,
    chomp_secs: f32,
    /// Walking legs: out while the Nommer moves and for a moment after.
    legs: Legs,
    /// The cell of a wrong eat, crossed out when its box is closed.
    proven: Option<Pos>,
    gaze: Gaze,
    snarks: Vec<Snark>,
    warnings: Vec<Warning>,
    /// Seconds until the next spawn attempt.
    spawn_secs: f32,
    /// The Reviver, while one floats over the board. It is no part of
    /// `snarks`: it harms no one and counts toward no limit on them.
    reviver: Option<Reviver>,
    /// Seconds until the next chance of a Reviver; infinite on a level
    /// before the tuning's first Reviver level, and on every level of a
    /// difficulty it never comes on.
    reviver_secs: f32,
    /// Cells armed by a wrong eat, in the order they were armed, each to
    /// hatch into a Snark (Extra hard only; always empty below it).
    hatches: Vec<Hatch>,
    /// The level's gates; none below `gates.from_level`.
    gates: Vec<Gate>,
    /// Power-ups waiting in the pockets.
    items: Vec<Item>,
    /// The gate box, while it is up.
    gate_box: Option<GateBox>,
    /// Freeze, Peek and Shield in play.
    effects: Effects,
    /// Friendly Snarks a Helper brought.
    helpers: Vec<Helper>,
    spawns_this_level: u32,
    events: Vec<GameEvent>,
}

impl Game {
    pub fn new(cfg: GameConfig) -> Self {
        debug_assert_eq!(cfg.tuning.validate(), Ok(()), "unplayable tuning");
        let cfg = GameConfig {
            start_level: cfg.start_level.max(1),
            grid_w: cfg.grid_w.max(1),
            grid_h: cfg.grid_h.max(1),
            ..cfg
        };
        let rng = StdRng::seed_from_u64(cfg.seed);
        let gate_layout = StdRng::seed_from_u64(cfg.seed ^ gates::GATE_STREAM);
        let gate_play = StdRng::seed_from_u64(cfg.seed ^ gates::GATE_PLAY_STREAM);
        let mut boards = StdRng::seed_from_u64(cfg.seed ^ BOARD_STREAM);
        let level = cfg.start_level;
        let rules = rules::rules_for_level(cfg.mode, level, &cfg.tuning, &mut boards);
        let mut walls = StdRng::seed_from_u64(cfg.seed ^ WALL_STREAM);
        let mut board = Board::generate(
            &rules,
            level,
            i32::from(cfg.grid_w),
            i32::from(cfg.grid_h),
            &cfg.tuning,
            &mut boards,
        );
        board.walls = deal_walls(&board, level, &cfg.tuning, &mut walls);
        let lives = cfg.tuning.lives.start;
        let next_life_at = cfg.tuning.lives.points_per_extra;
        let gaze = Gaze::new(cfg.seed, &cfg.tuning);
        let mut game = Game {
            cfg,
            rng,
            boards,
            walls,
            gate_layout,
            gate_play,
            phase: Phase::LevelIntro,
            phase_secs: 0.0,
            level,
            score: 0,
            lives,
            next_life_at,
            rules,
            board,
            nommer: still(Pos::default()),
            nommer_secs: 0.0,
            chomp_secs: 0.0,
            legs: Legs::default(),
            proven: None,
            gaze,
            snarks: Vec::new(),
            warnings: Vec::new(),
            spawn_secs: 0.0,
            spawns_this_level: 0,
            reviver: None,
            reviver_secs: f32::INFINITY,
            hatches: Vec::new(),
            gates: Vec::new(),
            items: Vec::new(),
            gate_box: None,
            effects: Effects::default(),
            helpers: Vec::new(),
            events: Vec::new(),
        };
        game.deal_gates();
        game.reset_level_state();
        game
    }

    pub fn handle(&mut self, action: Action) {
        match (action, &self.phase) {
            (Action::Move(dir), Phase::Playing) => self.move_nommer(dir),
            (Action::Eat, Phase::Playing) => self.eat(),
            (Action::TogglePause, Phase::Playing) => self.phase = Phase::Paused,
            (Action::TogglePause, Phase::Paused) => self.phase = Phase::Playing,
            (Action::Continue, Phase::LevelIntro) => self.phase = Phase::Playing,
            (Action::ToggleMark, Phase::Playing) => self.toggle_mark(),
            (Action::Continue, Phase::Explaining(_)) => {
                if self.lives == 0 {
                    self.phase = Phase::GameOver;
                    self.events.push(GameEvent::GameOver);
                } else {
                    self.phase = Phase::Playing;
                    if let Some(pos) = self.proven.take() {
                        self.board.set_mark(pos, Some(Mark::Proven));
                    }
                }
            }
            (Action::Continue, Phase::Intermission) => self.next_level(),
            (Action::Continue, Phase::Gate) => self.answer_gate(),
            (Action::Back, Phase::Gate) => {
                self.gate_box = None;
                self.phase = Phase::Playing;
            }
            (Action::Move(dir), Phase::BonusDash) => self.move_nommer(dir),
            _ => {}
        }
    }

    /// Advance by `dt`. The app calls this with fixed 1/60 s steps.
    pub fn tick(&mut self, dt: Duration) {
        let dt = dt.as_secs_f32();
        let timings = &self.cfg.tuning.timings;
        let (intro, clear, intermission) = (
            timings.level_intro_secs,
            timings.level_clear_secs,
            timings.intermission_secs,
        );
        match self.phase {
            Phase::Playing => self.tick_playing(dt),
            Phase::LevelIntro => {
                if self.timed_phase_done(dt, intro) {
                    self.phase = Phase::Playing;
                }
            }
            Phase::LevelClear => {
                if self.timed_phase_done(dt, clear) {
                    if self.cfg.tuning.intermission_after(self.level) {
                        self.phase = Phase::Intermission;
                        self.phase_secs = 0.0;
                        self.events.push(GameEvent::Intermission);
                    } else {
                        self.next_level();
                    }
                }
            }
            Phase::Intermission => {
                if self.timed_phase_done(dt, intermission) {
                    self.next_level();
                }
            }
            // The gate box: only its answers turn over.
            Phase::Gate => {
                if let Some(b) = &mut self.gate_box {
                    b.secs += dt;
                }
            }
            Phase::BonusDash => self.tick_dash(dt),
            Phase::Paused | Phase::Explaining(_) | Phase::GameOver => {}
        }
    }

    /// Events since the last call, oldest first.
    pub fn take_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }
    /// Every rule on the board, in the order the rule line lists them: the
    /// one rule of a single mode, or each badge kind of a Mixed board.
    pub fn rules(&self) -> &[Rule] {
        self.rules.list()
    }
    pub fn mode(&self) -> Mode {
        self.cfg.mode
    }
    pub fn difficulty(&self) -> Challenge {
        self.cfg.difficulty
    }
    /// The game-rule numbers this game runs on.
    pub fn tuning(&self) -> &Tuning {
        &self.cfg.tuning
    }
    pub fn level(&self) -> u32 {
        self.level
    }
    pub fn score(&self) -> u64 {
        self.score
    }
    pub fn lives(&self) -> u8 {
        self.lives
    }
    /// (width, height) in cells.
    pub fn grid_size(&self) -> (u16, u16) {
        (self.cfg.grid_w, self.cfg.grid_h)
    }
    /// The value at `pos`, or `None` if eaten or off the board.
    pub fn cell(&self, pos: Pos) -> Option<&Cell> {
        self.board.get(pos).map(|s| &s.cell)
    }
    /// The label of the right answer eaten from `pos`, drawn as a faint
    /// ghost until the level clears.
    pub fn ghost(&self, pos: Pos) -> Option<&str> {
        self.board.ghost_at(pos)
    }
    /// The cross on the number at `pos`, if it has one.
    pub fn mark(&self, pos: Pos) -> Option<Mark> {
        self.board.get(pos).and_then(|s| s.mark)
    }
    /// Whether the number at `pos` is crossed out, either way.
    pub fn marked(&self, pos: Pos) -> bool {
        self.mark(pos).is_some()
    }
    /// Whether a wrong eat armed the number at `pos` to hatch (Extra
    /// hard).
    pub fn armed(&self, pos: Pos) -> bool {
        self.hatches.iter().any(|h| h.cell == pos)
    }
    /// Whether the number at `pos` is about to hatch, so its label
    /// wobbles: within `hatching.wobble_secs` of its time, and while a
    /// hatch that is due waits.
    pub fn wobbling(&self, pos: Pos) -> bool {
        let wobble = self.cfg.tuning.hatching.wobble_secs;
        self.hatches
            .iter()
            .any(|h| h.cell == pos && h.wobbling(wobble))
    }
    /// Correct cells still on the board.
    pub fn remaining(&self) -> usize {
        self.board.remaining()
    }
    pub fn nommer(&self) -> Motion {
        self.nommer
    }
    /// True for a moment after an eat (200 ms by default), for the chomp
    /// animation.
    pub fn nommer_chomping(&self) -> bool {
        self.chomp_secs > 0.0
    }
    /// The Nommer's walk frame, 0 or 1, while its legs are out: from a
    /// move until a moment after it stops. `None` when they are tucked.
    pub fn nommer_legs(&self) -> Option<u8> {
        self.legs.out.then_some(self.legs.stride)
    }
    /// Hint mode: which way the Nommer's eyes look, toward the nearest
    /// right answer within reach once it has stood still for a while.
    /// `None` is straight ahead; always `None` with hints off.
    pub fn nommer_gaze(&self) -> Option<Dir> {
        if !self.cfg.hints {
            return None;
        }
        self.gaze.dir(self.nommer_pos(), &self.board)
    }
    /// Whether a wall stands on the `dir` side of `pos`, between it and
    /// its neighbour. The board's outer edge is not a wall.
    pub fn wall(&self, pos: Pos, dir: Dir) -> bool {
        self.board.walls.blocked(pos, dir)
    }
    /// Every wall, as a cell and the side it stands on (`Dir::Right` or
    /// `Dir::Down`), in reading order.
    pub fn walls(&self) -> Vec<(Pos, Dir)> {
        self.board.walls.list()
    }
    pub fn snarks(&self) -> Vec<SnarkView> {
        self.snarks.iter().map(Snark::view).collect()
    }
    pub fn warnings(&self) -> Vec<Warning> {
        self.warnings.clone()
    }
    /// The Reviver, while one floats over the board.
    pub fn reviver(&self) -> Option<ReviverView> {
        self.reviver.as_ref().map(Reviver::view)
    }
    /// The level's gates, in the order they were dealt; none while every
    /// wall is down in the bonus dash.
    pub fn gates(&self) -> Vec<GateView> {
        if self.board.walls.down() {
            return Vec::new();
        }
        self.gates
            .iter()
            .map(|g| GateView {
                cell: g.edge.cell,
                side: g.edge.side,
                state: g.state,
            })
            .collect()
    }
    /// The gate box, while it is up.
    pub fn gate_box(&self) -> Option<GateBoxView> {
        let b = self.gate_box.as_ref()?;
        let gate = self.gates.get(b.gate)?;
        let cycle = self.cfg.tuning.gates.cycle_secs;
        let index = b.showing(cycle);
        Some(GateBoxView {
            problem: gate.problem.label(),
            showing: b.order[index],
            index,
            count: b.order.len(),
            progress: (b.secs / cycle).fract(),
            tries_left: self.cfg.tuning.gates.tries.saturating_sub(gate.wrong),
        })
    }
    /// The power-ups still waiting in their cells.
    pub fn power_ups(&self) -> Vec<PowerUpView> {
        self.items
            .iter()
            .map(|i| PowerUpView {
                cell: i.cell,
                kind: i.kind,
                badge: i.badge,
            })
            .collect()
    }
    /// The friendly Snarks Helpers brought.
    pub fn helpers(&self) -> Vec<HelperView> {
        self.helpers
            .iter()
            .map(|h| HelperView {
                motion: h.motion,
                frame: h.frame,
                left: h.left,
            })
            .collect()
    }
    /// Freeze, Peek and Shield as they stand.
    pub fn effects(&self) -> Effects {
        self.effects
    }
    /// While a Peek lasts, the right answers within `power_ups.peek_radius`
    /// moves of the Nommer, round walls and shut gates; else none.
    pub fn peeking(&self) -> Vec<Pos> {
        if self.effects.peek_secs <= 0.0 {
            return Vec::new();
        }
        let radius = self.cfg.tuning.power_ups.peek_radius;
        let moves = self.board.walls.distances(self.nommer_pos());
        let w = self.board.w;
        self.board
            .slots()
            .filter(|(p, s)| {
                s.cell.correct && moves[(p.y * w + p.x) as usize].is_some_and(|d| d <= radius)
            })
            .map(|(p, _)| p)
            .collect()
    }
    /// Seconds left in the bonus dash, while it runs.
    pub fn dash_left(&self) -> Option<f32> {
        (self.phase == Phase::BonusDash)
            .then(|| (self.cfg.tuning.power_ups.dash_secs - self.phase_secs).max(0.0))
    }

    /// The cell the Nommer is on (or moving into).
    fn nommer_pos(&self) -> Pos {
        self.nommer.to
    }

    /// Adds `dt` to the phase clock; true once it reaches `limit`.
    fn timed_phase_done(&mut self, dt: f32, limit: f32) -> bool {
        self.phase_secs += dt;
        self.phase_secs >= limit
    }

    /// Puts the Nommer in the centre, clears Snarks, restarts the spawn
    /// clock and shows the level intro.
    fn reset_level_state(&mut self) {
        self.nommer = still(centre(&self.board));
        self.nommer_secs = 0.0;
        self.chomp_secs = 0.0;
        self.legs = Legs::default();
        self.gaze.restart(&self.cfg.tuning);
        self.snarks.clear();
        self.warnings.clear();
        self.spawn_secs = rules::jittered_gap(&self.cfg.tuning, self.level, &mut self.rng);
        self.spawns_this_level = 0;
        self.reviver = None;
        self.reviver_secs = self.reviver_gap();
        self.hatches.clear();
        // A shield waits for its catch, level after level; the rest end.
        self.effects = Effects {
            shield: self.effects.shield,
            ..Effects::default()
        };
        self.helpers.clear();
        self.gate_box = None;
        self.phase = Phase::LevelIntro;
        self.phase_secs = 0.0;
    }

    fn next_level(&mut self) {
        self.level += 1;
        let tuning = &self.cfg.tuning;
        let next = rules::rules_after(
            &self.rules,
            self.cfg.mode,
            self.level,
            tuning,
            &mut self.boards,
        );
        let (w, h) = (self.board.w, self.board.h);
        self.board = Board::generate(&next, self.level, w, h, tuning, &mut self.boards);
        self.board.walls = deal_walls(&self.board, self.level, tuning, &mut self.walls);
        self.rules = next;
        self.deal_gates();
        self.reset_level_state();
    }

    /// The level's gates, pockets and power-ups, from `gates.from_level`;
    /// none before, and then the gate streams are left alone.
    fn deal_gates(&mut self) {
        self.gates.clear();
        self.items.clear();
        let tuning = &self.cfg.tuning;
        if !tuning.gates_at(self.level) {
            return;
        }
        let main = centre(&self.board);
        let (gates, items) = gates::deal(
            &mut self.board,
            main,
            self.level,
            tuning,
            &mut self.gate_layout,
        );
        self.gates = gates;
        self.items = items;
    }

    fn add_score(&mut self, points: u64) {
        self.score += points;
        let lives = &self.cfg.tuning.lives;
        while self.score >= self.next_life_at {
            self.next_life_at += lives.points_per_extra;
            if self.lives < lives.max {
                self.lives += 1;
                self.events.push(GameEvent::ExtraLife);
            }
        }
    }

    fn move_nommer(&mut self, dir: Dir) {
        // Even a move blocked by the edge or a wall makes the Nommer look
        // ahead.
        self.gaze.restart(&self.cfg.tuning);
        let from = self.nommer_pos();
        if !self.board.walls.open(from, dir) {
            // A shut gate that can still open brings up its box.
            let edge = walls::Edge::of(from, dir);
            if self.phase == Phase::Playing
                && let Some(i) = self
                    .gates
                    .iter()
                    .position(|g| g.edge == edge && g.state == GateState::Closed)
            {
                self.knock(i);
            }
            return;
        }
        let to = from.step(dir);
        self.nommer = Motion {
            from,
            to,
            progress: 0.0,
        };
        self.nommer_secs = 0.0;
        self.legs.step();
        self.events.push(GameEvent::Moved);
        self.take_power_up(to);
        // In the bonus dash the Snarks stand still and harm no one.
        if self.phase == Phase::BonusDash {
            return;
        }
        // A Snark that has leapt over `to` is caught there too.
        if let Some(s) = self
            .snarks
            .iter()
            .find(|s| s.pos == to || s.leapt_over() == Some(to))
        {
            self.caught(s.kind, s.extras.badge());
        }
    }

    fn eat(&mut self) {
        let pos = self.nommer_pos();
        // An empty or crossed-out cell: nothing happens.
        let Some(slot) = self.board.get(pos).filter(|s| s.mark.is_none()) else {
            return;
        };
        self.chomp_secs = self.cfg.tuning.timings.chomp_secs;
        self.gaze.restart(&self.cfg.tuning);
        if slot.cell.correct {
            self.board.eat_correct(pos);
            self.events.push(GameEvent::CorrectEat);
            self.add_score(self.cfg.tuning.eat_points(self.level));
            if self.board.remaining() == 0 {
                self.board_cleared();
            }
        } else {
            let text = rules::wrong_text(&slot.rule, &slot.value, slot.cell.badge.is_some());
            // On easier levels the box's Continue crosses the number out.
            if self.level <= self.cfg.tuning.marks.auto_mark_through_level {
                self.proven = Some(pos);
            }
            // On Extra hard the number is armed to hatch; eating it again
            // leaves its clock as it was.
            let tuning = &self.cfg.tuning;
            if tuning.hatches(self.cfg.difficulty) && !self.armed(pos) {
                let secs = self.rng.random_range(tuning.hatching.secs.range());
                self.hatches.push(Hatch::arm(pos, secs));
            }
            self.lives = self.lives.saturating_sub(1);
            self.events.push(GameEvent::WrongEat);
            self.phase = Phase::Explaining(text);
        }
    }

    /// X on the Nommer's cell: cross out a number or clear the cross. A
    /// proven cross stays, and an empty cell takes none.
    fn toggle_mark(&mut self) {
        let pos = self.nommer_pos();
        let (mark, event) = match self.board.get(pos).map(|s| s.mark) {
            Some(None) => (Some(Mark::Guess), GameEvent::Marked),
            Some(Some(Mark::Guess)) => (None, GameEvent::Unmarked),
            Some(Some(Mark::Proven)) | None => return,
        };
        self.board.set_mark(pos, mark);
        self.events.push(event);
    }

    /// The last right answer is gone: the bonus dash if a power-up is
    /// left to grab, else the level is clear.
    fn board_cleared(&mut self) {
        if self.items.is_empty() {
            self.level_clear();
            return;
        }
        self.board.walls.drop_all();
        self.gate_box = None;
        self.phase = Phase::BonusDash;
        self.phase_secs = 0.0;
        self.events.push(GameEvent::BonusDash);
    }

    /// The bonus dash runs: the Nommer walks, nothing else moves, and it
    /// ends when its time is up or no power-up is left.
    fn tick_dash(&mut self, dt: f32) {
        self.tick_nommer(dt);
        let dash = self.cfg.tuning.power_ups.dash_secs;
        if self.timed_phase_done(dt, dash) || self.items.is_empty() {
            self.level_clear();
        }
    }

    fn level_clear(&mut self) {
        self.board.clear_marks();
        self.board.clear_ghosts();
        self.reviver = None;
        self.hatches.clear();
        self.phase = Phase::LevelClear;
        self.phase_secs = 0.0;
        self.events.push(GameEvent::LevelClear);
        self.add_score(self.cfg.tuning.clear_bonus(self.level));
    }

    /// The Nommer bumped shut gate `i`: up comes its box, the answers in
    /// a fresh order.
    fn knock(&mut self, i: usize) {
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

    /// Enter in the gate box: the answer showing is taken. Right, and the
    /// gate opens for the rest of the level. Wrong, and a box says why;
    /// the gate's next problem is a step up the ladder with more answers
    /// to cycle through, or after the last try it seals. No life is lost.
    fn answer_gate(&mut self) {
        let Some(b) = self.gate_box.take() else {
            self.phase = Phase::Playing;
            return;
        };
        let tuning = &self.cfg.tuning;
        let picked = b.order[b.showing(tuning.gates.cycle_secs)];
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
        self.phase = Phase::Explaining(text);
    }

    /// The Nommer stepped onto `cell`: it takes the power-up there, if
    /// any. In the bonus dash each one also scores, and a Helper brings
    /// no friend, since no right answer is left.
    fn take_power_up(&mut self, cell: Pos) {
        let Some(i) = self.items.iter().position(|it| it.cell == cell) else {
            return;
        };
        let item = self.items.remove(i);
        let p = &self.cfg.tuning.power_ups;
        match item.kind {
            PowerUp::Freeze => self.effects.freeze_secs = p.freeze_secs,
            PowerUp::Peek => self.effects.peek_secs = p.peek_secs,
            PowerUp::Shield => self.effects.shield = true,
            PowerUp::Heart => self.lives = (self.lives + 1).min(self.cfg.tuning.lives.max),
            PowerUp::Helper => {
                if self.phase == Phase::Playing {
                    self.helpers.push(Helper {
                        pos: cell,
                        motion: still(cell),
                        elapsed: 0.0,
                        frame: 0,
                        left: item.badge.unwrap_or(0),
                        leaving: false,
                    });
                }
            }
        }
        self.events.push(GameEvent::PowerUp(item.kind));
        if self.phase == Phase::BonusDash {
            let points = p.dash_points_per_level * u64::from(self.level);
            self.add_score(points);
        }
    }

    /// Moves the Helpers' friends along. True if the board was cleared.
    fn tick_helpers(&mut self, dt: f32) -> bool {
        let step = self.cfg.tuning.power_ups.helper_step_secs;
        let mut i = 0;
        while i < self.helpers.len() {
            let h = &mut self.helpers[i];
            h.elapsed += dt;
            if h.elapsed >= step {
                h.elapsed -= step;
                if h.leaving {
                    self.helpers.remove(i);
                    continue;
                }
                if self.step_helper(i) {
                    return true;
                }
            }
            let h = &mut self.helpers[i];
            h.motion.progress = (h.elapsed / step).min(1.0);
            i += 1;
        }
        false
    }

    /// One step of Helper friend `i`: on a right answer with some still
    /// to eat, it stops and eats it, for no points; else it steps toward
    /// the nearest right answer round the walls, or, with none left to
    /// eat or none in reach, the nearest way off the board. True if the
    /// board was cleared.
    fn step_helper(&mut self, i: usize) -> bool {
        let h = self.helpers[i];
        let walls = &self.board.walls;
        if h.left > 0 && self.board.get(h.pos).is_some_and(|s| s.cell.correct) {
            self.board.eat_correct(h.pos);
            let h = &mut self.helpers[i];
            h.left -= 1;
            h.motion = still(h.pos);
            self.events.push(GameEvent::HelperAte);
            if self.board.remaining() == 0 {
                self.board_cleared();
                return true;
            }
            return false;
        }
        let moves = walls.distances(h.pos);
        let w = self.board.w;
        let target = (h.left > 0)
            .then(|| {
                self.board
                    .slots()
                    .filter(|(_, s)| s.cell.correct)
                    .filter_map(|(p, _)| Some((p, moves[(p.y * w + p.x) as usize]?)))
                    .min_by_key(|(_, d)| *d)
                    .map(|(p, _)| p)
            })
            .flatten();
        let dir = match target {
            Some(t) => walls.first_steps(h.pos, t).first().copied(),
            None => walls.exit_steps(h.pos).first().copied(),
        };
        let h = &mut self.helpers[i];
        if target.is_none() {
            h.left = 0;
        }
        if let Some(d) = dir {
            let to = h.pos.step(d);
            h.motion = Motion {
                from: h.pos,
                to,
                progress: 0.0,
            };
            h.pos = to;
            h.frame ^= 1;
            h.leaving = !walls.in_bounds(to);
        }
        false
    }

    /// A Snark of `kind` showing the `badge` extra caught the Nommer. The
    /// Snarks leave; a Reviver, harmless, floats on, and armed cells keep
    /// their clocks.
    /// With a shield up, the catch costs no life and uses the shield up;
    /// the Snarks leave either way.
    fn caught(&mut self, kind: SnarkKind, badge: Option<Ability>) {
        let shielded = self.effects.shield;
        if shielded {
            self.effects.shield = false;
            self.events.push(GameEvent::Shielded);
        } else {
            self.lives = self.lives.saturating_sub(1);
            self.events.push(GameEvent::Caught);
        }
        self.snarks.clear();
        self.warnings.clear();
        self.spawn_secs = rules::jittered_gap(&self.cfg.tuning, self.level, &mut self.rng);
        self.phase = Phase::Explaining(if shielded {
            rules::shielded_text(kind)
        } else {
            rules::caught_text(kind, badge)
        });
    }

    /// The Nommer slides into its cell, its legs linger and its chomp
    /// runs down.
    fn tick_nommer(&mut self, dt: f32) {
        if self.nommer.progress < 1.0 {
            self.nommer_secs += dt;
            let slide = self.cfg.tuning.timings.nommer_move_secs;
            self.nommer.progress = (self.nommer_secs / slide).min(1.0);
        }
        if self.nommer.progress >= 1.0 {
            self.legs
                .linger(dt, self.cfg.tuning.timings.legs_linger_secs);
        }
        self.chomp_secs = (self.chomp_secs - dt).max(0.0);
    }

    fn tick_playing(&mut self, dt: f32) {
        self.tick_nommer(dt);

        // A Freeze holds the Snarks, their warnings, the spawn clock, the
        // hatches and the Reviver still.
        let frozen = self.effects.freeze_secs > 0.0;
        self.effects.tick(dt);
        if !frozen {
            if self.tick_warnings(dt) || self.tick_snarks(dt) {
                return;
            }
            self.spawn_secs -= dt;
            if self.spawn_secs <= 0.0 {
                self.try_spawn();
                self.spawn_secs = rules::jittered_gap(&self.cfg.tuning, self.level, &mut self.rng);
            }
            self.tick_hatches(dt);
            self.tick_reviver(dt);
        }
        if self.tick_helpers(dt) {
            return;
        }
        // Last, so the gaze sees any value a Scrambler changed this frame.
        if self.cfg.hints && self.nommer.progress >= 1.0 {
            let at = self.nommer_pos();
            self.gaze.tick(dt, at, &self.board, &self.cfg.tuning);
        }
    }

    /// Counts warnings down and lets due Snarks in. True if play stopped.
    fn tick_warnings(&mut self, dt: f32) -> bool {
        for w in &mut self.warnings {
            w.remaining -= dt;
        }
        let (due, waiting): (Vec<Warning>, Vec<Warning>) =
            self.warnings.iter().partition(|w| w.remaining <= 0.0);
        self.warnings = waiting;
        let base_step = self.cfg.tuning.step_secs(self.level);
        for w in due {
            let snark = Snark::enter(
                w.kind,
                w.cell,
                w.edge,
                base_step,
                &self.cfg.tuning,
                &mut self.rng,
            );
            let snark = snark.with_extras(self.draw_extras(w.kind));
            let badge = snark.extras.badge();
            self.snarks.push(snark);
            if w.cell == self.nommer_pos() {
                self.caught(w.kind, badge);
                return true;
            }
        }
        false
    }

    /// Moves Snarks along. True if play stopped (a catch or a level clear).
    fn tick_snarks(&mut self, dt: f32) -> bool {
        let mut i = 0;
        while i < self.snarks.len() {
            let s = &mut self.snarks[i];
            s.elapsed += dt;
            if s.elapsed >= s.step_secs {
                s.elapsed -= s.step_secs;
                if s.leaving {
                    self.snarks.remove(i);
                    continue;
                }
                if self.step_snark(i) {
                    return true;
                }
            }
            let s = &mut self.snarks[i];
            s.motion.progress = (s.elapsed / s.step_secs).min(1.0);
            i += 1;
        }
        false
    }

    /// Takes one step for Snark `i`. True if play stopped.
    fn step_snark(&mut self, i: usize) -> bool {
        let others: Vec<Pos> = self
            .snarks
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, s)| s.pos)
            .collect();
        let around = snark::Surroundings {
            walls: &self.board.walls,
            nommer: self.nommer_pos(),
            others: &others,
            tuning: &self.cfg.tuning,
        };
        let left = self.snarks[i].step(&around, &mut self.rng);
        let s = &self.snarks[i];
        let (kind, pos, extras) = (s.kind, s.pos, s.extras);

        // A Scrambler, or a Snark with the Scrambling extra, rewrites the
        // number it leaves under the same rule, and on a Mixed board the
        // same badge. A Scrambler draws the new value from the board
        // stream, as it always has; the extra draws from the Snark
        // stream, so it never shifts the boards of later levels.
        if (kind == SnarkKind::Scrambler || extras.has(Ability::Scrambling))
            && left != pos
            && let Some((rule, badged)) = self
                .board
                .get(left)
                .map(|s| (s.rule, s.cell.badge.is_some()))
        {
            let tuning = &self.cfg.tuning;
            let rng = if kind == SnarkKind::Scrambler {
                &mut self.boards
            } else {
                &mut self.rng
            };
            let correct = rng.random_bool(tuning.snarks.scrambler_correct_chance);
            let value = self
                .board
                .fresh_value(&rule, self.level, correct, tuning, rng);
            self.board
                .set(left, board::Slot::dealt(&rule, value, badged));
            // The wrong number that was to hatch is gone.
            self.hatches.retain(|h| h.cell != left);
            if self.board.remaining() == 0 {
                self.board_cleared();
                return true;
            }
        }
        // A leap catches the Nommer on the cell it jumped over as well as
        // the one it landed on.
        let nommer = self.nommer_pos();
        if pos == nommer || self.snarks[i].leapt_over() == Some(nommer) {
            self.caught(kind, extras.badge());
            return true;
        }
        false
    }

    /// The extras a Snark of `kind` gets at this level and difficulty.
    fn draw_extras(&mut self, kind: SnarkKind) -> Extras {
        let (level, difficulty) = (self.level, self.cfg.difficulty);
        snark::draw_extras(kind, level, difficulty, &self.cfg.tuning, &mut self.rng)
    }

    /// Seconds until the next chance of a Reviver: a draw from the
    /// tuning's gap from its first level on, on a difficulty it comes on;
    /// else never.
    fn reviver_gap(&mut self) -> f32 {
        let tuning = &self.cfg.tuning;
        match tuning.reviver_from(self.cfg.difficulty) {
            Some(from) if self.level >= from => {
                self.rng.random_range(tuning.reviver.gap_secs.range())
            }
            _ => f32::INFINITY,
        }
    }

    /// Runs the armed cells' clocks, and hatches each that is due, in the
    /// order they were armed, unless the Nommer stands on it, a Snark
    /// does, or the board has no room for another Snark: then it waits.
    fn tick_hatches(&mut self, dt: f32) {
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

    /// Floats the Reviver along, restoring its ghost when it arrives and
    /// dropping it once it is off the board; and when the clock runs out
    /// and none is flying, sends one in if there is a ghost to restore.
    /// It never touches the Nommer.
    fn tick_reviver(&mut self, dt: f32) {
        if let Some(r) = &mut self.reviver {
            let speed = self.cfg.tuning.reviver.cells_per_sec;
            if let Some(cell) = r.fly(speed * dt) {
                self.board.revive(cell);
                r.leave(&mut self.rng);
            }
            if r.gone(self.board.w, self.board.h) {
                self.reviver = None;
            }
        }
        self.reviver_secs -= dt;
        if self.reviver_secs <= 0.0 {
            if self.reviver.is_none() {
                self.reviver = Reviver::enter(&self.board, &mut self.rng);
            }
            self.reviver_secs = self.reviver_gap();
        }
    }

    /// Queues a Snark at a random edge cell, if there is room for one.
    fn try_spawn(&mut self) {
        let tuning = &self.cfg.tuning;
        if self.snarks.len() + self.warnings.len() >= tuning.max_snarks(self.level) {
            return;
        }
        // The first Snark of the level a kind joins at is that kind.
        let newcomer = SnarkKind::ALL
            .into_iter()
            .find(|k| k.first_level(tuning) == self.level && self.spawns_this_level == 0);
        let unlocked: Vec<SnarkKind> = SnarkKind::ALL
            .into_iter()
            .filter(|k| k.first_level(tuning) <= self.level)
            .collect();
        let Some(kind) = newcomer.or_else(|| unlocked.choose(&mut self.rng).copied()) else {
            return;
        };

        let (w, h) = (self.board.w, self.board.h);
        let nommer = self.nommer_pos();
        let mut entries = Vec::new();
        for x in 0..w {
            entries.push((Pos { x, y: 0 }, Dir::Up));
            entries.push((Pos { x, y: h - 1 }, Dir::Down));
        }
        for y in 0..h {
            entries.push((Pos { x: 0, y }, Dir::Left));
            entries.push((Pos { x: w - 1, y }, Dir::Right));
        }
        // Never into a pocket still shut away.
        let walls = &self.board.walls;
        entries.retain(|(cell, _)| {
            *cell != nommer
                && self.warnings.iter().all(|w| w.cell != *cell)
                && !walls.cut_off(*cell)
        });

        let Some(&(cell, edge)) = entries.choose(&mut self.rng) else {
            return;
        };
        self.warnings.push(Warning {
            cell,
            edge,
            kind,
            remaining: self.cfg.tuning.timings.warning_secs,
        });
        self.spawns_this_level += 1;
        self.events.push(GameEvent::SnarkWarning);
    }
}

/// The Nommer's walking legs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Legs {
    out: bool,
    /// Walk frame, flipped on each move.
    stride: u8,
    /// Seconds stood still with the legs out.
    rest_secs: f32,
}

impl Legs {
    /// A move: legs out, the other foot forward.
    fn step(&mut self) {
        self.out = true;
        self.stride ^= 1;
        self.rest_secs = 0.0;
    }

    /// `dt` seconds standing still: tuck the legs away after `linger`.
    fn linger(&mut self, dt: f32, linger: f32) {
        if self.out {
            self.rest_secs += dt;
            self.out = self.rest_secs < linger;
        }
    }
}

/// The walls for a fresh `board` at `level`, as many as the tuning's
/// density asks for.
fn deal_walls(board: &Board, level: u32, tuning: &Tuning, rng: &mut StdRng) -> Walls {
    let none = Walls::none(board.w, board.h);
    let count = tuning.wall_count(level, none.inner_edges().len());
    Walls::generate(board.w, board.h, count, rng)
}

/// The board's main part starts here: the Nommer's cell at the start of
/// each level, which no pocket ever takes.
fn centre(board: &Board) -> Pos {
    Pos {
        x: board.w / 2,
        y: board.h / 2,
    }
}

fn still(p: Pos) -> Motion {
    Motion {
        from: p,
        to: p,
        progress: 1.0,
    }
}

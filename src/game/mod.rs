//! Game rules and state. Pure logic: no terminal, rendering or audio code.
//!
//! The public items in this file are the contract that `gfx`, `ui` and
//! `app` code against. Keep their names and signatures; add private
//! submodules and fields freely.

use std::time::Duration;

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
}

/// The rule for the current level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    MultiplesOf(u32),
    FactorsOf(u32),
    Primes,
    Equals(i64),
}

impl Rule {
    /// The rule line shown above the board, e.g. "MULTIPLES OF 7".
    pub fn title(&self) -> String {
        todo!("game: Rule::title")
    }
}

/// One board cell that still holds a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    /// Text drawn in the cell, at most 9 columns: "21", "7+5", "36÷3".
    pub label: String,
    /// Whether the cell fits the current rule.
    pub correct: bool,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SnarkKind {
    Drifter,
    Hopper,
    Stalker,
    Scrambler,
}

/// What the renderer needs to draw one Snark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnarkView {
    pub kind: SnarkKind,
    pub motion: Motion,
    /// Walk animation frame, 0 or 1. Flips on each step.
    pub frame: u8,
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
    /// Shows the level number and rule. `Continue` or 2.5 s → `Playing`.
    LevelIntro,
    Playing,
    Paused,
    /// Play is frozen after a wrong eat or a Snark catch. The text is the
    /// explanation. `Continue` → `Playing`, or `GameOver` if no lives left.
    Explaining(String),
    /// Board cleared; lasts about 1.5 s, then `Intermission` (after every
    /// third level) or `LevelIntro` for the next level.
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameConfig {
    pub mode: Mode,
    /// 1-based.
    pub start_level: u32,
    pub seed: u64,
    /// Grid size in cells, at least 6×5.
    pub grid_w: u16,
    pub grid_h: u16,
}

/// The whole game state.
pub struct Game {
    cfg: GameConfig,
}

impl Game {
    pub fn new(cfg: GameConfig) -> Self {
        let _ = cfg;
        todo!("game: Game::new")
    }

    pub fn handle(&mut self, action: Action) {
        let _ = action;
        todo!("game: Game::handle")
    }

    /// Advance by `dt`. The app calls this with fixed 1/60 s steps.
    pub fn tick(&mut self, dt: Duration) {
        let _ = dt;
        todo!("game: Game::tick")
    }

    /// Events since the last call, oldest first.
    pub fn take_events(&mut self) -> Vec<GameEvent> {
        todo!("game: Game::take_events")
    }

    pub fn phase(&self) -> &Phase {
        todo!("game: Game::phase")
    }
    pub fn rule(&self) -> &Rule {
        todo!("game: Game::rule")
    }
    pub fn mode(&self) -> Mode {
        self.cfg.mode
    }
    pub fn level(&self) -> u32 {
        todo!("game: Game::level")
    }
    pub fn score(&self) -> u64 {
        todo!("game: Game::score")
    }
    pub fn lives(&self) -> u8 {
        todo!("game: Game::lives")
    }
    /// (width, height) in cells.
    pub fn grid_size(&self) -> (u16, u16) {
        (self.cfg.grid_w, self.cfg.grid_h)
    }
    /// The value at `pos`, or `None` if eaten or off the board.
    pub fn cell(&self, pos: Pos) -> Option<&Cell> {
        let _ = pos;
        todo!("game: Game::cell")
    }
    /// Correct cells still on the board.
    pub fn remaining(&self) -> usize {
        todo!("game: Game::remaining")
    }
    pub fn nommer(&self) -> Motion {
        todo!("game: Game::nommer")
    }
    /// True for about 200 ms after an eat, for the chomp animation.
    pub fn nommer_chomping(&self) -> bool {
        todo!("game: Game::nommer_chomping")
    }
    pub fn snarks(&self) -> Vec<SnarkView> {
        todo!("game: Game::snarks")
    }
    pub fn warnings(&self) -> Vec<Warning> {
        todo!("game: Game::warnings")
    }
}

//! Every game-rule number of nomnum in one place.
//!
//! [`Tuning::default()`] is the game as designed. Each group below holds
//! the numbers for one part of the rules, and the formulas that combine
//! them with the level number are methods on [`Tuning`], so the shape of a
//! formula sits beside its numbers. The game reads all of them from the
//! `Tuning` it was started with; none are repeated in its code.
//!
//! Levels are 1-based. Rendering, sound and layout numbers are not game
//! rules and live with their code in the game crate.
//!
//! The numbers are not checked as they are read. A zero divisor, a range
//! with its ends swapped or a chance above 1 makes the game panic or hang,
//! so anything that builds a `Tuning` from outside the code (a file, a
//! flag) must call [`Tuning::validate`] first and refuse one that fails.
//!
//! The struct is serde-ready with `#[serde(default)]` on every group, so a
//! partial file fills the rest from the defaults.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

mod abilities;
mod demo;
mod gates;
mod mixed;
mod recipes;
mod tables;

pub use abilities::{Abilities, Ability, AbilityStage, Challenge, Hatching, Reviver};

pub use demo::Demo;
pub use gates::{
    GATE_PROBLEM_COLS, Gates, HELPER_PRIMES, HelperStage, Ladder, MAX_GATE_CHOICES, MAX_GATE_TRIES,
    MAX_GATES_PER_30, PowerUp, PowerUps,
};

pub use mixed::{MAX_BADGE, MIXED_KINDS, Mixed, MixedStage, RuleKind};

pub use recipes::{
    ADDITION_BUILDERS, DIVISION_BUILDERS, EQUALS_BUILDERS, FACTORS_BUILDERS, MAX_ADJUST, MAX_TABLE,
    MULTIPLES_BUILDERS, MULTIPLICATION_BUILDERS, ORDER_BUILDERS, ORDER_MIN_ANSWER, PRIMES_BUILDERS,
    Recipes, SUBTRACTION_BUILDERS, Stage, TABLES_BUILDERS,
};
pub use tables::Tables;

/// An inclusive range of values, drawn uniformly unless a field says
/// otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span<T> {
    pub min: T,
    pub max: T,
}

impl<T: Copy> Span<T> {
    pub const fn new(min: T, max: T) -> Self {
        Span { min, max }
    }

    /// `min..=max`, for drawing from.
    pub fn range(&self) -> RangeInclusive<T> {
        self.min..=self.max
    }
}

/// All the game-rule numbers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tuning {
    pub scoring: Scoring,
    pub lives: Lives,
    pub board: Board,
    pub multiples: Multiples,
    pub factors: Factors,
    pub primes: Primes,
    pub equals: Equals,
    pub snarks: Snarks,
    pub abilities: Abilities,
    pub reviver: Reviver,
    pub hatching: Hatching,
    pub difficulty: Difficulty,
    pub timings: Timings,
    pub music: Music,
    pub hints: Hints,
    pub marks: Marks,
    pub walls: Walls,
    pub gates: Gates,
    pub power_ups: PowerUps,
    pub mixed: Mixed,
    pub recipes: Recipes,
    pub operations: Operations,
    pub order: Order,
    pub tables: Tables,
    pub demo: Demo,
}

/// Points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scoring {
    /// Points for eating a correct cell, times the level number.
    pub correct_per_level: u64,
    /// Bonus points for clearing a level, times the level number.
    pub clear_per_level: u64,
}

impl Default for Scoring {
    fn default() -> Self {
        Scoring {
            correct_per_level: 5,
            clear_per_level: 25,
        }
    }
}

/// Lives and extra lives.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lives {
    /// Lives at the start of a game.
    pub start: u8,
    /// Most lives the player can hold; extra lives past it are lost.
    pub max: u8,
    /// Points between extra lives.
    pub points_per_extra: u64,
}

impl Default for Lives {
    fn default() -> Self {
        Lives {
            start: 5,
            max: 8,
            points_per_extra: 1000,
        }
    }
}

/// A board's size in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grid {
    /// Columns of cells.
    pub w: u16,
    /// Rows of cells.
    pub h: u16,
}

/// The board's size and how a fresh board is filled.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    /// Cells on a Normal board, whatever the terminal size (a Large board
    /// fills the window instead).
    pub normal_grid: Grid,
    /// Share of a board's cells that fit the rule, a fraction drawn once
    /// per board.
    pub correct_share: Span<f64>,
    /// Fewest correct cells per 30 cells, scaled up for bigger boards.
    pub min_correct_per_30: usize,
}

impl Default for Board {
    fn default() -> Self {
        Board {
            normal_grid: Grid { w: 6, h: 5 },
            correct_share: Span::new(0.36, 0.44),
            min_correct_per_30: 7,
        }
    }
}

/// MULTIPLES OF n.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Multiples {
    /// Smallest n at level 1.
    pub n_low_first: u32,
    /// Levels it takes for the smallest n to grow by one.
    pub n_low_every: u32,
    /// Largest n at level 1.
    pub n_high_first: u32,
    /// How much the largest n grows per level.
    pub n_high_per_level: u32,
    /// Largest n at any level.
    pub n_max: u32,
    /// Least gap between the smallest and the largest n.
    pub n_spread: u32,
    /// Largest k in k×n: values run up to this many times n.
    pub max_multiplier: u32,
    /// Tables whose multiples show by a digit pattern (2: even, 5: ends in
    /// 0 or 5, 10: ends in 0, 11: a repeated digit), so a player can spot
    /// them without doing the math. Recipes weight them down after the
    /// warm-up levels.
    pub pattern_tables: Vec<u32>,
    /// First level on which pattern tables must be rare.
    pub pattern_rare_from: u32,
    /// Largest share (0–1) of a level's table weight that pattern tables
    /// may carry from `pattern_rare_from` on; [`Tuning::validate`] checks
    /// it against the recipes.
    pub pattern_share_max: f64,
}

impl Default for Multiples {
    fn default() -> Self {
        Multiples {
            n_low_first: 2,
            n_low_every: 3,
            n_high_first: 5,
            n_high_per_level: 1,
            n_max: 12,
            n_spread: 3,
            max_multiplier: 12,
            pattern_tables: vec![2, 5, 10, 11],
            pattern_rare_from: 3,
            pattern_share_max: 0.15,
        }
    }
}

/// FACTORS OF t.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Factors {
    /// Smallest target at level 1.
    pub target_low_first: u32,
    /// How much the smallest target grows per level.
    pub target_low_per_level: u32,
    /// Largest value the smallest target reaches.
    pub target_low_max: u32,
    /// Largest target at level 1.
    pub target_high_first: u32,
    /// How much the largest target grows per level.
    pub target_high_per_level: u32,
    /// Largest target at any level.
    pub target_high_max: u32,
    /// Fewest divisors a target needs (1 and itself included), so that a
    /// board's right answers are mostly different factors.
    pub min_divisors: usize,
    /// Target used if no number in range has enough divisors.
    pub fallback_target: u32,
    /// Chance (0–1) that 1 joins a board's right answers, once, as a
    /// lesson; the target itself never does.
    pub one_answer_chance: f64,
}

impl Default for Factors {
    fn default() -> Self {
        Factors {
            target_low_first: 24,
            target_low_per_level: 4,
            target_low_max: 60,
            target_high_first: 48,
            target_high_per_level: 8,
            target_high_max: 100,
            min_divisors: 8,
            fallback_target: 36,
            one_answer_chance: 0.25,
        }
    }
}

/// PRIMES.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Primes {
    /// Largest number on the board at level 1.
    pub max_first: u32,
    /// How much the largest number grows per level.
    pub max_per_level: u32,
    /// Largest number on the board at any level.
    pub max_cap: u32,
}

impl Default for Primes {
    fn default() -> Self {
        Primes {
            max_first: 29,
            max_per_level: 15,
            max_cap: 150,
        }
    }
}

/// EQUALS t.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Equals {
    /// Smallest target at level 1.
    pub target_low_first: i64,
    /// How much the smallest target grows per level.
    pub target_low_per_level: i64,
    /// Largest value the smallest target reaches.
    pub target_low_max: i64,
    /// Largest target at level 1.
    pub target_high_first: i64,
    /// How much the largest target grows per level.
    pub target_high_per_level: i64,
    /// Largest target at any level.
    pub target_high_max: i64,
    /// The numbers either side of ×, the number outside brackets and the
    /// side of a square run over this range (from 2).
    pub times_factors: Span<i64>,
    /// The number taken away in subtract-to-target (from 2).
    pub sub_amount: Span<i64>,
    /// The divisor in a division fact (from 2); the tier caps it at 6, 8
    /// and then 10.
    pub divisor: Span<i64>,
    /// How an Equals board's wrong answers are made from a builder's
    /// right one.
    pub slips: Slips,
}

/// Weights of the slips an Equals wrong answer is built from. A slip
/// that can't apply to a builder's expression passes to the others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slips {
    /// One number of a right answer off by one or two: `4×7` for 24.
    pub operand_off: u32,
    /// A right answer's numbers with another operator: `4+6` for 24.
    pub swap_op: u32,
    /// A sum or difference that is right only with a carry or borrow
    /// slip: `19+5` (24) for 34 or 14.
    pub carry_slip: u32,
    /// Doubling where the label halves or squares: `½ of 12` or `12²`
    /// for 24.
    pub double_half: u32,
}

impl Default for Slips {
    fn default() -> Self {
        Slips {
            operand_off: 4,
            swap_op: 3,
            carry_slip: 2,
            double_half: 3,
        }
    }
}

impl Default for Equals {
    fn default() -> Self {
        Equals {
            target_low_first: 5,
            target_low_per_level: 1,
            target_low_max: 20,
            target_high_first: 13,
            target_high_per_level: 3,
            target_high_max: 60,
            times_factors: Span::new(2, 12),
            sub_amount: Span::new(1, 12),
            divisor: Span::new(2, 10),
            slips: Slips::default(),
        }
    }
}

/// The operation modes (Addition, Subtraction, Multiplication,
/// Division): weights of the slips their wrong answers are built from.
/// Every slip keeps the board's one operation and lands near the target;
/// one that can't apply to a builder passes to the others. A
/// times-then-adjust cell (`(2×3)+4`, `(30÷5)−2`) has slips of its own:
/// `adjust_slip`, `sign_slip` and `step_slip`. Their recipes are in
/// [`Recipes`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Operations {
    /// A number of a right answer off by one or two, or a dividend off by
    /// the divisor once or twice, a neighbouring fact: `7+6` for 12,
    /// `4×7` for 24, `35÷5` for 6.
    pub near_miss: u32,
    /// A sum or difference that is right only with a carry or borrow
    /// slip, a ten out: for Addition a sum a ten over the target, its
    /// carry dropped (`37+5` is 42, read as 32); for Subtraction a
    /// difference a ten under it, its borrow not made (`30−19` is 11,
    /// read as 21). Only from a recipe stage of tier 2 on: a first stage
    /// keeps to small facts.
    pub carry_slip: u32,
    /// A right answer's dividend over another divisor, a wrong division
    /// fact: `42÷6` for 6.
    pub wrong_fact: u32,
    /// A times-then-adjust cell with the number added or taken away off
    /// by one: `(2×3)+5` for 10.
    pub adjust_slip: u32,
    /// A times-then-adjust cell with the opposite sign: `(3×4)+2` for 10
    /// (it is `(3×4)−2`).
    pub sign_slip: u32,
    /// A times-then-adjust cell whose fact is one step along its table:
    /// `(2×4)+4` for 10 (it is `(2×3)+4`), `(35÷5)−2` for 4.
    pub step_slip: u32,
    /// Fewest different right answers a target should have among its
    /// stage's builders. A target with fewer is redrawn a few times (the
    /// first draw with enough stands); failing that, the first with at
    /// least two stands, which drops only the one-label boards such as
    /// `2×2`. With times-then-adjust cells nearly every Multiplication
    /// and Division target has five or more.
    pub variety: u32,
}

impl Default for Operations {
    fn default() -> Self {
        Operations {
            near_miss: 4,
            carry_slip: 2,
            wrong_fact: 3,
            adjust_slip: 3,
            sign_slip: 2,
            step_slip: 3,
            variety: 5,
        }
    }
}

/// Order of operations: weights of the slips its wrong answers are built
/// from. Most are a misreading worth the target: a cell read left to
/// right, ignoring that × and ÷ come first (`2+3×4`, worth 14, read as
/// 20), or read with its brackets left out (`(2+3)×4`, worth 20, read as
/// 14). The rest are near misses, a right cell with one number one or
/// two up or down, worth between a third of the target and about twice
/// it. A slip that can't apply to a builder passes to the others. The recipes are [`Recipes::order`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Order {
    /// A cell without brackets worth the target only when read left to
    /// right: `2+3×4` for 20.
    pub left_to_right: u32,
    /// A cell with brackets worth the target only when read without
    /// them: `(2+3)×4` for 14.
    pub no_brackets: u32,
    /// A right cell with one number one or two up or down, worth between
    /// a third of the target and about twice it: `3+3×4` for 14.
    pub near_miss: u32,
}

impl Default for Order {
    fn default() -> Self {
        Order {
            left_to_right: 4,
            no_brackets: 4,
            near_miss: 1,
        }
    }
}

/// What each kind of Snark does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snarks {
    /// Level at which Drifters join; the first Snark of that level is one.
    pub drifter_level: u32,
    /// Level at which Hoppers join.
    pub hopper_level: u32,
    /// Level at which Stalkers join.
    pub stalker_level: u32,
    /// Level at which Scramblers join.
    pub scrambler_level: u32,
    /// Steps a Hopper takes before it heads for the nearest edge.
    pub hopper_moves: Span<u32>,
    /// Steps a Stalker takes before it heads for the nearest edge.
    pub stalker_moves: Span<u32>,
    /// Steps a Scrambler takes before it heads for the nearest edge.
    pub scrambler_moves: Span<u32>,
    /// Chance (0–1) that a Stalker's step goes toward the Nommer.
    pub stalker_chase_chance: f64,
    /// A Stalker's seconds per step, as a multiple of the base step time.
    pub stalker_step_factor: f32,
    /// Chance (0–1) that a value a Scrambler leaves behind fits the rule.
    pub scrambler_correct_chance: f64,
    /// Steps a Drifter takes after its first turn at a wall before it
    /// heads for the nearest edge. A Drifter that meets no wall crosses
    /// the board in a straight line, whatever its width.
    pub drifter_wall_steps: u32,
}

impl Default for Snarks {
    fn default() -> Self {
        Snarks {
            drifter_level: 1,
            hopper_level: 2,
            stalker_level: 3,
            scrambler_level: 4,
            hopper_moves: Span::new(8, 12),
            stalker_moves: Span::new(14, 20),
            scrambler_moves: Span::new(12, 18),
            stalker_chase_chance: 0.8,
            stalker_step_factor: 1.4,
            scrambler_correct_chance: 0.4,
            drifter_wall_steps: 12,
        }
    }
}

/// How Snark pressure rises with the level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Difficulty {
    /// Most Snarks on the board at once at level 0, before growth.
    pub max_snarks_base: usize,
    /// Levels per extra Snark allowed on the board.
    pub max_snarks_every: usize,
    /// Most Snarks on the board at once at any level.
    pub max_snarks_cap: usize,
    /// Seconds between spawns at level 0, before the per-level drop.
    pub spawn_gap_base: f32,
    /// Seconds the spawn gap drops per level.
    pub spawn_gap_per_level: f32,
    /// Shortest spawn gap in seconds.
    pub spawn_gap_min: f32,
    /// Random spread of each spawn gap, as a fraction either way.
    pub spawn_jitter: f32,
    /// Seconds per Snark step at level 0, before the per-level drop.
    pub step_secs_base: f32,
    /// Seconds the Snark step time drops per level.
    pub step_secs_per_level: f32,
    /// Shortest Snark step time in seconds.
    pub step_secs_min: f32,
}

impl Default for Difficulty {
    fn default() -> Self {
        Difficulty {
            max_snarks_base: 1,
            max_snarks_every: 2,
            max_snarks_cap: 5,
            spawn_gap_base: 8.0,
            spawn_gap_per_level: 0.6,
            spawn_gap_min: 2.5,
            spawn_jitter: 0.2,
            step_secs_base: 1.1,
            step_secs_per_level: 0.07,
            step_secs_min: 0.35,
        }
    }
}

/// How long things take.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timings {
    /// Seconds the Nommer takes to slide one cell.
    pub nommer_move_secs: f32,
    /// Seconds the chomp animation lasts after an eat.
    pub chomp_secs: f32,
    /// Seconds the Nommer's legs stay out after it stops, before they
    /// tuck away.
    pub legs_linger_secs: f32,
    /// Seconds the level intro shows before play starts by itself.
    pub level_intro_secs: f32,
    /// Seconds the level-clear pause lasts.
    pub level_clear_secs: f32,
    /// Seconds the intermission lasts if not skipped.
    pub intermission_secs: f32,
    /// Seconds between a Snark's entry warning and its stepping in.
    pub warning_secs: f32,
    /// Seconds of play the message line explains a right answer for,
    /// unless the next right answer replaces it first.
    pub explainer_secs: f32,
    /// Seconds an explanation box (a catch, a wrong eat, a gate's wrong
    /// answer) ignores Continue after it opens, so the Space that ate, or
    /// its key repeat, cannot dismiss the box it just brought up.
    pub box_guard_secs: f32,
    /// An intermission follows every this many levels.
    pub intermission_every: u32,
}

impl Default for Timings {
    fn default() -> Self {
        Timings {
            nommer_move_secs: 0.1,
            chomp_secs: 0.2,
            legs_linger_secs: 0.3,
            level_intro_secs: 2.5,
            level_clear_secs: 1.5,
            intermission_secs: 6.0,
            warning_secs: 1.5,
            explainer_secs: 10.0,
            box_guard_secs: 0.4,
            intermission_every: 3,
        }
    }
}

/// When the music changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Music {
    /// Correct cells left (and at least one) when the music turns Hurry.
    pub hurry_at: usize,
}

impl Default for Music {
    fn default() -> Self {
        Music { hurry_at: 3 }
    }
}

/// Hint mode: the Nommer peeks at a nearby right answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hints {
    /// Farthest a correct cell may be for the Nommer to peek at it, in
    /// moves along the shortest path around walls (its own cell is 0).
    pub radius: u32,
    /// Seconds the Nommer must stand still before it peeks, drawn
    /// uniformly each time the wait restarts.
    pub delay_secs: Span<f32>,
}

impl Default for Hints {
    fn default() -> Self {
        Hints {
            radius: 3,
            delay_secs: Span::new(2.0, 5.0),
        }
    }
}

/// Crossing numbers out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    /// Last level on which a wrong eat crosses the number out by itself,
    /// once its explanation is closed; from the next level on, only the
    /// player's own crosses remain.
    pub auto_mark_through_level: u32,
    /// The marks bonus: how much each of the player's own crosses on a
    /// wrong number adds to the multiplier on a right eat's points (0.1
    /// takes 3 such crosses to ×1.3). Whole hundredths, 0.01–1.
    pub bonus_step: f64,
    /// Highest the multiplier goes, however many wrong numbers are
    /// crossed out. Whole hundredths, 1–10.
    pub bonus_max: f64,
    /// What each cross the player puts on a right answer takes off the
    /// multiplier for the rest of the level, even if the cross is cleared
    /// (0.2: two such crosses cost as much as four wrong numbers earn).
    /// Whole hundredths, 0–1.
    pub miss_cost: f64,
}

impl Default for Marks {
    fn default() -> Self {
        Marks {
            auto_mark_through_level: 5,
            bonus_step: 0.1,
            bonus_max: 2.0,
            miss_cost: 0.2,
        }
    }
}

/// `x` in whole hundredths, if it is one to within float error.
fn hundredths(x: f64) -> Option<u64> {
    let h = (x * 100.0).round();
    ((x * 100.0 - h).abs() < 1e-6 && h >= 0.0).then_some(h as u64)
}

/// Maze walls: edge walls between neighbouring cells, dealt per level so
/// every cell can still reach every other. They block the Nommer and
/// every Snark.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Walls {
    /// First level with walls; every level before it has none.
    pub from_level: u32,
    /// Share (0–1) of the board's inner edges (the grid lines between two
    /// cells) that hold a wall at `from_level`.
    pub density_first: f64,
    /// How much that share grows per level after `from_level`.
    pub density_per_level: f64,
    /// Largest share at any level.
    pub density_max: f64,
}

impl Default for Walls {
    fn default() -> Self {
        Walls {
            from_level: 2,
            density_first: 0.08,
            density_per_level: 0.02,
            density_max: 0.24,
        }
    }
}

/// Largest wall share [`Tuning::validate`] accepts. A connected 6×5 board
/// keeps at least 29 of its 49 inner edges open, so at most 20 (0.41) can
/// be walls; well below that the board stays a playfield, not a corridor.
pub const MAX_WALL_DENSITY: f64 = 0.35;

/// Highest level [`Tuning::validate`] checks the formulas at.
const CHECKED_LEVELS: u32 = 99;

impl Tuning {
    /// Every reason these numbers can't be played, or `Ok` if none.
    /// [`Tuning::default`] always passes.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut bad = Vec::new();
        fn need(bad: &mut Vec<String>, ok: bool, what: &str) {
            if !ok {
                bad.push(what.to_string());
            }
        }
        fn chance(x: f64) -> bool {
            (0.0..=1.0).contains(&x)
        }
        fn ordered<T: PartialOrd>(s: &Span<T>) -> bool {
            s.min <= s.max
        }

        need(
            &mut bad,
            self.lives.points_per_extra > 0,
            "lives.points_per_extra must be above 0",
        );
        need(
            &mut bad,
            self.lives.start >= 1,
            "lives.start must be at least 1",
        );
        need(
            &mut bad,
            self.lives.start <= self.lives.max,
            "lives.start must not exceed lives.max",
        );

        let b = &self.board;
        need(
            &mut bad,
            ordered(&b.correct_share),
            "board.correct_share: min above max",
        );
        need(
            &mut bad,
            chance(b.correct_share.min) && chance(b.correct_share.max),
            "board.correct_share must lie in 0..=1",
        );

        let m = &self.multiples;
        need(
            &mut bad,
            m.n_low_every > 0,
            "multiples.n_low_every must be above 0",
        );
        need(
            &mut bad,
            m.max_multiplier >= 2,
            "multiples.max_multiplier must be at least 2",
        );
        need(
            &mut bad,
            m.n_spread <= m.n_high_first.min(m.n_max),
            "multiples.n_spread must not exceed n_high_first or n_max",
        );
        need(
            &mut bad,
            chance(m.pattern_share_max),
            "multiples.pattern_share_max must lie in 0..=1",
        );
        need(
            &mut bad,
            chance(self.factors.one_answer_chance),
            "factors.one_answer_chance must lie in 0..=1",
        );

        let e = &self.equals;
        for (span, name) in [
            (&e.times_factors, "equals.times_factors"),
            (&e.sub_amount, "equals.sub_amount"),
            (&e.divisor, "equals.divisor"),
        ] {
            need(&mut bad, ordered(span), &format!("{name}: min above max"));
        }
        need(
            &mut bad,
            e.divisor.min >= 1,
            "equals.divisor must not include 0",
        );
        let o = &self.operations;
        need(
            &mut bad,
            o.near_miss > 0,
            "operations.near_miss must be above 0: every builder can make one",
        );
        need(
            &mut bad,
            o.adjust_slip + o.sign_slip + o.step_slip > 0,
            "operations.adjust_slip, sign_slip and step_slip can't all be 0: \
             times-then-adjust cells need a wrong answer",
        );
        need(
            &mut bad,
            self.order.near_miss > 0,
            "order.near_miss must be above 0: every Order builder can make one",
        );

        let k = &self.snarks;
        for (span, name) in [
            (&k.hopper_moves, "snarks.hopper_moves"),
            (&k.stalker_moves, "snarks.stalker_moves"),
            (&k.scrambler_moves, "snarks.scrambler_moves"),
        ] {
            need(&mut bad, ordered(span), &format!("{name}: min above max"));
        }
        need(
            &mut bad,
            chance(k.stalker_chase_chance),
            "snarks.stalker_chase_chance must lie in 0..=1",
        );
        need(
            &mut bad,
            chance(k.scrambler_correct_chance),
            "snarks.scrambler_correct_chance must lie in 0..=1",
        );

        let d = &self.difficulty;
        need(
            &mut bad,
            d.max_snarks_every > 0,
            "difficulty.max_snarks_every must be above 0",
        );
        need(
            &mut bad,
            (0.0..1.0).contains(&d.spawn_jitter),
            "difficulty.spawn_jitter must lie in 0..1",
        );
        need(
            &mut bad,
            d.spawn_gap_min > 0.0,
            "difficulty.spawn_gap_min must be above 0",
        );
        need(
            &mut bad,
            d.step_secs_min > 0.0,
            "difficulty.step_secs_min must be above 0",
        );

        need(
            &mut bad,
            self.timings.intermission_every > 0,
            "timings.intermission_every must be above 0",
        );
        need(
            &mut bad,
            self.timings.explainer_secs > 0.0,
            "timings.explainer_secs must be above 0",
        );
        need(
            &mut bad,
            self.timings.box_guard_secs.is_finite()
                && (0.0..3.0).contains(&self.timings.box_guard_secs),
            "timings.box_guard_secs must be 0 or more and below 3",
        );
        need(
            &mut bad,
            ordered(&self.hints.delay_secs),
            "hints.delay_secs: min above max",
        );
        let w = &self.walls;
        need(
            &mut bad,
            w.from_level >= 2,
            "walls.from_level must be at least 2: level 1 has no walls",
        );
        for (x, name) in [
            (w.density_first, "walls.density_first"),
            (w.density_max, "walls.density_max"),
        ] {
            need(
                &mut bad,
                (0.0..=MAX_WALL_DENSITY).contains(&x),
                &format!("{name} must lie in 0..={MAX_WALL_DENSITY}"),
            );
        }
        need(
            &mut bad,
            (0.0..=MAX_WALL_DENSITY).contains(&w.density_per_level),
            &format!("walls.density_per_level must lie in 0..={MAX_WALL_DENSITY}"),
        );
        need(
            &mut bad,
            w.density_first <= w.density_max,
            "walls.density_first must not exceed walls.density_max",
        );
        let mk = &self.marks;
        need(
            &mut bad,
            (0.01..=1.0).contains(&mk.bonus_step) && hundredths(mk.bonus_step).is_some(),
            "marks.bonus_step must be whole hundredths in 0.01..=1",
        );
        need(
            &mut bad,
            (1.0..=10.0).contains(&mk.bonus_max) && hundredths(mk.bonus_max).is_some(),
            "marks.bonus_max must be whole hundredths in 1..=10",
        );
        need(
            &mut bad,
            (0.0..=1.0).contains(&mk.miss_cost) && hundredths(mk.miss_cost).is_some(),
            "marks.miss_cost must be whole hundredths in 0..=1",
        );
        self.check_mixed(&mut bad);
        self.check_abilities(&mut bad);
        self.check_gates(&mut bad);
        self.check_demo(&mut bad);
        self.check_tables_mode(&mut bad);
        bad.extend(self.recipes.problems());

        // The formulas only run when the fields they divide or subtract by
        // are sound; then every level's range must come out the right way
        // round, whatever the individual numbers are.
        if bad.is_empty() {
            for level in 1..=CHECKED_LEVELS {
                let (lo, hi) = self.multiples_range(level);
                need(
                    &mut bad,
                    lo >= 1 && lo <= hi,
                    &format!("multiples range is empty at level {level}"),
                );
                need(
                    &mut bad,
                    self.multiples_range(level).0 >= 2,
                    &format!("multiples range starts below 2 at level {level}"),
                );
                let (lo, hi) = self.factors_range(level);
                need(
                    &mut bad,
                    lo >= 1 && lo <= hi,
                    &format!("factors range is empty at level {level}"),
                );
                let (lo, hi) = self.equals_range(level);
                need(
                    &mut bad,
                    lo >= 1 && lo <= hi,
                    &format!("equals range is empty at level {level}"),
                );
                need(
                    &mut bad,
                    self.primes_max(level) >= 2,
                    &format!("primes_max below 2 at level {level}"),
                );
                self.check_tables(level, &mut bad);
                self.check_badges(level, &mut bad);
                let targets = self.factors_targets(level);
                need(
                    &mut bad,
                    targets.is_empty() || targets.iter().any(|(_, w)| *w > 0),
                    &format!("recipes.factors: every target weighs 0 at level {level}"),
                );
            }
        }
        if bad.is_empty() { Ok(()) } else { Err(bad) }
    }

    /// Points for a correct eat at `level`.
    pub fn eat_points(&self, level: u32) -> u64 {
        self.scoring.correct_per_level * u64::from(level)
    }

    /// The marks bonus multiplier, in hundredths (130 is ×1.3), with
    /// `wrong` of the player's own crosses on wrong numbers now and
    /// `misses` crosses put on right answers this level: 1 + `bonus_step`
    /// × `wrong` − `miss_cost` × `misses`, held between ×1 and
    /// `bonus_max`.
    pub fn mark_multiplier(&self, wrong: u32, misses: u32) -> u64 {
        let m = &self.marks;
        let step = hundredths(m.bonus_step).unwrap_or(0) as i64;
        let cost = hundredths(m.miss_cost).unwrap_or(0) as i64;
        let max = hundredths(m.bonus_max).unwrap_or(100).max(100) as i64;
        let raw = 100 + step * i64::from(wrong) - cost * i64::from(misses);
        raw.clamp(100, max) as u64
    }

    /// Points for a correct eat at `level` with `wrong` of the player's
    /// own crosses on wrong numbers: [`Tuning::eat_points`] times
    /// [`Tuning::mark_multiplier`], to the nearest whole point, a half
    /// rounding up. Whole numbers all the way, so no float rounding can
    /// move a score.
    pub fn marked_eat_points(&self, level: u32, wrong: u32, misses: u32) -> u64 {
        (self.eat_points(level) * self.mark_multiplier(wrong, misses) + 50) / 100
    }

    /// Bonus for clearing `level`.
    pub fn clear_bonus(&self, level: u32) -> u64 {
        self.scoring.clear_per_level * u64::from(level)
    }

    /// Fewest correct cells on a board of `cells` cells.
    pub fn min_correct(&self, cells: usize) -> usize {
        (self.board.min_correct_per_30 * cells).div_ceil(30)
    }

    /// The range n is drawn from in MULTIPLES OF n at `level` (≥ 1).
    pub fn multiples_range(&self, level: u32) -> (u32, u32) {
        let m = &self.multiples;
        let hi = (m.n_high_first + m.n_high_per_level * (level - 1)).min(m.n_max);
        let lo = (m.n_low_first + (level - 1) / m.n_low_every).min(hi - m.n_spread);
        (lo, hi)
    }

    /// The range the target is drawn from in FACTORS OF t at `level` (≥ 1).
    pub fn factors_range(&self, level: u32) -> (u32, u32) {
        let f = &self.factors;
        let hi =
            (f.target_high_first + f.target_high_per_level * (level - 1)).min(f.target_high_max);
        let lo = (f.target_low_first + f.target_low_per_level * (level - 1)).min(f.target_low_max);
        (lo, hi)
    }

    /// The tables MULTIPLES OF n draws from at `level` (≥ 1), each with
    /// its weight from the level's recipe.
    pub fn multiples_tables(&self, level: u32) -> Vec<(u32, u32)> {
        let (lo, hi) = self.multiples_range(level);
        let stage = Recipes::stage(&self.recipes.multiples, level);
        (lo..=hi)
            .map(|n| (n, stage.map_or(1, |s| s.target_weight(n))))
            .collect()
    }

    /// The targets FACTORS OF t draws from at `level` (≥ 1): those in
    /// range with enough divisors, each with its weight from the level's
    /// recipe. Empty if none has enough, and the fallback target is used.
    pub fn factors_targets(&self, level: u32) -> Vec<(u32, u32)> {
        let (lo, hi) = self.factors_range(level);
        let stage = Recipes::stage(&self.recipes.factors, level);
        (lo..=hi)
            .filter(|t| (1..=*t).filter(|d| t % d == 0).count() >= self.factors.min_divisors)
            .map(|t| (t, stage.map_or(1, |s| s.target_weight(t))))
            .collect()
    }

    /// Checks the table weights at `level`: some table can be drawn, and
    /// after the warm-up levels the pattern tables are rare.
    fn check_tables(&self, level: u32, bad: &mut Vec<String>) {
        let m = &self.multiples;
        let tables = self.multiples_tables(level);
        let total: u32 = tables.iter().map(|(_, w)| w).sum();
        if total == 0 {
            bad.push(format!(
                "recipes.multiples: every table weighs 0 at level {level}"
            ));
            return;
        }
        let pattern: u32 = tables
            .iter()
            .filter(|(n, _)| m.pattern_tables.contains(n))
            .map(|(_, w)| w)
            .sum();
        if level >= m.pattern_rare_from
            && f64::from(pattern) > m.pattern_share_max * f64::from(total)
        {
            bad.push(format!(
                "recipes.multiples: pattern tables weigh more than \
                 multiples.pattern_share_max at level {level}"
            ));
        }
    }

    /// Largest number on a PRIMES board at `level` (≥ 1).
    pub fn primes_max(&self, level: u32) -> u32 {
        let p = &self.primes;
        (p.max_first + p.max_per_level * (level - 1)).min(p.max_cap)
    }

    /// The range the target is drawn from in EQUALS t at `level` (≥ 1).
    pub fn equals_range(&self, level: u32) -> (i64, i64) {
        let e = &self.equals;
        let l = i64::from(level) - 1;
        (
            (e.target_low_first + e.target_low_per_level * l).min(e.target_low_max),
            (e.target_high_first + e.target_high_per_level * l).min(e.target_high_max),
        )
    }

    /// Most Snarks on the board at once at `level`.
    pub fn max_snarks(&self, level: u32) -> usize {
        let d = &self.difficulty;
        (d.max_snarks_base + level as usize / d.max_snarks_every).min(d.max_snarks_cap)
    }

    /// Mean seconds between Snark spawns at `level`, before jitter.
    pub fn spawn_gap(&self, level: u32) -> f32 {
        let d = &self.difficulty;
        (d.spawn_gap_base - d.spawn_gap_per_level * level as f32).max(d.spawn_gap_min)
    }

    /// The factor each spawn gap is multiplied by, drawn uniformly.
    pub fn spawn_jitter_range(&self) -> RangeInclusive<f32> {
        let j = self.difficulty.spawn_jitter;
        (1.0 - j)..=(1.0 + j)
    }

    /// Seconds per Snark step at `level` (a Stalker takes longer).
    pub fn step_secs(&self, level: u32) -> f32 {
        let d = &self.difficulty;
        (d.step_secs_base - d.step_secs_per_level * level as f32).max(d.step_secs_min)
    }

    /// Whether clearing `level` leads to an intermission.
    pub fn intermission_after(&self, level: u32) -> bool {
        level.is_multiple_of(self.timings.intermission_every)
    }

    /// Share of a board's inner edges that hold a wall at `level`: none
    /// before `walls.from_level`, then rising to `walls.density_max`.
    pub fn wall_density(&self, level: u32) -> f64 {
        let w = &self.walls;
        if level < w.from_level {
            return 0.0;
        }
        let grown = w.density_first + w.density_per_level * f64::from(level - w.from_level);
        grown.min(w.density_max)
    }

    /// Walls on a board with `inner_edges` edges between neighbouring
    /// cells at `level`, rounded to the nearest whole wall.
    pub fn wall_count(&self, level: u32, inner_edges: usize) -> usize {
        (self.wall_density(level) * inner_edges as f64).round() as usize
    }

    /// Whether the music should hurry with `left` correct cells left.
    pub fn hurry(&self, left: usize) -> bool {
        (1..=self.music.hurry_at).contains(&left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_match_the_design() {
        let t = Tuning::default();
        assert_eq!(t.multiples_range(1), (2, 5));
        assert_eq!(t.multiples_range(30), (9, 12));
        assert_eq!(t.factors_range(1), (24, 48));
        assert_eq!(t.factors_range(20), (60, 100));
        assert_eq!(t.primes_max(1), 29);
        assert_eq!(t.primes_max(50), 150);
        assert_eq!(t.equals_range(1), (5, 13));
        assert_eq!(t.equals_range(30), (20, 60));
        assert_eq!(t.min_correct(30), 7);
        assert_eq!(t.min_correct(31), 8);
        assert_eq!((t.eat_points(3), t.clear_bonus(3)), (15, 75));
        let mult: Vec<u64> = [0, 1, 3, 10, 11, 40]
            .map(|n| t.mark_multiplier(n, 0))
            .into();
        assert_eq!(mult, [100, 110, 130, 200, 200, 200]);
        // Each miss takes 0.2, never below ×1 and never past the cap.
        let missed: Vec<u64> = [(3, 1), (3, 2), (1, 1), (0, 4), (12, 1), (20, 0)]
            .map(|(n, m)| t.mark_multiplier(n, m))
            .into();
        assert_eq!(missed, [110, 100, 100, 100, 200, 200]);
        // 5 × 1.1 = 5.5 rounds up to 6; 15 × 1.3 = 19.5 to 20; 10 × 1.3
        // is 13 exactly; the cap holds at ×2.
        assert_eq!(t.marked_eat_points(1, 0, 0), 5);
        assert_eq!(t.marked_eat_points(1, 1, 0), 6);
        assert_eq!(t.marked_eat_points(3, 3, 0), 20);
        assert_eq!(t.marked_eat_points(2, 3, 0), 13);
        assert_eq!(t.marked_eat_points(1, 2, 0), 6);
        assert_eq!(t.marked_eat_points(4, 25, 0), 40);
        // The step and the cap come from the tuning.
        let mut tuned = Tuning::default();
        tuned.marks.bonus_step = 0.25;
        tuned.marks.bonus_max = 1.5;
        assert_eq!(tuned.validate(), Ok(()));
        let mult: Vec<u64> = [0, 1, 2, 3].map(|n| tuned.mark_multiplier(n, 0)).into();
        assert_eq!(mult, [100, 125, 150, 150]);
        assert_eq!(tuned.marked_eat_points(1, 1, 0), 6, "6.25 rounds down");
        assert_eq!(t.max_snarks(1), 1);
        assert_eq!(t.max_snarks(12), 5);
        assert!((t.spawn_gap(4) - 5.6).abs() < 1e-4);
        assert!((t.step_secs(12) - 0.35).abs() < 1e-6);
        assert!(t.intermission_after(3) && !t.intermission_after(4));
        assert!(!t.hurry(0) && t.hurry(1) && t.hurry(3) && !t.hurry(4));
        // A 6×5 board has 49 inner edges.
        let walls: Vec<usize> = (1..=12).map(|l| t.wall_count(l, 49)).collect();
        assert_eq!(walls, [0, 4, 5, 6, 7, 8, 9, 10, 11, 12, 12, 12]);
    }

    /// The jitter range is built from a fraction; it must come out as the
    /// exact `0.8..=1.2` the game drew from before, or seeded games drift.
    #[test]
    fn jitter_range_is_exact() {
        assert_eq!(Tuning::default().spawn_jitter_range(), 0.8..=1.2);
    }

    #[test]
    fn the_default_is_playable() {
        assert_eq!(Tuning::default().validate(), Ok(()));
    }

    /// Each value that would panic or hang the game is named.
    #[test]
    fn unplayable_values_are_named() {
        let fails = |edit: fn(&mut Tuning), field: &str| {
            let mut t = Tuning::default();
            edit(&mut t);
            let errs = t.validate().expect_err(field);
            assert!(errs.iter().any(|e| e.contains(field)), "{field}: {errs:?}");
        };
        fails(|t| t.lives.points_per_extra = 0, "lives.points_per_extra");
        fails(|t| t.multiples.n_low_every = 0, "multiples.n_low_every");
        fails(|t| t.multiples.n_spread = 9, "multiples.n_spread");
        fails(
            |t| t.multiples.max_multiplier = 1,
            "multiples.max_multiplier",
        );
        fails(
            |t| t.difficulty.max_snarks_every = 0,
            "difficulty.max_snarks_every",
        );
        fails(|t| t.equals.divisor = Span::new(0, 4), "equals.divisor");
        fails(
            |t| t.snarks.hopper_moves = Span::new(9, 3),
            "snarks.hopper_moves",
        );
        fails(
            |t| t.hints.delay_secs = Span::new(5.0, 2.0),
            "hints.delay_secs",
        );
        fails(
            |t| t.factors.one_answer_chance = 1.5,
            "factors.one_answer_chance",
        );
        fails(
            |t| t.timings.intermission_every = 0,
            "timings.intermission_every",
        );
        fails(
            |t| t.timings.box_guard_secs = -0.1,
            "timings.box_guard_secs",
        );
        fails(|t| t.timings.box_guard_secs = 3.0, "timings.box_guard_secs");
        fails(
            |t| t.timings.box_guard_secs = f32::NAN,
            "timings.box_guard_secs",
        );
        fails(|t| t.timings.explainer_secs = 0.0, "timings.explainer_secs");
        fails(
            |t| t.timings.explainer_secs = f32::NAN,
            "timings.explainer_secs",
        );
        fails(|t| t.marks.bonus_step = 0.0, "marks.bonus_step");
        fails(|t| t.marks.bonus_step = 1.5, "marks.bonus_step");
        fails(|t| t.marks.bonus_step = 0.125, "marks.bonus_step");
        fails(|t| t.marks.bonus_step = f64::NAN, "marks.bonus_step");
        fails(|t| t.marks.bonus_max = 0.9, "marks.bonus_max");
        fails(|t| t.marks.bonus_max = 11.0, "marks.bonus_max");
        fails(|t| t.marks.bonus_max = 1.555, "marks.bonus_max");
        fails(|t| t.marks.miss_cost = -0.1, "marks.miss_cost");
        fails(|t| t.marks.miss_cost = 1.5, "marks.miss_cost");
        fails(|t| t.marks.miss_cost = 0.225, "marks.miss_cost");
        fails(|t| t.marks.miss_cost = f64::NAN, "marks.miss_cost");
        fails(|t| t.walls.from_level = 1, "walls.from_level");
        fails(|t| t.walls.density_first = -0.1, "walls.density_first");
        fails(|t| t.walls.density_max = 0.5, "walls.density_max");
        fails(
            |t| t.walls.density_per_level = f64::NAN,
            "walls.density_per_level",
        );
        fails(
            |t| {
                t.walls.density_first = 0.3;
                t.walls.density_max = 0.2;
            },
            "walls.density_first must not exceed",
        );
        // Sound fields, unsound together: the low end overtakes the high.
        fails(
            |t| t.factors.target_low_first = 500,
            "factors range is empty",
        );
    }

    /// Mixed deals two kinds at first and four from level 5, and a Mixed
    /// stage the game can't deal is named.
    #[test]
    fn mixed_stages_are_checked() {
        use RuleKind::*;
        let t = Tuning::default();
        let counts: Vec<usize> = (1..=8).map(|l| t.mixed_kinds(l).len()).collect();
        assert_eq!(counts, [2, 2, 3, 3, 4, 4, 4, 4]);
        assert_eq!(t.mixed_kinds(99), RuleKind::MIXED);

        let fails = |edit: fn(&mut Tuning), what: &str| {
            let mut t = Tuning::default();
            edit(&mut t);
            let errs = t.validate().expect_err(what);
            assert!(errs.iter().any(|e| e.contains(what)), "{what}: {errs:?}");
        };
        fails(
            |t| t.mixed.stages.clear(),
            "mixed.stages must start at level 1",
        );
        fails(
            |t| t.mixed.stages[0].from_level = 2,
            "mixed.stages must start at level 1",
        );
        fails(
            |t| t.mixed.stages[2].from_level = 3,
            "mixed.stages must start at rising levels",
        );
        fails(
            |t| t.mixed.stages[0].kinds = vec![Primes],
            "deals 1 kinds, not 2 to 4",
        );
        fails(
            |t| t.mixed.stages[2].kinds.push(Primes),
            "deals 5 kinds, not 2 to 4",
        );
        fails(
            |t| t.mixed.stages[1].kinds = vec![Factors, Factors],
            "a kind is listed twice",
        );
        // The operation modes stay out of Mixed.
        fails(
            |t| t.mixed.stages[0].kinds.push(Addition),
            "Mixed does not deal Addition",
        );
        fails(
            |t| t.mixed.stages[2].kinds[0] = Division,
            "Mixed does not deal Division",
        );
        fails(
            |t| t.mixed.badge_max = 100,
            "mixed.badge_max must be at most 99",
        );
        // Too small for the Equals targets a level reaches, or for every
        // table of a level.
        fails(
            |t| t.mixed.badge_max = 40,
            "mixed.badge_max leaves Equals no number at level",
        );
        fails(
            |t| {
                t.mixed.stages[0].kinds = vec![Multiples, Primes];
                t.mixed.badge_max = 1;
                t.factors.fallback_target = 1;
            },
            "mixed.badge_max leaves Multiples no number at level 1",
        );
        // Every Factors target is a three-digit one: 100 alone.
        let mut t = Tuning::default();
        t.factors.target_low_first = 100;
        t.factors.target_low_max = 100;
        t.factors.target_high_first = 100;
        let errs = t.validate().expect_err("no Factors target for a badge");
        let want = |l: u32| format!("mixed.badge_max leaves Factors no number at level {l}");
        assert_eq!(errs.first(), Some(&want(3)), "{errs:?}");
        assert!(
            errs.iter()
                .all(|e| *e == want(3) || e.starts_with("mixed.badge_max leaves Factors")),
            "{errs:?}"
        );
        fails(
            |t| t.factors.fallback_target = 120,
            "factors.fallback_target must not exceed mixed.badge_max",
        );
    }

    /// Extras start at level 6 and grow, one stage per level, and a table
    /// or chance the game can't use is named.
    #[test]
    fn ability_stages_are_checked() {
        use Ability::*;
        let t = Tuning::default();
        let at = |level| Tuning::ability_stage(&t.abilities.normal, level).unwrap();
        // Nothing before level 6: games below it play as before.
        for level in 1..=5 {
            assert_eq!(at(level).chance, 0.0, "level {level}");
        }
        assert_eq!(at(6).abilities, [Wanderer]);
        assert_eq!(at(7).abilities, [Wanderer, Scrambling]);
        assert_eq!(at(8).abilities, [Wanderer, Scrambling, Chaser]);
        assert_eq!((at(9).abilities.len(), at(9).most), (4, 1));
        assert_eq!((at(11).most, at(40).chance), (2, 0.75));
        assert_eq!(t.reviver.from_level, 7);
        assert_eq!(Tuning::ability_stage(&[], 3), None);
        assert_eq!(t.abilities.table(Challenge::Normal), t.abilities.normal);

        let fails = |edit: fn(&mut Tuning), what: &str| {
            let mut t = Tuning::default();
            edit(&mut t);
            let errs = t.validate().expect_err(what);
            assert!(errs.iter().any(|e| e.contains(what)), "{what}: {errs:?}");
        };
        fails(
            |t| t.abilities.normal.clear(),
            "abilities.normal must start at level 1",
        );
        fails(
            |t| t.abilities.normal[0].from_level = 2,
            "abilities.normal must start at level 1",
        );
        fails(
            |t| t.abilities.normal[2].from_level = 6,
            "abilities.normal must start at rising levels",
        );
        fails(
            |t| t.abilities.normal[1].chance = 1.5,
            "from level 6: chance must lie in 0..=1",
        );
        fails(
            |t| t.abilities.normal[1].abilities.clear(),
            "from level 6: a chance above 0 needs abilities",
        );
        fails(
            |t| t.abilities.normal[1].abilities.push(Wanderer),
            "from level 6: an ability is listed twice",
        );
        fails(
            |t| t.abilities.normal[4].most = 0,
            "from level 9: most must lie in 1..=4",
        );
        fails(
            |t| t.abilities.normal[4].most = 5,
            "from level 9: most must lie in 1..=4",
        );
        fails(|t| t.abilities.jump_chance = -0.1, "abilities.jump_chance");
        fails(
            |t| t.abilities.chase_chance = f64::NAN,
            "abilities.chase_chance",
        );
        fails(
            |t| t.abilities.wander_chance = 2.0,
            "abilities.wander_chance",
        );
        fails(|t| t.reviver.from_level = 0, "reviver.from_level");
        fails(|t| t.reviver.cells_per_sec = 0.0, "reviver.cells_per_sec");
        fails(
            |t| t.reviver.gap_secs = Span::new(9.0, 3.0),
            "reviver.gap_secs: min above max",
        );
        fails(
            |t| t.reviver.gap_secs = Span::new(0.0, 3.0),
            "reviver.gap_secs must be above 0",
        );
        fails(
            |t| t.reviver.gap_secs = Span::new(3.0, f32::INFINITY),
            "reviver.gap_secs must be finite",
        );
        fails(
            |t| t.reviver.gap_secs = Span::new(f32::INFINITY, f32::INFINITY),
            "reviver.gap_secs must be finite",
        );
        // The tables round-trip through a file.
        let back: Tuning = toml::from_str(&toml::to_string(&t).unwrap()).unwrap();
        assert_eq!(back.abilities, t.abilities);
        assert_eq!((back.reviver, back.hatching), (t.reviver, t.hatching));
    }

    /// Hard and Extra hard have tables of their own, each checked and
    /// named like Normal's; at every level each gives at least the chance,
    /// the abilities and the most of the one below it, and somewhere more.
    #[test]
    fn harder_tables_give_more_sooner() {
        use Ability::*;
        let t = Tuning::default();
        let at = |d, level| Tuning::ability_stage(t.abilities.table(d), level).unwrap();
        assert_eq!(t.abilities.table(Challenge::Hard), t.abilities.hard);
        assert_eq!(
            t.abilities.table(Challenge::ExtraHard),
            t.abilities.extra_hard
        );
        // The first extras: level 6 on Normal, 4 on Hard, 3 on Extra hard.
        let first = |d| (1..=99).find(|l| at(d, *l).chance > 0.0);
        assert_eq!(first(Challenge::Normal), Some(6));
        assert_eq!(first(Challenge::Hard), Some(4));
        assert_eq!(first(Challenge::ExtraHard), Some(3));
        assert_eq!(at(Challenge::Hard, 7).abilities.len(), 4);
        assert_eq!(at(Challenge::ExtraHard, 6).abilities.len(), 4);
        assert_eq!(at(Challenge::ExtraHard, 3).abilities, [Wanderer]);
        for pair in Challenge::ALL.windows(2) {
            let (easy, hard) = (pair[0], pair[1]);
            let mut more = false;
            for level in 1..=CHECKED_LEVELS {
                let (e, h) = (at(easy, level), at(hard, level));
                assert!(h.chance >= e.chance, "{hard:?} level {level}");
                assert!(h.most >= e.most, "{hard:?} level {level}");
                assert!(
                    e.abilities.iter().all(|a| h.abilities.contains(a)),
                    "{hard:?} level {level}"
                );
                more |= h.chance > e.chance;
            }
            assert!(more, "{hard:?} gives no more than {easy:?}");
        }

        let fails = |edit: fn(&mut Tuning), what: &str| {
            let mut t = Tuning::default();
            edit(&mut t);
            let errs = t.validate().expect_err(what);
            assert!(errs.iter().any(|e| e.contains(what)), "{what}: {errs:?}");
        };
        fails(
            |t| t.abilities.hard[0].from_level = 2,
            "abilities.hard must start at level 1",
        );
        fails(
            |t| t.abilities.extra_hard[3].from_level = 3,
            "abilities.extra_hard must start at rising levels",
        );
        fails(
            |t| t.abilities.hard[1].chance = -0.5,
            "abilities.hard from level 4: chance must lie in 0..=1",
        );
        fails(
            |t| t.abilities.extra_hard[1].abilities.clear(),
            "abilities.extra_hard from level 3: a chance above 0 needs abilities",
        );
        fails(
            |t| t.abilities.extra_hard[6].most = 9,
            "abilities.extra_hard from level 10: most must lie in 1..=4",
        );
    }

    /// The Reviver comes on Hard and up only; hatching on Extra hard only;
    /// hatching's numbers are checked.
    #[test]
    fn reviver_and_hatching_by_difficulty() {
        let t = Tuning::default();
        assert_eq!(t.reviver_from(Challenge::Normal), None);
        assert_eq!(t.reviver_from(Challenge::Hard), Some(7));
        assert_eq!(t.reviver_from(Challenge::ExtraHard), Some(7));
        let hatches: Vec<bool> = Challenge::ALL.iter().map(|d| t.hatches(*d)).collect();
        assert_eq!(hatches, [false, false, true]);
        assert_eq!(t.hatching.secs, Span::new(2.0, 10.0));
        assert_eq!(t.hatching.wobble_secs, 1.5);

        let fails = |edit: fn(&mut Tuning), what: &str| {
            let mut t = Tuning::default();
            edit(&mut t);
            let errs = t.validate().expect_err(what);
            assert!(errs.iter().any(|e| e.contains(what)), "{what}: {errs:?}");
        };
        fails(
            |t| t.hatching.secs = Span::new(5.0, 3.0),
            "hatching.secs: min above max",
        );
        fails(
            |t| t.hatching.secs = Span::new(0.0, 3.0),
            "hatching.secs must be above 0",
        );
        fails(
            |t| t.hatching.secs = Span::new(3.0, f32::INFINITY),
            "hatching.secs must be finite",
        );
        fails(
            |t| t.hatching.secs = Span::new(f32::INFINITY, f32::INFINITY),
            "hatching.secs must be finite",
        );
        fails(
            |t| t.hatching.secs = Span::new(f32::NAN, 3.0),
            "hatching.secs must be above 0",
        );
        fails(
            |t| t.hatching.wobble_secs = -1.0,
            "hatching.wobble_secs must be 0 or more",
        );
        fails(
            |t| t.hatching.wobble_secs = f32::NAN,
            "hatching.wobble_secs must be 0 or more",
        );
        // The difficulty names its own keys, as a file spells them.
        let keys: Vec<&str> = Challenge::ALL.iter().map(|d| d.key()).collect();
        assert_eq!(keys, ["normal", "hard", "extra_hard"]);
        #[derive(Serialize, Deserialize)]
        struct One {
            d: Challenge,
        }
        for d in Challenge::ALL {
            let text = toml::to_string(&One { d }).unwrap();
            assert_eq!(text.trim(), format!("d = \"{}\"", d.key()));
        }
    }

    /// A broken recipe is caught and named.
    #[test]
    fn broken_recipes_are_named() {
        let fails = |edit: fn(&mut Tuning), what: &str| {
            let mut t = Tuning::default();
            edit(&mut t);
            let errs = t.validate().expect_err(what);
            assert!(errs.iter().any(|e| e.contains(what)), "{what}: {errs:?}");
        };
        fails(|t| t.recipes.primes.clear(), "recipes.primes is empty");
        fails(
            |t| {
                t.recipes.equals[1].builders.clear();
            },
            "no builders",
        );
        fails(
            |t| {
                t.recipes.equals[0]
                    .builders
                    .insert("make_tea".to_string(), 2);
            },
            "unknown builder \"make_tea\"",
        );
        fails(
            |t| {
                // A Factors builder in an Equals recipe is unknown there.
                t.recipes.equals[0]
                    .builders
                    .insert("factor_any".to_string(), 2);
            },
            "unknown builder \"factor_any\"",
        );
        fails(
            |t| {
                t.recipes.factors[0]
                    .builders
                    .insert("factor_any".to_string(), 0);
            },
            "weight must be above 0",
        );
        fails(
            |t| t.recipes.equals[0].builders.retain(|k, _| k == "make_ten"),
            "needs at least two builders",
        );
        fails(
            |t| t.recipes.multiples[0].from_level = 2,
            "start at level 1",
        );
        fails(|t| t.recipes.equals[2].from_level = 3, "rising levels");
        fails(|t| t.recipes.primes[0].tier = 0, "tier must be at least 1");
        fails(
            |t| t.recipes.multiples[1].other_targets = 1,
            "pattern tables weigh more",
        );
        fails(
            |t| t.recipes.multiples[0].other_targets = 0,
            "every table weighs 0",
        );
    }

    /// An operation mode's recipe that can't draw a target, or names
    /// another operation's builder, is caught and named.
    #[test]
    fn broken_operation_recipes_are_named() {
        let fails = |edit: fn(&mut Tuning), what: &str| {
            let mut t = Tuning::default();
            edit(&mut t);
            let errs = t.validate().expect_err(what);
            assert!(errs.iter().any(|e| e.contains(what)), "{what}: {errs:?}");
        };
        fails(|t| t.recipes.addition.clear(), "recipes.addition is empty");
        fails(
            |t| t.recipes.subtraction[1].answers = None,
            "recipes.subtraction from level 3: needs answers",
        );
        fails(
            |t| t.recipes.division[0].answers = Some(Span::new(1, 10)),
            "recipes.division from level 1: answers must run from 2 up",
        );
        fails(
            |t| t.recipes.addition[2].answers = Some(Span::new(40, 30)),
            "recipes.addition from level 5: answers must run from 2 up",
        );
        fails(
            |t| t.recipes.multiplication[0].tables = vec![(2, 0), (5, 0)],
            "recipes.multiplication from level 1: every table weighs 0",
        );
        fails(
            |t| t.recipes.division[2].tables.push((13, 1)),
            "recipes.division from level 5: tables must run from 2 to 12",
        );
        fails(
            |t| t.recipes.multiplication[3].times_max = 13,
            "recipes.multiplication from level 8: times_max must be from 2 to 12",
        );
        fails(
            |t| {
                t.recipes.multiplication[0]
                    .builders
                    .insert("add_facts".to_string(), 1);
            },
            "unknown builder \"add_facts\"",
        );
        fails(|t| t.recipes.division[1].from_level = 1, "rising levels");
        fails(
            |t| {
                t.recipes.multiplication[0]
                    .builders
                    .retain(|k, _| k == "times_adjust")
            },
            "recipes.multiplication from level 1: needs a builder besides the times-then-adjust one",
        );
        fails(
            |t| {
                t.recipes.division[2]
                    .builders
                    .retain(|k, _| k == "divide_adjust")
            },
            "recipes.division from level 5: needs a builder besides the times-then-adjust one",
        );
        fails(|t| t.operations.near_miss = 0, "operations.near_miss");
        fails(
            |t| {
                t.operations.adjust_slip = 0;
                t.operations.sign_slip = 0;
                t.operations.step_slip = 0;
            },
            "operations.adjust_slip, sign_slip and step_slip can't all be 0",
        );
        // One of them is enough.
        let mut t = Tuning::default();
        t.operations.adjust_slip = 0;
        t.operations.step_slip = 0;
        assert_eq!(t.validate(), Ok(()));
        fails(
            |t| t.recipes.multiplication[0].adjust_max = 0,
            "recipes.multiplication from level 1: adjust_max must be from 1 to 20",
        );
        fails(
            |t| t.recipes.division[3].adjust_max = 21,
            "recipes.division from level 8: adjust_max must be from 1 to 20",
        );
        fails(
            |t| {
                t.recipes.division[0]
                    .builders
                    .insert("times_adjust".to_string(), 1);
            },
            "unknown builder \"times_adjust\"",
        );
        // One builder is enough: a times-table board is all ×.
        let mut t = Tuning::default();
        t.recipes.addition[0]
            .builders
            .retain(|k, _| k == "add_facts");
        assert_eq!(t.validate(), Ok(()));
    }

    /// An Order recipe that can't draw a target or names another mode's
    /// builder is caught and named, and so are slips with no near miss.
    #[test]
    fn broken_order_recipes_are_named() {
        let fails = |edit: fn(&mut Tuning), what: &str| {
            let mut t = Tuning::default();
            edit(&mut t);
            let errs = t.validate().expect_err(what);
            assert!(errs.iter().any(|e| e.contains(what)), "{what}: {errs:?}");
        };
        fails(|t| t.recipes.order.clear(), "recipes.order is empty");
        fails(
            |t| t.recipes.order[1].answers = None,
            "recipes.order from level 3: needs answers",
        );
        fails(
            |t| t.recipes.order[0].answers = Some(Span::new(5, 20)),
            "recipes.order from level 1: answers must run from 6 up",
        );
        fails(
            |t| t.recipes.order[2].times_max = 13,
            "recipes.order from level 5: times_max must be from 2 to 12",
        );
        fails(
            |t| t.recipes.order[3].tier = 4,
            "recipes.order from level 8: tier must be from 1 to 3",
        );
        fails(
            |t| {
                t.recipes.order[4]
                    .builders
                    .retain(|k, _| k == "three_steps")
            },
            "recipes.order from level 11: needs a builder besides three_steps",
        );
        fails(
            |t| {
                t.recipes.order[0]
                    .builders
                    .insert("times_table".to_string(), 1);
            },
            "unknown builder \"times_table\"",
        );
        fails(|t| t.recipes.order[2].from_level = 3, "rising levels");
        fails(|t| t.order.near_miss = 0, "order.near_miss");
        // The misreadings may go: near misses alone still make a board.
        let mut t = Tuning::default();
        t.order.left_to_right = 0;
        t.order.no_brackets = 0;
        assert_eq!(t.validate(), Ok(()));
    }

    /// Order ramps as the design says: + and × (tier 1) on levels 1 to
    /// 4, − and ÷ (tier 2) from level 5, three signs (`three_steps`, tier
    /// 3) from level 11; its targets and tables never shrink.
    #[test]
    fn order_recipes_ramp() {
        let t = Tuning::default();
        let at = |level| Recipes::stage(&t.recipes.order, level).unwrap();
        for level in 1..20 {
            let (a, b) = (at(level), at(level + 1));
            let (sa, sb) = (a.answers.unwrap(), b.answers.unwrap());
            assert!(sb.min >= sa.min && sb.max >= sa.max, "level {level}");
            assert!(
                b.times_max >= a.times_max && b.tier >= a.tier,
                "level {level}"
            );
        }
        let tiers: Vec<u8> = [1, 4, 5, 10, 11, 20].map(|l| at(l).tier).to_vec();
        assert_eq!(tiers, [1, 1, 2, 2, 3, 3]);
        for level in 1..=20 {
            let three = at(level).builders.contains_key("three_steps");
            assert_eq!(three, level >= 11, "level {level}");
        }
        assert!(at(20).answers.unwrap().max > at(1).answers.unwrap().max);
    }

    /// The operation modes grow by level: their answers and tables never
    /// shrink from one level to the next, and the times tables come in as
    /// the design says: ×2 ×3 ×4 ×5 ×10, then ×6 ×9 ×11, then every table
    /// to ×11, then ×12, each stage weighing its newest tables most.
    #[test]
    fn operation_recipes_grow_by_level() {
        let t = Tuning::default();
        for (mode, stages, _) in t.recipes.operations() {
            let at = |level| Recipes::stage(stages, level).unwrap();
            let size = |level| {
                let s = at(level);
                let answers = s.answers.map_or((0, 0), |a| (a.min, a.max));
                let top = s.tables.iter().map(|(n, _)| *n).max().unwrap_or(0);
                (answers, top, s.times_max, s.tier)
            };
            for level in 1..20 {
                let (a, b) = (size(level), size(level + 1));
                assert!(
                    b.0.0 >= a.0.0 && b.0.1 >= a.0.1 && b.1 >= a.1 && b.2 >= a.2 && b.3 >= a.3,
                    "{mode} shrinks at level {}: {a:?} then {b:?}",
                    level + 1
                );
            }
            assert!(size(20) > size(1), "{mode} never grows");
        }
        let tables = |stages: &[Stage], level| -> Vec<u32> {
            let s = Recipes::stage(stages, level).unwrap();
            s.tables.iter().map(|(n, _)| *n).collect()
        };
        for stages in [&t.recipes.multiplication, &t.recipes.division] {
            assert_eq!(tables(stages, 1), [2, 3, 4, 5, 10]);
            assert_eq!(tables(stages, 2), [2, 3, 4, 5, 10]);
            assert_eq!(tables(stages, 3), [2, 3, 4, 5, 6, 9, 10, 11]);
            assert_eq!(tables(stages, 5), (2..=11).collect::<Vec<_>>());
            assert_eq!(tables(stages, 8), (2..=12).collect::<Vec<_>>());
            let weight = |level, n| {
                let s = Recipes::stage(stages, level).unwrap();
                s.tables.iter().find(|(m, _)| *m == n).unwrap().1
            };
            assert_eq!([2, 3, 4, 5, 10].map(|n| weight(1, n)), [1; 5]);
            assert_eq!([6, 9, 11].map(|n| weight(3, n)), [3; 3]);
            assert_eq!([5, 7, 8].map(|n| weight(5, n)), [1, 3, 3]);
            assert_eq!([6, 11, 12].map(|n| weight(8, n)), [2, 2, 3]);
        }
        // Small sums first: level 1 asks for 8 to 14.
        let first = Recipes::stage(&t.recipes.addition, 1).unwrap();
        assert_eq!(first.answers, Some(Span::new(8, 14)));
    }

    /// The times-then-adjust cells (`(2×3)+4`) grow with the level in
    /// Multiplication and Division: their builder's share of the stage's
    /// weight rises from level 1, where it is light (a fifth at most), to
    /// level 5, and from there holds at a quarter to a third; what they
    /// add or take away grows from 9 to 20 and never shrinks. The plain
    /// facts stay the core: they always weigh more.
    #[test]
    fn two_step_weight_grows_by_level() {
        let t = Tuning::default();
        for (stages, name) in [
            (&t.recipes.multiplication, "times_adjust"),
            (&t.recipes.division, "divide_adjust"),
        ] {
            let share = |level| {
                let s = Recipes::stage(stages, level).unwrap();
                let all: u32 = s.builders.values().sum();
                f64::from(s.builders[name]) / f64::from(all)
            };
            let most = |level| Recipes::stage(stages, level).unwrap().adjust_max;
            assert!(share(1) <= 0.2, "{name}: {}", share(1));
            assert!(share(1) < share(3) && share(3) < share(5), "{name}");
            for level in 5..=20 {
                let s = share(level);
                assert!((0.25..=0.35).contains(&s), "{name} level {level}: {s}");
            }
            for level in 1..20 {
                assert!(most(level + 1) >= most(level), "{name} level {level}");
            }
            assert_eq!((most(1), most(20)), (9, MAX_ADJUST));
        }
    }

    #[test]
    fn stages_apply_from_their_level() {
        let t = Tuning::default();
        let tier = |level| Recipes::stage(&t.recipes.equals, level).unwrap().tier;
        assert_eq!(
            [tier(1), tier(2), tier(3), tier(6), tier(7), tier(40)],
            [1, 1, 2, 3, 4, 4]
        );
        // Pattern tables are warm-ups, then rare.
        let w = |level, n| {
            t.multiples_tables(level)
                .into_iter()
                .find(|(m, _)| *m == n)
                .unwrap()
                .1
        };
        assert_eq!((w(1, 5), w(1, 3)), (1, 1));
        assert_eq!((w(3, 5), w(3, 3)), (1, 8));
    }

    #[test]
    fn a_partial_file_fills_the_rest() {
        let t: Tuning = toml::from_str("[lives]\nstart = 4\n[music]\n").unwrap();
        assert_eq!(t.lives.start, 4);
        assert_eq!(t.lives.max, 8);
        assert_eq!(t.music, Music::default());
        assert_eq!(t.snarks, Snarks::default());
        let back: Tuning = toml::from_str(&toml::to_string(&t).unwrap()).unwrap();
        assert_eq!(back, t);
    }
}

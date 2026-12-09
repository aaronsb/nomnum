//! Gates, pockets and power-ups: walls that hold a problem and open for
//! the right answer, the cells they shut away, the power-ups waiting in
//! them, and the bonus dash after a cleared board.

use serde::{Deserialize, Serialize};

use super::{Span, Tuning};

/// A power-up: a small sprite sitting in a pocket cell, taken by walking
/// onto it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PowerUp {
    /// The Snarks stop where they are for `power_ups.freeze_secs`.
    Freeze,
    /// The next Snark that catches the Nommer costs no life.
    Shield,
    /// For `power_ups.peek_secs`, every right answer within
    /// `power_ups.peek_radius` moves of the Nommer is marked.
    Peek,
    /// One more life, up to `lives.max`.
    Heart,
    /// A friendly Snark comes and eats N right answers for no points,
    /// N a prime shown on the power-up as a badge.
    Helper,
}

impl PowerUp {
    pub const ALL: [PowerUp; 5] = [
        PowerUp::Freeze,
        PowerUp::Shield,
        PowerUp::Peek,
        PowerUp::Heart,
        PowerUp::Helper,
    ];

    /// Its name on screen: "Freeze", "Shield", ...
    pub fn name(self) -> &'static str {
        match self {
            PowerUp::Freeze => "Freeze",
            PowerUp::Shield => "Shield",
            PowerUp::Peek => "Peek",
            PowerUp::Heart => "Heart",
            PowerUp::Helper => "Helper",
        }
    }
}

/// Gates and pockets: from `from_level` on, some walls are gates, each
/// holding a problem. The right answer opens a gate for the rest of the
/// level; each wrong one makes its next problem harder, and after
/// `tries` wrong answers it seals. Some gates shut a pocket of one or two
/// cells away from the rest of the board, with a power-up inside.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gates {
    /// First level with gates; every level before it plays as it did
    /// before gates.
    pub from_level: u32,
    /// Pockets per 30 cells at `from_level` (a larger board gets its
    /// share), each shut away behind one gate.
    pub pockets_first: u32,
    /// Levels between one more pocket and the next.
    pub pockets_every: u32,
    /// Most pockets per 30 cells.
    pub pockets_max: u32,
    /// Cells in one pocket, drawn evenly.
    pub pocket_cells: Span<u32>,
    /// Shortcut gates per 30 cells at `from_level`: gates between two
    /// cells the Nommer can reach anyway, which open a shorter way.
    pub shortcuts_first: u32,
    /// Levels between one more shortcut gate and the next.
    pub shortcuts_every: u32,
    /// Most shortcut gates per 30 cells.
    pub shortcuts_max: u32,
    /// Wrong answers a gate takes before it seals for the level.
    pub tries: u32,
    /// Seconds each answer shows in the gate box before the next.
    pub cycle_secs: f32,
    /// Seconds after the gate box opens before a key takes an answer: a
    /// press meant for the game, a moment after the bump, must not take
    /// the box's first answer unread. Below `cycle_secs`.
    pub input_guard_secs: f32,
    /// Seconds after an answer first shows during which Enter still takes
    /// the one before it: the player pressed on what they saw, and the
    /// screen has only just turned over. Below `cycle_secs`.
    pub answer_grace_secs: f32,
    /// Answers the gate box cycles through for its first problem, the
    /// right one among them.
    pub choices_first: u32,
    /// Answers that join the cycle with each wrong try.
    pub choices_per_try: u32,
    /// The numbers each step of the problem ladder is made from.
    pub ladder: Ladder,
}

/// The problem ladder: a gate's first problem is a times fact; each wrong
/// answer moves it a step up, comically harder, but never wider than a
/// cell label (9 columns). With the default three tries a player meets
/// the first three steps, so the comic division is the third problem; the
/// fourth step is for tunings with more tries.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ladder {
    /// Step 1, a times fact: `7×8`.
    pub facts: Span<i64>,
    /// Step 2, teens times teens: `17×13`.
    pub teens: Span<i64>,
    /// Step 3, an exact division plus a number: `144÷16+97`. The divisor,
    pub divisor: Span<i64>,
    /// the quotient,
    pub quotient: Span<i64>,
    /// and the number added.
    pub addend: Span<i64>,
    /// Step 4, two digits times two digits: `37×29`.
    pub big: Span<i64>,
}

impl Default for Ladder {
    fn default() -> Self {
        Ladder {
            facts: Span::new(3, 9),
            teens: Span::new(11, 19),
            big: Span::new(21, 49),
            divisor: Span::new(11, 19),
            quotient: Span::new(3, 12),
            addend: Span::new(51, 99),
        }
    }
}

impl Default for Gates {
    fn default() -> Self {
        Gates {
            from_level: 4,
            pockets_first: 1,
            pockets_every: 3,
            pockets_max: 3,
            pocket_cells: Span::new(1, 2),
            shortcuts_first: 1,
            shortcuts_every: 4,
            shortcuts_max: 2,
            tries: 3,
            cycle_secs: 1.0,
            input_guard_secs: 0.3,
            answer_grace_secs: 0.25,
            choices_first: 3,
            choices_per_try: 1,
            ladder: Ladder::default(),
        }
    }
}

/// Which primes a Helper's badge draws from, from one level on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HelperStage {
    /// First level the stage applies to.
    pub from_level: u32,
    /// Each prime with its weight.
    pub weights: Vec<(u32, u32)>,
}

/// Power-ups and the bonus dash.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerUps {
    /// How often each power-up is dealt into a pocket, by weight.
    pub weights: Vec<(PowerUp, u32)>,
    /// Seconds the Snarks stand still after a Freeze.
    pub freeze_secs: f32,
    /// Seconds a Peek marks the right answers.
    pub peek_secs: f32,
    /// How far a Peek sees, in moves round walls and closed gates.
    pub peek_radius: u32,
    /// Seconds per step of the friendly Snark a Helper brings.
    pub helper_step_secs: f32,
    /// The primes a Helper's badge shows, by level: the first stage
    /// starts at level 1 and each lasts until the next one's
    /// `from_level`. Bigger primes weigh more at higher levels.
    pub helper_primes: Vec<HelperStage>,
    /// Seconds of the bonus dash after a cleared board, while power-ups
    /// are left: every wall and gate is down and the Snarks stand still.
    pub dash_secs: f32,
    /// Points for each power-up grabbed in the dash, times the level.
    pub dash_points_per_level: u64,
}

impl Default for PowerUps {
    fn default() -> Self {
        let stage = |from_level, weights: &[(u32, u32)]| HelperStage {
            from_level,
            weights: weights.to_vec(),
        };
        PowerUps {
            weights: vec![
                (PowerUp::Freeze, 3),
                (PowerUp::Shield, 3),
                (PowerUp::Peek, 3),
                (PowerUp::Heart, 2),
                (PowerUp::Helper, 2),
            ],
            freeze_secs: 5.0,
            peek_secs: 5.0,
            peek_radius: 4,
            helper_step_secs: 0.4,
            helper_primes: vec![
                stage(1, &[(2, 6), (3, 5), (5, 3), (7, 1)]),
                stage(7, &[(2, 3), (3, 4), (5, 4), (7, 3), (11, 1)]),
                stage(10, &[(2, 1), (3, 2), (5, 3), (7, 4), (11, 3), (13, 2)]),
            ],
            dash_secs: 10.0,
            dash_points_per_level: 10,
        }
    }
}

/// Widest a gate problem may be, in columns: a cell label's width.
pub const GATE_PROBLEM_COLS: usize = 9;

/// Most answers the gate box cycles through.
pub const MAX_GATE_CHOICES: u32 = 8;

/// Most wrong tries a gate may take before it seals.
pub const MAX_GATE_TRIES: u32 = 6;

/// The primes a Helper's badge may show.
pub const HELPER_PRIMES: [u32; 6] = [2, 3, 5, 7, 11, 13];

/// Most pockets or shortcut gates per 30 cells [`Tuning::validate`]
/// accepts: a 6×5 board keeps its playfield.
pub const MAX_GATES_PER_30: u32 = 4;

impl Tuning {
    /// Whether `level` has gates and pockets.
    pub fn gates_at(&self, level: u32) -> bool {
        level >= self.gates.from_level
    }

    /// Pockets on a board of `cells` cells at `level`.
    pub fn pocket_count(&self, level: u32, cells: usize) -> usize {
        let g = &self.gates;
        per_30(
            level,
            g.from_level,
            g.pockets_first,
            g.pockets_every,
            g.pockets_max,
            cells,
        )
    }

    /// Shortcut gates on a board of `cells` cells at `level`.
    pub fn shortcut_count(&self, level: u32, cells: usize) -> usize {
        let g = &self.gates;
        per_30(
            level,
            g.from_level,
            g.shortcuts_first,
            g.shortcuts_every,
            g.shortcuts_max,
            cells,
        )
    }

    /// How many answers the gate box cycles through after `wrong` wrong
    /// tries at that gate.
    pub fn gate_choices(&self, wrong: u32) -> usize {
        let g = &self.gates;
        (g.choices_first + g.choices_per_try * wrong).min(MAX_GATE_CHOICES) as usize
    }

    /// The primes a Helper's badge draws from at `level`, with weights.
    pub fn helper_primes(&self, level: u32) -> &[(u32, u32)] {
        self.power_ups
            .helper_primes
            .iter()
            .rev()
            .find(|s| s.from_level <= level)
            .map_or(&[], |s| &s.weights)
    }

    /// Checks the gates', pockets' and power-ups' numbers.
    pub(crate) fn check_gates(&self, bad: &mut Vec<String>) {
        use std::cmp::Ordering::{Equal, Greater, Less};
        let mut need = |ok: bool, what: String| {
            if !ok {
                bad.push(what);
            }
        };
        let positive = |x: f32| matches!(x.partial_cmp(&0.0), Some(Greater)) && x.is_finite();
        let g = &self.gates;
        need(
            g.from_level >= 2,
            "gates.from_level must be at least 2: level 1 has no gates".into(),
        );
        need(
            g.pockets_every > 0,
            "gates.pockets_every must be above 0".into(),
        );
        need(
            g.shortcuts_every > 0,
            "gates.shortcuts_every must be above 0".into(),
        );
        for (x, name) in [
            (g.pockets_first, "gates.pockets_first"),
            (g.pockets_max, "gates.pockets_max"),
            (g.shortcuts_first, "gates.shortcuts_first"),
            (g.shortcuts_max, "gates.shortcuts_max"),
        ] {
            need(
                x <= MAX_GATES_PER_30,
                format!("{name} must be at most {MAX_GATES_PER_30}"),
            );
        }
        need(
            g.pocket_cells.min >= 1 && g.pocket_cells.min <= g.pocket_cells.max,
            "gates.pocket_cells must be at least 1, min not above max".into(),
        );
        need(
            g.pocket_cells.max <= 3,
            "gates.pocket_cells must be at most 3".into(),
        );
        need(
            (1..=MAX_GATE_TRIES).contains(&g.tries),
            format!("gates.tries must lie in 1..={MAX_GATE_TRIES}"),
        );
        need(
            positive(g.cycle_secs),
            "gates.cycle_secs must be above 0".into(),
        );
        need(
            g.input_guard_secs.is_finite()
                && g.input_guard_secs >= 0.0
                && g.input_guard_secs < g.cycle_secs,
            "gates.input_guard_secs must be 0 or more and below gates.cycle_secs".into(),
        );
        need(
            g.answer_grace_secs.is_finite()
                && g.answer_grace_secs >= 0.0
                && g.answer_grace_secs < g.cycle_secs,
            "gates.answer_grace_secs must be 0 or more and below gates.cycle_secs".into(),
        );
        need(
            g.choices_first >= 2,
            "gates.choices_first must be at least 2: the right answer and one more".into(),
        );
        need(
            g.choices_first + g.choices_per_try * g.tries.saturating_sub(1) <= MAX_GATE_CHOICES,
            format!(
                "gates.choices_first and choices_per_try give more than {MAX_GATE_CHOICES} answers"
            ),
        );
        let l = &g.ladder;
        for (s, name, low) in [
            (&l.facts, "gates.ladder.facts", 2),
            (&l.teens, "gates.ladder.teens", 2),
            (&l.big, "gates.ladder.big", 2),
            (&l.divisor, "gates.ladder.divisor", 2),
            (&l.quotient, "gates.ladder.quotient", 2),
            (&l.addend, "gates.ladder.addend", 1),
        ] {
            need(
                s.min >= low && matches!(s.min.cmp(&s.max), Less | Equal),
                format!("{name} must start at {low} or more, min not above max"),
            );
        }
        if ladder_sound(l) {
            let digits = |n: i64| n.max(0).to_string().len();
            let times = |s: &Span<i64>| 2 * digits(s.max) + 1;
            for (s, name) in [
                (&l.facts, "gates.ladder.facts"),
                (&l.teens, "gates.ladder.teens"),
                (&l.big, "gates.ladder.big"),
            ] {
                need(
                    times(s) <= GATE_PROBLEM_COLS,
                    format!("{name}: a problem is wider than {GATE_PROBLEM_COLS} columns"),
                );
            }
            let division = digits(l.divisor.max.saturating_mul(l.quotient.max))
                + 1
                + digits(l.divisor.max)
                + 1
                + digits(l.addend.max);
            need(
                division <= GATE_PROBLEM_COLS,
                format!(
                    "gates.ladder: a division problem is wider than {GATE_PROBLEM_COLS} columns"
                ),
            );
        }

        let p = &self.power_ups;
        need(
            p.weights.iter().any(|(_, w)| *w > 0),
            "power_ups.weights must give some power-up a weight above 0".into(),
        );
        need(
            !p.weights
                .iter()
                .enumerate()
                .any(|(i, (k, _))| p.weights[..i].iter().any(|(j, _)| j == k)),
            "power_ups.weights lists a power-up twice".into(),
        );
        for (x, name) in [
            (p.freeze_secs, "power_ups.freeze_secs"),
            (p.peek_secs, "power_ups.peek_secs"),
            (p.helper_step_secs, "power_ups.helper_step_secs"),
            (p.dash_secs, "power_ups.dash_secs"),
        ] {
            need(positive(x), format!("{name} must be above 0"));
        }
        need(
            p.peek_radius >= 1,
            "power_ups.peek_radius must be at least 1".into(),
        );
        let stages = &p.helper_primes;
        need(
            stages.first().map(|s| s.from_level) == Some(1),
            "power_ups.helper_primes must start at level 1".into(),
        );
        need(
            !stages
                .windows(2)
                .any(|w| w[1].from_level <= w[0].from_level),
            "power_ups.helper_primes must start at rising levels".into(),
        );
        for s in stages {
            let at = format!("power_ups.helper_primes from level {}", s.from_level);
            need(
                s.weights.iter().any(|(_, w)| *w > 0),
                format!("{at}: some prime must weigh above 0"),
            );
            need(
                s.weights.iter().all(|(n, _)| HELPER_PRIMES.contains(n)),
                format!("{at}: a badge must be a prime from 2 to 13"),
            );
        }
    }
}

/// Whether the ladder's spans are sound enough to measure widths from.
fn ladder_sound(l: &Ladder) -> bool {
    [
        &l.facts,
        &l.teens,
        &l.big,
        &l.divisor,
        &l.quotient,
        &l.addend,
    ]
    .iter()
    .all(|s| s.min >= 1 && s.min <= s.max)
}

/// A count per 30 cells: `first` at level `from`, one more every `every`
/// levels after, at most `max`; none before `from`. Scaled to `cells`
/// and rounded to the nearest whole one.
fn per_30(level: u32, from: u32, first: u32, every: u32, max: u32, cells: usize) -> usize {
    if level < from || every == 0 {
        return 0;
    }
    let base = (first + (level - from) / every).min(max) as usize;
    (base * cells + 15) / 30
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gates start at level 4 with one pocket and one shortcut on a 6×5
    /// board, a pocket more every three levels up to three, a shortcut
    /// more every four up to two; a larger board gets its share.
    #[test]
    fn gate_formulas_match_the_design() {
        let t = Tuning::default();
        assert!(!t.gates_at(3) && t.gates_at(4));
        let pockets: Vec<usize> = (1..=12).map(|l| t.pocket_count(l, 30)).collect();
        assert_eq!(pockets, [0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3]);
        let shortcuts: Vec<usize> = (1..=12).map(|l| t.shortcut_count(l, 30)).collect();
        assert_eq!(shortcuts, [0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 2]);
        assert_eq!(t.pocket_count(4, 120), 4);
        let choices: Vec<usize> = (0..4).map(|w| t.gate_choices(w)).collect();
        assert_eq!(choices, [3, 4, 5, 6]);
        assert_eq!(t.gate_choices(99), MAX_GATE_CHOICES as usize);
        assert_eq!(t.helper_primes(1), &[(2, 6), (3, 5), (5, 3), (7, 1)]);
        assert!(t.helper_primes(12).contains(&(13, 2)));
    }

    /// Bigger primes weigh more, level by level: the mean badge rises.
    #[test]
    fn helper_badges_grow_with_the_level() {
        let t = Tuning::default();
        let mean = |l: u32| {
            let w = t.helper_primes(l);
            let total: u32 = w.iter().map(|(_, w)| w).sum();
            w.iter().map(|(n, w)| n * w).sum::<u32>() as f64 / f64::from(total)
        };
        let means: Vec<f64> = [1, 7, 10].map(mean).to_vec();
        assert!(means.windows(2).all(|m| m[0] < m[1]), "{means:?}");
    }

    /// Each value the game can't use is named.
    #[test]
    fn unplayable_gate_values_are_named() {
        let fails = |edit: fn(&mut Tuning), what: &str| {
            let mut t = Tuning::default();
            edit(&mut t);
            let errs = t.validate().expect_err(what);
            assert!(errs.iter().any(|e| e.contains(what)), "{what}: {errs:?}");
        };
        fails(|t| t.gates.from_level = 1, "gates.from_level");
        fails(|t| t.gates.pockets_every = 0, "gates.pockets_every");
        fails(|t| t.gates.shortcuts_every = 0, "gates.shortcuts_every");
        fails(|t| t.gates.pockets_max = 9, "gates.pockets_max");
        fails(
            |t| t.gates.pocket_cells = Span::new(0, 2),
            "gates.pocket_cells",
        );
        fails(
            |t| t.gates.pocket_cells = Span::new(2, 1),
            "gates.pocket_cells",
        );
        fails(|t| t.gates.tries = 0, "gates.tries");
        fails(|t| t.gates.cycle_secs = f32::NAN, "gates.cycle_secs");
        fails(|t| t.gates.cycle_secs = 0.0, "gates.cycle_secs");
        fails(
            |t| t.gates.input_guard_secs = -0.1,
            "gates.input_guard_secs",
        );
        fails(|t| t.gates.input_guard_secs = 1.0, "gates.input_guard_secs");
        fails(
            |t| t.gates.input_guard_secs = f32::NAN,
            "gates.input_guard_secs",
        );
        fails(
            |t| t.gates.answer_grace_secs = -0.1,
            "gates.answer_grace_secs",
        );
        fails(
            |t| t.gates.answer_grace_secs = 1.0,
            "gates.answer_grace_secs",
        );
        fails(|t| t.gates.choices_first = 1, "gates.choices_first");
        fails(
            |t| t.gates.choices_per_try = 4,
            "choices_per_try give more than",
        );
        fails(
            |t| t.gates.ladder.facts = Span::new(9, 3),
            "gates.ladder.facts",
        );
        fails(
            |t| t.gates.ladder.big = Span::new(21, 12345),
            "gates.ladder.big: a problem is wider",
        );
        fails(
            |t| t.gates.ladder.addend = Span::new(51, 999),
            "a division problem is wider",
        );
        fails(
            |t| t.power_ups.weights.clear(),
            "power_ups.weights must give",
        );
        fails(
            |t| t.power_ups.weights.push((PowerUp::Heart, 1)),
            "lists a power-up twice",
        );
        fails(|t| t.power_ups.freeze_secs = -1.0, "power_ups.freeze_secs");
        fails(
            |t| t.power_ups.dash_secs = f32::INFINITY,
            "power_ups.dash_secs",
        );
        fails(|t| t.power_ups.peek_radius = 0, "power_ups.peek_radius");
        fails(
            |t| t.power_ups.helper_primes[0].from_level = 2,
            "helper_primes must start at level 1",
        );
        fails(
            |t| t.power_ups.helper_primes[2].from_level = 7,
            "helper_primes must start at rising levels",
        );
        fails(
            |t| t.power_ups.helper_primes[1].weights.push((9, 1)),
            "a badge must be a prime from 2 to 13",
        );
        fails(
            |t| t.power_ups.helper_primes[1].weights.push((17, 1)),
            "a badge must be a prime from 2 to 13",
        );
    }
}

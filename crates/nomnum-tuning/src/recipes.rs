//! Level recipes: which builders make each mode's cells, level by level.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Span;

/// Builder names a Multiples recipe may use.
pub const MULTIPLES_BUILDERS: [&str; 3] = ["multiple_near", "multiple_other_table", "multiple_any"];
/// Builder names a Factors recipe may use.
pub const FACTORS_BUILDERS: [&str; 3] = ["factor_of_neighbour", "factor_multiple", "factor_any"];
/// Builder names a Primes recipe may use.
pub const PRIMES_BUILDERS: [&str; 4] = [
    "prime_odd_composite",
    "prime_square",
    "prime_even",
    "prime_one",
];
/// Builder names an Equals recipe may use.
pub const EQUALS_BUILDERS: [&str; 10] = [
    "make_ten",
    "near_doubles",
    "subtract_to",
    "compensation",
    "times_fact",
    "division_fact",
    "three_terms",
    "multiply_add",
    "brackets",
    "squares_halves",
];

/// Builder names an Addition recipe may use.
pub const ADDITION_BUILDERS: [&str; 5] = [
    "add_facts",
    "make_ten",
    "near_doubles",
    "add_ones",
    "add_tens",
];
/// Builder names a Subtraction recipe may use.
pub const SUBTRACTION_BUILDERS: [&str; 4] = ["sub_facts", "subtract_to", "sub_ones", "sub_tens"];
/// Builder names a Multiplication recipe may use.
pub const MULTIPLICATION_BUILDERS: [&str; 4] =
    ["times_table", "times_fact", "times_big", "times_adjust"];
/// Builder names a Division recipe may use.
pub const DIVISION_BUILDERS: [&str; 4] = [
    "divide_table",
    "division_fact",
    "divide_big",
    "divide_adjust",
];

/// Builder names an Order recipe may use.
pub const ORDER_BUILDERS: [&str; 3] = ["times_first", "brackets_first", "three_steps"];

/// Builder names a Tables recipe may use.
pub const TABLES_BUILDERS: [&str; 4] = [
    "table_near",
    "table_neighbour",
    "table_past",
    "table_lookalike",
];

/// Largest table in Multiplication and Division, and the most a table is
/// multiplied by: the twelve times table.
pub const MAX_TABLE: u32 = 12;

/// The most a times-then-adjust cell (`(2×3)+4`) may add or take away.
pub const MAX_ADJUST: u32 = 20;

/// Which builders make each mode's cells, level by level. The
/// `nomnum-builders` crate implements every builder name.
///
/// In Equals a builder makes the right answers and, through
/// [`Slips`](crate::Slips), the wrong ones. Multiples, Factors, Primes
/// and Tables show bare numbers, so their right answers come from the rule alone and
/// their builders are the kinds of tempting wrong answer.
///
/// Each mode's list of stages runs in level order: the first starts at
/// level 1 and each lasts until the next one's `from_level`. A stage that
/// brings in new builders weights them highest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recipes {
    pub multiples: Vec<Stage>,
    pub factors: Vec<Stage>,
    pub primes: Vec<Stage>,
    pub equals: Vec<Stage>,
    /// The operation modes: a target, and cells that each use one
    /// operation only. Their difficulty grows with each stage's targets
    /// (`answers`, or for Multiplication `tables` times 2 to `times_max`)
    /// and tables as much as with its builders.
    pub addition: Vec<Stage>,
    pub subtraction: Vec<Stage>,
    pub multiplication: Vec<Stage>,
    pub division: Vec<Stage>,
    /// Order of operations: a target, and cells that mix operations,
    /// with brackets or without, whose value depends on the order they
    /// are worked in. A stage draws its target from `answers`, keeps
    /// every × and ÷ to a fact up to `times_max` and every number to its
    /// largest target; its `tier` says which signs it mixes (1: + and ×,
    /// 2 on: − and ÷ too).
    pub order: Vec<Stage>,
    /// Tables: the products of one times table, n×1 to n×12, among the
    /// near misses a player learning it trips on. Which table a level
    /// plays is [`Tables`](crate::Tables); a stage's builders are the
    /// kinds of wrong number.
    pub tables: Vec<Stage>,
}

/// A recipe from one level on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stage {
    /// First level the stage applies to.
    pub from_level: u32,
    /// Difficulty tier handed to the builders, from 1 (easiest).
    pub tier: u8,
    /// Builder name → weight (above 0), drawn per cell. When a builder
    /// can't make a cell for the target, another of the stage's does.
    pub builders: BTreeMap<String, u32>,
    /// Weights for the rule's number (n in MULTIPLES OF n, t in FACTORS
    /// OF t), as (number, weight) pairs; a number not listed weighs
    /// `other_targets`. A weight may be 0. Unused in Primes and Equals.
    pub targets: Vec<(u32, u32)>,
    /// Weight of a rule number not listed in `targets`.
    pub other_targets: u32,
    /// Addition, Subtraction, Division and Order: the range a board's
    /// target is drawn from (the sum, the difference, the quotient, the
    /// value). Unused elsewhere: a Multiplication target is a table times 2 to
    /// `times_max`.
    pub answers: Option<Span<u32>>,
    /// Multiplication and Division: the times tables in play, as (table,
    /// weight) pairs, each from 2 to [`MAX_TABLE`]. A Multiplication
    /// target is a table drawn by weight times 2 to `times_max`; a table
    /// fact multiplies by one of them, or divides by one. Unused
    /// elsewhere.
    pub tables: Vec<(u32, u32)>,
    /// Multiplication, Division and Order: the most a table is
    /// multiplied by, and so the largest quotient of a table fact. In
    /// Order both numbers of every × (and the divisor and answer of every
    /// ÷) are from 2 to it.
    pub times_max: u32,
    /// Multiplication and Division: the most a times-then-adjust cell
    /// (`times_adjust`, `divide_adjust`: `(2×3)+4`, `(30÷5)−2`) adds to
    /// or takes away from its table fact, from 1 to [`MAX_ADJUST`].
    pub adjust_max: u32,
}

impl Default for Stage {
    fn default() -> Self {
        Stage {
            from_level: 1,
            tier: 1,
            builders: BTreeMap::new(),
            targets: Vec::new(),
            other_targets: 1,
            answers: None,
            tables: Vec::new(),
            times_max: 10,
            adjust_max: 9,
        }
    }
}

impl Stage {
    fn new(from_level: u32, tier: u8, builders: &[(&str, u32)]) -> Stage {
        Stage {
            from_level,
            tier,
            builders: builders
                .iter()
                .map(|(name, w)| (name.to_string(), *w))
                .collect(),
            ..Stage::default()
        }
    }

    fn with_targets(self, targets: &[(u32, u32)], other_targets: u32) -> Stage {
        Stage {
            targets: targets.to_vec(),
            other_targets,
            ..self
        }
    }

    /// The stage at `tier` with `builders` and their weights, keeping
    /// its tables and adjustments.
    fn with_builders(self, tier: u8, builders: &[(&str, u32)]) -> Stage {
        Stage {
            adjust_max: self.adjust_max,
            ..Stage::new(self.from_level, tier, builders).with_tables(&self.tables, self.times_max)
        }
    }

    fn with_answers(self, min: u32, max: u32) -> Stage {
        Stage {
            answers: Some(Span::new(min, max)),
            ..self
        }
    }

    fn with_tables(self, tables: &[(u32, u32)], times_max: u32) -> Stage {
        Stage {
            tables: tables.to_vec(),
            times_max,
            ..self
        }
    }

    /// The weight of `n` as the rule's number.
    pub fn target_weight(&self, n: u32) -> u32 {
        self.targets
            .iter()
            .find(|(t, _)| *t == n)
            .map_or(self.other_targets, |(_, w)| *w)
    }
}

impl Default for Recipes {
    fn default() -> Self {
        // Pattern tables (2, 5, 10, 11) are warm-ups on levels 1–2, then
        // rare: the tables with no last-digit tell carry the weight.
        let pattern_rare = [(2, 1), (5, 1), (10, 1), (11, 1)];
        // Targets whose factors run to 5s and 10s weigh less than ones
        // such as 36, 42, 48 and 72.
        let tens_light = [
            (30, 1),
            (40, 1),
            (50, 1),
            (60, 2),
            (70, 1),
            (80, 1),
            (90, 2),
            (100, 1),
        ];
        Recipes {
            multiples: vec![
                Stage::new(1, 1, &[("multiple_near", 3), ("multiple_any", 2)]),
                Stage::new(
                    3,
                    2,
                    &[
                        ("multiple_near", 3),
                        ("multiple_any", 1),
                        ("multiple_other_table", 4),
                    ],
                )
                .with_targets(&pattern_rare, 8),
            ],
            factors: vec![
                Stage::new(1, 1, &[("factor_multiple", 3), ("factor_any", 2)])
                    .with_targets(&tens_light, 4),
                Stage::new(
                    3,
                    2,
                    &[
                        ("factor_multiple", 3),
                        ("factor_any", 1),
                        ("factor_of_neighbour", 4),
                    ],
                )
                .with_targets(&tens_light, 4),
            ],
            primes: vec![
                Stage::new(
                    1,
                    1,
                    &[
                        ("prime_odd_composite", 6),
                        ("prime_even", 3),
                        ("prime_one", 1),
                    ],
                ),
                Stage::new(
                    3,
                    2,
                    &[
                        ("prime_odd_composite", 6),
                        ("prime_even", 2),
                        ("prime_one", 1),
                        ("prime_square", 7),
                    ],
                ),
            ],
            // Targets are chosen so the heaviest builders of the stage
            // can reach them.
            equals: vec![
                // All four operations from the start: the times and
                // division facts join the + and − builders on level 1.
                Stage::new(
                    1,
                    1,
                    &[
                        ("near_doubles", 3),
                        ("subtract_to", 3),
                        ("make_ten", 2),
                        ("times_fact", 2),
                        ("division_fact", 2),
                    ],
                ),
                Stage::new(
                    3,
                    2,
                    &[
                        ("make_ten", 1),
                        ("near_doubles", 1),
                        ("subtract_to", 1),
                        ("compensation", 4),
                        ("times_fact", 3),
                        ("division_fact", 3),
                    ],
                ),
                Stage::new(
                    5,
                    3,
                    &[
                        ("make_ten", 1),
                        ("near_doubles", 1),
                        ("subtract_to", 1),
                        ("compensation", 2),
                        ("times_fact", 2),
                        ("division_fact", 2),
                        ("three_terms", 3),
                        ("multiply_add", 3),
                        ("brackets", 3),
                    ],
                ),
                Stage::new(
                    7,
                    4,
                    &[
                        ("make_ten", 1),
                        ("near_doubles", 1),
                        ("subtract_to", 1),
                        ("compensation", 1),
                        ("times_fact", 1),
                        ("division_fact", 1),
                        ("three_terms", 2),
                        ("multiply_add", 2),
                        ("brackets", 2),
                        ("squares_halves", 4),
                    ],
                ),
            ],
            addition: addition(),
            subtraction: subtraction(),
            multiplication: multiplication(),
            division: division(),
            order: order(),
            tables: tables_mode(),
        }
    }
}

/// Addition: small facts and make-ten, then sums that cross a ten, then
/// two digits plus one, then two digits plus two.
fn addition() -> Vec<Stage> {
    vec![
        Stage::new(
            1,
            1,
            &[("add_facts", 3), ("make_ten", 2), ("near_doubles", 2)],
        )
        .with_answers(8, 14),
        Stage::new(
            3,
            2,
            &[("make_ten", 4), ("add_facts", 2), ("near_doubles", 1)],
        )
        .with_answers(11, 16),
        Stage::new(
            5,
            3,
            &[("add_ones", 4), ("make_ten", 2), ("near_doubles", 1)],
        )
        .with_answers(25, 70),
        Stage::new(
            8,
            4,
            &[
                ("add_tens", 4),
                ("add_ones", 2),
                ("make_ten", 1),
                ("near_doubles", 1),
            ],
        )
        .with_answers(40, 99),
        Stage::new(
            11,
            4,
            &[("add_tens", 4), ("add_ones", 1), ("near_doubles", 1)],
        )
        .with_answers(60, 150),
    ]
}

/// Subtraction: facts within 20, then borrowing, then two digits take
/// away one or two. Subtract-to-target (`30−6`) joins with borrowing,
/// since it takes away from as high as 22.
fn subtraction() -> Vec<Stage> {
    vec![
        Stage::new(1, 1, &[("sub_facts", 1)]).with_answers(2, 10),
        Stage::new(
            3,
            2,
            &[("sub_ones", 4), ("sub_facts", 2), ("subtract_to", 2)],
        )
        .with_answers(5, 30),
        Stage::new(
            5,
            3,
            &[("sub_tens", 4), ("sub_ones", 2), ("subtract_to", 1)],
        )
        .with_answers(10, 60),
        Stage::new(
            8,
            4,
            &[("sub_tens", 4), ("sub_ones", 1), ("subtract_to", 1)],
        )
        .with_answers(15, 85),
    ]
}

/// The tables 2 to [`MAX_TABLE`] that weigh more than 0 by `w`.
fn tables(w: impl Fn(u32) -> u32) -> Vec<(u32, u32)> {
    (2..=MAX_TABLE)
        .map(|n| (n, w(n)))
        .filter(|(_, w)| *w > 0)
        .collect()
}

/// The times tables by stage, shared by Multiplication and Division: ×2
/// ×3 ×4 ×5 ×10, then ×6 ×9 and ×11 join, then every table to ×11, then
/// ×12. Each stage weighs its newest tables most. A times-then-adjust
/// cell adds or takes away up to 9 at first, 12 from level 5 and 20 from
/// level 8. The stages have no builders yet.
fn table_stages() -> [Stage; 4] {
    let at = |from_level, w: fn(u32) -> u32, times_max, adjust_max| Stage {
        adjust_max,
        ..Stage::new(from_level, 1, &[]).with_tables(&tables(w), times_max)
    };
    [
        at(1, |n| u32::from([2, 3, 4, 5, 10].contains(&n)), 10, 9),
        at(
            3,
            |n| match n {
                6 | 9 | 11 => 3,
                2..=5 | 10 => 1,
                _ => 0,
            },
            10,
            9,
        ),
        at(
            5,
            |n| match n {
                7 | 8 => 3,
                6 | 9 | 11 => 2,
                2..=5 | 10 => 1,
                _ => 0,
            },
            10,
            12,
        ),
        at(
            8,
            |n| match n {
                12 => 3,
                11 | 6..=9 => 2,
                _ => 1,
            },
            MAX_TABLE,
            MAX_ADJUST,
        ),
    ]
}

/// Multiplication: table facts as the tables grow, then a two-digit
/// number times a one-digit one. The Equals times fact, which runs to
/// ×12, joins with the ×11 and ×12 tables. Times-then-adjust
/// (`(2×3)+4`) weighs a fifth of the stage on level 1, a quarter on
/// level 3, 0.29 on level 5 and 0.30 on level 8.
fn multiplication() -> Vec<Stage> {
    let [a, b, c, d] = table_stages();
    vec![
        a.with_builders(1, &[("times_table", 4), ("times_adjust", 1)]),
        b.with_builders(2, &[("times_table", 3), ("times_adjust", 1)]),
        c.with_builders(3, &[("times_table", 5), ("times_adjust", 2)]),
        d.with_builders(
            4,
            &[
                ("times_table", 3),
                ("times_big", 3),
                ("times_fact", 1),
                ("times_adjust", 3),
            ],
        ),
    ]
}

/// Division: the inverse facts, growing as Multiplication's tables do,
/// then a two-digit answer. Divide-then-adjust (`(30÷5)−2`) grows as
/// times-then-adjust does: a fifth on level 1, a quarter on level 3, a
/// third on level 5 and a quarter (0.25) on level 8.
fn division() -> Vec<Stage> {
    let [a, b, c, d] = table_stages();
    vec![
        a.with_builders(1, &[("divide_table", 4), ("divide_adjust", 1)])
            .with_answers(2, 10),
        b.with_builders(2, &[("divide_table", 3), ("divide_adjust", 1)])
            .with_answers(2, 10),
        c.with_builders(
            3,
            &[
                ("divide_table", 3),
                ("division_fact", 1),
                ("divide_adjust", 2),
            ],
        )
        .with_answers(2, 10),
        d.with_builders(
            4,
            &[
                ("divide_big", 3),
                ("divide_table", 2),
                ("division_fact", 1),
                ("divide_adjust", 2),
            ],
        )
        .with_answers(10, 25),
    ]
}

/// Order of operations: + and × first, two signs a cell, with
/// brackets or without (`2+3×4`, `(2+3)×4`); then − and ÷ join
/// (`20−12÷4`, `(9−3)×2`); then three signs a cell (`2+3×4−5`,
/// `(2+3)×4−1`). The targets and the tables grow as they go.
fn order() -> Vec<Stage> {
    let at = |from_level, tier, builders: &[(&str, u32)], (lo, hi), times_max| Stage {
        times_max,
        ..Stage::new(from_level, tier, builders).with_answers(lo, hi)
    };
    let two = [("times_first", 3), ("brackets_first", 2)];
    let both = [("times_first", 3), ("brackets_first", 3)];
    let three = [
        ("times_first", 2),
        ("brackets_first", 2),
        ("three_steps", 4),
    ];
    vec![
        at(1, 1, &two, (10, 24), 6),
        at(3, 1, &two, (12, 40), 10),
        at(5, 2, &both, (12, 40), 10),
        at(8, 2, &both, (15, 60), 12),
        at(11, 3, &three, (15, 60), 12),
    ]
}

/// Tables: at first the plain slips, a product one or two off (43 for
/// 6×7 = 42), the next products past ×12 (78 for the 6s) and the
/// neighbouring tables (56 = 7×8 for the 6s); from level 4 the
/// neighbours weigh most, and numbers that only look like a product
/// join them, its digits turned round (65 for 7×8 = 56) or its tens
/// moved (32 for 6×7 = 42).
fn tables_mode() -> Vec<Stage> {
    vec![
        Stage::new(
            1,
            1,
            &[("table_near", 3), ("table_past", 2), ("table_neighbour", 2)],
        ),
        Stage::new(
            4,
            2,
            &[
                ("table_near", 3),
                ("table_past", 1),
                ("table_neighbour", 4),
                ("table_lookalike", 2),
            ],
        ),
    ]
}

impl Recipes {
    /// The stage of `stages` in force at `level`: the last that has
    /// started. `None` only for an empty list.
    pub fn stage(stages: &[Stage], level: u32) -> Option<&Stage> {
        stages
            .iter()
            .rev()
            .find(|s| s.from_level <= level)
            .or(stages.first())
    }

    /// Each mode's stages with the builder names it may use, for checks.
    pub fn modes(&self) -> [(&'static str, &[Stage], &'static [&'static str]); 4] {
        [
            ("multiples", &self.multiples, &MULTIPLES_BUILDERS),
            ("factors", &self.factors, &FACTORS_BUILDERS),
            ("primes", &self.primes, &PRIMES_BUILDERS),
            ("equals", &self.equals, &EQUALS_BUILDERS),
        ]
    }

    /// The operation modes' stages with the builder names each may use,
    /// for checks.
    pub fn operations(&self) -> [(&'static str, &[Stage], &'static [&'static str]); 4] {
        [
            ("addition", &self.addition, &ADDITION_BUILDERS),
            ("subtraction", &self.subtraction, &SUBTRACTION_BUILDERS),
            (
                "multiplication",
                &self.multiplication,
                &MULTIPLICATION_BUILDERS,
            ),
            ("division", &self.division, &DIVISION_BUILDERS),
        ]
    }

    /// Order's stages with the builder names it may use, for checks.
    pub fn order(&self) -> (&'static str, &[Stage], &'static [&'static str]) {
        ("order", &self.order, &ORDER_BUILDERS)
    }

    /// Tables' stages with the builder names it may use, for checks.
    pub fn tables(&self) -> (&'static str, &[Stage], &'static [&'static str]) {
        ("tables", &self.tables, &TABLES_BUILDERS)
    }

    /// Every reason the recipes can't be played; empty if none.
    pub(crate) fn problems(&self) -> Vec<String> {
        let mut bad = Vec::new();
        let all = self
            .modes()
            .into_iter()
            .chain(self.operations())
            .chain([self.order(), self.tables()]);
        for (mode, stages, known) in all {
            if stages.is_empty() {
                bad.push(format!("recipes.{mode} is empty"));
                continue;
            }
            if stages[0].from_level != 1 {
                bad.push(format!("recipes.{mode} must start at level 1"));
            }
            for pair in stages.windows(2) {
                if pair[1].from_level <= pair[0].from_level {
                    bad.push(format!(
                        "recipes.{mode}: stages must start at rising levels"
                    ));
                }
            }
            for s in stages {
                let at = format!("recipes.{mode} from level {}", s.from_level);
                if s.tier == 0 {
                    bad.push(format!("{at}: tier must be at least 1"));
                }
                if s.builders.is_empty() {
                    bad.push(format!("{at}: no builders"));
                }
                // Every Equals board mixes at least two kinds of builder.
                if mode == "equals" && s.builders.len() < 2 {
                    bad.push(format!("{at}: needs at least two builders"));
                }
                for (name, weight) in &s.builders {
                    if !known.contains(&name.as_str()) {
                        bad.push(format!("{at}: unknown builder {name:?}"));
                    }
                    if *weight == 0 {
                        bad.push(format!("{at}: builder {name} weight must be above 0"));
                    }
                }
            }
        }
        for (mode, stages, _) in self.operations() {
            for s in stages {
                operation_problems(mode, s, &mut bad);
            }
        }
        for s in &self.order {
            order_problems(s, &mut bad);
        }
        bad
    }
}

/// Smallest target an Order stage may ask for: the smallest a cell of
/// two signs, + and ×, makes. 6 is `2+2×2`, its only one at tier 1 (the
/// smallest bracketed product is `(2+2)×2` = 8), and below 6 there is
/// none, so a stage whose targets start low leans on the target draw to
/// pass over those with too few cells.
pub const ORDER_MIN_ANSWER: u32 = 6;

/// What an Order stage needs to draw a target and its cells: answers
/// from [`ORDER_MIN_ANSWER`] up, low to high, a `times_max` from 2 to
/// [`MAX_TABLE`], a tier from 1 to 3, and a builder of two signs besides
/// the three-sign one (`three_steps` alone would leave the first stages'
/// lesson out).
fn order_problems(s: &Stage, bad: &mut Vec<String>) {
    let at = format!("recipes.order from level {}", s.from_level);
    match s.answers {
        None => bad.push(format!("{at}: needs answers")),
        Some(a) if a.min < ORDER_MIN_ANSWER || a.min > a.max => bad.push(format!(
            "{at}: answers must run from {ORDER_MIN_ANSWER} up, low to high"
        )),
        Some(_) => {}
    }
    if !(2..=MAX_TABLE).contains(&s.times_max) {
        bad.push(format!("{at}: times_max must be from 2 to {MAX_TABLE}"));
    }
    if s.tier > 3 {
        bad.push(format!("{at}: tier must be from 1 to 3"));
    }
    if !s.builders.is_empty() && s.builders.keys().all(|n| n == "three_steps") {
        bad.push(format!("{at}: needs a builder besides three_steps"));
    }
}

/// What an operation mode's stage needs to draw a target: answers from 2
/// up, low to high (Addition, Subtraction, Division), and tables from 2
/// to [`MAX_TABLE`], some weighing more than 0, with a `times_max` from 2
/// to it and an `adjust_max` from 1 to [`MAX_ADJUST`] (Multiplication,
/// Division).
fn operation_problems(mode: &str, s: &Stage, bad: &mut Vec<String>) {
    let at = format!("recipes.{mode} from level {}", s.from_level);
    if mode != "multiplication" {
        match s.answers {
            None => bad.push(format!("{at}: needs answers")),
            Some(a) if a.min < 2 || a.min > a.max => {
                bad.push(format!("{at}: answers must run from 2 up, low to high"));
            }
            Some(_) => {}
        }
    }
    if mode == "multiplication" || mode == "division" {
        if s.tables.iter().all(|(_, w)| *w == 0) {
            bad.push(format!("{at}: every table weighs 0"));
        }
        // The target is drawn for what the one-step builders reach.
        if !s.builders.is_empty() && s.builders.keys().all(|n| n.ends_with("_adjust")) {
            bad.push(format!(
                "{at}: needs a builder besides the times-then-adjust one"
            ));
        }
        if s.tables.iter().any(|(n, _)| !(2..=MAX_TABLE).contains(n)) {
            bad.push(format!("{at}: tables must run from 2 to {MAX_TABLE}"));
        }
        if !(2..=MAX_TABLE).contains(&s.times_max) {
            bad.push(format!("{at}: times_max must be from 2 to {MAX_TABLE}"));
        }
        if !(1..=MAX_ADJUST).contains(&s.adjust_max) {
            bad.push(format!("{at}: adjust_max must be from 1 to {MAX_ADJUST}"));
        }
    }
}

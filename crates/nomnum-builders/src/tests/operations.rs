//! The operation modes (Addition, Subtraction, Multiplication,
//! Division): every cell uses its one operation (a two-step × or ÷ cell
//! adds or takes away once after it), right cells are worth the target
//! and wrong ones are not but land near it, labels fit, every step is
//! whole, and the numbers grow with the level as the recipes say.

use super::*;
use crate::ops::{self, Slip};

const OPS: [Op; 4] = [Op::Add, Op::Sub, Op::Mul, Op::Div];

/// A board's worth of cells for `op` at `level`, as the game deals one:
/// the target and 30 cells, 12 of them dealt as right answers, each with
/// whether it was.
fn board(op: Op, level: u32, seed: u64) -> (i64, Vec<(Expr, bool)>) {
    let mut r = rng(seed);
    let t = operation_target(op, level, &T, &mut r);
    let rule = Rule::Using(op, t);
    let mut dealer = Dealer::new(&rule, level, &T, &mut r);
    dealer.plan(12);
    let cells = (0..30)
        .map(|i| {
            let correct = i % 5 < 2;
            let Value::Expr(e) = dealer.cell(correct, &mut r) else {
                panic!("a bare number on an operation board")
            };
            (e, correct)
        })
        .collect();
    (t, cells)
}

/// The two numbers of a one-step cell, `a ○ b`.
fn pair(e: &Expr) -> (i64, i64) {
    match e {
        Expr::Bin(_, a, b) => match (&**a, &**b) {
            (Expr::Num(a), Expr::Num(b)) => (*a, *b),
            _ => panic!("not two numbers: {e}"),
        },
        _ => panic!("not two numbers: {e}"),
    }
}

/// The two numbers of a cell's fact: `a ○ b`, or of a two-step cell
/// `(a ○ b)±c` the two in brackets.
fn fact(op: Op, e: &Expr) -> (i64, i64) {
    match ops::adjusted(e, op) {
        Some((a, b, _, _)) => (a, b),
        None => pair(e),
    }
}

/// The signs a label holds, read from its text alone.
fn signs(label: &str) -> String {
    label.chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// Whether a label shows the mode's shape, read from its text alone: the
/// one sign between two numbers (`4×6`), or a two-step cell, the fact in
/// brackets and then one + or − (`(2×3)+4`, `(30÷5)−2`).
fn shows_shape(label: &str, op: Op) -> bool {
    let s = signs(label);
    s == op.symbol().to_string()
        || [format!("({})+", op.symbol()), format!("({})−", op.symbol())]
            .iter()
            .any(|two| s == *two && label.starts_with('('))
}

/// Every cell of every operation board, levels 1 to 20, uses its one
/// operation once between two numbers, or for × and ÷ a two-step cell,
/// its fact in brackets with one + or − after; right cells are worth the
/// target, wrong ones something else from a third of it to about twice
/// it; and every label fits a cell and steps through whole numbers, never
/// below zero.
#[test]
fn every_cell_uses_its_one_operation() {
    for op in OPS {
        for level in 1..=20 {
            for seed in 0..20 {
                let (t, cells) = board(op, level, seed * 100 + u64::from(level));
                assert!(t >= 2, "{op:?} level {level}: target {t}");
                let rule = Rule::Using(op, t);
                for (e, correct) in cells {
                    let label = e.label();
                    assert!(shows_shape(&label, op), "{op:?}: {label}");
                    if matches!(op, Op::Add | Op::Sub) {
                        assert_eq!(signs(&label), op.symbol().to_string(), "{label}");
                    }
                    check_label(&e);
                    let v = e.eval().unwrap();
                    assert_eq!(rule.fits(&Value::Expr(e.clone())), correct, "{label}");
                    if correct {
                        assert_eq!(v, t, "{label} for {t}");
                    } else {
                        assert_ne!(v, t, "{label} for {t}");
                        assert!(
                            ((t / 3).max(2)..=2 * t + 5).contains(&v),
                            "{op:?} level {level}: {label} = {v} is too far from {t}"
                        );
                    }
                }
            }
        }
    }
}

/// Every cell of 40 boards of `op` at `level`: its board's target, the
/// cell, and whether it is a right answer.
fn cells_at(op: Op, level: u32) -> Vec<(i64, Expr, bool)> {
    (0..40)
        .flat_map(|seed| {
            let (t, cells) = board(op, level, 7000 + seed);
            cells.into_iter().map(move |(e, c)| (t, e, c))
        })
        .collect()
}

/// Addition grows from small facts to two digits plus two: levels 1 and
/// 2 keep every number, right or wrong, to 10; level 3 crosses a ten;
/// from level 5 a two-digit number meets a one-digit one, and from level
/// 8 two two-digit numbers meet. Its targets rise stage by stage.
#[test]
fn addition_grows_by_level() {
    let ones = |e: &Expr| {
        let (a, b) = pair(e);
        a.min(b) < 10
    };
    for level in 1..=2 {
        for (_, e, _) in cells_at(Op::Add, level) {
            let (a, b) = pair(&e);
            assert!(a <= 10 && b <= 10, "level {level}: {e}");
        }
    }
    let crossing = cells_at(Op::Add, 3)
        .iter()
        .filter(|(_, e, c)| {
            *c && {
                let (a, b) = pair(e);
                a % 10 + b % 10 > 10 && a < 10 && b < 10
            }
        })
        .count();
    assert!(crossing > 0, "level 3 crosses a ten");
    let two_and_one = cells_at(Op::Add, 5)
        .iter()
        .filter(|(_, e, c)| *c && ones(e) && pair(e).0.max(pair(e).1) >= 20)
        .count();
    assert!(two_and_one > 0, "level 5 adds one digit to two");
    for level in [8, 12, 20] {
        let two_and_two = cells_at(Op::Add, level)
            .iter()
            .filter(|(_, e, c)| *c && !ones(e))
            .count();
        assert!(two_and_two > 0, "level {level} adds two digits to two");
    }
    assert!(mean_target(Op::Add, 1) < mean_target(Op::Add, 3));
    assert!(mean_target(Op::Add, 3) < mean_target(Op::Add, 5));
    assert!(mean_target(Op::Add, 5) < mean_target(Op::Add, 8));
    assert!(mean_target(Op::Add, 8) < mean_target(Op::Add, 11));
}

/// Subtraction grows from facts within 20 to two digits take away two:
/// levels 1 and 2 never start above 20; level 3 borrows; from level 5 a
/// two-digit number is taken from a two-digit one.
#[test]
fn subtraction_grows_by_level() {
    for level in 1..=2 {
        for (_, e, _) in cells_at(Op::Sub, level) {
            assert!(pair(&e).0 <= 20, "level {level}: {e}");
        }
    }
    let borrowing = cells_at(Op::Sub, 3)
        .iter()
        .filter(|(_, e, c)| {
            *c && {
                let (a, b) = pair(e);
                a >= 20 && a % 10 < b % 10
            }
        })
        .count();
    assert!(borrowing > 0, "level 3 borrows");
    for level in [5, 8, 20] {
        let two_from_two = cells_at(Op::Sub, level)
            .iter()
            .filter(|(_, e, c)| *c && pair(e).1 >= 11 && pair(e).1 % 10 != 0)
            .count();
        assert!(two_from_two > 0, "level {level} takes two digits");
    }
    assert!(mean_target(Op::Sub, 1) < mean_target(Op::Sub, 3));
    assert!(mean_target(Op::Sub, 3) < mean_target(Op::Sub, 5));
    assert!(mean_target(Op::Sub, 5) < mean_target(Op::Sub, 8));
}

/// Whether one side of `a×b` is in `tables` and the other at most
/// `most`, or the divisor of `a÷b` is in `tables` (a wrong division fact
/// such as `50÷2` for 10 may answer past the tables); for a two-step
/// cell, its fact in brackets.
fn table_fact(op: Op, e: &Expr, tables: &[i64], most: i64) -> bool {
    let (a, b) = fact(op, e);
    match op {
        Op::Mul => (tables.contains(&a) && b <= most) || (tables.contains(&b) && a <= most),
        _ => tables.contains(&b),
    }
}

/// Multiplication and Division grow the same way, by their tables: ×2 ×3
/// ×4 ×5 ×10 on levels 1 and 2, then ×6 ×9 and ×11 join, then every table
/// to ×11, then ×12 and a two-digit number times, or answer over, a
/// one-digit one. Every cell, right or wrong, keeps to the level's
/// tables, a two-step cell's fact too: a × times 10 at most, a ÷ by one
/// of them.
#[test]
fn times_and_division_grow_by_their_tables() {
    for (op, most) in [(Op::Mul, 10), (Op::Div, 10)] {
        let keeps = |levels: std::ops::RangeInclusive<u32>, tables: &[i64]| {
            for level in levels {
                for (_, e, _) in cells_at(op, level) {
                    assert!(
                        table_fact(op, &e, tables, most),
                        "{op:?} level {level}: {e}"
                    );
                }
            }
        };
        keeps(1..=2, &[2, 3, 4, 5, 10]);
        keeps(3..=4, &[2, 3, 4, 5, 6, 9, 10, 11]);
        keeps(5..=7, &[2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        let late = cells_at(op, 9);
        let twelves = late
            .iter()
            .filter(|(_, e, c)| *c && table_fact(op, e, &[12], 12))
            .count();
        assert!(twelves > 0, "{op:?}: ×12 by level 9");
        let big = late
            .iter()
            .filter(|(_, e, c)| {
                let (a, b) = fact(op, e);
                *c && match op {
                    Op::Mul => a.max(b) >= 13 && a.min(b) <= 9,
                    _ => a / b >= 13 && b <= 9,
                }
            })
            .count();
        assert!(big > 0, "{op:?}: two digits and one by level 9");
    }
}

type Counts = std::collections::BTreeMap<i64, u32>;

/// How often each target comes up in `n` draws at `level`.
fn target_counts(op: Op, level: u32, n: u64) -> Counts {
    let mut counts = Counts::new();
    for seed in 0..n {
        *counts
            .entry(operation_target(op, level, &T, &mut rng(seed)))
            .or_default() += 1;
    }
    counts
}

/// The share of the draws in `counts` whose target satisfies `f`.
fn share(counts: &Counts, f: impl Fn(i64) -> bool) -> f64 {
    let all: u32 = counts.values().sum();
    let hit: u32 = counts.iter().filter(|(t, _)| f(**t)).map(|(_, c)| *c).sum();
    f64::from(hit) / f64::from(all)
}

/// Whether `t` is a product of the 2 3 4 5 or 10 table and a number to
/// 10, as every board of the first stage is.
fn small_table_product(t: i64) -> bool {
    [2, 3, 4, 5, 10]
        .into_iter()
        .any(|n| t % n == 0 && (2..=10).contains(&(t / n)))
}

/// Multiplication targets follow the tables' weights, not the most
/// composite numbers: asking for variety once piled 91% of the first
/// stage onto 20, 30 and 40, and left the ×6 to ×9 tables 1% of the
/// fifth stage (their weights ask for a quarter) and ×11 none of the
/// eighth. With the two-step cells nearly every first draw has five
/// right answers and stands; the first stage's 50 to 100 (×10 by 5 to
/// 10, at most four right answers with 9 the most a two-step cell adds)
/// are the ones it redraws.
#[test]
fn multiplication_targets_follow_the_tables() {
    let first = target_counts(Op::Mul, 1, 2000);
    let round = share(&first, |t| [20, 30, 40].contains(&t));
    assert!(round < 0.4, "20, 30 and 40 are {round:.2} of level 1");
    assert!(first.len() >= 15, "level 1 draws only {first:?}");
    // The products only the newer tables make: ×6 to ×9 and ×11.
    for level in [3, 5] {
        let counts = target_counts(Op::Mul, level, 2000);
        let new = share(&counts, |t| !small_table_product(t));
        assert!(new >= 0.1, "×6 to ×11 are {new:.2} of level {level}");
    }
    // Level 8 turns to the two-digit products, ×12 and ×11 among them,
    // the odd multiples of 11 too (33, 55, 77, 99), which were rare when
    // they had two to four right answers and now have two-step cells.
    let eighth = target_counts(Op::Mul, 8, 20_000);
    let odd_elevens: Vec<_> = eighth
        .keys()
        .filter(|t| **t % 11 == 0 && (**t / 11) % 2 == 1)
        .collect();
    assert!(!odd_elevens.is_empty(), "no odd ×11 at level 8: {eighth:?}");
    assert!(eighth.keys().any(|t| t % 12 == 0 && t / 12 > 10), "×12");
    assert!(eighth.keys().any(|t| t % 11 == 0 && t / 11 > 10), "11×11");
}

/// Division turns the same tables round: every table of the level is a
/// divisor of its right answers, the new ones included, and by level 8
/// ÷11 and ÷12 turn up, ÷11 over an odd answer too.
#[test]
fn division_uses_every_table_of_the_level() {
    let divisors = |level: u32| -> Counts {
        let mut seen = Counts::new();
        for (_, e, correct) in cells_at(Op::Div, level) {
            if correct {
                *seen.entry(fact(Op::Div, &e).1).or_default() += 1;
            }
        }
        seen
    };
    for (level, tables) in [
        (1, vec![2, 3, 4, 5, 10]),
        (3, vec![2, 3, 4, 5, 6, 9, 10, 11]),
        (5, vec![2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
    ] {
        let seen = divisors(level);
        for n in tables {
            assert!(seen.contains_key(&n), "level {level}: no ÷{n} in {seen:?}");
        }
    }
    let late = cells_at(Op::Div, 8);
    for d in [11, 12] {
        assert!(
            late.iter().any(|(_, e, c)| *c && fact(Op::Div, e).1 == d),
            "no right ÷{d} at level 8"
        );
    }
    assert!(
        late.iter().any(|(_, e, c)| {
            let (a, d) = fact(Op::Div, e);
            *c && d == 11 && (a / d) % 2 == 1
        }),
        "no right ÷11 over an odd answer at level 8"
    );
    // ÷6 to ÷9 are a fair part of level 5's right answers, as their
    // tables are of its Multiplication.
    let five = divisors(5);
    let new = share(&five, |d| (6..=9).contains(&d));
    assert!(new >= 0.2, "÷6 to ÷9 are {new:.2} of level 5: {five:?}");
}

/// What a stage's `answers` say is what its targets draw: the stage's
/// heaviest builders reach every target in the range, and 2,000 draws
/// land on every one of them. (A range with a hole, as Addition's 11 to
/// 30 once had at 17 to 19, states targets it never draws, since few
/// builders reach them with five right answers.)
#[test]
fn stated_answers_are_the_targets_drawn() {
    for op in [Op::Add, Op::Sub, Op::Div] {
        for stage in ops::stages(op, &T) {
            let a = stage.answers.expect("answers");
            let at = stage.from_level;
            let ctx = ops::Ctx::new(op, at, &T);
            let range: BTreeSet<i64> = (i64::from(a.min)..=i64::from(a.max)).collect();
            for t in &range {
                assert!(
                    ops::variety(*t, &ctx).is_some(),
                    "{op:?} from level {at}: the heaviest builders miss {t}"
                );
            }
            let drawn: BTreeSet<i64> = target_counts(op, at, 2000).into_keys().collect();
            assert_eq!(drawn, range, "{op:?} from level {at}: drawn and stated");
        }
    }
}

/// The different right answers a board shows.
fn right_labels(cells: &[(Expr, bool)]) -> usize {
    cells
        .iter()
        .filter(|(_, c)| *c)
        .map(|(e, _)| e.label())
        .collect::<HashSet<_>>()
        .len()
}

/// The labels of the right cells of a 30-cell board for `t`, `right` of
/// them right and spread through it, dealt as the game does.
fn right_cells_for(op: Op, level: u32, t: i64, right: usize, seed: u64) -> Vec<String> {
    let mut r = rng(seed);
    let rule = Rule::Using(op, t);
    let mut dealer = Dealer::new(&rule, level, &T, &mut r);
    dealer.plan(right);
    let mut labels = Vec::new();
    for i in 0..30 {
        let correct = (i * right) / 30 != ((i + 1) * right) / 30;
        let v = dealer.cell(correct, &mut r);
        if correct {
            labels.push(v.label());
        }
    }
    assert_eq!(labels.len(), right);
    labels
}

/// How often the most repeated label shows, and how many labels differ.
fn spread(labels: &[String]) -> (usize, usize) {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for l in labels {
        *counts.entry(l).or_insert(0) += 1;
    }
    (counts.values().copied().max().unwrap_or(0), counts.len())
}

/// Every target a × or ÷ mode could draw at `level` that has five
/// different right answers or more, the ones a board can be dealt for.
fn drawn_targets(op: Op, level: u32) -> Vec<i64> {
    let ctx = ops::Ctx::new(op, level, &T);
    let stage = ctx.stage.unwrap();
    let mut out: Vec<i64> = if op == Op::Mul {
        stage
            .tables
            .iter()
            .filter(|(_, w)| *w > 0)
            .flat_map(|(n, _)| (2..=i64::from(stage.times_max)).map(move |m| i64::from(*n) * m))
            .collect()
    } else {
        let a = stage.answers.unwrap();
        (i64::from(a.min)..=i64::from(a.max)).collect()
    };
    out.sort();
    out.dedup();
    out.retain(|t| ops::variety(*t, &ctx).is_some_and(|n| n >= 5));
    out
}

/// Every board shows at least five different right answers at every
/// level, not one sum or one fact over and over: the target is drawn for
/// variety. A × board for 10 once showed only `2×5` and `5×2`; the
/// two-step cells (`(2×3)+4`, `(3×3)+1`) give every × and ÷ target five
/// or more, the small ones of the first stage too. The targets once
/// short (6 at levels 1 to 3 and 99 at levels 3 and 4, where a build
/// picked "plus" or "minus" and then one candidate) are dealt on their
/// own, over many seeds, and so is every target a level draws.
#[test]
fn boards_show_different_right_answers() {
    for op in OPS {
        for level in 1..=20 {
            for seed in 0..60 {
                let (t, cells) = board(op, level, seed);
                // The target's right answers, and what the board shows of them.
                let ways = ops::variety(t, &ops::Ctx::new(op, level, &T)).unwrap_or(0);
                let n = right_labels(&cells);
                assert!(ways >= 5, "{op:?} level {level}, {t}: {ways} ways");
                assert!(n >= 5, "{op:?} level {level}, {t}: only {n}");
            }
        }
    }
    for (op, t) in [(Op::Mul, 6), (Op::Mul, 99), (Op::Div, 6)] {
        for level in 1..=4 {
            if !drawn_targets(op, level).contains(&t) {
                continue;
            }
            for seed in 0..1500 {
                for right in [7, 12] {
                    let (_, n) = spread(&right_cells_for(op, level, t, right, seed));
                    assert!(n >= 5, "{op:?} level {level}, {t}, seed {seed}: only {n}");
                }
            }
        }
    }
    for op in [Op::Mul, Op::Div] {
        for level in [1, 2, 3, 4, 5, 8, 12, 20] {
            for t in drawn_targets(op, level) {
                for seed in 0..40 {
                    for right in [7, 12] {
                        let (_, n) = spread(&right_cells_for(op, level, t, right, seed));
                        assert!(n >= 5, "{op:?} level {level}, {t}, seed {seed}: only {n}");
                    }
                }
            }
        }
    }
}

/// A target is never one with fewer than five different right answers,
/// however the redraw falls (50 and the 6 to 10 times 10 on
/// Multiplication's first stage have at most four, and 60 only two).
#[test]
fn drawn_targets_have_five_right_answers() {
    for op in [Op::Mul, Op::Div] {
        for level in 1..=20 {
            let ctx = ops::Ctx::new(op, level, &T);
            for seed in 0..500 {
                let t = operation_target(op, level, &T, &mut rng(seed));
                let ways = ops::variety(t, &ctx).unwrap_or(0);
                assert!(
                    ways >= 5,
                    "{op:?} level {level}, seed {seed}: {t} has {ways}"
                );
            }
        }
    }
}

/// No label shows more than `ceil(right cells ÷ 5)` times on a board: the
/// 25 board at level 1, which has `5×5` for its one plain fact, shows it
/// at most twice of 7 right cells, three times of 12, whatever the seed.
#[test]
fn one_right_label_repeats_at_most_the_cap() {
    for seed in 0..3000 {
        for right in [7, 12] {
            let labels = right_cells_for(Op::Mul, 1, 25, right, seed);
            let cap = right.div_ceil(5);
            let fives = labels.iter().filter(|l| *l == "5×5").count();
            assert!(fives <= cap, "seed {seed}: {fives} of 5×5: {labels:?}");
            let (most, _) = spread(&labels);
            assert!(most <= cap, "seed {seed}: {most} of a label: {labels:?}");
        }
    }
    for op in [Op::Mul, Op::Div] {
        for level in [1, 3, 5, 8] {
            for t in drawn_targets(op, level) {
                for seed in 0..20 {
                    let labels = right_cells_for(op, level, t, 7, seed);
                    let (most, _) = spread(&labels);
                    assert!(most <= 2, "{op:?} {level} {t} seed {seed}: {labels:?}");
                }
            }
        }
    }
}

/// MULTIPLY TO MAKE 10 on level 1, the board that showed `2×5` and `5×2`
/// over and over: now both facts and at least three two-step cells,
/// such as `(2×3)+4`, `(3×3)+1` and `(4×3)−2`, on every board.
#[test]
fn make_ten_by_multiplying_is_varied() {
    let rule = Rule::Using(Op::Mul, 10);
    for seed in 0..200 {
        let mut r = rng(seed);
        let mut dealer = Dealer::new(&rule, 1, &T, &mut r);
        let right: HashSet<String> = (0..12).map(|_| dealer.cell(true, &mut r).label()).collect();
        assert!(right.len() >= 5, "seed {seed}: {right:?}");
        let two_step = right.iter().filter(|l| l.starts_with('(')).count();
        assert!(two_step >= 3, "seed {seed}: {right:?}");
    }
    // Every right answer level 1 can write for 10.
    let ctx = ops::Ctx::new(Op::Mul, 1, &T);
    let all: HashSet<String> = (0..400)
        .filter_map(|seed| ops::build(Builder::TimesAdjust, 10, &ctx, &mut rng(seed)))
        .map(|(e, _)| e.label())
        .collect();
    for label in ["(2×3)+4", "(3×3)+1", "(4×3)−2", "(2×4)+2", "(3×4)−2"] {
        assert!(all.contains(label), "{label}: {all:?}");
    }
}

/// Every two-step cell either builder writes, for every target its
/// stages draw at levels 1 to 20, right or wrong: its label is the fact
/// in brackets, then one + or −, then a number (`(2×3)+4`), with the
/// game's glyphs; it is worth what the label says, step by step, never
/// below zero; the fact is one of the level's table facts; it adds or
/// takes away 1 to the stage's `adjust_max`; and it fits a cell.
#[test]
fn two_step_cells_evaluate_as_labelled() {
    for (b, op) in [
        (Builder::TimesAdjust, Op::Mul),
        (Builder::DivideAdjust, Op::Div),
    ] {
        for level in 1..=20 {
            let ctx = ops::Ctx::new(op, level, &T);
            let stage = ctx.stage.unwrap();
            let tables: Vec<i64> = stage.tables.iter().map(|(n, _)| i64::from(*n)).collect();
            let most = i64::from(stage.times_max);
            let mut made = 0;
            for t in 2..=150 {
                for seed in 0..6 {
                    let mut r = rng(seed * 1000 + t as u64);
                    let right = ops::build(b, t, &ctx, &mut r).map(|(e, _)| e);
                    let wrong = ops::distractor(b, t, &ctx, &mut r);
                    for (e, correct) in [(right, true), (wrong, false)] {
                        let Some(e) = e else { continue };
                        made += 1;
                        let label = e.label();
                        check_label(&e);
                        let (x, y, sign, c) = ops::adjusted(&e, op).expect(&label);
                        let want = format!("({x}{}{y}){}{c}", op.symbol(), sign.symbol());
                        assert_eq!(label, want);
                        assert!(
                            label.chars().all(|ch| ch.is_ascii_digit()
                                || "()+−".contains(ch)
                                || ch == op.symbol()),
                            "{label}"
                        );
                        let f = Expr::pair(x, op, y).eval().expect(&label);
                        let v = if sign == Op::Add { f + c } else { f - c };
                        assert_eq!(e.eval(), Some(v), "{label}");
                        assert!(v >= 0, "{label}");
                        assert!(table_fact(op, &e, &tables, most), "level {level}: {label}");
                        if op == Op::Div {
                            assert!((2..=most).contains(&f), "level {level}: {label}");
                        }
                        assert!(
                            (1..=i64::from(stage.adjust_max)).contains(&c),
                            "level {level}: {label}"
                        );
                        assert_eq!(v == t, correct, "{label} for {t}");
                    }
                }
            }
            assert!(made > 100, "{b:?} level {level}: {made}");
        }
    }
}

/// A two-step cell's wrong answers keep its shape with one slip, each
/// the kind it says: what it adds or takes away off by one, the opposite
/// sign, or the fact one step along a table (one factor one up or down,
/// a dividend a divisor out). Each lands near the target and is never
/// worth it; all three turn up for × and ÷.
#[test]
fn two_step_slips_are_the_stated_ones() {
    let mut seen = HashSet::new();
    for (b, op) in [
        (Builder::TimesAdjust, Op::Mul),
        (Builder::DivideAdjust, Op::Div),
    ] {
        for level in [1, 3, 5, 8, 12] {
            let ctx = ops::Ctx::new(op, level, &T);
            for seed in 0..300 {
                let t = operation_target(op, level, &T, &mut rng(seed));
                let Some((e, slip)) = ops::distractor_with_slip(b, t, &ctx, &mut rng(seed)) else {
                    continue;
                };
                let label = e.label();
                let (x, y, sign, c) = ops::adjusted(&e, op).expect(&label);
                let v = e.eval().unwrap();
                assert_ne!(v, t, "{label}");
                assert!(
                    ((t / 3).max(2)..=2 * t + 5).contains(&v),
                    "{label} = {v} for {t}"
                );
                // The right cell it slipped from, worth `t`.
                let is_right = |x: i64, y: i64, sign: Op, c: i64| {
                    c >= 1 && ops::adjust(x, op, y, sign, c).eval() == Some(t)
                };
                let flip = if sign == Op::Add { Op::Sub } else { Op::Add };
                let from = match slip {
                    Slip::Adjust => is_right(x, y, sign, c - 1) || is_right(x, y, sign, c + 1),
                    Slip::Sign => is_right(x, y, flip, c),
                    Slip::Step if op == Op::Div => {
                        is_right(x - y, y, sign, c) || is_right(x + y, y, sign, c)
                    }
                    Slip::Step => [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                        .into_iter()
                        .any(|(x, y)| x >= 2 && y >= 2 && is_right(x, y, sign, c)),
                    other => panic!("{label}: a one-step slip {other:?}"),
                };
                assert!(from, "{slip:?}: {label} for {t}");
                seen.insert((op, slip));
            }
        }
    }
    for op in [Op::Mul, Op::Div] {
        for slip in [Slip::Adjust, Slip::Sign, Slip::Step] {
            assert!(seen.contains(&(op, slip)), "{op:?} {slip:?}: {seen:?}");
        }
    }
}

/// The share of a level's right cells that are two-step.
fn two_step_share(op: Op, level: u32) -> f64 {
    let cells = cells_at(op, level);
    let right: Vec<_> = cells.iter().filter(|(_, _, c)| *c).collect();
    let two = right
        .iter()
        .filter(|(_, e, _)| ops::adjusted(e, op).is_some())
        .count();
    two as f64 / right.len() as f64
}

/// The two-step cells grow with the level, as their recipe weights do:
/// fewer on level 1, where the plain facts are the core, than on level
/// 3, and fewer there than from level 5 on, where they are about a third
/// of the right cells or more (a board's plain facts run out before its
/// twelve right cells do, and the dealer looks for a label not yet on the
/// board, so the share runs above the weight). They never take over: at
/// every level most right cells are plain facts.
#[test]
fn two_step_cells_grow_by_level() {
    for op in [Op::Mul, Op::Div] {
        let shares: Vec<f64> = [1, 3, 5, 8, 12].map(|l| two_step_share(op, l)).to_vec();
        println!("{op:?} two-step shares at 1, 3, 5, 8, 12: {shares:.2?}");
        assert!(shares[0] < shares[2], "{op:?}: {shares:?}");
        assert!(shares[1] < shares[2] + 0.05, "{op:?}: {shares:?}");
        assert!(shares[0] > 0.0, "{op:?}: none on level 1");
        for s in &shares[2..] {
            assert!(*s >= 0.25, "{op:?}: {shares:?}");
        }
        for s in &shares {
            assert!(*s < 0.6, "{op:?}: {shares:?}");
        }
    }
}

/// The average target over many draws at `level`.
fn mean_target(op: Op, level: u32) -> f64 {
    let sum: i64 = (0..200)
        .map(|seed| operation_target(op, level, &T, &mut rng(seed)))
        .sum();
    sum as f64 / 200.0
}

/// The new builders write each of their forms, crossing a ten and not,
/// borrowing and not, across the targets their stages draw.
#[test]
fn each_operation_builder_writes_each_form() {
    let shapes = [
        (Builder::AddOnes, Op::Add, 5),
        (Builder::AddTens, Op::Add, 8),
        (Builder::SubOnes, Op::Sub, 3),
        (Builder::SubTens, Op::Sub, 8),
    ];
    for (b, op, level) in shapes {
        let ctx = ops::Ctx::new(op, level, &T);
        let mut seen = BTreeSet::new();
        for t in 10..=90 {
            for seed in 0..10 {
                if let Some((e, form)) = ops::build(b, t, &ctx, &mut rng(seed)) {
                    let (x, y) = pair(&e);
                    let carried = match op {
                        Op::Add => x % 10 + y % 10 >= 10,
                        _ => x % 10 < y % 10,
                    };
                    assert_eq!(carried, form != "plain", "{b:?} {form}: {e}");
                    seen.insert(form);
                }
            }
        }
        assert_eq!(seen.len(), 2, "{b:?}: {seen:?}");
    }
}

/// The examples from the design and the modes screen.
#[test]
fn the_design_examples() {
    let labels = |op: Op, level: u32, t: i64, correct: bool| -> HashSet<String> {
        let rule = Rule::Using(op, t);
        let a = ask(&rule, level, 1);
        let ctx = ops::Ctx::new(op, level, &T);
        Builder::ALL
            .into_iter()
            .filter(|b| b.op() == Some(op))
            .filter(|b| ctx.stage.is_some_and(|s| s.builders.contains_key(b.name())))
            .flat_map(|b| {
                (0..300).filter_map(move |seed| {
                    let v = if correct {
                        b.correct(&a, &mut rng(seed))
                    } else {
                        b.distractor(&a, &mut rng(seed))
                    };
                    v.map(|v| v.label())
                })
            })
            .collect()
    };
    let right = |op, level, t, label: &str| {
        let seen = labels(op, level, t, true);
        assert!(seen.contains(label), "{label} for {t}: {seen:?}");
    };
    let wrong = |op, level, t, label: &str| {
        let seen = labels(op, level, t, false);
        assert!(seen.contains(label), "{label} for {t}: {seen:?}");
    };
    right(Op::Add, 1, 12, "7+5");
    right(Op::Add, 1, 10, "7+3");
    right(Op::Add, 5, 41, "34+7");
    right(Op::Add, 8, 85, "47+38");
    right(Op::Sub, 1, 7, "15−8");
    right(Op::Sub, 3, 36, "43−7");
    right(Op::Sub, 8, 34, "72−38");
    right(Op::Mul, 5, 24, "4×6");
    right(Op::Mul, 5, 24, "3×8");
    right(Op::Mul, 8, 52, "13×4");
    right(Op::Div, 5, 6, "42÷7");
    right(Op::Div, 8, 21, "84÷4");
    // Near misses of the same operation.
    wrong(Op::Add, 1, 12, "7+6");
    wrong(Op::Mul, 5, 24, "4×7");
    wrong(Op::Div, 5, 6, "35÷5");
    // A carry slip (37+5 is 42, read as 32), a borrow slip (30−19 is 11,
    // read as 21) and a wrong division fact.
    wrong(Op::Add, 5, 32, "37+5");
    wrong(Op::Sub, 5, 21, "30−19");
    wrong(Op::Div, 5, 6, "42÷6");
}

/// Every slip turns up, each the kind it says: a near miss is one number
/// off by one or two, or a dividend a divisor or two out; a carry slip is
/// ten over (+) or under (−) and carries or borrows, in + and − only, from the second stage;
/// a wrong fact divides a right answer's dividend by another number, in ÷
/// only.
#[test]
fn each_slip_keeps_its_operation() {
    let mut seen = HashSet::new();
    for op in OPS {
        for level in [1, 3, 5, 8, 12] {
            let ctx = ops::Ctx::new(op, level, &T);
            for seed in 0..60 {
                let t = operation_target(op, level, &T, &mut rng(seed));
                let one_step = Builder::ALL
                    .into_iter()
                    .filter(|b| b.op() == Some(op) && !ops::two_step(*b));
                for b in one_step {
                    let Some((e, slip)) = ops::distractor_with_slip(b, t, &ctx, &mut rng(seed))
                    else {
                        continue;
                    };
                    let v = e.eval().unwrap();
                    let (x, y) = pair(&e);
                    match slip {
                        Slip::NearMiss if op == Op::Div => {
                            assert_eq!(x % y, 0, "{e}");
                            assert!((1..=2).contains(&(v - t).abs()), "{e} for {t}");
                        }
                        Slip::NearMiss => {
                            assert!(right_with_one_off(op, &e, t), "{e} for {t}");
                        }
                        Slip::Carry => {
                            assert!(matches!(op, Op::Add | Op::Sub), "{e}");
                            assert!(ctx.tier >= 2, "{e} at level {level}");
                            assert!(equals::carries(&e), "{e}");
                            // Only one way is a slip: + dropped a carry (a
                            // ten over), − made no borrow (a ten under).
                            let ten = if op == Op::Add { 10 } else { -10 };
                            assert_eq!(v - t, ten, "{e} for {t}");
                        }
                        // x is a right answer's dividend: x ÷ (x/t) is t.
                        Slip::WrongFact => {
                            assert_eq!(op, Op::Div, "{e}");
                            assert_eq!(x % t, 0, "{e} for {t}");
                            assert!((2..=12).contains(&(x / t)), "{e} for {t}");
                            assert_ne!(y, x / t, "{e} for {t}");
                        }
                        other => panic!("{e}: a two-step slip {other:?}"),
                    }
                    seen.insert((op, slip));
                }
            }
        }
    }
    for op in OPS {
        assert!(seen.contains(&(op, Slip::NearMiss)), "{op:?}: {seen:?}");
    }
    assert!(seen.contains(&(Op::Add, Slip::Carry)), "{seen:?}");
    assert!(seen.contains(&(Op::Sub, Slip::Carry)), "{seen:?}");
    assert!(seen.contains(&(Op::Div, Slip::WrongFact)), "{seen:?}");
}

/// Whether `e` is a right answer for `t` with one of its two numbers
/// moved by one or two: some number one or two away from one of its
/// numbers makes it worth `t`.
fn right_with_one_off(op: Op, e: &Expr, t: i64) -> bool {
    let (x, y) = pair(e);
    [-2, -1, 1, 2].into_iter().any(|d| {
        [(x + d, y), (x, y + d)]
            .into_iter()
            .any(|(a, b)| Expr::pair(a, op, b).eval() == Some(t))
    }) || [-2, -1, 1, 2].into_iter().any(|d| e.eval() == Some(t + d))
}

/// The rule line and badge name the operation, and a wrong eat says what
/// the cell was worth.
#[test]
fn rule_titles_and_explanations() {
    let cases = [
        (Op::Add, 12, "ADD TO MAKE 12", "+12"),
        (Op::Sub, 7, "TAKE AWAY TO MAKE 7", "−7"),
        (Op::Mul, 24, "MULTIPLY TO MAKE 24", "×24"),
        (Op::Div, 6, "DIVIDE TO MAKE 6", "÷6"),
    ];
    for (op, t, title, badge) in cases {
        let rule = Rule::Using(op, t);
        assert_eq!(rule.title(), title);
        assert_eq!(rule.badge(), badge);
        assert_eq!(kind_op(rule.kind()), Some(op));
    }
    let say = |op, t, a, b| Rule::Using(op, t).explain(&Value::Expr(Expr::pair(a, op, b)));
    assert_eq!(say(Op::Add, 12, 8, 5), "8+5 = 13, not 12.");
    assert_eq!(say(Op::Sub, 7, 15, 9), "15−9 = 6, not 7.");
    assert_eq!(say(Op::Mul, 24, 4, 7), "4×7 = 28, not 24.");
    assert_eq!(say(Op::Div, 6, 42, 6), "42÷6 = 7, not 6.");
    // A right answer of another operation does not serve the mode.
    let a = ask(&Rule::Using(Op::Add, 12), 1, 1);
    assert_eq!(Builder::TimesTable.correct(&a, &mut rng(1)), None);
    assert_eq!(Builder::SubFacts.distractor(&a, &mut rng(1)), None);
}

/// The worst case over many seeds: `cargo test stress_right_labels --
/// --ignored --nocapture` prints, for each level, the fewest different
/// right labels and the most repeats of one label seen on a board.
#[test]
#[ignore]
fn stress_right_labels() {
    for op in [Op::Mul, Op::Div] {
        for level in 1..=20 {
            let (mut fewest, mut most) = (usize::MAX, 0);
            for seed in 0..2000 {
                for right in [7, 12] {
                    let mut r = rng(seed);
                    let t = operation_target(op, level, &T, &mut r);
                    let labels = right_cells_for(op, level, t, right, seed);
                    let (m, n) = spread(&labels);
                    fewest = fewest.min(n);
                    most = most.max(m);
                    assert!(n >= 5, "{op:?} {level} {t} seed {seed}: {labels:?}");
                    assert!(m <= right.div_ceil(5), "{op:?} {level} {t} seed {seed}");
                }
            }
            println!("{op:?} level {level}: fewest labels {fewest}, most repeats {most}");
        }
    }
}

//! The operation modes (Addition, Subtraction, Multiplication,
//! Division): every cell uses its one operation, right cells are worth
//! the target and wrong ones are not but land near it, labels fit, every
//! step is whole, and the numbers grow with the level as the recipes say.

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

/// The two numbers of a cell, `a ○ b`.
fn pair(e: &Expr) -> (i64, i64) {
    match e {
        Expr::Bin(_, a, b) => match (&**a, &**b) {
            (Expr::Num(a), Expr::Num(b)) => (*a, *b),
            _ => panic!("not two numbers: {e}"),
        },
        _ => panic!("not two numbers: {e}"),
    }
}

/// The signs a label holds, read from its text alone.
fn signs(label: &str) -> String {
    label.chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// Every cell of every operation board, levels 1 to 20, uses its one
/// operation once between two numbers; right cells are worth the target,
/// wrong ones something else from a third of it to about twice it; and
/// every label fits a cell and steps through whole numbers, never below
/// zero.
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
                    assert_eq!(signs(&label), op.symbol().to_string(), "{label}");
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
/// such as `50÷2` for 10 may answer past the tables).
fn table_fact(op: Op, e: &Expr, tables: &[i64], most: i64) -> bool {
    let (a, b) = pair(e);
    match op {
        Op::Mul => (tables.contains(&a) && b <= most) || (tables.contains(&b) && a <= most),
        _ => tables.contains(&b),
    }
}

/// Multiplication and Division grow the same way, by their tables: ×2 ×5
/// ×10 on levels 1 and 2, then ×3 and ×4, then up to ×9, then ×11 and
/// ×12 and a two-digit number times, or answer over, a one-digit one.
/// Every cell, right or wrong, keeps to the level's tables: a × times 10
/// at most, a ÷ by one of them.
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
        keeps(1..=2, &[2, 5, 10]);
        keeps(3..=4, &[2, 3, 4, 5, 10]);
        keeps(5..=7, &[2, 3, 4, 5, 6, 7, 8, 9, 10]);
        let late = cells_at(op, 9);
        let elevens = late
            .iter()
            .filter(|(_, e, c)| *c && table_fact(op, e, &[11, 12], 12))
            .count();
        assert!(elevens > 0, "{op:?}: ×11 and ×12 by level 9");
        let big = late
            .iter()
            .filter(|(_, e, c)| {
                let (a, b) = pair(e);
                *c && match op {
                    Op::Mul => a.max(b) >= 13 && a.min(b) <= 9,
                    _ => a / b >= 13 && b <= 9,
                }
            })
            .count();
        assert!(big > 0, "{op:?}: two digits and one by level 9");
    }
}

/// A + or − board shows at least five different right answers at every
/// level, not one sum over and over: the target is drawn for variety.
#[test]
fn sums_and_differences_vary() {
    for op in [Op::Add, Op::Sub] {
        for level in 1..=20 {
            for seed in 0..20 {
                let (t, cells) = board(op, level, seed);
                let right: HashSet<String> = cells
                    .iter()
                    .filter(|(_, c)| *c)
                    .map(|(e, _)| e.label())
                    .collect();
                assert!(
                    right.len() >= 5,
                    "{op:?} level {level}, {t}: only {right:?}"
                );
            }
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
    // A carry slip, ten out, and a wrong division fact.
    wrong(Op::Add, 5, 42, "27+5");
    wrong(Op::Div, 5, 6, "42÷6");
}

/// Every slip turns up, each the kind it says: a near miss is one number
/// off by one or two, or a dividend a divisor or two out; a carry slip is
/// ten out and carries or borrows, in + and − only, from the second stage;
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
                for b in Builder::ALL.into_iter().filter(|b| b.op() == Some(op)) {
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
                            assert_eq!((v - t).abs(), 10, "{e} for {t}");
                        }
                        // x is a right answer's dividend: x ÷ (x/t) is t.
                        Slip::WrongFact => {
                            assert_eq!(op, Op::Div, "{e}");
                            assert_eq!(x % t, 0, "{e} for {t}");
                            assert!((2..=12).contains(&(x / t)), "{e} for {t}");
                            assert_ne!(y, x / t, "{e} for {t}");
                        }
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

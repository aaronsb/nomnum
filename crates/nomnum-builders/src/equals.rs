//! Equals builders: expressions for a target, and wrong ones that tempt.
//!
//! Each builder has a few forms. A form lists every expression of its
//! shape that it would write for the target; a builder picks a form at
//! random among those with any, then an expression. A builder reaches a
//! target exactly when one of its forms has an expression for it.

use nomnum_tuning::{Recipes, Tuning};
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{Rng, RngExt};

use crate::expr::{Expr, MAX_LABEL, Op};
use crate::{Builder, weighted_order};

/// Each Equals builder and the names of its forms.
pub(crate) const FORMS: [(Builder, &[&str]); 10] = [
    (Builder::MakeTen, &["bridge", "complement"]),
    (Builder::NearDoubles, &["double", "near"]),
    (Builder::SubtractTo, &["round", "near"]),
    (
        Builder::Compensation,
        &["add_near_ten", "take_near_ten", "from_near_ten"],
    ),
    (Builder::TimesFact, &["fact"]),
    (Builder::DivisionFact, &["fact"]),
    (Builder::ThreeTerms, &["add3", "sub_add", "add_sub"]),
    (Builder::MultiplyAdd, &["mul_add", "mul_sub"]),
    (Builder::Brackets, &["sum_times", "diff_times"]),
    (Builder::SquaresHalves, &["square", "square_near", "half"]),
];

pub(crate) fn forms(b: Builder) -> &'static [&'static str] {
    FORMS
        .iter()
        .find(|(fb, _)| *fb == b)
        .map_or(&[], |(_, f)| f)
}

/// A right answer for `t`: an expression a person would write, worth
/// exactly `t`, that fits a cell.
pub(crate) fn right(e: &Expr, t: i64) -> bool {
    e.tidy() && e.eval() == Some(t) && e.width() <= MAX_LABEL
}

/// A wrong answer for `t`: as tidy as a right one, worth something else.
pub(crate) fn wrong(e: &Expr, t: i64) -> bool {
    e.tidy() && e.eval().is_some_and(|v| v != t) && e.width() <= MAX_LABEL
}

/// Every expression of `form` that `b` would write for `t`, unchecked.
pub(crate) fn candidates(b: Builder, form: &str, t: i64, tier: u8, tuning: &Tuning) -> Vec<Expr> {
    use Op::*;
    let e = &tuning.equals;
    let times = e.times_factors.min.max(2)..=e.times_factors.max;
    let mut out = Vec::new();
    let mut add = |a: i64, op: Op, b: i64| out.push(Expr::pair(a, op, b));
    match (b, form) {
        // 16+8: the units cross a ten, so you make ten on the way.
        (Builder::MakeTen, "bridge") => {
            for b in 2..=9 {
                let a = t - b;
                if a >= 2 && a % 10 != 0 && a % 10 + b > 10 {
                    add(a, Add, b);
                    add(b, Add, a);
                }
            }
        }
        // 26+4 for 30: the units make a ten.
        (Builder::MakeTen, "complement") if t % 10 == 0 => {
            for a in (t / 2..t).filter(|a| a % 10 != 0) {
                add(a, Add, t - a);
            }
        }
        (Builder::NearDoubles, "double") if t % 2 == 0 => add(t / 2, Add, t / 2),
        (Builder::NearDoubles, "near") => {
            let (a, b) = if t % 2 == 0 {
                (t / 2 - 1, t / 2 + 1)
            } else {
                (t / 2, t / 2 + 1)
            };
            if a >= 2 {
                add(a, Add, b);
                add(b, Add, a);
            }
        }
        // 30−6, 40−16: down from the next tens.
        (Builder::SubtractTo, "round") => {
            let next = (t / 10 + 1) * 10;
            for a in [next, next + 10] {
                let b = a - t;
                if b >= 2 && b % 10 != 0 {
                    add(a, Sub, b);
                }
            }
        }
        (Builder::SubtractTo, "near") => {
            for b in e.sub_amount.range().filter(|b| *b >= 2) {
                add(t + b, Sub, b);
            }
        }
        // 19+5: add 20, take 1.
        (Builder::Compensation, "add_near_ten") => {
            for a in near_tens(t) {
                if t - a >= 2 {
                    add(a, Add, t - a);
                }
            }
        }
        // 33−9: take 10, add 1.
        (Builder::Compensation, "take_near_ten") => {
            for b in near_tens(40) {
                add(t + b, Sub, b);
            }
        }
        // 29−5: 30−5, take 1.
        (Builder::Compensation, "from_near_ten") => {
            for a in near_tens(t + 30).into_iter().filter(|a| a - t >= 2) {
                add(a, Sub, a - t);
            }
        }
        (Builder::TimesFact, "fact") => {
            for a in times.clone() {
                if t % a == 0 && times.contains(&(t / a)) {
                    add(a, Mul, t / a);
                }
            }
        }
        // Tier widens the divisors (up to 6, 8, then 10) and the number
        // divided (up to 100, 150, then 200).
        (Builder::DivisionFact, "fact") => {
            let tier = i64::from(tier.max(2));
            let top = e.divisor.max.min(2 + 2 * tier);
            for d in e.divisor.min.max(2)..=top {
                if t * d <= 50 * tier {
                    add(t * d, Div, d);
                }
            }
        }
        // 10+10+4: a few starting points, a round one included.
        (Builder::ThreeTerms, "add3") => {
            let step = (t / 12).max(1);
            let starts = (2..=t - 4)
                .step_by(step as usize)
                .chain((10..t - 3).step_by(10));
            for a in starts {
                for b in (2..=9).chain([10, 20]) {
                    let c = t - a - b;
                    if c >= 2 {
                        out.push(Expr::bin(Add, Expr::pair(a, Add, b), Expr::num(c)));
                    }
                }
            }
        }
        // 30−8+2.
        (Builder::ThreeTerms, "sub_add") => {
            for b in 2..=9 {
                for c in (2..=9).filter(|c| *c < t) {
                    let a = t - c + b;
                    out.push(Expr::bin(Add, Expr::pair(a, Sub, b), Expr::num(c)));
                }
            }
        }
        // 20+7−3.
        (Builder::ThreeTerms, "add_sub") => {
            for c in 2..=9 {
                for a in (10..t + c - 1).step_by(10).chain([(t + c) / 2]) {
                    let b = t + c - a;
                    if b >= 2 {
                        out.push(Expr::bin(Sub, Expr::pair(a, Add, b), Expr::num(c)));
                    }
                }
            }
        }
        // 5×4+4, 5×5−1.
        (Builder::MultiplyAdd, "mul_add" | "mul_sub") => {
            let plus = form == "mul_add";
            for a in times.clone() {
                for b in times.clone() {
                    let c = if plus { t - a * b } else { a * b - t };
                    if (1..=9).contains(&c) {
                        let op = if plus { Add } else { Sub };
                        out.push(Expr::bin(op, Expr::pair(a, Mul, b), Expr::num(c)));
                    }
                }
            }
        }
        // (2+4)×4, (9−3)×4.
        (Builder::Brackets, "sum_times" | "diff_times") => {
            for c in times.clone().filter(|c| t % c == 0) {
                let s = t / c;
                let pairs: Vec<(i64, Op, i64)> = if form == "sum_times" {
                    (2..=s / 2).map(|a| (a, Add, s - a)).collect()
                } else if s >= 2 {
                    (1..=9).map(|b| (s + b, Sub, b)).collect()
                } else {
                    Vec::new()
                };
                for (a, op, b) in pairs {
                    out.push(Expr::bin(Mul, Expr::pair(a, op, b), Expr::num(c)));
                    out.push(Expr::bin(Mul, Expr::num(c), Expr::pair(a, op, b)));
                }
            }
        }
        (Builder::SquaresHalves, "square") => {
            for s in times.clone().filter(|s| s * s == t) {
                out.push(Expr::square(Expr::num(s)));
            }
        }
        // 5²−1, 4²+8.
        (Builder::SquaresHalves, "square_near") => {
            for s in times.clone() {
                let c = t - s * s;
                if (1..=9).contains(&c) {
                    out.push(Expr::bin(Add, Expr::square(Expr::num(s)), Expr::num(c)));
                } else if (1..=9).contains(&-c) {
                    out.push(Expr::bin(Sub, Expr::square(Expr::num(s)), Expr::num(-c)));
                }
            }
        }
        (Builder::SquaresHalves, "half") => out.push(Expr::half(Expr::num(2 * t))),
        _ => {}
    }
    out
}

/// Numbers below `limit` that end in 9 or 8, from 8 up.
fn near_tens(limit: i64) -> Vec<i64> {
    (8..limit).filter(|n| n % 10 >= 8).collect()
}

/// A right answer for `t` from `b`, with the name of its form, or `None`
/// if `b` can't reach `t`.
pub(crate) fn build<R: Rng + ?Sized>(
    b: Builder,
    t: i64,
    tier: u8,
    tuning: &Tuning,
    rng: &mut R,
) -> Option<(Expr, &'static str)> {
    let mut order = forms(b).to_vec();
    order.shuffle(rng);
    order.into_iter().find_map(|form| {
        let mut list = candidates(b, form, t, tier, tuning);
        list.retain(|e| right(e, t));
        list.choose(rng).map(|e| (e.clone(), form))
    })
}

/// Whether `b` has a right answer for `t`.
pub(crate) fn reaches(b: Builder, t: i64, tier: u8, tuning: &Tuning) -> bool {
    forms(b).iter().any(|form| {
        candidates(b, form, t, tier, tuning)
            .iter()
            .any(|e| right(e, t))
    })
}

/// The ways a wrong answer is made from a right one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Slip {
    /// One number off by one or two: `4×7` for 24.
    OperandOff,
    /// Another operator: `4+6` for 24.
    SwapOp,
    /// Right only with a carry or borrow slip, a ten out: `39+5` for 34.
    Carry,
    /// Doubling where the label halves or squares: `½ of 12` for 24.
    DoubleHalf,
}

/// A wrong answer for `t` in the shape of `b`'s right ones, built by one
/// of the tuning's slips; the slips are tried heaviest-first at random,
/// and one that can't apply passes to the next.
pub(crate) fn distractor<R: Rng + ?Sized>(
    b: Builder,
    t: i64,
    tier: u8,
    tuning: &Tuning,
    rng: &mut R,
) -> Option<Expr> {
    distractor_with_slip(b, t, tier, tuning, rng).map(|(e, _)| e)
}

pub(crate) fn distractor_with_slip<R: Rng + ?Sized>(
    b: Builder,
    t: i64,
    tier: u8,
    tuning: &Tuning,
    rng: &mut R,
) -> Option<(Expr, Slip)> {
    let s = &tuning.equals.slips;
    let weights = [
        (Slip::OperandOff, s.operand_off),
        (Slip::SwapOp, s.swap_op),
        (Slip::Carry, s.carry_slip),
        (Slip::DoubleHalf, s.double_half),
    ];
    weighted_order(&weights, rng)
        .into_iter()
        .filter(|slip| weights.iter().any(|(w, n)| w == slip && *n > 0))
        .find_map(|slip| slip_once(slip, b, t, tier, tuning, rng).map(|e| (e, slip)))
}

fn slip_once<R: Rng + ?Sized>(
    slip: Slip,
    b: Builder,
    t: i64,
    tier: u8,
    tuning: &Tuning,
    rng: &mut R,
) -> Option<Expr> {
    // A wrong answer tempts only if it lands near enough to pass for the
    // target, from a third of it to about twice it: for 24, 12×12 and
    // 12÷12 don't. Doubling slips are exempt, since 12² for 24 is the
    // very slip.
    let found = |e: Expr| {
        let near = e
            .eval()
            .is_some_and(|v| ((t / 3).max(2)..=2 * t + 5).contains(&v));
        (wrong(&e, t) && near).then_some(e)
    };
    match slip {
        Slip::OperandOff => {
            if let Some((base, _)) = build(b, t, tier, tuning, rng) {
                let leaves: Vec<usize> = base
                    .nodes()
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| matches!(n, Expr::Num(_)))
                    .map(|(i, _)| i)
                    .collect();
                for _ in 0..8 {
                    let &i = leaves.choose(rng)?;
                    let Expr::Num(n) = base.nodes()[i] else {
                        continue;
                    };
                    let d = *[-2, -1, 1, 2].choose(rng)?;
                    if let Some(e) = found(base.replace(i, &Expr::num(n + d))) {
                        return Some(e);
                    }
                }
            }
            // No right answer to nudge, or every nudge failed: a right
            // answer for a target one or two away.
            let mut offs = [-2, -1, 1, 2];
            offs.shuffle(rng);
            offs.into_iter()
                .filter(|d| t + d >= 1)
                .find_map(|d| build(b, t + d, tier, tuning, rng).and_then(|(e, _)| found(e)))
        }
        Slip::SwapOp => {
            let (base, _) = build(b, t, tier, tuning, rng)?;
            let ops: &[Op] = &Op::ALL;
            let mut swaps: Vec<(usize, Op)> = base
                .nodes()
                .iter()
                .enumerate()
                .filter_map(|(i, n)| match n {
                    Expr::Bin(op, _, _) => Some((i, *op)),
                    _ => None,
                })
                .flat_map(|(i, op)| {
                    ops.iter()
                        .copied()
                        .filter(move |o| *o != op)
                        .map(move |o| (i, o))
                })
                .collect();
            swaps.shuffle(rng);
            swaps.into_iter().find_map(|(i, op)| {
                let Expr::Bin(_, a, c) = base.nodes()[i] else {
                    return None;
                };
                found(base.replace(i, &Expr::bin(op, (**a).clone(), (**c).clone())))
            })
        }
        Slip::Carry => {
            // Only one direction is a slip: a sum worth a ten over, whose
            // carry was dropped (`37+5` is 42, read as 32), or a difference
            // worth a ten under, whose borrow was not made (`30-19` is 11,
            // read as 21). A sum a ten under is just a number ten away.
            let mut near = [(t - 10, Op::Sub), (t + 10, Op::Add)];
            near.shuffle(rng);
            near.into_iter()
                .filter(|(n, _)| *n >= 1)
                .find_map(|(n, op)| {
                    (0..4).find_map(|_| {
                        let (e, _) = build(b, n, tier, tuning, rng)?;
                        if matches!(&e, Expr::Bin(o, _, _) if *o == op) && carries(&e) {
                            found(e)
                        } else {
                            None
                        }
                    })
                })
        }
        Slip::DoubleHalf => {
            if b != Builder::SquaresHalves {
                return None;
            }
            let mut list = Vec::new();
            if t % 4 == 0 {
                list.push(Expr::half(Expr::num(t / 2)));
            }
            if t % 2 == 0 {
                list.push(Expr::square(Expr::num(t / 2)));
            }
            list.retain(|e| wrong(e, t));
            list.choose(rng).cloned()
        }
    }
}

/// Whether `e` is a two-number sum that carries or a difference that
/// borrows, with a number of two digits or more: the place a carry slip
/// happens.
pub(crate) fn carries(e: &Expr) -> bool {
    match e {
        Expr::Bin(Op::Add, a, b) => match (&**a, &**b) {
            (Expr::Num(a), Expr::Num(b)) => a.max(b) >= &10 && a % 10 + b % 10 >= 10,
            _ => false,
        },
        Expr::Bin(Op::Sub, a, b) => match (&**a, &**b) {
            (Expr::Num(a), Expr::Num(b)) => *a >= 10 && a % 10 < b % 10,
            _ => false,
        },
        _ => false,
    }
}

/// Why `e` is not `t`: "5+4 = 9, not 10.", with each step shown when
/// there is more than one, "(2×4)+4 = 8+4 = 12, not 10.", and a word on
/// doubling where the slip was doubling.
pub(crate) fn explain(t: i64, e: &Expr) -> String {
    let v = e.eval().unwrap_or_default();
    let steps: Vec<String> = e.steps().iter().map(Expr::label).collect();
    let worked = if steps.is_empty() {
        format!("{} = {v}", e.label())
    } else {
        steps.join(" = ")
    };
    let mut text = format!("{worked}, not {t}.");
    match e {
        Expr::Half(a) => {
            if let Expr::Num(x) = **a
                && 2 * x == t
            {
                text += &format!(" Half of {x} is {}; doubling it gives {t}.", x / 2);
            }
        }
        Expr::Square(a) => {
            if let Expr::Num(x) = **a
                && 2 * x == t
            {
                text += &format!(" {x}² means {x}×{x}, not {x}×2.");
            }
        }
        _ => {}
    }
    text
}

/// Why `e` is worth its target, the long form first: each step it is
/// worked through, `3×(17−4) = 3×13 = 39`, and then the expression and
/// its value alone, `3×(17−4) = 39`. One step makes one form, `7+5 = 12`.
pub(crate) fn why_right(e: &Expr) -> Vec<String> {
    let steps: Vec<String> = e.steps().iter().map(Expr::label).collect();
    let (Some(first), Some(last)) = (steps.first(), steps.last()) else {
        return Vec::new();
    };
    let short = format!("{first} = {last}");
    let long = steps.join(" = ");
    if long == short {
        vec![short]
    } else {
        vec![long, short]
    }
}

/// A target for EQUALS at `level`: drawn from the level's range, and
/// redrawn a few times for one that at least two of the recipe's builders
/// can reach, the heaviest among them all. That keeps the builders the
/// level is about, such as × facts, on its boards.
pub fn equals_target<R: Rng + ?Sized>(level: u32, tuning: &Tuning, rng: &mut R) -> i64 {
    let (lo, hi) = tuning.equals_range(level);
    let mut t = rng.random_range(lo..=hi);
    let Some(stage) = Recipes::stage(&tuning.recipes.equals, level) else {
        return t;
    };
    let builders: Vec<(Builder, u32)> = stage
        .builders
        .iter()
        .filter_map(|(name, w)| Some((Builder::from_name(name)?, *w)))
        .collect();
    let top = builders.iter().map(|(_, w)| *w).max().unwrap_or(0);
    let suits = |t: i64| {
        let reached = |b: Builder| reaches(b, t, stage.tier, tuning);
        builders.iter().filter(|(b, _)| reached(*b)).count() >= 2
            && builders
                .iter()
                .filter(|(_, w)| *w == top)
                .all(|(b, _)| reached(*b))
    };
    for _ in 0..8 {
        if suits(t) {
            break;
        }
        t = rng.random_range(lo..=hi);
    }
    t
}

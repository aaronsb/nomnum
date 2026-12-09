//! Slips: how an operation board's wrong answers are made from right
//! ones, keeping the operation.

use rand::Rng;
use rand::seq::SliceRandom;

use super::{Ctx, build, candidates, forms, only, op_of};
use crate::equals::{self, carries};
use crate::expr::{Expr, Op};
use crate::{Builder, weighted_order};

/// Whether `e` is one of `b`'s own right answers for what it is worth,
/// so a slip keeps to the numbers the level uses: `6×4` is no near miss
/// on a board of the 2, 3, 4, 5 and 10 times tables.
fn in_shape(b: Builder, e: &Expr, ctx: &Ctx) -> bool {
    e.eval().is_some_and(|v| {
        forms(b)
            .iter()
            .any(|form| candidates(b, form, v, ctx).contains(e))
    })
}

/// The ways a wrong answer is made from a right one, keeping its
/// operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Slip {
    /// A number off by one or two, a dividend off by its divisor: `4×7`
    /// for 24, `35÷5` for 6.
    NearMiss,
    /// Right only with a carry or borrow slip, a ten out: `37+5` (42)
    /// for 32, a sum whose carry was dropped; `30−19` (11) for 21, a
    /// difference whose borrow was not made.
    Carry,
    /// The dividend over another divisor: `42÷6` for 6.
    WrongFact,
}

/// A wrong answer for `t` in the shape of `b`'s right ones, by one of the
/// tuning's slips, tried heaviest-first at random.
pub(crate) fn distractor<R: Rng + ?Sized>(
    b: Builder,
    t: i64,
    ctx: &Ctx,
    rng: &mut R,
) -> Option<Expr> {
    distractor_with_slip(b, t, ctx, rng).map(|(e, _)| e)
}

pub(crate) fn distractor_with_slip<R: Rng + ?Sized>(
    b: Builder,
    t: i64,
    ctx: &Ctx,
    rng: &mut R,
) -> Option<(Expr, Slip)> {
    if op_of(b) != Some(ctx.op) {
        return None;
    }
    let o = &ctx.tuning.operations;
    let weights = [
        (Slip::NearMiss, o.near_miss),
        (Slip::Carry, o.carry_slip),
        (Slip::WrongFact, o.wrong_fact),
    ];
    weighted_order(&weights, rng)
        .into_iter()
        .filter(|slip| weights.iter().any(|(w, n)| w == slip && *n > 0))
        .find_map(|slip| slip_once(slip, b, t, ctx, rng).map(|e| (e, slip)))
}

/// Whether a wrong answer worth `v` lands near enough to `t` to pass for
/// it: from a third of it to about twice it, as on an Equals board.
pub(crate) fn near(v: i64, t: i64) -> bool {
    ((t / 3).max(2)..=2 * t + 5).contains(&v)
}

fn slip_once<R: Rng + ?Sized>(
    slip: Slip,
    b: Builder,
    t: i64,
    ctx: &Ctx,
    rng: &mut R,
) -> Option<Expr> {
    let op = ctx.op;
    let found = |e: Expr| {
        let ok = equals::wrong(&e, t)
            && only(&e, op)
            && e.eval().is_some_and(|v| near(v, t))
            && in_shape(b, &e, ctx);
        ok.then_some(e)
    };
    match slip {
        Slip::NearMiss => {
            if let Some((Expr::Bin(_, x, y), _)) = build(b, t, ctx, rng)
                && let (Expr::Num(x), Expr::Num(y)) = (*x, *y)
            {
                let mut nudged: Vec<(i64, i64)> = if op == Op::Div {
                    [-2, -1, 1, 2].map(|k| (x + k * y, y)).to_vec()
                } else {
                    [-2, -1, 1, 2]
                        .into_iter()
                        .flat_map(|d| [(x + d, y), (x, y + d)])
                        .collect()
                };
                nudged.shuffle(rng);
                if let Some(e) = nudged
                    .into_iter()
                    .filter(|(x, y)| *x >= 1 && *y >= 1)
                    .find_map(|(x, y)| found(Expr::pair(x, op, y)))
                {
                    return Some(e);
                }
            }
            // No right answer to nudge, or every nudge left the shape: a
            // right answer for a target one or two away.
            let mut offs = [-2, -1, 1, 2];
            offs.shuffle(rng);
            offs.into_iter()
                .filter(|d| t + d >= 1)
                .find_map(|d| build(b, t + d, ctx, rng).and_then(|(e, _)| found(e)))
        }
        // From the second stage on, when sums cross ten and differences
        // borrow; a first stage keeps to small facts.
        Slip::Carry => {
            if !matches!(op, Op::Add | Op::Sub) || ctx.tier < 2 {
                return None;
            }
            // Only one direction is a slip: a carry dropped (`37+5`, worth
            // 42, read as 32) for +, a borrow not made (`30−19`, worth 11,
            // read as 21) for −.
            let n = if op == Op::Add { t + 10 } else { t - 10 };
            if n < 1 {
                return None;
            }
            (0..4).find_map(|_| {
                let (e, _) = build(b, n, ctx, rng)?;
                if carries(&e) { found(e) } else { None }
            })
        }
        Slip::WrongFact => {
            if op != Op::Div {
                return None;
            }
            let (Expr::Bin(_, x, y), _) = build(b, t, ctx, rng)? else {
                return None;
            };
            let (Expr::Num(a), Expr::Num(d)) = (*x, *y) else {
                return None;
            };
            let mut others: Vec<i64> = (2..=12).filter(|e| *e != d && a % *e == 0).collect();
            others.shuffle(rng);
            others
                .into_iter()
                .find_map(|e| found(Expr::pair(a, Op::Div, e)))
        }
    }
}

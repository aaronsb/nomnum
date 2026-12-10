//! Operation builders: the cells of the operation modes (Addition,
//! Subtraction, Multiplication, Division), where every expression uses
//! one operation only, and wrong ones that tempt with that same
//! operation. Multiplication and Division also have a two-step cell, a
//! table fact in brackets with a little added or taken away after it:
//! `(2×3)+4`, `(30÷5)−2`.
//!
//! A builder serves one operation. The new ones here make their shape
//! with numbers the level's recipe stage allows (its tables and
//! `times_max` for × and ÷); a few Equals builders that already make one
//! operation only serve as they are (make-ten, near doubles and
//! subtract-to-target, the times and division facts). A wrong answer is a
//! slip that keeps the operation and the builder's shape: a number off by
//! one or two, a dividend a divisor out (a neighbouring fact), a carry
//! slip (a sum ten over) or borrow slip (a difference ten under), or a
//! dividend over another table. A two-step cell's wrong answers slip in
//! the second step or the fact: the number added off by one, the
//! opposite sign, or the fact one step along its table.

use std::collections::HashSet;

use nomnum_tuning::{Recipes, RuleKind, Stage, Tuning};
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{Rng, RngExt};

use crate::equals;
use crate::expr::{Expr, Op};
use crate::{Builder, pick_weighted};

mod slips;
#[cfg(test)]
pub(crate) use slips::Slip;
pub(crate) use slips::distractor;
#[cfg(test)]
pub(crate) use slips::distractor_with_slip;

/// The operation each builder serves in an operation mode, with the
/// names of its forms; reused Equals builders keep their own forms.
const OPS: [(Builder, Op, &[&str]); 17] = [
    (Builder::AddFacts, Op::Add, &["fact"]),
    (Builder::MakeTen, Op::Add, &[]),
    (Builder::NearDoubles, Op::Add, &[]),
    (Builder::AddOnes, Op::Add, &["carry", "plain"]),
    (Builder::AddTens, Op::Add, &["carry", "plain"]),
    (Builder::SubFacts, Op::Sub, &["fact"]),
    (Builder::SubtractTo, Op::Sub, &[]),
    (Builder::SubOnes, Op::Sub, &["borrow", "plain"]),
    (Builder::SubTens, Op::Sub, &["borrow", "plain"]),
    (Builder::TimesTable, Op::Mul, &["fact"]),
    (Builder::TimesFact, Op::Mul, &[]),
    (Builder::TimesBig, Op::Mul, &["fact"]),
    (Builder::DivideTable, Op::Div, &["fact"]),
    (Builder::DivisionFact, Op::Div, &[]),
    (Builder::DivideBig, Op::Div, &["fact"]),
    (Builder::TimesAdjust, Op::Mul, &["plus", "minus"]),
    (Builder::DivideAdjust, Op::Div, &["plus", "minus"]),
];

/// Whether `b` writes two-step cells, a table fact in brackets and then
/// a little added or taken away: `(2×3)+4`.
pub(crate) fn two_step(b: Builder) -> bool {
    matches!(b, Builder::TimesAdjust | Builder::DivideAdjust)
}

/// The operation an operation mode of `kind` uses; `None` for the other
/// kinds.
pub fn kind_op(kind: RuleKind) -> Option<Op> {
    match kind {
        RuleKind::Addition => Some(Op::Add),
        RuleKind::Subtraction => Some(Op::Sub),
        RuleKind::Multiplication => Some(Op::Mul),
        RuleKind::Division => Some(Op::Div),
        _ => None,
    }
}

/// The kind of operation mode that uses `op`.
pub(crate) fn op_kind(op: Op) -> RuleKind {
    match op {
        Op::Add => RuleKind::Addition,
        Op::Sub => RuleKind::Subtraction,
        Op::Mul => RuleKind::Multiplication,
        Op::Div => RuleKind::Division,
    }
}

/// The operation `b` serves in an operation mode, if any.
pub(crate) fn op_of(b: Builder) -> Option<Op> {
    OPS.iter().find(|(o, _, _)| *o == b).map(|(_, op, _)| *op)
}

fn forms(b: Builder) -> &'static [&'static str] {
    if b.is_equals() {
        return equals::forms(b);
    }
    OPS.iter()
        .find(|(o, _, _)| *o == b)
        .map_or(&[], |(_, _, f)| f)
}

/// The recipe stages of the operation mode that uses `op`.
pub(crate) fn stages(op: Op, tuning: &Tuning) -> &[Stage] {
    let r = &tuning.recipes;
    match op {
        Op::Add => &r.addition,
        Op::Sub => &r.subtraction,
        Op::Mul => &r.multiplication,
        Op::Div => &r.division,
    }
}

/// Whether every operation in `e` is `op`, with no square, half or
/// kept brackets.
pub(crate) fn only(e: &Expr, op: Op) -> bool {
    let mut ok = true;
    e.walk(&mut |n| match n {
        Expr::Num(_) => {}
        Expr::Bin(o, _, _) => ok &= *o == op,
        Expr::Square(_) | Expr::Half(_) | Expr::Group(_) => ok = false,
    });
    ok
}

/// The parts of a two-step cell `(a○b)±c` of `op`: `a`, `b`, the sign
/// (+ or −) and `c`; `None` for any other shape.
pub(crate) fn adjusted(e: &Expr, op: Op) -> Option<(i64, i64, Op, i64)> {
    let Expr::Bin(sign @ (Op::Add | Op::Sub), fact, c) = e else {
        return None;
    };
    let (Expr::Group(fact), Expr::Num(c)) = (&**fact, &**c) else {
        return None;
    };
    match &**fact {
        Expr::Bin(o, a, b) if *o == op => match (&**a, &**b) {
            (Expr::Num(a), Expr::Num(b)) => Some((*a, *b, *sign, *c)),
            _ => None,
        },
        _ => None,
    }
}

/// The two-step cell `(a○b)±c`, its fact in brackets kept for reading.
pub(crate) fn adjust(a: i64, op: Op, b: i64, sign: Op, c: i64) -> Expr {
    Expr::bin(sign, Expr::group(Expr::pair(a, op, b)), Expr::num(c))
}

/// Whether `e` has an operation mode's shape for `op`: `op` alone, or a
/// two-step cell of `op` and one + or −.
pub(crate) fn shaped(e: &Expr, op: Op) -> bool {
    only(e, op) || adjusted(e, op).is_some()
}

/// A right answer for `t`: a tidy expression that fits a cell, worth
/// exactly `t`, in the mode's shape.
pub(crate) fn right(e: &Expr, op: Op, t: i64) -> bool {
    equals::right(e, t) && shaped(e, op)
}

/// What a builder works from: the operation, the level's stage, its
/// tier and the tuning.
#[derive(Clone, Copy)]
pub(crate) struct Ctx<'a> {
    pub op: Op,
    pub stage: Option<&'a Stage>,
    pub tier: u8,
    pub tuning: &'a Tuning,
}

impl<'a> Ctx<'a> {
    pub(crate) fn new(op: Op, level: u32, tuning: &'a Tuning) -> Ctx<'a> {
        let stage = Recipes::stage(stages(op, tuning), level.max(1));
        Ctx {
            op,
            stage,
            tier: stage.map_or(1, |s| s.tier.max(1)),
            tuning,
        }
    }

    /// The tables a × or ÷ uses at this stage, from 2 up.
    fn tables(&self) -> Vec<i64> {
        self.stage
            .map(|s| {
                s.tables
                    .iter()
                    .filter(|(n, w)| *w > 0 && *n >= 2)
                    .map(|(n, _)| i64::from(*n))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The most a table is multiplied by at this stage.
    fn times_max(&self) -> i64 {
        i64::from(self.stage.map_or(10, |s| s.times_max))
    }

    /// The most a two-step cell adds or takes away at this stage.
    fn adjust_max(&self) -> i64 {
        i64::from(self.stage.map_or(9, |s| s.adjust_max))
    }
}

/// One-digit numbers from 2, the small side of most shapes.
const ONES: std::ops::RangeInclusive<i64> = 2..=9;
/// Two-digit numbers.
const TENS: std::ops::RangeInclusive<i64> = 10..=99;

/// Every expression of `form` that `b` would write for `t`, unchecked.
fn candidates(b: Builder, form: &str, t: i64, ctx: &Ctx) -> Vec<Expr> {
    use Op::*;
    if b.is_equals() {
        return equals::candidates(b, form, t, ctx.tier, ctx.tuning);
    }
    let mut out = Vec::new();
    let mut both = |a: i64, op: Op, c: i64| {
        out.push(Expr::pair(a, op, c));
        if a != c {
            out.push(Expr::pair(c, op, a));
        }
    };
    let crosses = |a: i64, c: i64| a % 10 + c % 10 >= 10;
    let borrows = |a: i64, c: i64| a % 10 < c % 10;
    match (b, form) {
        // 7+5: two numbers from 2 to 10.
        (Builder::AddFacts, _) => {
            for a in 2..=t / 2 {
                if (2..=10).contains(&a) && (2..=10).contains(&(t - a)) {
                    both(a, Add, t - a);
                }
            }
        }
        // 34+7: two digits and one, crossing a ten or not.
        (Builder::AddOnes, _) => {
            for c in ONES {
                let a = t - c;
                if TENS.contains(&a) && crosses(a, c) == (form == "carry") {
                    both(a, Add, c);
                }
            }
        }
        // 47+38: two digits and two, the ones carrying or not.
        (Builder::AddTens, _) => {
            for a in 10..=t / 2 {
                let c = t - a;
                if TENS.contains(&a) && TENS.contains(&c) && crosses(a, c) == (form == "carry") {
                    both(a, Add, c);
                }
            }
        }
        // 13−5: within 20, taking away 2 to 10.
        (Builder::SubFacts, _) => {
            for c in 2..=10 {
                if t + c <= 20 {
                    out.push(Expr::pair(t + c, Sub, c));
                }
            }
        }
        // 43−7: two digits take away one, borrowing or not.
        (Builder::SubOnes, _) => {
            for c in ONES {
                let a = t + c;
                if TENS.contains(&a) && borrows(a, c) == (form == "borrow") {
                    out.push(Expr::pair(a, Sub, c));
                }
            }
        }
        // 72−38: two digits take away two, borrowing or not.
        (Builder::SubTens, _) => {
            for c in TENS {
                let a = t + c;
                if TENS.contains(&a) && borrows(a, c) == (form == "borrow") {
                    out.push(Expr::pair(a, Sub, c));
                }
            }
        }
        // 4×6: a table times 2 up to `times_max`, either way round.
        (Builder::TimesTable, _) => {
            for n in ctx.tables() {
                let m = t / n;
                if t % n == 0 && (2..=ctx.times_max()).contains(&m) {
                    both(n, Mul, m);
                }
            }
        }
        // 13×4: two digits times one.
        (Builder::TimesBig, _) => {
            for c in ONES {
                if t % c == 0 && TENS.contains(&(t / c)) {
                    both(t / c, Mul, c);
                }
            }
        }
        // 42÷7: a table fact turned round.
        (Builder::DivideTable, _) if (2..=ctx.times_max()).contains(&t) => {
            for d in ctx.tables() {
                out.push(Expr::pair(t * d, Div, d));
            }
        }
        // 84÷4: a two-digit answer, divided by one digit.
        (Builder::DivideBig, _) if TENS.contains(&t) => {
            for d in ONES {
                out.push(Expr::pair(t * d, Div, d));
            }
        }
        // (2×3)+4, (3×4)−2, (30÷5)+4: a table fact of the stage, then 1 to
        // `adjust_max` added ("plus") or taken away ("minus").
        (Builder::TimesAdjust | Builder::DivideAdjust, _) => {
            let sign = if form == "plus" { Add } else { Sub };
            for n in ctx.tables() {
                for m in 2..=ctx.times_max() {
                    let (facts, v) = if b == Builder::TimesAdjust {
                        (vec![(n, Mul, m), (m, Mul, n)], n * m)
                    } else {
                        (vec![(n * m, Div, n)], m)
                    };
                    let c = if sign == Add { t - v } else { v - t };
                    if (1..=ctx.adjust_max()).contains(&c) {
                        for (x, op, y) in facts {
                            out.push(adjust(x, op, y, sign, c));
                        }
                    }
                }
            }
        }
        _ => {}
    }
    let mut seen = HashSet::new();
    out.retain(|e| seen.insert(e.clone()));
    out
}

/// A right answer for `t` from `b`, with the name of its form, or `None`
/// if `b` can't reach `t` with its operation.
pub(crate) fn build<R: Rng + ?Sized>(
    b: Builder,
    t: i64,
    ctx: &Ctx,
    rng: &mut R,
) -> Option<(Expr, &'static str)> {
    if op_of(b) != Some(ctx.op) {
        return None;
    }
    let mut order = forms(b).to_vec();
    order.shuffle(rng);
    order.into_iter().find_map(|form| {
        let mut list = candidates(b, form, t, ctx);
        list.retain(|e| right(e, ctx.op, t));
        list.choose(rng).map(|e| (e.clone(), form))
    })
}

/// Every right answer for `t` that `b` can write, of any form.
pub(crate) fn right_candidates(b: Builder, t: i64, ctx: &Ctx) -> Vec<Expr> {
    if op_of(b) != Some(ctx.op) {
        return Vec::new();
    }
    forms(b)
        .iter()
        .flat_map(|form| candidates(b, form, t, ctx))
        .filter(|e| right(e, ctx.op, t))
        .collect()
}

/// Whether `b` has a right answer for `t`.
pub(crate) fn reaches(b: Builder, t: i64, ctx: &Ctx) -> bool {
    op_of(b) == Some(ctx.op)
        && forms(b).iter().any(|form| {
            candidates(b, form, t, ctx)
                .iter()
                .any(|e| right(e, ctx.op, t))
        })
}

/// How many different right answers the stage's builders write for `t`,
/// or `None` if the stage's heaviest one-step builders do not all reach
/// it. The two-step builders add variety but never decide which targets
/// a stage draws: a board of `12×12` has no two-step cell that fits.
pub(crate) fn variety(t: i64, ctx: &Ctx) -> Option<usize> {
    let builders: Vec<(Builder, u32)> = ctx
        .stage?
        .builders
        .iter()
        .filter_map(|(name, w)| Some((Builder::from_name(name)?, *w)))
        .collect();
    // The one-step builders decide; a stage with none (which
    // `Tuning::validate` refuses) falls back to all of them.
    let mut core: Vec<(Builder, u32)> = builders
        .iter()
        .copied()
        .filter(|(b, _)| !two_step(*b))
        .collect();
    if core.is_empty() {
        core = builders.clone();
    }
    let top = core.iter().map(|(_, w)| *w).max().unwrap_or(0);
    if !core
        .iter()
        .filter(|(_, w)| *w == top)
        .all(|(b, _)| reaches(*b, t, ctx))
    {
        return None;
    }
    let labels: HashSet<Expr> = builders
        .iter()
        .flat_map(|(b, _)| right_candidates(*b, t, ctx))
        .collect();
    Some(labels.len())
}

/// A target for the operation mode of `op` at `level`: for Addition,
/// Subtraction and Division drawn from the stage's answers, for
/// Multiplication a table drawn by weight times 2 to `times_max`. It is
/// redrawn up to eight times for one that the stage's heaviest one-step
/// builders all reach, and the first with at least `operations.variety`
/// different right answers among the stage's builders stands. Failing
/// that, the first reached with at least two stands, except for
/// Multiplication and Division, which draw on until one has `variety`
/// (a board of fewer would repeat a label: 50 on the first stage has
/// four). With the two-step cells nearly every Multiplication and
/// Division target has five, so the first draw stands: `2×2` has `(2×3)−2`, `(3×3)−5` and more
/// besides. Taking the first that suffices, not the
/// best, keeps the draw close to its weights: the most varied target is a
/// highly composite one, and always taking it would pile every
/// small-table board onto 20, 30 and 40. So an Addition board for 28,
/// whose right answers are little more than `19+9`, gives way to one for
/// 23.
pub fn operation_target<R: Rng + ?Sized>(op: Op, level: u32, tuning: &Tuning, rng: &mut R) -> i64 {
    let ctx = Ctx::new(op, level, tuning);
    let Some(stage) = ctx.stage else {
        return 12;
    };
    let draw = |rng: &mut R| -> i64 {
        if op == Op::Mul {
            let n = pick_weighted(&stage.tables, rng).unwrap_or(2);
            i64::from(n) * rng.random_range(2..=ctx.times_max().max(2))
        } else {
            let (lo, hi) = stage.answers.map_or((2, 12), |a| (a.min, a.max.max(a.min)));
            i64::from(rng.random_range(lo..=hi))
        }
    };
    let want = (tuning.operations.variety as usize).max(2);
    // A × or ÷ board needs `want` different right answers (the dealer
    // shows that many), so those draw on until one has them; the others
    // fall back after eight to the first draw with at least two.
    let strict = matches!(op, Op::Mul | Op::Div);
    let tries = if strict { 10_000 } else { 8 };
    let mut enough: Option<i64> = None;
    let mut t = draw(rng);
    for _ in 0..tries {
        if let Some(n) = variety(t, &ctx) {
            if n >= want {
                return t;
            }
            if n >= 2 && enough.is_none() && !strict {
                enough = Some(t);
            }
        }
        t = draw(rng);
    }
    enough.unwrap_or(t)
}

/// A plain cell for `t` with `op`, for when no builder of the recipe has
/// one: worth `t` if `correct`, else a little off it. A right Addition
/// cell for a target under 2 and a right Multiplication cell for a prime
/// target do not exist: `Tuning::validate` keeps the answers from 2 up,
/// and a Multiplication target is a table times 2 or more.
pub(crate) fn fallback(op: Op, t: i64, correct: bool) -> Expr {
    match (op, correct) {
        (Op::Add, true) => {
            debug_assert!(t >= 2, "no sum for the target {t}");
            Expr::pair(t - 1, Op::Add, 1)
        }
        (Op::Add, false) => Expr::pair(t, Op::Add, 1),
        (Op::Sub, true) => Expr::pair(t + 1, Op::Sub, 1),
        (Op::Sub, false) => Expr::pair(t + 2, Op::Sub, 1),
        (Op::Mul, true) => {
            let d = (2..t).find(|d| t % d == 0);
            debug_assert!(d.is_some(), "no product for the prime target {t}");
            let d = d.unwrap_or(1);
            Expr::pair(d, Op::Mul, t / d)
        }
        (Op::Mul, false) => Expr::pair(2, Op::Mul, t / 2 + 1),
        (Op::Div, true) => Expr::pair(2 * t, Op::Div, 2),
        (Op::Div, false) => Expr::pair(2 * t + 2, Op::Div, 2),
    }
}

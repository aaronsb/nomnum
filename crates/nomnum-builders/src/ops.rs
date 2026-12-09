//! Operation builders: the cells of the operation modes (Addition,
//! Subtraction, Multiplication, Division), where every expression uses
//! one operation only, and wrong ones that tempt with that same
//! operation.
//!
//! A builder serves one operation. The new ones here make their shape
//! with numbers the level's recipe stage allows (its tables and
//! `times_max` for × and ÷); a few Equals builders that already make one
//! operation only serve as they are (make-ten, near doubles and
//! subtract-to-target, the times and division facts). A wrong answer is a
//! slip that keeps the operation and the builder's shape: a number off by
//! one or two, a dividend a divisor out (a neighbouring fact), a carry or
//! borrow slip ten out, or a dividend over another table.

use std::collections::HashSet;

use nomnum_tuning::{Recipes, RuleKind, Stage, Tuning};
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{Rng, RngExt};

use crate::equals::{self, carries};
use crate::expr::{Expr, Op};
use crate::{Builder, pick_weighted, weighted_order};

/// The operation each builder serves in an operation mode, with the
/// names of its forms; reused Equals builders keep their own forms.
const OPS: [(Builder, Op, &[&str]); 15] = [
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
];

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

/// Whether every operation in `e` is `op`, with no square or half.
pub(crate) fn only(e: &Expr, op: Op) -> bool {
    let mut ok = true;
    e.walk(&mut |n| match n {
        Expr::Num(_) => {}
        Expr::Bin(o, _, _) => ok &= *o == op,
        Expr::Square(_) | Expr::Half(_) => ok = false,
    });
    ok
}

/// A right answer for `t`: a tidy expression that fits a cell, worth
/// exactly `t`, using `op` alone.
fn right(e: &Expr, op: Op, t: i64) -> bool {
    equals::right(e, t) && only(e, op)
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

/// Whether `b` has a right answer for `t`.
pub(crate) fn reaches(b: Builder, t: i64, ctx: &Ctx) -> bool {
    op_of(b) == Some(ctx.op)
        && forms(b).iter().any(|form| {
            candidates(b, form, t, ctx)
                .iter()
                .any(|e| right(e, ctx.op, t))
        })
}

/// Whether `e` is one of `b`'s own right answers for what it is worth,
/// so a slip keeps to the numbers the level uses: `6×4` is no near miss
/// on a board of the 2, 5 and 10 times tables.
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
    /// Ten out, right only with a carry or borrow slip: `27+5` for 42.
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
            let mut tens = [t - 10, t + 10];
            tens.shuffle(rng);
            tens.into_iter().filter(|n| *n >= 1).find_map(|n| {
                (0..4).find_map(|_| {
                    let (e, _) = build(b, n, ctx, rng)?;
                    if carries(&e) { found(e) } else { None }
                })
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

/// How many different right answers the stage's builders write for `t`.
fn variety(builders: &[(Builder, u32)], t: i64, ctx: &Ctx) -> usize {
    let mut labels = HashSet::new();
    for (b, _) in builders {
        for form in forms(*b) {
            for e in candidates(*b, form, t, ctx) {
                if right(&e, ctx.op, t) {
                    labels.insert(e);
                }
            }
        }
    }
    labels.len()
}

/// A target for the operation mode of `op` at `level`: for Addition,
/// Subtraction and Division drawn from the stage's answers, for
/// Multiplication a table drawn by weight times 2 to `times_max`. It is
/// redrawn a few times for one that the stage's heaviest builders all
/// reach with at least `operations.variety` different right answers
/// among the stage's builders; failing that, the draw the heaviest
/// builders reach with the most. So an Addition board for 28, whose
/// right answers are little more than `19+9`, gives way to one for 23.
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
    let builders: Vec<(Builder, u32)> = stage
        .builders
        .iter()
        .filter_map(|(name, w)| Some((Builder::from_name(name)?, *w)))
        .collect();
    let top = builders.iter().map(|(_, w)| *w).max().unwrap_or(0);
    let reached = |t: i64| {
        builders
            .iter()
            .filter(|(_, w)| *w == top)
            .all(|(b, _)| reaches(*b, t, &ctx))
    };
    let want = tuning.operations.variety as usize;
    // The best draw so far: reached by the heaviest builders, with the
    // most different right answers.
    let mut best: Option<(i64, usize)> = None;
    let mut t = draw(rng);
    for _ in 0..8 {
        if reached(t) {
            let n = variety(&builders, t, &ctx);
            if n >= want {
                return t;
            }
            if best.is_none_or(|(_, m)| n > m) {
                best = Some((t, n));
            }
        }
        t = draw(rng);
    }
    best.map_or(t, |(t, _)| t)
}

/// A plain cell for `t` with `op`, for when no builder of the recipe has
/// one: right, or one off.
pub(crate) fn fallback(op: Op, t: i64, correct: bool) -> Expr {
    match (op, correct) {
        (Op::Add, true) if t >= 2 => Expr::pair(t - 1, Op::Add, 1),
        (Op::Add, _) => Expr::pair(t, Op::Add, 1),
        (Op::Sub, true) => Expr::pair(t + 1, Op::Sub, 1),
        (Op::Sub, false) => Expr::pair(t + 2, Op::Sub, 1),
        (Op::Mul, true) => {
            let d = (2..t).find(|d| t % d == 0).unwrap_or(1);
            Expr::pair(d, Op::Mul, t / d)
        }
        (Op::Mul, false) => Expr::pair(2, Op::Mul, t / 2 + 1),
        (Op::Div, true) => Expr::pair(2 * t, Op::Div, 2),
        (Op::Div, false) => Expr::pair(2 * t + 2, Op::Div, 2),
    }
}

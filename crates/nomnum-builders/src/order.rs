//! Order of operations: cells that mix operations, with brackets or
//! without, worth the target only when worked in order. `2+3×4` is 14,
//! since × comes first; `(2+3)×4` is 20, since brackets come first.
//!
//! A builder writes the forms of its tier, each a pattern of signs and
//! brackets with `n` for each number (`n+n×n`, `(n+n)×n`). A right cell
//! is worth the target and is a lesson: misread, left to right or with
//! its brackets left out, it is worth something else. A wrong cell is
//! mostly a misreading that lands on the target, `2+3×4` on a board for
//! 20 (left to right it is 20, worked in order 14), or `(2+3)×4` on a
//! board for 14 (without its brackets it is 14); the rest are near
//! misses, a right cell with a number nudged one or two.
//!
//! Cells come from solving a form for the target: the form is parsed the
//! way it is read (in order, left to right, or without brackets) and its
//! numbers worked back from the value one sign at a time, each within
//! its range. Every × is a table fact up to the stage's `times_max`,
//! every ÷ one turned round, the first number is at most the stage's
//! largest target and every other number added or taken away at most 12.

use std::collections::{HashMap, HashSet};
use std::ops::RangeInclusive;

use nomnum_tuning::{Recipes, Stage, Tuning};
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{Rng, RngExt};

use crate::expr::{Expr, MAX_LABEL, Op};
use crate::{Builder, weighted_order};

mod explain;
mod read;

pub(crate) use explain::explain;
pub(crate) use read::Reading;
use read::{Shape, Tok, fill, lex, shape, worth};
#[cfg(test)]
pub(crate) use read::{parse, read};

/// Each Order builder's forms and the tier each joins at: + and × at
/// tier 1, − and ÷ from tier 2. `three_steps` comes in a stage of its own
/// (tier 3), where all its forms are in play.
const FORMS: [(Builder, &str, u8); 19] = [
    (Builder::TimesFirst, "n+n×n", 1),
    (Builder::TimesFirst, "n−n×n", 2),
    (Builder::TimesFirst, "n+n÷n", 2),
    (Builder::TimesFirst, "n−n÷n", 2),
    (Builder::BracketsFirst, "(n+n)×n", 1),
    (Builder::BracketsFirst, "n×(n+n)", 1),
    (Builder::BracketsFirst, "(n−n)×n", 2),
    (Builder::BracketsFirst, "n×(n−n)", 2),
    (Builder::BracketsFirst, "(n+n)÷n", 2),
    (Builder::BracketsFirst, "n−(n+n)", 2),
    (Builder::ThreeSteps, "n+n×n−n", 1),
    (Builder::ThreeSteps, "n+n×n+n", 1),
    (Builder::ThreeSteps, "n×n+n×n", 1),
    (Builder::ThreeSteps, "(n+n)×n−n", 1),
    (Builder::ThreeSteps, "(n+n)×n+n", 1),
    (Builder::ThreeSteps, "n×(n+n)−n", 1),
    (Builder::ThreeSteps, "n−n×n+n", 2),
    (Builder::ThreeSteps, "n×n−n×n", 2),
    (Builder::ThreeSteps, "n−n÷n+n", 2),
];

/// Smallest number a cell shows: a `1` added (`(1+1)×3`) reads oddly.
const LEAST: i64 = 2;

/// The most a number after the first may be when it is added or taken
/// away: `53−(7+15)` and `60+7×3−54` ask more of the reader than the
/// order does.
const SMALL: i64 = 12;

/// Whether `b` is an Order builder.
pub(crate) fn serves(b: Builder) -> bool {
    FORMS.iter().any(|(o, _, _)| *o == b)
}

/// The patterns `b` writes at `tier`.
pub(crate) fn patterns(b: Builder, tier: u8) -> Vec<&'static str> {
    FORMS
        .iter()
        .filter(|(o, _, t)| *o == b && *t <= tier)
        .map(|(_, f, _)| *f)
        .collect()
}

/// What a builder works from: the level's stage, its tier and the
/// tuning.
#[derive(Clone, Copy)]
pub(crate) struct Ctx<'a> {
    pub stage: Option<&'a Stage>,
    pub tier: u8,
    pub tuning: &'a Tuning,
}

impl<'a> Ctx<'a> {
    pub(crate) fn new(level: u32, tuning: &'a Tuning) -> Ctx<'a> {
        let stage = Recipes::stage(&tuning.recipes.order, level.max(1));
        Ctx {
            stage,
            tier: stage.map_or(1, |s| s.tier.max(1)),
            tuning,
        }
    }

    /// The most a × multiplies by, and a ÷ divides by or comes to.
    pub(crate) fn times_max(&self) -> i64 {
        i64::from(self.stage.map_or(10, |s| s.times_max)).max(2)
    }

    /// The stage's targets.
    pub(crate) fn answers(&self) -> RangeInclusive<i64> {
        let (lo, hi) = self
            .stage
            .and_then(|s| s.answers)
            .map_or((10, 30), |a| (a.min, a.max.max(a.min)));
        i64::from(lo)..=i64::from(hi)
    }

    /// The largest target, and so the largest number a cell shows.
    pub(crate) fn most(&self) -> i64 {
        (*self.answers().end()).max(LEAST)
    }
}

/// How a cell is misread: left to right if it has no brackets, without
/// its brackets if it has.
fn misreading(bracketed: bool) -> Reading {
    if bracketed {
        Reading::NoBrackets
    } else {
        Reading::LeftToRight
    }
}

/// A form ready to fill: its tree worked in order and misread, the
/// numbers each place may hold, and how many columns its signs and
/// brackets take.
struct Form {
    real: Shape,
    misread: Shape,
    bracketed: bool,
    ranges: Vec<RangeInclusive<i64>>,
    signs: usize,
    times_max: i64,
}

impl Form {
    fn new(pattern: &'static str, ctx: &Ctx) -> Option<Form> {
        let (toks, _) = lex(pattern)?;
        let bracketed = toks.contains(&Tok::Open);
        let real = shape(&toks, Reading::InOrder)?;
        let misread = shape(&toks, misreading(bracketed))?;
        let places_n = toks.iter().filter(|t| **t == Tok::N).count();
        let mut ranges = vec![LEAST..=SMALL.min(ctx.most()); places_n];
        if let Some(first) = ranges.first_mut() {
            *first = LEAST..=ctx.most();
        }
        let tm = ctx.times_max();
        places(&real, None, tm, &mut ranges);
        Some(Form {
            real,
            misread,
            bracketed,
            ranges,
            signs: pattern.chars().filter(|c| *c != 'n').count(),
            times_max: tm,
        })
    }

    /// The tree read as `how` says.
    fn read(&self, how: Reading) -> &Shape {
        if how == Reading::InOrder {
            &self.real
        } else {
            &self.misread
        }
    }

    /// Whether `nums` make a cell the stage would show: a value worked
    /// in order with every × and ÷ a table fact, in 9 columns.
    fn shown(&self, nums: &[i64]) -> Option<i64> {
        let digits: usize = nums.iter().map(|n| n.to_string().len()).sum();
        if self.signs + digits > MAX_LABEL {
            return None;
        }
        worth(&self.real, nums, Some(self.times_max))
    }

    /// Every way to fill the form so it is worth `t` read as `how` says
    /// and shows as the stage would, with its value worked in order.
    fn solutions(&self, how: Reading, t: i64) -> Vec<(Vec<i64>, i64)> {
        let most = (*self.ranges.iter().map(|r| r.end()).max().unwrap_or(&LEAST))
            .max(self.times_max * self.times_max);
        let mut nums = vec![0; self.ranges.len()];
        let mut out = Vec::new();
        solve(
            self.read(how),
            t,
            &self.ranges,
            most,
            &mut nums,
            &mut |nums: &mut Vec<i64>| {
                if let Some(v) = self.shown(nums) {
                    out.push((nums.clone(), v));
                }
            },
        );
        out
    }

    /// Every right cell of the form for `t`: worth it worked in order and
    /// something else misread.
    fn rights(&self, t: i64) -> Vec<Vec<i64>> {
        self.solutions(Reading::InOrder, t)
            .into_iter()
            .filter(|(nums, v)| *v == t && worth(&self.misread, nums, None) != Some(t))
            .map(|(nums, _)| nums)
            .collect()
    }

    fn expr(&self, nums: &[i64]) -> Expr {
        fill(&self.real, nums)
    }
}

/// Narrows the range of each place of `s` (a form worked in order) by
/// its part: either side of a ×, and a ÷'s divisor, 2 to `times_max`; a
/// ÷'s dividend 4 to `times_max` squared. `under` is the sign the part
/// sits under, if any.
fn places(s: &Shape, under: Option<(Op, bool)>, tm: i64, ranges: &mut [RangeInclusive<i64>]) {
    match s {
        Shape::Slot(i) => match under {
            Some((Op::Mul, _)) | Some((Op::Div, false)) => ranges[*i] = 2..=tm,
            Some((Op::Div, true)) => ranges[*i] = 4..=tm * tm,
            _ => {}
        },
        Shape::Bin(op, a, b) => {
            places(a, Some((*op, true)), tm, ranges);
            places(b, Some((*op, false)), tm, ranges);
        }
        Shape::Group(a) => places(a, None, tm, ranges),
    }
}

/// Calls `found` with every way to fill `s` so it is worth `t`, a number
/// in each place from its range: the right side's value is tried in
/// turn (a place's range, or for a part 1 to `most`) and the left side's
/// worked back from it, `t − b` under +, `t ÷ b` under × and so on.
fn solve(
    s: &Shape,
    t: i64,
    ranges: &[RangeInclusive<i64>],
    most: i64,
    nums: &mut Vec<i64>,
    found: &mut dyn FnMut(&mut Vec<i64>),
) {
    match s {
        Shape::Slot(i) => {
            if ranges[*i].contains(&t) {
                nums[*i] = t;
                found(nums);
            }
        }
        Shape::Group(a) => solve(a, t, ranges, most, nums, found),
        Shape::Bin(op, a, b) => {
            let values = match &**b {
                Shape::Slot(i) => ranges[*i].clone(),
                _ => 1..=most,
            };
            for vb in values {
                let va = match op {
                    Op::Add => t - vb,
                    Op::Sub => t + vb,
                    Op::Mul if t % vb == 0 => t / vb,
                    Op::Mul => continue,
                    Op::Div => t * vb,
                };
                if !(1..=most).contains(&va) {
                    continue;
                }
                solve(a, va, ranges, most, nums, &mut |nums: &mut Vec<i64>| {
                    solve(b, vb, ranges, most, nums, found)
                });
            }
        }
    }
}

/// Whether `e` is a cell an Order stage could show: tidy, fits a cell,
/// every number from 2 to the largest target (or a ÷'s dividend, to
/// `times_max` squared), both sides of every × from 2 to `times_max`,
/// and every ÷ a table fact turned round, its divisor and answer from 2
/// to `times_max`.
#[cfg(test)]
pub(crate) fn in_stage(e: &Expr, ctx: &Ctx) -> bool {
    if !e.tidy() || e.width() > MAX_LABEL {
        return false;
    }
    let tm = 2..=ctx.times_max();
    let mut ok = true;
    e.walk(&mut |n| match n {
        Expr::Num(v) => ok &= (LEAST..=ctx.most().max(tm.end() * tm.end())).contains(v),
        Expr::Bin(Op::Mul, a, b) => {
            ok &= [a, b]
                .iter()
                .all(|x| x.eval().is_some_and(|v| tm.contains(&v)));
        }
        Expr::Bin(Op::Div, _, b) => {
            ok &= b.eval().is_some_and(|v| tm.contains(&v))
                && n.eval().is_some_and(|v| tm.contains(&v));
        }
        _ => {}
    });
    ok
}

/// The forms `b` writes at the stage.
fn forms(b: Builder, ctx: &Ctx) -> Vec<Form> {
    patterns(b, ctx.tier)
        .into_iter()
        .filter_map(|p| Form::new(p, ctx))
        .collect()
}

/// Every right cell `b` writes for `t` at the stage.
pub(crate) fn right_candidates(b: Builder, t: i64, ctx: &Ctx) -> Vec<Expr> {
    forms(b, ctx)
        .iter()
        .flat_map(|f| f.rights(t).into_iter().map(|nums| f.expr(&nums)))
        .collect()
}

/// A right cell for `t` from `b`: a form drawn among those that have
/// one, then a cell of it; `None` if it has none.
pub(crate) fn build<R: Rng + ?Sized>(b: Builder, t: i64, ctx: &Ctx, rng: &mut R) -> Option<Expr> {
    let mut forms = forms(b, ctx);
    forms.shuffle(rng);
    forms
        .iter()
        .find_map(|f| f.rights(t).choose(rng).map(|nums| f.expr(nums)))
}

/// The ways an Order cell is made wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Slip {
    /// Worth the target read left to right: `2+3×4` for 20.
    LeftToRight,
    /// Worth the target read without its brackets: `(2+3)×4` for 14.
    NoBrackets,
    /// A right cell with one number one or two off: `3+3×4` for 14.
    NearMiss,
}

/// Whether a near miss worth `v` passes for `t`: from a third of it to
/// about twice it, as on the other boards.
fn near(v: i64, t: i64) -> bool {
    ((t / 3).max(2)..=2 * t + 5).contains(&v)
}

/// A wrong cell for `t` from `b`, by the tuning's slips tried heaviest
/// first at random, with the slip it came from.
pub(crate) fn distractor_with_slip<R: Rng + ?Sized>(
    b: Builder,
    t: i64,
    ctx: &Ctx,
    rng: &mut R,
) -> Option<(Expr, Slip)> {
    if !serves(b) {
        return None;
    }
    let o = &ctx.tuning.order;
    let weights = [
        (Slip::LeftToRight, o.left_to_right),
        (Slip::NoBrackets, o.no_brackets),
        (Slip::NearMiss, o.near_miss),
    ];
    let mut forms = forms(b, ctx);
    forms.shuffle(rng);
    weighted_order(&weights, rng)
        .into_iter()
        .filter(|slip| weights.iter().any(|(w, n)| w == slip && *n > 0))
        .find_map(|slip| {
            forms.iter().find_map(|f| {
                let mut wrong = slipped(slip, f, t);
                wrong.shuffle(rng);
                wrong.first().map(|nums| (f.expr(nums), slip))
            })
        })
}

/// A wrong cell for `t` from `b`.
pub(crate) fn distractor<R: Rng + ?Sized>(
    b: Builder,
    t: i64,
    ctx: &Ctx,
    rng: &mut R,
) -> Option<Expr> {
    distractor_with_slip(b, t, ctx, rng).map(|(e, _)| e)
}

/// Every wrong cell `b` makes for `t`, a list for each of the tuning's
/// slips in weighted order, as [`distractor_with_slip`] tries them.
pub(crate) fn wrong_candidates<R: Rng + ?Sized>(
    b: Builder,
    t: i64,
    ctx: &Ctx,
    rng: &mut R,
) -> Vec<Vec<Expr>> {
    if !serves(b) {
        return Vec::new();
    }
    let o = &ctx.tuning.order;
    let weights = [
        (Slip::LeftToRight, o.left_to_right),
        (Slip::NoBrackets, o.no_brackets),
        (Slip::NearMiss, o.near_miss),
    ];
    let forms = forms(b, ctx);
    weighted_order(&weights, rng)
        .into_iter()
        .filter(|slip| weights.iter().any(|(w, n)| w == slip && *n > 0))
        .map(|slip| {
            forms
                .iter()
                .flat_map(|f| slipped(slip, f, t).into_iter().map(|n| f.expr(&n)))
                .collect()
        })
        .collect()
}

/// Every wrong cell of form `f` for `t` by `slip`, as its numbers.
fn slipped(slip: Slip, f: &Form, t: i64) -> Vec<Vec<i64>> {
    match slip {
        // Worth `t` misread: the form solved for `t` read the wrong way.
        Slip::LeftToRight | Slip::NoBrackets => {
            if f.bracketed != (slip == Slip::NoBrackets) {
                return Vec::new();
            }
            f.solutions(misreading(f.bracketed), t)
                .into_iter()
                .filter(|(_, v)| *v != t)
                .map(|(nums, _)| nums)
                .collect()
        }
        // Each number of each right cell one or two up or down, still in
        // its place's range.
        Slip::NearMiss => {
            let mut seen = HashSet::new();
            let mut out: Vec<Vec<i64>> = Vec::new();
            for nums in f.rights(t) {
                for (i, d) in (0..nums.len()).flat_map(|i| [-2, -1, 1, 2].map(|d| (i, d))) {
                    let mut x = nums.clone();
                    x[i] += d;
                    let ok = f.ranges[i].contains(&x[i])
                        && f.shown(&x).is_some_and(|v| v != t && near(v, t));
                    if ok && seen.insert(x.clone()) {
                        out.push(x);
                    }
                }
            }
            out
        }
    }
}

/// Every wrong cell `b` makes for `t` by `slip`.
#[cfg(test)]
pub(crate) fn slips(slip: Slip, b: Builder, t: i64, ctx: &Ctx) -> Vec<Expr> {
    forms(b, ctx)
        .iter()
        .flat_map(|f| slipped(slip, f, t).into_iter().map(|n| f.expr(&n)))
        .collect()
}

/// How well `t` suits the stage as a target: whether every builder of
/// the stage has a right cell for it, and how many different right
/// cells they write among them. Each form's cells differ from each other
/// and from every other form's, whose signs differ.
pub(crate) fn suits(t: i64, ctx: &Ctx) -> (bool, usize) {
    let Some(stage) = ctx.stage else {
        return (false, 0);
    };
    let (mut every, mut total) = (true, 0);
    for name in stage.builders.keys() {
        let n: usize = Builder::from_name(name)
            .map(|b| forms(b, ctx).iter().map(|f| f.rights(t).len()).sum())
            .unwrap_or(0);
        every &= n > 0;
        total += n;
    }
    (every, total)
}

/// How many different right cells the stage's builders write for `t`,
/// or `None` if one of them has none: a board teaches every lesson of
/// its stage, so a prime target, which no bracketed product makes, is no
/// board of the first stages.
#[cfg(test)]
pub(crate) fn variety(t: i64, ctx: &Ctx) -> Option<usize> {
    let (every, total) = suits(t, ctx);
    every.then_some(total)
}

/// How many targets [`order_target`] draws before it settles.
const TARGET_DRAWS: usize = 1000;

/// A target for Order at `level`, drawn from the stage's answers until
/// every builder of the stage has a right cell for it and they have at
/// least `operations.variety` different ones among them (a board shows
/// that many): the first that does. A stage none of whose targets does
/// gets, after [`TARGET_DRAWS`] draws, the best one drawn: one every
/// builder has a cell for if any, with the most right cells.
pub fn order_target<R: Rng + ?Sized>(level: u32, tuning: &Tuning, rng: &mut R) -> i64 {
    let ctx = Ctx::new(level, tuning);
    let want = (tuning.operations.variety as usize).max(2);
    let mut known: HashMap<i64, (bool, usize)> = HashMap::new();
    let mut best: Option<((bool, usize), i64)> = None;
    let mut t = rng.random_range(ctx.answers());
    for _ in 0..TARGET_DRAWS {
        let fit = *known.entry(t).or_insert_with(|| suits(t, &ctx));
        if fit.0 && fit.1 >= want {
            return t;
        }
        if best.is_none_or(|(b, _)| fit > b) {
            best = Some((fit, t));
        }
        t = rng.random_range(ctx.answers());
    }
    best.map_or(t, |(_, b)| b)
}

/// A plain cell for `t`, for when no builder of the recipe has one:
/// `(t−4)+2×2` if right, `1+2×t` (worth `2t+1`) if wrong.
pub(crate) fn fallback(t: i64, correct: bool) -> Expr {
    let four = Expr::pair(2, Op::Mul, 2);
    if correct {
        Expr::bin(Op::Add, Expr::num((t - 4).max(1)), four)
    } else {
        Expr::bin(Op::Add, Expr::num(1), Expr::pair(2, Op::Mul, t.max(2)))
    }
}

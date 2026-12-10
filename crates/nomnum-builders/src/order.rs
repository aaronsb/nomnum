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

use std::collections::HashSet;
use std::ops::RangeInclusive;

use nomnum_tuning::{Recipes, Stage, Tuning};
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{Rng, RngExt};

use crate::expr::{Expr, MAX_LABEL, Op};
use crate::{Builder, weighted_order};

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

/// How a cell is read: worked in order (the right way), left to right
/// whatever the signs, or with its brackets left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    InOrder,
    LeftToRight,
    NoBrackets,
}

/// A label's or pattern's signs, brackets and number places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tok {
    N,
    Sign(Op),
    Open,
    Close,
}

/// The tokens of a label (`2+3×4`) or pattern (`n+n×n`) and the numbers
/// of a label in order; `None` for anything else (`²`, `½ of`).
fn lex(text: &str) -> Option<(Vec<Tok>, Vec<i64>)> {
    let (mut toks, mut nums) = (Vec::new(), Vec::new());
    let mut digits: Option<i64> = None;
    for ch in text.chars() {
        if let Some(d) = ch.to_digit(10) {
            digits = Some(digits.unwrap_or(0).checked_mul(10)? + i64::from(d));
            continue;
        }
        if let Some(n) = digits.take() {
            toks.push(Tok::N);
            nums.push(n);
        }
        toks.push(match ch {
            'n' => Tok::N,
            '(' => Tok::Open,
            ')' => Tok::Close,
            _ => Tok::Sign(Op::ALL.into_iter().find(|op| op.symbol() == ch)?),
        });
    }
    if let Some(n) = digits {
        toks.push(Tok::N);
        nums.push(n);
    }
    Some((toks, nums))
}

/// A form as a tree, its numbers as places to fill: the `n`s in order.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Shape {
    Slot(usize),
    Bin(Op, Box<Shape>, Box<Shape>),
    Group(Box<Shape>),
}

/// The tree `toks` read as `how` says; `None` if they don't parse.
fn shape(toks: &[Tok], how: Reading) -> Option<Shape> {
    struct Parser<'a> {
        toks: Vec<&'a Tok>,
        at: usize,
        slot: usize,
        in_order: bool,
    }
    impl Parser<'_> {
        fn binding(&self, op: Op) -> u8 {
            match (self.in_order, op) {
                (true, Op::Mul | Op::Div) => 2,
                _ => 1,
            }
        }
        // Precedence climbing, left to right among equals.
        fn expr(&mut self, least: u8) -> Option<Shape> {
            let mut lhs = self.atom()?;
            while let Some(Tok::Sign(op)) = self.toks.get(self.at).copied() {
                let p = self.binding(*op);
                if p < least {
                    break;
                }
                self.at += 1;
                let rhs = self.expr(p + 1)?;
                lhs = Shape::Bin(*op, Box::new(lhs), Box::new(rhs));
            }
            Some(lhs)
        }
        fn atom(&mut self) -> Option<Shape> {
            let tok = self.toks.get(self.at).copied()?;
            self.at += 1;
            match tok {
                Tok::N => {
                    self.slot += 1;
                    Some(Shape::Slot(self.slot - 1))
                }
                Tok::Open => {
                    let inner = self.expr(0)?;
                    if self.toks.get(self.at).copied() != Some(&Tok::Close) {
                        return None;
                    }
                    self.at += 1;
                    Some(Shape::Group(Box::new(inner)))
                }
                _ => None,
            }
        }
    }
    let toks: Vec<&Tok> = toks
        .iter()
        .filter(|t| how != Reading::NoBrackets || !matches!(t, Tok::Open | Tok::Close))
        .collect();
    let mut p = Parser {
        toks,
        at: 0,
        slot: 0,
        in_order: how != Reading::LeftToRight,
    };
    let s = p.expr(0)?;
    (p.at == p.toks.len()).then_some(s)
}

/// The expression `s` with `nums` in its places.
fn fill(s: &Shape, nums: &[i64]) -> Expr {
    match s {
        Shape::Slot(i) => Expr::num(nums[*i]),
        Shape::Bin(op, a, b) => Expr::bin(*op, fill(a, nums), fill(b, nums)),
        Shape::Group(a) => Expr::group(fill(a, nums)),
    }
}

/// What `s` is worth with `nums` in its places: `None` if a step goes
/// below zero or a ÷ is not exact, or, with `times_max`, if a × or ÷ is
/// not a table fact up to it (both sides of ×, a ÷'s divisor and answer,
/// from 2).
fn worth(s: &Shape, nums: &[i64], times_max: Option<i64>) -> Option<i64> {
    match s {
        Shape::Slot(i) => Some(nums[*i]),
        Shape::Group(a) => worth(a, nums, times_max),
        Shape::Bin(op, a, b) => {
            let (x, y) = (worth(a, nums, times_max)?, worth(b, nums, times_max)?);
            let v = op.apply(x, y)?;
            let fact = |n: i64| times_max.is_none_or(|tm| (2..=tm).contains(&n));
            let ok = match op {
                Op::Mul => fact(x) && fact(y),
                Op::Div => fact(y) && fact(v),
                _ => true,
            };
            ok.then_some(v)
        }
    }
}

/// What `e` is worth read as `how` says, from its label; `None` if it
/// has no value that way (a step below zero or a ÷ not exact) or is not
/// made of whole numbers, signs and brackets alone.
#[cfg(test)]
pub(crate) fn read(e: &Expr, how: Reading) -> Option<i64> {
    let (toks, nums) = lex(&e.label())?;
    worth(&shape(&toks, how)?, &nums, None)
}

/// The cell a label shows, as the builders write it: worked in order,
/// its brackets kept.
#[cfg(test)]
pub(crate) fn parse(label: &str) -> Option<Expr> {
    let (toks, nums) = lex(label)?;
    Some(fill(&shape(&toks, Reading::InOrder)?, &nums))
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

/// How many different right cells the stage's builders write for `t`,
/// or `None` if one of them has none: a board teaches every lesson of
/// its stage, so a prime target, which no bracketed product makes, is no
/// board of the first stages. Each form's cells differ from each other
/// and from every other form's, whose signs differ.
pub(crate) fn variety(t: i64, ctx: &Ctx) -> Option<usize> {
    let mut total = 0;
    for name in ctx.stage?.builders.keys() {
        let b = Builder::from_name(name)?;
        let n: usize = forms(b, ctx).iter().map(|f| f.rights(t).len()).sum();
        if n == 0 {
            return None;
        }
        total += n;
    }
    Some(total)
}

/// A target for Order at `level`, drawn from the stage's answers until
/// every builder of the stage has a right cell for it and they have at
/// least `operations.variety` different ones among them (a board shows
/// that many): the first that does.
pub fn order_target<R: Rng + ?Sized>(level: u32, tuning: &Tuning, rng: &mut R) -> i64 {
    let ctx = Ctx::new(level, tuning);
    let want = (tuning.operations.variety as usize).max(2);
    let mut t = rng.random_range(ctx.answers());
    for _ in 0..1000 {
        if variety(t, &ctx).is_some_and(|n| n >= want) {
            break;
        }
        t = rng.random_range(ctx.answers());
    }
    t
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

/// Why `e` is not `t`, walking the order it is worked in: "Multiply
/// first: 3×4 = 12, then 2+12 = 14, not 20." or "Brackets first: 2+3 =
/// 5, then 5×4 = 20, not 14." Each step works every innermost part at
/// once ([`Expr::steps`]), joined by "and": "Multiply first: 2×3 = 6
/// and 4×5 = 20, then 6+20 = 26, not 50."
pub(crate) fn explain(t: i64, e: &Expr) -> String {
    let steps = e.steps();
    let Some(v) = e.eval() else {
        return format!("{} has no value, so it is not {t}.", e.label());
    };
    if steps.len() < 3 {
        return format!("{} = {v}, not {t}.", e.label());
    }
    let parts: Vec<String> = steps
        .windows(2)
        .enumerate()
        .map(|(i, pair)| {
            let mut found = Vec::new();
            worked(&pair[0], &pair[1], false, &mut found);
            let sums: Vec<String> = found
                .iter()
                .map(|(x, n, _)| format!("{} = {n}", x.label()))
                .collect();
            let sums = sums.join(" and ");
            if i == 0 {
                format!("{}: {sums}", first_word(&found))
            } else {
                format!("then {sums}")
            }
        })
        .collect();
    format!("{}, not {t}.", parts.join(", "))
}

/// What a first step says it does first: brackets, × or ÷.
fn first_word(found: &[(Expr, i64, bool)]) -> &'static str {
    let ops: HashSet<Op> = found
        .iter()
        .filter_map(|(x, _, _)| match x {
            Expr::Bin(op, _, _) => Some(*op),
            _ => None,
        })
        .collect();
    if found.iter().any(|(_, _, inside)| *inside) {
        "Brackets first"
    } else if ops.iter().all(|op| *op == Op::Mul) {
        "Multiply first"
    } else if ops.iter().all(|op| *op == Op::Div) {
        "Divide first"
    } else if ops.iter().all(|op| matches!(op, Op::Mul | Op::Div)) {
        "Multiply and divide first"
    } else {
        "First"
    }
}

/// The parts of `before` that one step worked into numbers in `after`:
/// each part (its brackets dropped), its value, and whether it was in
/// brackets.
fn worked(before: &Expr, after: &Expr, inside: bool, out: &mut Vec<(Expr, i64, bool)>) {
    match (before, after) {
        (Expr::Num(_), _) => {}
        (Expr::Group(a), Expr::Num(n)) => out.push(((**a).clone(), *n, true)),
        (x, Expr::Num(n)) => out.push((x.clone(), *n, inside)),
        (Expr::Bin(_, a1, b1), Expr::Bin(_, a2, b2)) => {
            worked(a1, a2, inside, out);
            worked(b1, b2, inside, out);
        }
        (Expr::Group(a1), Expr::Group(a2)) => worked(a1, a2, true, out),
        (Expr::Square(a1), Expr::Square(a2)) | (Expr::Half(a1), Expr::Half(a2)) => {
            worked(a1, a2, inside, out);
        }
        _ => {}
    }
}

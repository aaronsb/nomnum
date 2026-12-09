//! Rules: choosing a rule for a level, drawing cell values that fit or miss
//! it, and explaining why a value misses.

use nomnum_tuning::Tuning;
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use rand::{Rng, RngExt};

use super::{Mode, Rule, SnarkKind};

/// An arithmetic operator in an Equals expression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    pub(crate) fn symbol(self) -> char {
        match self {
            Op::Add => '+',
            Op::Sub => '−',
            Op::Mul => '×',
            Op::Div => '÷',
        }
    }

    /// The whole-number result, or `None` if it would be negative or the
    /// division is not exact.
    pub(crate) fn apply(self, a: i64, b: i64) -> Option<i64> {
        match self {
            Op::Add => Some(a + b),
            Op::Sub => (a >= b).then_some(a - b),
            Op::Mul => Some(a * b),
            Op::Div => (b != 0 && a % b == 0).then(|| a / b),
        }
    }

    /// Operators in play at `level`, in the order + − × ÷: + always, the
    /// others from the levels the tuning gives them.
    pub(crate) fn enabled(level: u32, tuning: &Tuning) -> Vec<Op> {
        let e = &tuning.equals;
        [
            (Op::Add, 0),
            (Op::Sub, e.sub_level),
            (Op::Mul, e.mul_level),
            (Op::Div, e.div_level),
        ]
        .into_iter()
        .filter(|(_, from)| level >= *from)
        .map(|(op, _)| op)
        .collect()
    }
}

/// What a cell holds, behind its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Value {
    Num(u32),
    Expr { a: i64, op: Op, b: i64, result: i64 },
}

impl Value {
    pub(crate) fn label(&self) -> String {
        match *self {
            Value::Num(n) => n.to_string(),
            Value::Expr { a, op, b, .. } => format!("{a}{}{b}", op.symbol()),
        }
    }

    fn expr(a: i64, op: Op, b: i64) -> Option<Value> {
        op.apply(a, b)
            .filter(|r| *r >= 0)
            .map(|result| Value::Expr { a, op, b, result })
    }
}

pub(crate) fn is_prime(n: u32) -> bool {
    if n < 2 {
        return false;
    }
    let mut d = 2;
    while d * d <= n {
        if n.is_multiple_of(d) {
            return false;
        }
        d += 1;
    }
    true
}

fn smallest_factor(n: u32) -> u32 {
    (2..n).find(|d| n.is_multiple_of(*d)).unwrap_or(n)
}

fn divisors(n: u32) -> Vec<u32> {
    (1..=n).filter(|d| n.is_multiple_of(*d)).collect()
}

/// Factor pairs a×b = t with both sides in the tuning's × range, a ≤ b.
fn times_pairs(t: i64, tuning: &Tuning) -> Vec<(i64, i64)> {
    let sides = tuning.equals.times_factors.range();
    sides
        .clone()
        .filter(|a| t % a == 0 && sides.contains(&(t / a)) && *a <= t / a)
        .map(|a| (a, t / a))
        .collect()
}

/// The mode a level uses: Mixed rotates Multiples → Factors → Primes →
/// Equals, one per level.
pub(crate) fn mode_for_level(mode: Mode, level: u32) -> Mode {
    match mode {
        Mode::Mixed => [Mode::Multiples, Mode::Factors, Mode::Primes, Mode::Equals]
            [((level.max(1) - 1) % 4) as usize],
        m => m,
    }
}

impl Rule {
    /// A rule for `level` (1-based) of `mode`.
    pub(crate) fn for_level(mode: Mode, level: u32, tuning: &Tuning, rng: &mut StdRng) -> Rule {
        let level = level.max(1);
        match mode_for_level(mode, level) {
            Mode::Multiples => {
                let (lo, hi) = tuning.multiples_range(level);
                Rule::MultiplesOf(rng.random_range(lo..=hi))
            }
            Mode::Factors => {
                let f = &tuning.factors;
                let (lo, hi) = tuning.factors_range(level);
                let pool: Vec<u32> = (lo..=hi)
                    .filter(|t| divisors(*t).len() >= f.min_divisors)
                    .collect();
                Rule::FactorsOf(*pool.choose(rng).unwrap_or(&f.fallback_target))
            }
            Mode::Primes => Rule::Primes,
            Mode::Equals | Mode::Mixed => {
                let (lo, hi) = tuning.equals_range(level);
                let mut t = rng.random_range(lo..=hi);
                if level >= tuning.equals.mul_level {
                    // Prefer a target that × can reach.
                    for _ in 0..8 {
                        if !times_pairs(t, tuning).is_empty() {
                            break;
                        }
                        t = rng.random_range(lo..=hi);
                    }
                }
                Rule::Equals(t)
            }
        }
    }

    /// Whether `v` fits the rule.
    pub(crate) fn fits(&self, v: &Value) -> bool {
        match (self, v) {
            (Rule::MultiplesOf(n), Value::Num(x)) => *x > 0 && x % n == 0,
            (Rule::FactorsOf(t), Value::Num(x)) => *x > 0 && t % x == 0,
            (Rule::Primes, Value::Num(x)) => is_prime(*x),
            (Rule::Equals(t), Value::Expr { result, .. }) => result == t,
            _ => false,
        }
    }

    /// Draws a value for a cell: one that fits the rule if `correct`, else
    /// a plausible miss from the same range.
    pub(crate) fn gen_value(
        &self,
        level: u32,
        correct: bool,
        tuning: &Tuning,
        rng: &mut StdRng,
    ) -> Value {
        let level = level.max(1);
        let v = match *self {
            Rule::MultiplesOf(n) => Value::Num(gen_multiple(n, correct, tuning, rng)),
            Rule::FactorsOf(t) => Value::Num(gen_factor(t, correct, tuning, rng)),
            Rule::Primes => Value::Num(gen_prime(level, correct, tuning, rng)),
            Rule::Equals(t) => gen_expr(t, level, correct, tuning, rng),
        };
        debug_assert_eq!(self.fits(&v), correct, "{v:?} vs {self:?}");
        v
    }

    /// Why `v` does not fit the rule, in a sentence or two.
    pub(crate) fn explain(&self, v: &Value) -> String {
        match (self, *v) {
            (Rule::MultiplesOf(n), Value::Num(x)) => {
                let k = x / n;
                format!(
                    "{x} is not a multiple of {n}: {n}×{k} = {} and {n}×{} = {}.",
                    n * k,
                    k + 1,
                    n * (k + 1)
                )
            }
            (Rule::FactorsOf(t), Value::Num(x)) if x > *t => {
                format!("{x} is not a factor of {t}: a factor of {t} can't be bigger than {t}.")
            }
            (Rule::FactorsOf(t), Value::Num(x)) if x > 0 => {
                format!(
                    "{x} is not a factor of {t}: {t} ÷ {x} = {} remainder {}.",
                    t / x,
                    t % x
                )
            }
            (Rule::Primes, Value::Num(1)) => {
                "1 is not prime: a prime has exactly two factors, 1 and itself.".to_string()
            }
            (Rule::Primes, Value::Num(x)) if x > 1 => {
                let p = smallest_factor(x);
                format!("{x} is not prime: {x} = {p}×{}.", x / p)
            }
            (Rule::Equals(t), Value::Expr { result, .. }) => {
                format!("{} = {result}, not {t}.", v.label())
            }
            _ => format!(
                "{} does not fit {}.",
                v.label(),
                self.title().to_lowercase()
            ),
        }
    }
}

fn gen_multiple(n: u32, correct: bool, tuning: &Tuning, rng: &mut StdRng) -> u32 {
    let m = &tuning.multiples;
    if correct {
        return n * rng.random_range(1..=m.max_multiplier);
    }
    loop {
        let x = if rng.random_bool(m.near_miss_chance) {
            // Near a multiple: just off k×n.
            let k = rng.random_range(1..=m.max_multiplier - 1);
            let off = rng.random_range(1..n);
            if rng.random_bool(0.5) {
                n * k + off
            } else {
                n * (k + 1) - off
            }
        } else {
            rng.random_range(n + 1..=m.max_multiplier * n)
        };
        if x % n != 0 {
            return x;
        }
    }
}

fn gen_factor(t: u32, correct: bool, tuning: &Tuning, rng: &mut StdRng) -> u32 {
    let divs = divisors(t);
    if correct {
        return *divs.choose(rng).unwrap_or(&1);
    }
    // Lookalikes: multiples of a proper divisor that don't divide t.
    let lookalikes: Vec<u32> = (2..t)
        .filter(|x| {
            !t.is_multiple_of(*x) && divs[1..divs.len() - 1].iter().any(|d| x.is_multiple_of(*d))
        })
        .collect();
    if !lookalikes.is_empty() && rng.random_bool(tuning.factors.lookalike_chance) {
        return *lookalikes.choose(rng).unwrap_or(&(t - 1));
    }
    loop {
        let x = rng.random_range(2..t);
        if !t.is_multiple_of(x) {
            return x;
        }
    }
}

fn gen_prime(level: u32, correct: bool, tuning: &Tuning, rng: &mut StdRng) -> u32 {
    let max = tuning.primes_max(level);
    if correct {
        let primes: Vec<u32> = (2..=max).filter(|n| is_prime(*n)).collect();
        return *primes.choose(rng).unwrap_or(&2);
    }
    if rng.random_bool(tuning.primes.one_chance) {
        return 1;
    }
    // Odd composites look most like primes; even ones fill in.
    let odd = rng.random_bool(tuning.primes.odd_chance);
    let pool: Vec<u32> = (4..=max)
        .filter(|n| !is_prime(*n) && (n % 2 == 1) == odd)
        .collect();
    *pool.choose(rng).unwrap_or(&9)
}

/// A correct expression for `t` using one of `ops`, if any can reach it.
fn expr_for(t: i64, ops: &[Op], tuning: &Tuning, rng: &mut StdRng) -> Option<Value> {
    let e = &tuning.equals;
    let pairs = times_pairs(t, tuning);
    let usable: Vec<Op> = ops
        .iter()
        .copied()
        .filter(|op| match op {
            Op::Add => t >= 2,
            Op::Mul => !pairs.is_empty(),
            Op::Sub | Op::Div => t >= 1,
        })
        .collect();
    let op = *usable.choose(rng)?;
    match op {
        Op::Add => {
            let a = rng.random_range(1..t);
            Value::expr(a, Op::Add, t - a)
        }
        Op::Sub => {
            let b = rng.random_range(e.sub_amount.range());
            Value::expr(t + b, Op::Sub, b)
        }
        Op::Mul => {
            let &(a, b) = pairs.choose(rng)?;
            if rng.random_bool(0.5) {
                Value::expr(a, Op::Mul, b)
            } else {
                Value::expr(b, Op::Mul, a)
            }
        }
        Op::Div => {
            let b = rng.random_range(e.divisor.range());
            Value::expr(t * b, Op::Div, b)
        }
    }
}

fn gen_expr(t: i64, level: u32, correct: bool, tuning: &Tuning, rng: &mut StdRng) -> Value {
    let ops = Op::enabled(level, tuning);
    let ops = ops.as_slice();
    if correct {
        return expr_for(t, ops, tuning, rng).unwrap_or(Value::Expr {
            a: t,
            op: Op::Add,
            b: 0,
            result: t,
        });
    }
    // A swapped operator: a correct pair of numbers with the wrong sign.
    if ops.len() > 1 && rng.random_bool(tuning.equals.swap_chance) {
        for _ in 0..8 {
            let Some(Value::Expr { a, op, b, .. }) = expr_for(t, ops, tuning, rng) else {
                break;
            };
            let other = *ops.choose(rng).unwrap_or(&op);
            if other == op {
                continue;
            }
            if let Some(v @ Value::Expr { result, .. }) = Value::expr(a, other, b)
                && result != t
                && v.label().chars().count() <= 9
            {
                return v;
            }
        }
    }
    // A near miss: a correct expression for a target a little way off.
    loop {
        let off = rng.random_range(tuning.equals.near_miss_offset.range());
        let near = if t - off >= 1 && rng.random_bool(0.5) {
            t - off
        } else {
            t + off
        };
        if let Some(v) = expr_for(near, ops, tuning, rng) {
            return v;
        }
    }
}

/// What the box says after a Snark catches the Nommer.
pub(crate) fn caught_text(kind: SnarkKind) -> String {
    match kind {
        SnarkKind::Drifter => {
            "A Drifter got you! Drifters fly straight across. Watch the flashing edges."
        }
        SnarkKind::Hopper => {
            "A Hopper got you! Hoppers jump at random, so keep a cell or two away."
        }
        SnarkKind::Stalker => {
            "A Stalker got you! Stalkers follow you, but they are slow. Keep moving."
        }
        SnarkKind::Scrambler => {
            "A Scrambler got you! Scramblers change the numbers they walk over."
        }
    }
    .to_string()
}

/// A spawn gap for `level`, with the tuning's jitter.
pub(crate) fn jittered_gap<R: Rng>(tuning: &Tuning, level: u32, rng: &mut R) -> f32 {
    tuning.spawn_gap(level) * rng.random_range(tuning.spawn_jitter_range())
}

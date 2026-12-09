//! Rules: choosing a rule for a level, drawing cell values that fit or miss
//! it, and explaining why a value misses.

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

    /// Operators in play at `level`: + at 1, − at 2, × at 3, ÷ at 4.
    pub(crate) fn enabled(level: u32) -> &'static [Op] {
        const ALL: [Op; 4] = [Op::Add, Op::Sub, Op::Mul, Op::Div];
        &ALL[..(level.clamp(1, 4) as usize)]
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

/// Factor pairs a×b = t with both sides in 2..=12, a ≤ b.
fn times_pairs(t: i64) -> Vec<(i64, i64)> {
    (2..=12)
        .filter(|a| t % a == 0 && (2..=12).contains(&(t / a)) && *a <= t / a)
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

/// Range for n in MULTIPLES OF n: 2–5 at level 1, reaching 12.
pub(crate) fn multiples_range(level: u32) -> (u32, u32) {
    let hi = (4 + level).min(12);
    let lo = (2 + (level - 1) / 3).min(hi - 3);
    (lo, hi)
}

/// Range for the target in FACTORS OF t: 12–30 at level 1, rising to 100.
pub(crate) fn factors_range(level: u32) -> (u32, u32) {
    let hi = (30 + 10 * (level - 1)).min(100);
    let lo = (12 + 6 * (level - 1)).min(60);
    (lo, hi)
}

/// Largest number on a PRIMES board: 29 at level 1, widening to 150.
pub(crate) fn primes_max(level: u32) -> u32 {
    (29 + 15 * (level - 1)).min(150)
}

/// Range for the target in EQUALS t.
pub(crate) fn equals_range(level: u32) -> (i64, i64) {
    let l = i64::from(level);
    ((4 + l).min(20), (10 + 3 * l).min(60))
}

impl Rule {
    /// A rule for `level` (1-based) of `mode`.
    pub(crate) fn for_level(mode: Mode, level: u32, rng: &mut StdRng) -> Rule {
        let level = level.max(1);
        match mode_for_level(mode, level) {
            Mode::Multiples => {
                let (lo, hi) = multiples_range(level);
                Rule::MultiplesOf(rng.random_range(lo..=hi))
            }
            Mode::Factors => {
                let (lo, hi) = factors_range(level);
                let pool: Vec<u32> = (lo..=hi).filter(|t| divisors(*t).len() >= 6).collect();
                Rule::FactorsOf(*pool.choose(rng).unwrap_or(&36))
            }
            Mode::Primes => Rule::Primes,
            Mode::Equals | Mode::Mixed => {
                let (lo, hi) = equals_range(level);
                let mut t = rng.random_range(lo..=hi);
                if level >= 3 {
                    // Prefer a target that × can reach.
                    for _ in 0..8 {
                        if !times_pairs(t).is_empty() {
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
    pub(crate) fn gen_value(&self, level: u32, correct: bool, rng: &mut StdRng) -> Value {
        let level = level.max(1);
        let v = match *self {
            Rule::MultiplesOf(n) => Value::Num(gen_multiple(n, correct, rng)),
            Rule::FactorsOf(t) => Value::Num(gen_factor(t, correct, rng)),
            Rule::Primes => Value::Num(gen_prime(primes_max(level), correct, rng)),
            Rule::Equals(t) => gen_expr(t, level, correct, rng),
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

fn gen_multiple(n: u32, correct: bool, rng: &mut StdRng) -> u32 {
    if correct {
        return n * rng.random_range(1..=12);
    }
    loop {
        let x = if rng.random_bool(0.6) {
            // Near a multiple: just off k×n.
            let k = rng.random_range(1..=11);
            let off = rng.random_range(1..n);
            if rng.random_bool(0.5) {
                n * k + off
            } else {
                n * (k + 1) - off
            }
        } else {
            rng.random_range(n + 1..=12 * n)
        };
        if x % n != 0 {
            return x;
        }
    }
}

fn gen_factor(t: u32, correct: bool, rng: &mut StdRng) -> u32 {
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
    if !lookalikes.is_empty() && rng.random_bool(0.7) {
        return *lookalikes.choose(rng).unwrap_or(&(t - 1));
    }
    loop {
        let x = rng.random_range(2..t);
        if !t.is_multiple_of(x) {
            return x;
        }
    }
}

fn gen_prime(max: u32, correct: bool, rng: &mut StdRng) -> u32 {
    if correct {
        let primes: Vec<u32> = (2..=max).filter(|n| is_prime(*n)).collect();
        return *primes.choose(rng).unwrap_or(&2);
    }
    if rng.random_bool(0.06) {
        return 1;
    }
    // Odd composites look most like primes; even ones fill in.
    let odd = rng.random_bool(0.75);
    let pool: Vec<u32> = (4..=max)
        .filter(|n| !is_prime(*n) && (n % 2 == 1) == odd)
        .collect();
    *pool.choose(rng).unwrap_or(&9)
}

/// A correct expression for `t` using one of `ops`, if any can reach it.
fn expr_for(t: i64, ops: &[Op], rng: &mut StdRng) -> Option<Value> {
    let pairs = times_pairs(t);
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
            let b = rng.random_range(1..=12);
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
            let b = rng.random_range(2..=10);
            Value::expr(t * b, Op::Div, b)
        }
    }
}

fn gen_expr(t: i64, level: u32, correct: bool, rng: &mut StdRng) -> Value {
    let ops = Op::enabled(level);
    if correct {
        return expr_for(t, ops, rng).unwrap_or(Value::Expr {
            a: t,
            op: Op::Add,
            b: 0,
            result: t,
        });
    }
    // A swapped operator: a correct pair of numbers with the wrong sign.
    if ops.len() > 1 && rng.random_bool(0.35) {
        for _ in 0..8 {
            let Some(Value::Expr { a, op, b, .. }) = expr_for(t, ops, rng) else {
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
    // A near miss: a correct expression for a target 1–3 away.
    loop {
        let off = rng.random_range(1..=3);
        let near = if t - off >= 1 && rng.random_bool(0.5) {
            t - off
        } else {
            t + off
        };
        if let Some(v) = expr_for(near, ops, rng) {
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

/// Difficulty at level `l`: most Snarks on the board at once.
pub(crate) fn max_snarks(level: u32) -> usize {
    (1 + level as usize / 2).min(5)
}

/// Difficulty at level `l`: mean seconds between spawns (before jitter).
pub(crate) fn spawn_gap(level: u32) -> f32 {
    (8.0 - 0.6 * level as f32).max(2.5)
}

/// Difficulty at level `l`: seconds per Snark step.
pub(crate) fn step_secs(level: u32) -> f32 {
    (1.1 - 0.07 * level as f32).max(0.35)
}

/// A spawn gap with ±20% jitter.
pub(crate) fn jittered_gap<R: Rng>(level: u32, rng: &mut R) -> f32 {
    spawn_gap(level) * rng.random_range(0.8..=1.2)
}

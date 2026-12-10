//! Bare-number builders for Multiples, Factors, Primes and Tables: the
//! right answers a rule has, and wrong ones that look right.

use rand::Rng;
use rand::seq::IndexedRandom;

use crate::{Ask, Builder, Rule, divisors, is_prime, tables};

/// Every right answer the rule has at `ask.level`, smallest first. For
/// Factors that leaves out 1 and the target itself, which give the game
/// away; 1 joins a board only now and then (see the dealer).
pub(crate) fn answers(ask: &Ask) -> Vec<u32> {
    match *ask.rule {
        Rule::MultiplesOf(n) => (1..=ask.tuning.multiples.max_multiplier)
            .map(|k| n * k)
            .collect(),
        Rule::FactorsOf(t) => {
            let proper: Vec<u32> = divisors(t)
                .into_iter()
                .filter(|d| *d != 1 && *d != t)
                .collect();
            if proper.is_empty() { vec![1] } else { proper }
        }
        Rule::Primes => (2..=ask.tuning.primes_max(ask.level))
            .filter(|n| is_prime(*n))
            .collect(),
        Rule::Table(n) => tables::answers(n),
        Rule::Equals(_) | Rule::Using(..) | Rule::Order(_) => Vec::new(),
    }
}

/// A right answer, any one.
pub(crate) fn right<R: Rng + ?Sized>(ask: &Ask, rng: &mut R) -> Option<u32> {
    answers(ask).choose(rng).copied()
}

/// A wrong answer of `b`'s kind, or `None` if it has none here.
pub(crate) fn wrong<R: Rng + ?Sized>(b: Builder, ask: &Ask, rng: &mut R) -> Option<u32> {
    let mut list = misses(b, ask);
    list.retain(|x| !ask.rule.fits(&crate::Value::Num(*x)));
    list.choose(rng).copied()
}

/// Every wrong answer of `b`'s kind for the rule, unchecked.
fn misses(b: Builder, ask: &Ask) -> Vec<u32> {
    match (*ask.rule, b) {
        (Rule::MultiplesOf(n), _) => {
            let top = ask.tuning.multiples.max_multiplier;
            let in_range = move |x: &u32| *x > 0 && *x <= n * top + 2 && !x.is_multiple_of(n);
            match b {
                // 27 by 28, 44 by 42; never below the table itself, where
                // a number can't pass for one of its multiples.
                Builder::MultipleNear => (1..=top)
                    .flat_map(|k| [n * k - 2, n * k - 1, n * k + 1, n * k + 2])
                    .filter(|x| in_range(x) && *x > n)
                    .collect(),
                // 48 in the 7s: a multiple from the next table over, or
                // any other if the neighbours have none.
                Builder::MultipleOtherTable => {
                    let table = |m: u32| (2..=top).map(move |j| m * j);
                    let near: Vec<u32> = [n - 1, n + 1]
                        .into_iter()
                        .filter(|m| *m >= 3)
                        .flat_map(table)
                        .filter(|x| *x > n && in_range(x))
                        .collect();
                    if near.is_empty() {
                        (3..=9)
                            .filter(|m| *m != n)
                            .flat_map(table)
                            .filter(|x| *x > n && in_range(x))
                            .collect()
                    } else {
                        near
                    }
                }
                Builder::MultipleAny => (n + 1..=n * top).filter(in_range).collect(),
                _ => Vec::new(),
            }
        }
        (Rule::FactorsOf(t), _) => {
            let divides = |x: u32| t.is_multiple_of(x);
            let proper: Vec<u32> = divisors(t)
                .into_iter()
                .filter(|d| *d != 1 && *d != t)
                .collect();
            match b {
                // 8 for 36: it divides 32, a number close by.
                Builder::FactorOfNeighbour => {
                    let mut out: Vec<u32> = (1..=6)
                        .flat_map(|k| [t.saturating_sub(k), t + k])
                        .filter(|u| *u >= 4)
                        .flat_map(|u| divisors(u).into_iter().filter(move |d| *d != u))
                        .filter(|d| *d >= 2 && *d < t && !divides(*d))
                        .collect();
                    out.sort_unstable();
                    out.dedup();
                    out
                }
                // 24 for 36: a multiple of 4 and of 6, both factors.
                Builder::FactorMultiple => (2..t)
                    .filter(|x| !divides(*x) && proper.iter().any(|d| x.is_multiple_of(*d)))
                    .collect(),
                Builder::FactorAny => (2..t).filter(|x| !divides(*x)).collect(),
                _ => Vec::new(),
            }
        }
        (Rule::Primes, _) => {
            let max = ask.tuning.primes_max(ask.level);
            let square_of_prime = |x: u32| {
                let r = x.isqrt();
                r * r == x && is_prime(r)
            };
            match b {
                // 21, 27, 51, 91: odd, and not a prime's square.
                Builder::PrimeOddComposite => (9..=max)
                    .filter(|x| x % 2 == 1 && !is_prime(*x) && !square_of_prime(*x))
                    .collect(),
                Builder::PrimeSquare => (4..=max).filter(|x| square_of_prime(*x)).collect(),
                Builder::PrimeEven => (6..=max).filter(|x| x % 2 == 0).collect(),
                Builder::PrimeOne => vec![1],
                _ => Vec::new(),
            }
        }
        (Rule::Table(n), _) => tables::misses(b, n),
        (Rule::Equals(_) | Rule::Using(..) | Rule::Order(_), _) => Vec::new(),
    }
}

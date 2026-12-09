//! Gate problems: the problem a gate in the maze holds, and the answers
//! its box cycles through, the right one and near misses.
//!
//! A gate starts on a times fact. Each wrong try moves it a step up the
//! ladder, comically harder (`7×8`, `17×13`, `144÷16+97`, `37×29`), but
//! never wider than a cell label. The near misses are the slips the
//! Equals builders tempt with: an operand off by one or two (`7×9` for
//! `7×8`), a carry slip (ten or a hundred out), and the answer's digits
//! swapped.

use nomnum_tuning::{Ladder, Span};
use rand::seq::SliceRandom;
use rand::{Rng, RngExt};

use crate::expr::{Expr, MAX_LABEL, Op};

/// Steps on the ladder; a step past the last stays on the last.
pub const LADDER_STEPS: u32 = 4;

/// A gate's problem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateProblem {
    pub expr: Expr,
    pub answer: i64,
    /// The answers the box cycles through: the right one and near misses,
    /// all different, in no particular order.
    pub choices: Vec<i64>,
}

impl GateProblem {
    /// The problem as the box shows it, e.g. `7×8`.
    pub fn label(&self) -> String {
        self.expr.label()
    }

    /// Why `picked` is not the answer: "7×8 = 56, not 54."
    pub fn explain(&self, picked: i64) -> String {
        format!("{} = {}, not {picked}.", self.label(), self.answer)
    }
}

/// The problem on step `step` (0-based) of the ladder, with `choices`
/// answers to cycle through (at least 2).
pub fn gate_problem<R: Rng + ?Sized>(
    step: u32,
    choices: usize,
    ladder: &Ladder,
    rng: &mut R,
) -> GateProblem {
    let expr = ladder_expr(step.min(LADDER_STEPS - 1), ladder, rng);
    let answer = expr.eval().unwrap_or_default();
    let mut misses = near_misses(&expr, answer);
    misses.shuffle(rng);
    misses.truncate(choices.max(2) - 1);
    // Every ladder problem has plenty of near misses; this only pads a
    // tuning whose numbers leave too few.
    let mut pad = 1;
    while misses.len() + 1 < choices.max(2) {
        for v in [answer + pad, answer - pad] {
            if v > 0 && !misses.contains(&v) && misses.len() + 1 < choices.max(2) {
                misses.push(v);
            }
        }
        pad += 1;
    }
    let mut all = vec![answer];
    all.extend(misses);
    GateProblem {
        expr,
        answer,
        choices: all,
    }
}

fn draw<R: Rng + ?Sized>(s: &Span<i64>, rng: &mut R) -> i64 {
    rng.random_range(s.range())
}

/// A problem on `step`, its label no wider than a cell's.
fn ladder_expr<R: Rng + ?Sized>(step: u32, l: &Ladder, rng: &mut R) -> Expr {
    let times = |s: &Span<i64>, rng: &mut R| Expr::pair(draw(s, rng), Op::Mul, draw(s, rng));
    let e = match step {
        0 => times(&l.facts, rng),
        1 => times(&l.teens, rng),
        2 => {
            let d = draw(&l.divisor, rng);
            let q = draw(&l.quotient, rng);
            Expr::bin(
                Op::Add,
                Expr::pair(d * q, Op::Div, d),
                Expr::num(draw(&l.addend, rng)),
            )
        }
        _ => times(&l.big, rng),
    };
    debug_assert!(e.width() <= MAX_LABEL, "{e} is too wide for a gate");
    e
}

/// Wrong answers a person might give for `expr`, worth `answer`: each
/// number in it off by one or two, the answer out by ten or a hundred,
/// and its digits swapped. All positive, all different, none right, and
/// none far off: from half the answer to twice it.
fn near_misses(expr: &Expr, answer: i64) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut add = |v: i64| {
        let near = (answer / 2..=answer * 2).contains(&v);
        if v > 0 && v != answer && near && !out.contains(&v) {
            out.push(v);
        }
    };
    for (i, node) in expr.nodes().iter().enumerate() {
        if let Expr::Num(n) = node {
            for d in [-1, 1, -2, 2] {
                if *n + d >= 2
                    && let Some(v) = expr.replace(i, &Expr::num(n + d)).eval()
                {
                    add(v);
                }
            }
        }
    }
    for d in [10, 100] {
        if answer >= d {
            add(answer + d);
            add(answer - d);
        }
    }
    let swapped: String = answer.to_string().chars().rev().collect();
    if !swapped.starts_with('0')
        && let Ok(v) = swapped.parse()
    {
        add(v);
    }
    out
}

#[cfg(test)]
mod tests {
    use nomnum_tuning::Tuning;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;

    /// Over many seeds, every step's problem fits a cell label, its
    /// answer is what it evaluates to, and its box cycles through as many
    /// answers as asked: all different, all positive, the right one
    /// exactly once, and each wrong one a near miss.
    #[test]
    fn every_problem_fits_and_its_choices_are_near_misses() {
        let ladder = Tuning::default().gates.ladder;
        for seed in 0..400 {
            let mut rng = StdRng::seed_from_u64(seed);
            for step in 0..LADDER_STEPS + 1 {
                for choices in 2..=8 {
                    let p = gate_problem(step, choices, &ladder, &mut rng);
                    let label = p.label();
                    assert!(label.chars().count() <= MAX_LABEL, "{label}");
                    assert_eq!(p.expr.eval(), Some(p.answer), "{label}");
                    assert_eq!(p.choices.len(), choices, "{label}: {:?}", p.choices);
                    let right = p.choices.iter().filter(|c| **c == p.answer).count();
                    assert_eq!(right, 1, "{label}: {:?}", p.choices);
                    for (i, c) in p.choices.iter().enumerate() {
                        assert!(
                            *c > 0 && !p.choices[..i].contains(c),
                            "{label}: {:?}",
                            p.choices
                        );
                    }
                    // The padding only ever reaches past the near misses
                    // for the smallest facts with the most choices.
                    if choices <= 5 {
                        for c in &p.choices {
                            assert!((p.answer / 2..=2 * p.answer).contains(c), "{label}: {c}");
                        }
                    }
                }
            }
        }
    }

    /// Each step has its shape: a times fact, teens times teens, a
    /// division plus a number, then two digits times two digits; a step
    /// past the last stays on the last.
    #[test]
    fn the_ladder_climbs() {
        let ladder = Tuning::default().gates.ladder;
        let mut rng = StdRng::seed_from_u64(7);
        let factors = |e: &Expr| match e {
            Expr::Bin(Op::Mul, a, b) => match (&**a, &**b) {
                (Expr::Num(a), Expr::Num(b)) => Some((*a, *b)),
                _ => None,
            },
            _ => None,
        };
        for _ in 0..200 {
            for (step, span) in [
                (0, ladder.facts),
                (1, ladder.teens),
                (3, ladder.big),
                (9, ladder.big),
            ] {
                let p = gate_problem(step, 3, &ladder, &mut rng);
                let (a, b) = factors(&p.expr).expect("a times problem");
                assert!(span.range().contains(&a) && span.range().contains(&b));
            }
            // The third problem a player meets, with the default three
            // tries, is the comic one.
            let p = gate_problem(2, 3, &ladder, &mut rng);
            let Expr::Bin(Op::Add, div, c) = &p.expr else {
                panic!("{}", p.label())
            };
            assert!(matches!(**div, Expr::Bin(Op::Div, _, _)), "{}", p.label());
            assert!(matches!(**c, Expr::Num(_)), "{}", p.label());
        }
    }

    #[test]
    fn a_wrong_pick_is_explained() {
        let p = GateProblem {
            expr: Expr::pair(7, Op::Mul, 8),
            answer: 56,
            choices: vec![56, 54, 63],
        };
        assert_eq!(p.explain(54), "7×8 = 56, not 54.");
    }

    /// `cargo test -p nomnum-builders sample_gates -- --ignored --nocapture`
    /// prints a ladder or two to look over.
    #[test]
    #[ignore]
    fn sample_gates() {
        let ladder = Tuning::default().gates.ladder;
        let mut rng = StdRng::seed_from_u64(1);
        for _ in 0..3 {
            for step in 0..LADDER_STEPS {
                let p = gate_problem(step, 3 + step as usize, &ladder, &mut rng);
                println!("{:>9} = {:<5} {:?}", p.label(), p.answer, p.choices);
            }
        }
    }
}

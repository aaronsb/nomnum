//! The dealer: fills a board's cells one at a time from the level's
//! recipe.

use std::collections::{HashMap, HashSet};

use nomnum_tuning::Tuning;
use rand::seq::IndexedRandom;
use rand::{Rng, RngExt};

use crate::expr::{Expr, Op};
use crate::{Ask, Builder, Rule, Value, numbers, ops, weighted_order};

/// Tries for a label not already on the board before one repeats.
const FRESH_TRIES: usize = 8;

/// Deals the cells of one board for a rule and level. Each cell asks a
/// builder drawn by the recipe's weights; when that builder can't reach
/// the target, the recipe's others are tried, heaviest first at random.
///
/// Bare-number right answers come from a deck: every distinct one is
/// dealt before any repeats, so a Factors board shows 2, 3, 4, 6, 8, 9,
/// 12 and 18 for 36, not 2, 3, 2, 6, 3. Labels already on the board are
/// avoided where there is a choice, except a plain × or ÷ fact once the
/// board shows `operations.variety` different right answers: a level-1
/// target has two to four plain facts, and avoiding every repeat would
/// fill the rest of the board with two-step cells (`(2×3)+4`), which are
/// meant to be the lighter part of it.
pub struct Dealer<'a> {
    ask: Ask<'a>,
    builders: Vec<(Builder, u32)>,
    deck: Option<Deck>,
    used: HashSet<String>,
    /// The different right answers on the board.
    right: HashSet<String>,
}

/// Bare-number right answers and how often each has been dealt.
struct Deck {
    answers: Vec<u32>,
    /// An answer allowed only once (1 in Factors, as a lesson).
    once: Option<u32>,
    dealt: HashMap<u32, usize>,
}

impl Deck {
    fn deal<R: Rng + ?Sized>(&mut self, rng: &mut R) -> Option<u32> {
        let open: Vec<u32> = self
            .answers
            .iter()
            .copied()
            .filter(|x| Some(*x) != self.once || self.count(*x) == 0)
            .collect();
        let least = open.iter().map(|x| self.count(*x)).min()?;
        let fresh: Vec<u32> = open
            .into_iter()
            .filter(|x| self.count(*x) == least)
            .collect();
        fresh.choose(rng).copied()
    }

    fn count(&self, x: u32) -> usize {
        self.dealt.get(&x).copied().unwrap_or(0)
    }
}

impl<'a> Dealer<'a> {
    /// A dealer for a board of `rule` at `level` (1-based).
    pub fn new<R: Rng + ?Sized>(
        rule: &'a Rule,
        level: u32,
        tuning: &'a Tuning,
        rng: &mut R,
    ) -> Dealer<'a> {
        let level = level.max(1);
        let stage = rule.stage(level, tuning);
        let ask = Ask {
            rule,
            level,
            tier: stage.map_or(1, |s| s.tier.max(1)),
            tuning,
        };
        let builders = stage
            .map(|s| {
                s.builders
                    .iter()
                    .filter_map(|(name, w)| Some((Builder::from_name(name)?, *w)))
                    .collect()
            })
            .unwrap_or_default();
        let deck = match rule {
            Rule::Equals(_) | Rule::Using(..) => None,
            _ => {
                let mut answers = numbers::answers(&ask);
                let mut once = None;
                if matches!(rule, Rule::FactorsOf(_))
                    && !answers.contains(&1)
                    && rng.random_bool(tuning.factors.one_answer_chance)
                {
                    answers.insert(0, 1);
                    once = Some(1);
                }
                Some(Deck {
                    answers,
                    once,
                    dealt: HashMap::new(),
                })
            }
        };
        Dealer {
            ask,
            builders,
            deck,
            used: HashSet::new(),
            right: HashSet::new(),
        }
    }

    /// How many different right answers it can deal, for a bare-number
    /// rule; `None` for Equals, which has plenty.
    pub fn distinct_correct(&self) -> Option<usize> {
        self.deck.as_ref().map(|d| d.answers.len())
    }

    /// For a board that needs `needed` right cells: when a Factors deck
    /// has fewer distinct answers, 1 joins it (once), so a target with few
    /// factors fills the minimum without repeating one.
    pub fn stretch_to(&mut self, needed: usize) {
        if let (Rule::FactorsOf(_), Some(deck)) = (self.ask.rule, self.deck.as_mut())
            && deck.answers.len() < needed
            && !deck.answers.contains(&1)
        {
            deck.answers.push(1);
            deck.once = Some(1);
        }
    }

    /// Notes a value already on the board, so the dealer avoids repeating
    /// it where it can.
    pub fn seen(&mut self, v: &Value) {
        if let (Some(deck), Value::Num(x)) = (self.deck.as_mut(), v) {
            *deck.dealt.entry(*x).or_insert(0) += 1;
        }
        if self.ask.rule.fits(v) {
            self.right.insert(v.label());
        }
        self.used.insert(v.label());
    }

    /// Whether `v`, already on the board, may be dealt again: a plain
    /// right × or ÷ fact (`2×5`, not `(2×3)+4`) once the board shows
    /// `operations.variety` different right answers.
    fn may_repeat(&self, v: &Value) -> bool {
        let Rule::Using(op @ (Op::Mul | Op::Div), _) = *self.ask.rule else {
            return false;
        };
        let Value::Expr(e) = v else {
            return false;
        };
        let enough = self.right.len() >= self.ask.tuning.operations.variety as usize;
        enough && self.ask.rule.fits(v) && ops::adjusted(e, op).is_none()
    }

    /// The next cell: a right answer if `correct`, else a tempting wrong
    /// one.
    pub fn cell<R: Rng + ?Sized>(&mut self, correct: bool, rng: &mut R) -> Value {
        let dealt = if correct {
            self.deck.as_mut().and_then(|d| d.deal(rng)).map(Value::Num)
        } else {
            None
        };
        let v = dealt.unwrap_or_else(|| {
            let mut v = self.build(correct, rng);
            for _ in 1..FRESH_TRIES {
                if !self.used.contains(&v.label()) || self.may_repeat(&v) {
                    break;
                }
                v = self.build(correct, rng);
            }
            v
        });
        debug_assert_eq!(self.ask.rule.fits(&v), correct, "{v:?}");
        self.seen(&v);
        v
    }

    /// One cell from the recipe's builders, or a plain fallback if none
    /// can make one.
    fn build<R: Rng + ?Sized>(&self, correct: bool, rng: &mut R) -> Value {
        weighted_order(&self.builders, rng)
            .into_iter()
            .find_map(|b| {
                if correct {
                    b.correct(&self.ask, rng)
                } else {
                    b.distractor(&self.ask, rng)
                }
            })
            .unwrap_or_else(|| self.fallback(correct))
    }

    /// A plain cell for when no builder of the recipe has one.
    fn fallback(&self, correct: bool) -> Value {
        match (*self.ask.rule, correct) {
            (Rule::Equals(t), true) if t >= 2 => Value::Expr(Expr::pair(t - 1, Op::Add, 1)),
            (Rule::Equals(t), true) => Value::Expr(Expr::pair(t + 1, Op::Sub, 1)),
            (Rule::Equals(t), false) => Value::Expr(Expr::pair(t, Op::Add, 1)),
            (Rule::MultiplesOf(n), true) => Value::Num(n),
            (Rule::MultiplesOf(n), false) => Value::Num(n + 1),
            (Rule::FactorsOf(_), true) => Value::Num(1),
            (Rule::FactorsOf(t), false) => Value::Num(t + 1),
            (Rule::Primes, true) => Value::Num(2),
            (Rule::Primes, false) => Value::Num(1),
            (Rule::Using(op, t), _) => Value::Expr(ops::fallback(op, t, correct)),
        }
    }
}

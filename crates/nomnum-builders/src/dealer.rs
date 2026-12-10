//! The dealer: fills a board's cells one at a time from the level's
//! recipe.

use std::collections::{HashMap, HashSet};

use nomnum_tuning::{MAX_TABLE, Tuning};
use rand::seq::IndexedRandom;
use rand::{Rng, RngExt};

use crate::expr::{Expr, Op};
use crate::{Ask, Builder, Rule, Value, numbers, ops, order, tables, weighted_order};

/// Tries for a label not already on the board before one repeats.
const FRESH_TRIES: usize = 8;

/// The most times one wrong label shows on an Order or Tables board,
/// while the builders have another under it.
const WRONG_CAP: usize = 2;

/// Deals the cells of one board for a rule and level. Each cell asks a
/// builder drawn by the recipe's weights; when that builder can't reach
/// the target, the recipe's others are tried, heaviest first at random.
///
/// Bare-number right answers come from a deck: every distinct one is
/// dealt before any repeats, so a Factors board shows 2, 3, 4, 6, 8, 9,
/// 12 and 18 for 36, not 2, 3, 2, 6, 3. Labels already on the board are
/// avoided where there is a choice, except a plain × or ÷ fact once the
/// board shows `operations.variety` different right answers (and then no
/// label more than `ceil(right cells ÷ variety)` times): some level-1
/// targets have a single plain fact (4, 9, 25 each) and none has more
/// than three, so avoiding every repeat would fill the rest of the board
/// with two-step cells (`(2×3)+4`), which are meant to be the lighter
/// part of it. Until the board shows that many, a repeat is the last
/// resort: the dealer looks through every right answer the recipe's
/// builders can write for a label not yet shown. An Order board does the
/// same, and lets no label repeat while one not yet shown is left: its
/// targets are drawn with five different right cells or more, so it
/// always shows five, and no label more than the cap. Its wrong cells
/// repeat no label more than twice ([`WRONG_CAP`]): when the builds land
/// on one shown that often, the dealer looks through every wrong cell
/// the recipe's builders make for one shown less, the least shown if
/// none is under the cap, so a small target whose slips are few still
/// fills its board. A Tables board caps its wrong labels the same way:
/// the 1 times table has twelve wrong numbers (13 to 24) for some
/// eighteen wrong cells, and its near misses are 13 and 14 alone, so
/// without the cap they would fill the board.
pub struct Dealer<'a> {
    ask: Ask<'a>,
    builders: Vec<(Builder, u32)>,
    deck: Option<Deck>,
    used: HashSet<String>,
    /// The different right answers on the board.
    right: HashSet<String>,
    /// How often each right label is on the board.
    right_counts: HashMap<String, usize>,
    /// How often each wrong label is on the board.
    wrong_counts: HashMap<String, usize>,
    /// How many right cells the board has, once known (`plan`).
    right_cells: Option<usize>,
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
            Rule::Equals(_) | Rule::Using(..) | Rule::Order(_) => None,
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
            right_counts: HashMap::new(),
            wrong_counts: HashMap::new(),
            right_cells: None,
        }
    }

    /// Tells the dealer how many right cells the board will have, so it
    /// can cap how often one label repeats.
    pub fn plan(&mut self, right_cells: usize) {
        self.right_cells = Some(right_cells);
    }

    /// The most times one right label may be on the board, if the board's
    /// right cells are known: `ceil(right cells ÷ variety)`.
    fn cap(&self) -> Option<usize> {
        let variety = (self.ask.tuning.operations.variety as usize).max(1);
        self.right_cells.map(|n| n.div_ceil(variety).max(1))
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
            *self.right_counts.entry(v.label()).or_insert(0) += 1;
        } else {
            *self.wrong_counts.entry(v.label()).or_insert(0) += 1;
        }
        self.used.insert(v.label());
    }

    /// Whether `v`, already on the board, may be dealt again: a plain
    /// right × or ÷ fact (`2×5`, not `(2×3)+4`) once the board shows
    /// `operations.variety` different right answers, and not yet as often
    /// as the cap allows.
    fn may_repeat(&self, v: &Value) -> bool {
        let Rule::Using(op @ (Op::Mul | Op::Div), _) = *self.ask.rule else {
            return false;
        };
        let Value::Expr(e) = v else {
            return false;
        };
        let enough = self.right.len() >= self.ask.tuning.operations.variety as usize;
        let room = self.cap().is_none_or(|cap| self.count(&v.label()) < cap);
        enough && room && self.ask.rule.fits(v) && ops::adjusted(e, op).is_none()
    }

    fn count(&self, label: &str) -> usize {
        self.right_counts.get(label).copied().unwrap_or(0)
    }

    /// A right answer for a × or ÷ board, or an Order board, that is not
    /// on it yet, from any of the recipe's builders tried in weighted
    /// order (every answer a builder can write, so a target with few is
    /// not missed by chance); failing that, one under the cap. `None` if
    /// there is none.
    fn another_right<R: Rng + ?Sized>(&self, rng: &mut R) -> Option<Value> {
        let (level, tuning) = (self.ask.level, self.ask.tuning);
        let candidates: Box<dyn Fn(Builder) -> Vec<Expr>> = match *self.ask.rule {
            Rule::Using(op @ (Op::Mul | Op::Div), t) => {
                let ctx = ops::Ctx::new(op, level, tuning);
                Box::new(move |b| ops::right_candidates(b, t, &ctx))
            }
            Rule::Order(t) => {
                let ctx = order::Ctx::new(level, tuning);
                Box::new(move |b| order::right_candidates(b, t, &ctx))
            }
            _ => return None,
        };
        let order = weighted_order(&self.builders, rng);
        let all: Vec<Vec<Expr>> = order.iter().map(|b| candidates(*b)).collect();
        let pick = |ok: &dyn Fn(&Expr) -> bool, rng: &mut R| {
            all.iter().find_map(|list| {
                let fit: Vec<&Expr> = list.iter().filter(|e| ok(e)).collect();
                fit.choose(rng).map(|e| Value::Expr((*e).clone()))
            })
        };
        pick(&|e| !self.used.contains(&e.label()), rng).or_else(|| {
            let cap = self.cap()?;
            pick(&|e| self.count(&e.label()) < cap, rng)
        })
    }

    fn wrong_count(&self, label: &str) -> usize {
        self.wrong_counts.get(label).copied().unwrap_or(0)
    }

    /// A wrong cell for an Order or Tables board shown fewer than
    /// [`WRONG_CAP`] times, not yet shown if there is one, from any of
    /// the recipe's builders in weighted order (an Order builder's slips
    /// in weighted order too); failing that, the least shown. `None` on
    /// any other board, or if the builders have no wrong cell at all.
    fn another_wrong<R: Rng + ?Sized>(&self, rng: &mut R) -> Option<Value> {
        let lists: Vec<Vec<Value>> = match *self.ask.rule {
            Rule::Order(t) => {
                let ctx = order::Ctx::new(self.ask.level, self.ask.tuning);
                weighted_order(&self.builders, rng)
                    .into_iter()
                    .flat_map(|b| order::wrong_candidates(b, t, &ctx, rng))
                    .map(|list| list.into_iter().map(Value::Expr).collect())
                    .collect()
            }
            Rule::Table(n) => weighted_order(&self.builders, rng)
                .into_iter()
                .map(|b| tables::misses(b, n).into_iter().map(Value::Num).collect())
                .collect(),
            _ => return None,
        };
        let shown = |v: &Value| self.wrong_count(&v.label());
        let pick = |under: usize, rng: &mut R| {
            lists.iter().find_map(|list| {
                let fit: Vec<&Value> = list.iter().filter(|v| shown(v) < under).collect();
                fit.choose(rng).map(|v| (*v).clone())
            })
        };
        let least = lists.iter().flatten().map(shown).min()?;
        pick(1, rng)
            .or_else(|| pick(WRONG_CAP, rng))
            .or_else(|| pick(least + 1, rng))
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
            if correct && self.used.contains(&v.label()) && !self.may_repeat(&v) {
                v = self.another_right(rng).unwrap_or(v);
            }
            let capped = matches!(self.ask.rule, Rule::Order(_) | Rule::Table(_));
            if !correct && capped && self.wrong_count(&v.label()) >= WRONG_CAP {
                v = self.another_wrong(rng).unwrap_or(v);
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
            (Rule::Table(n), true) => Value::Num(n),
            (Rule::Table(n), false) => Value::Num(n * (MAX_TABLE + 1)),
            (Rule::Using(op, t), _) => Value::Expr(ops::fallback(op, t, correct)),
            (Rule::Order(t), _) => Value::Expr(order::fallback(t, correct)),
        }
    }
}

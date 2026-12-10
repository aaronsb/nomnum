//! Problem builders for nomnum: given a rule, they compute cells that fit
//! it and tempting ones that don't.
//!
//! Pure code: no terminal, no game state. A [`Builder`] takes a target, a
//! difficulty tier and a random stream, and returns a right answer for
//! the target, or a wrong one built to tempt (an operand off by one, a
//! swapped operator, a carry slip, doubling where the label halves). Every
//! label is checked by evaluation before it is returned.
//!
//! Which builders a level uses, and how often, is data: the recipes in
//! `nomnum-tuning`. A [`Dealer`] reads the level's recipe and fills a
//! board's cells one at a time, falling back to another builder of the
//! recipe when one can't reach the target.
//!
//! Equals cells are [`Expr`] trees, and so are the cells of the
//! operation modes (Addition, Subtraction, Multiplication, Division),
//! each with one operation only, and of Order, which mixes them so the
//! order they are worked in matters. Multiples, Factors, Primes and
//! Tables cells stay bare numbers, since an expression would give the
//! answer away.

mod dealer;
mod equals;
mod expr;
mod gate;
mod numbers;
mod ops;
mod order;
mod tables;
#[cfg(test)]
mod tests;

use nomnum_tuning::{Recipes, RuleKind, Stage, Tuning};
use rand::{Rng, RngExt};

pub use dealer::Dealer;
pub use equals::equals_target;
pub use expr::{Expr, MAX_LABEL, Op};
pub use gate::{GateProblem, LADDER_STEPS, gate_problem};
pub use ops::{kind_op, operation_target};
pub use order::order_target;

/// The PRIMES badge as text: P, as the board draws it in pixels.
pub const PRIME_BADGE: char = 'P';

/// A level's rule: what a cell must be to be eaten.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    MultiplesOf(u32),
    FactorsOf(u32),
    Primes,
    Equals(i64),
    /// An operation mode: expressions worth the target that use the one
    /// operation, `7+5` for ADD TO MAKE 12.
    Using(Op, i64),
    /// Order of operations: expressions worth the target worked in order,
    /// `2+3×4` and `(5+2)×2` for MAKE 14.
    Order(i64),
    /// Tables: the products of the n times table, n×1 to n×12, `42` for
    /// THE 6 TIMES TABLE; a multiple past ×12, `78`, is not one.
    Table(u32),
}

impl Rule {
    /// The rule line shown above the board, e.g. "MULTIPLES OF 7",
    /// "TAKE AWAY TO MAKE 7" or "THE 6 TIMES TABLE".
    pub fn title(&self) -> String {
        match self {
            Rule::MultiplesOf(n) => format!("MULTIPLES OF {n}"),
            Rule::FactorsOf(t) => format!("FACTORS OF {t}"),
            Rule::Primes => "PRIMES".to_string(),
            Rule::Equals(t) => format!("EQUALS {t}"),
            Rule::Using(op, t) => format!("{} TO MAKE {t}", op_verb(*op)),
            Rule::Order(t) => format!("MAKE {t}"),
            Rule::Table(n) => format!("THE {n} TIMES TABLE"),
        }
    }

    /// The rule's badge, as text: "×7", "÷36", "=12", and "P" for
    /// PRIMES, whose badge on a board is a P drawn in pixels; an
    /// operation mode's is its sign and target, "+12" or "−7", and
    /// Order's, which asks for any sign, "=14" as in Equals; a times
    /// table's is "×6", as its multiples' is.
    pub fn badge(&self) -> String {
        match self {
            Rule::MultiplesOf(n) | Rule::Table(n) => format!("×{n}"),
            Rule::FactorsOf(t) => format!("÷{t}"),
            Rule::Primes => PRIME_BADGE.to_string(),
            Rule::Equals(t) | Rule::Order(t) => format!("={t}"),
            Rule::Using(op, t) => format!("{}{t}", op.symbol()),
        }
    }

    /// The kind of rule it is.
    pub fn kind(&self) -> RuleKind {
        match self {
            Rule::MultiplesOf(_) => RuleKind::Multiples,
            Rule::FactorsOf(_) => RuleKind::Factors,
            Rule::Primes => RuleKind::Primes,
            Rule::Equals(_) => RuleKind::Equals,
            Rule::Using(op, _) => ops::op_kind(*op),
            Rule::Order(_) => RuleKind::Order,
            Rule::Table(_) => RuleKind::Tables,
        }
    }

    /// Whether `v` fits the rule. An operation mode's or Order's cell
    /// fits by its value, as an Equals cell does; the builders give it
    /// its shape.
    pub fn fits(&self, v: &Value) -> bool {
        match (self, v) {
            (Rule::MultiplesOf(n), Value::Num(x)) => *x > 0 && x % n == 0,
            (Rule::FactorsOf(t), Value::Num(x)) => *x > 0 && t % x == 0,
            (Rule::Primes, Value::Num(x)) => is_prime(*x),
            (Rule::Table(n), Value::Num(x)) => tables::contains(*n, *x),
            (Rule::Equals(t) | Rule::Using(_, t) | Rule::Order(t), Value::Expr(e)) => {
                e.eval() == Some(*t)
            }
            _ => false,
        }
    }

    /// Why `v` does not fit the rule, in a sentence or two. Order walks
    /// the order the cell is worked in: "Multiply first: 3×4 = 12, then
    /// 2+12 = 14, not 20." Tables names the table the number is in, or
    /// the product it misses: "56 is 7×8, not in the 6 times table."
    pub fn explain(&self, v: &Value) -> String {
        match (self, v) {
            (Rule::MultiplesOf(n), Value::Num(x)) => {
                let k = x / n;
                format!(
                    "{x} is not a multiple of {n}: {n}×{k} = {} and {n}×{} = {}.",
                    n * k,
                    k + 1,
                    n * (k + 1)
                )
            }
            (Rule::FactorsOf(t), Value::Num(x)) if x > t => {
                format!("{x} is not a factor of {t}: a factor of {t} can't be bigger than {t}.")
            }
            (Rule::FactorsOf(t), Value::Num(x)) if *x > 0 => {
                format!(
                    "{x} is not a factor of {t}: {t} ÷ {x} = {} remainder {}.",
                    t / x,
                    t % x
                )
            }
            (Rule::Primes, Value::Num(1)) => {
                "1 is not prime: a prime has exactly two factors, 1 and itself.".to_string()
            }
            (Rule::Primes, Value::Num(x)) if *x > 1 => {
                let p = smallest_factor(*x);
                format!("{x} is not prime: {x} = {p}×{}.", x / p)
            }
            (Rule::Table(n), Value::Num(x)) if !self.fits(v) => tables::explain(*n, *x),
            (Rule::Equals(t) | Rule::Using(_, t), Value::Expr(e))
                if e.eval().is_some_and(|r| r != *t) =>
            {
                equals::explain(*t, e)
            }
            (Rule::Order(t), Value::Expr(e)) if e.eval().is_some_and(|r| r != *t) => {
                order::explain(*t, e)
            }
            _ => format!(
                "{} does not fit {}.",
                v.label(),
                self.title().to_lowercase()
            ),
        }
    }

    /// Why `v` fits the rule, in one line, the counterpart of
    /// [`Rule::explain`]: the long form first, then shorter ones for a
    /// narrow line. "24 = 3×8, a multiple of 3" or "24 = 3×8"; "42 =
    /// 6×7, in the 6 times table" or "42 = 6×7"; "9 is a
    /// factor of 36: 36÷9 = 4" or "36÷9 = 4"; "13 is prime: only 1 and 13
    /// divide it" or "13 is prime"; an expression worked step by step,
    /// "3×(17−4) = 3×13 = 39", or straight to its value, "3×(17−4) = 39".
    /// Empty if `v` does not fit.
    pub fn why_right(&self, v: &Value) -> Vec<String> {
        match (self, v) {
            (Rule::MultiplesOf(n), Value::Num(x)) if self.fits(v) => {
                let times = format!("{x} = {n}×{}", x / n);
                vec![format!("{times}, a multiple of {n}"), times]
            }
            (Rule::FactorsOf(t), Value::Num(x)) if self.fits(v) => {
                let share = format!("{t}÷{x} = {}", t / x);
                vec![format!("{x} is a factor of {t}: {share}"), share]
            }
            (Rule::Table(n), Value::Num(x)) if self.fits(v) => tables::why_right(*n, *x),
            (Rule::Primes, Value::Num(x)) if self.fits(v) => {
                let prime = format!("{x} is prime");
                vec![format!("{prime}: only 1 and {x} divide it"), prime]
            }
            (Rule::Equals(_) | Rule::Using(..) | Rule::Order(_), Value::Expr(e))
                if self.fits(v) =>
            {
                equals::why_right(e)
            }
            _ => Vec::new(),
        }
    }

    /// The recipe stages for this rule's mode.
    fn stages<'a>(&self, tuning: &'a Tuning) -> &'a [Stage] {
        let r = &tuning.recipes;
        match self {
            Rule::MultiplesOf(_) => &r.multiples,
            Rule::FactorsOf(_) => &r.factors,
            Rule::Primes => &r.primes,
            Rule::Equals(_) => &r.equals,
            Rule::Using(op, _) => ops::stages(*op, tuning),
            Rule::Order(_) => &r.order,
            Rule::Table(_) => &r.tables,
        }
    }

    /// The recipe stage in force at `level`.
    pub fn stage<'a>(&self, level: u32, tuning: &'a Tuning) -> Option<&'a Stage> {
        Recipes::stage(self.stages(tuning), level)
    }
}

/// What a cell holds, behind its label.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    Num(u32),
    Expr(Expr),
}

impl Value {
    /// The text a cell shows: "21", "7+5", "½ of 48".
    pub fn label(&self) -> String {
        match self {
            Value::Num(n) => n.to_string(),
            Value::Expr(e) => e.label(),
        }
    }
}

/// What a builder is asked to build for.
#[derive(Clone, Copy, Debug)]
pub struct Ask<'a> {
    pub rule: &'a Rule,
    /// The level, 1-based: bare-number ranges grow with it.
    pub level: u32,
    /// The recipe's difficulty tier, from 1.
    pub tier: u8,
    pub tuning: &'a Tuning,
}

/// One way of making cells. In Equals a builder makes right answers and
/// wrong ones of its own shape; in the bare-number modes it is a kind of
/// tempting wrong answer, and right answers come from the rule alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Builder {
    /// `16+8`: one part lands on a ten.
    MakeTen,
    /// `12+12`, `11+13`.
    NearDoubles,
    /// `30−6`: down from a round number.
    SubtractTo,
    /// `19+5`, `33−9`, `29−5`: a number next to a ten.
    Compensation,
    /// `4×6`.
    TimesFact,
    /// `72÷3`.
    DivisionFact,
    /// `10+10+4`, `30−8+2`.
    ThreeTerms,
    /// `5×4+4`.
    MultiplyAdd,
    /// `(2+4)×4`.
    Brackets,
    /// `5²−1`, `½ of 48`.
    SquaresHalves,
    /// Multiples: just off a multiple, 27 by 28 or 44 by 42.
    MultipleNear,
    /// Multiples: in another times table, 48 for 7.
    MultipleOtherTable,
    /// Multiples: anything in range.
    MultipleAny,
    /// Factors: a factor of a nearby number, 8 (of 32) for 36.
    FactorOfNeighbour,
    /// Factors: a multiple of a real factor, 24 for 36.
    FactorMultiple,
    /// Factors: anything below the target.
    FactorAny,
    /// Primes: an odd composite, 21, 27, 51, 91.
    PrimeOddComposite,
    /// Primes: the square of a prime, 49.
    PrimeSquare,
    /// Primes: an even number above 2.
    PrimeEven,
    /// Primes: 1.
    PrimeOne,
    /// Addition: two numbers from 2 to 10, `7+5`.
    AddFacts,
    /// Addition: two digits and one, `34+7`, crossing a ten or not.
    AddOnes,
    /// Addition: two digits and two, `47+38`, carrying or not.
    AddTens,
    /// Subtraction: within 20, `13−5`.
    SubFacts,
    /// Subtraction: two digits take away one, `43−7`, borrowing or not.
    SubOnes,
    /// Subtraction: two digits take away two, `72−38`, borrowing or not.
    SubTens,
    /// Multiplication: a table of the level times 2 up, `4×6`.
    TimesTable,
    /// Multiplication: two digits times one, `13×4`.
    TimesBig,
    /// Division: a table fact turned round, `42÷7`.
    DivideTable,
    /// Division: a two-digit answer, `84÷4`.
    DivideBig,
    /// Multiplication: a table fact, then a little added or taken away,
    /// `(2×3)+4`, `(3×4)−2`.
    TimesAdjust,
    /// Division: a table fact turned round, then a little added or taken
    /// away, `(30÷5)+4`, `(12÷3)−2`.
    DivideAdjust,
    /// Order: two signs, × or ÷ after + or −, no brackets, `2+3×4`.
    TimesFirst,
    /// Order: two signs and brackets that change the value, `(2+3)×4`.
    BracketsFirst,
    /// Order: three signs, with brackets or without, `2+3×4−5`.
    ThreeSteps,
    /// Tables: a product one or two off, 43 for 6×7 = 42.
    TableNear,
    /// Tables: a product of a table next door, 56 = 7×8 for the 6s.
    TableNeighbour,
    /// Tables: a product past ×12, 78 = 6×13; for the 1s, 13 to 24.
    TablePast,
    /// Tables: a number that looks like a product, its digits turned
    /// round (65 for 56) or its tens moved (32 for 42).
    TableLookalike,
}

impl Builder {
    pub const ALL: [Builder; 39] = [
        Builder::MakeTen,
        Builder::NearDoubles,
        Builder::SubtractTo,
        Builder::Compensation,
        Builder::TimesFact,
        Builder::DivisionFact,
        Builder::ThreeTerms,
        Builder::MultiplyAdd,
        Builder::Brackets,
        Builder::SquaresHalves,
        Builder::MultipleNear,
        Builder::MultipleOtherTable,
        Builder::MultipleAny,
        Builder::FactorOfNeighbour,
        Builder::FactorMultiple,
        Builder::FactorAny,
        Builder::PrimeOddComposite,
        Builder::PrimeSquare,
        Builder::PrimeEven,
        Builder::PrimeOne,
        Builder::AddFacts,
        Builder::AddOnes,
        Builder::AddTens,
        Builder::SubFacts,
        Builder::SubOnes,
        Builder::SubTens,
        Builder::TimesTable,
        Builder::TimesBig,
        Builder::DivideTable,
        Builder::DivideBig,
        Builder::TimesAdjust,
        Builder::DivideAdjust,
        Builder::TimesFirst,
        Builder::BracketsFirst,
        Builder::ThreeSteps,
        Builder::TableNear,
        Builder::TableNeighbour,
        Builder::TablePast,
        Builder::TableLookalike,
    ];

    /// The name recipes use.
    pub fn name(self) -> &'static str {
        match self {
            Builder::MakeTen => "make_ten",
            Builder::NearDoubles => "near_doubles",
            Builder::SubtractTo => "subtract_to",
            Builder::Compensation => "compensation",
            Builder::TimesFact => "times_fact",
            Builder::DivisionFact => "division_fact",
            Builder::ThreeTerms => "three_terms",
            Builder::MultiplyAdd => "multiply_add",
            Builder::Brackets => "brackets",
            Builder::SquaresHalves => "squares_halves",
            Builder::MultipleNear => "multiple_near",
            Builder::MultipleOtherTable => "multiple_other_table",
            Builder::MultipleAny => "multiple_any",
            Builder::FactorOfNeighbour => "factor_of_neighbour",
            Builder::FactorMultiple => "factor_multiple",
            Builder::FactorAny => "factor_any",
            Builder::PrimeOddComposite => "prime_odd_composite",
            Builder::PrimeSquare => "prime_square",
            Builder::PrimeEven => "prime_even",
            Builder::PrimeOne => "prime_one",
            Builder::AddFacts => "add_facts",
            Builder::AddOnes => "add_ones",
            Builder::AddTens => "add_tens",
            Builder::SubFacts => "sub_facts",
            Builder::SubOnes => "sub_ones",
            Builder::SubTens => "sub_tens",
            Builder::TimesTable => "times_table",
            Builder::TimesBig => "times_big",
            Builder::DivideTable => "divide_table",
            Builder::DivideBig => "divide_big",
            Builder::TimesAdjust => "times_adjust",
            Builder::DivideAdjust => "divide_adjust",
            Builder::TimesFirst => "times_first",
            Builder::BracketsFirst => "brackets_first",
            Builder::ThreeSteps => "three_steps",
            Builder::TableNear => "table_near",
            Builder::TableNeighbour => "table_neighbour",
            Builder::TablePast => "table_past",
            Builder::TableLookalike => "table_lookalike",
        }
    }

    pub fn from_name(name: &str) -> Option<Builder> {
        Builder::ALL.into_iter().find(|b| b.name() == name)
    }

    /// Whether it makes Equals expressions.
    pub fn is_equals(self) -> bool {
        equals::FORMS.iter().any(|(b, _)| *b == self)
    }

    /// The operation it uses in an operation mode, if it serves one: its
    /// own (`add_facts`, `times_table`) or, for the Equals builders that
    /// make one operation only, that one.
    pub fn op(self) -> Option<Op> {
        ops::op_of(self)
    }

    /// Whether it makes Order cells, which mix operations.
    pub fn is_order(self) -> bool {
        order::serves(self)
    }

    /// Whether it makes Tables cells, near misses of a times table.
    pub fn is_table(self) -> bool {
        tables::serves(self)
    }

    /// Whether it makes expressions of some mode, not bare numbers.
    fn makes_expressions(self) -> bool {
        self.is_equals() || self.op().is_some() || self.is_order()
    }

    /// A right answer for the rule, or `None` if this builder can't reach
    /// the target (or doesn't serve the rule's mode).
    pub fn correct<R: Rng + ?Sized>(self, ask: &Ask, rng: &mut R) -> Option<Value> {
        let v = match *ask.rule {
            Rule::Equals(t) if self.is_equals() => {
                Value::Expr(equals::build(self, t, ask.tier, ask.tuning, rng)?.0)
            }
            Rule::Equals(_) => return None,
            Rule::Using(op, t) => {
                let ctx = ops::Ctx::new(op, ask.level, ask.tuning);
                Value::Expr(ops::build(self, t, &ctx, rng)?.0)
            }
            Rule::Order(t) => {
                let ctx = order::Ctx::new(ask.level, ask.tuning);
                Value::Expr(order::build(self, t, &ctx, rng)?)
            }
            _ if self.makes_expressions() => return None,
            _ => Value::Num(numbers::right(ask, rng)?),
        };
        Some(v).filter(|v| ask.rule.fits(v))
    }

    /// A wrong answer of this builder's kind, built to tempt, or `None`
    /// if it has none for the target.
    pub fn distractor<R: Rng + ?Sized>(self, ask: &Ask, rng: &mut R) -> Option<Value> {
        let v = match *ask.rule {
            Rule::Equals(t) if self.is_equals() => {
                Value::Expr(equals::distractor(self, t, ask.tier, ask.tuning, rng)?)
            }
            Rule::Equals(_) => return None,
            Rule::Using(op, t) => {
                let ctx = ops::Ctx::new(op, ask.level, ask.tuning);
                Value::Expr(ops::distractor(self, t, &ctx, rng)?)
            }
            Rule::Order(t) => {
                let ctx = order::Ctx::new(ask.level, ask.tuning);
                Value::Expr(order::distractor(self, t, &ctx, rng)?)
            }
            _ if self.makes_expressions() => return None,
            _ => Value::Num(numbers::wrong(self, ask, rng)?),
        };
        Some(v).filter(|v| !ask.rule.fits(v) && v.label().chars().count() <= MAX_LABEL)
    }
}

/// What an operation mode's rule line asks: "ADD", "TAKE AWAY",
/// "MULTIPLY" or "DIVIDE" (to make the target).
pub fn op_verb(op: Op) -> &'static str {
    match op {
        Op::Add => "ADD",
        Op::Sub => "TAKE AWAY",
        Op::Mul => "MULTIPLY",
        Op::Div => "DIVIDE",
    }
}

/// Draws one of `items` in proportion to its weight; `None` if every
/// weight is 0.
pub fn pick_weighted<T: Copy, R: Rng + ?Sized>(items: &[(T, u32)], rng: &mut R) -> Option<T> {
    let total: u64 = items.iter().map(|(_, w)| u64::from(*w)).sum();
    if total == 0 {
        return None;
    }
    let mut roll = rng.random_range(0..total);
    for (item, w) in items {
        let w = u64::from(*w);
        if roll < w {
            return Some(*item);
        }
        roll -= w;
    }
    None
}

/// `items` in a random order where heavier ones tend to come first: each
/// place is drawn by weight from those left. Weight-0 items come last.
pub(crate) fn weighted_order<T: Copy + PartialEq, R: Rng + ?Sized>(
    items: &[(T, u32)],
    rng: &mut R,
) -> Vec<T> {
    let mut left: Vec<(T, u32)> = items.to_vec();
    let mut out = Vec::with_capacity(left.len());
    while let Some(item) = pick_weighted(&left, rng) {
        out.push(item);
        left.retain(|(i, _)| *i != item);
    }
    out.extend(left.into_iter().map(|(i, _)| i));
    out
}

pub fn is_prime(n: u32) -> bool {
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

/// Every divisor of `n`, smallest first.
pub fn divisors(n: u32) -> Vec<u32> {
    (1..=n).filter(|d| n.is_multiple_of(*d)).collect()
}

//! Expressions: a small tree with one evaluator and one formatter.
//!
//! Evaluation is exact whole-number arithmetic: no floats, no negative
//! intermediate results, ÷ and ½ only when they come out even. The label
//! uses `− × ÷ ² ½` and brackets only where precedence needs them, or
//! where a builder asks to keep them with [`Expr::group`]: `(2×3)+4`.

use std::fmt;

/// The widest label a board cell can show, in columns.
pub const MAX_LABEL: usize = 9;

/// An arithmetic operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    pub const ALL: [Op; 4] = [Op::Add, Op::Sub, Op::Mul, Op::Div];

    pub fn symbol(self) -> char {
        match self {
            Op::Add => '+',
            Op::Sub => '−',
            Op::Mul => '×',
            Op::Div => '÷',
        }
    }

    /// The whole-number result, or `None` if it would be negative, the
    /// division is not exact, or it overflows.
    pub fn apply(self, a: i64, b: i64) -> Option<i64> {
        match self {
            Op::Add => a.checked_add(b),
            Op::Sub => (a >= b).then_some(a - b),
            Op::Mul => a.checked_mul(b),
            Op::Div => (b != 0 && a % b == 0).then(|| a / b),
        }
    }

    /// Binding strength: × and ÷ bind tighter than + and −.
    fn precedence(self) -> u8 {
        match self {
            Op::Add | Op::Sub => 1,
            Op::Mul | Op::Div => 2,
        }
    }
}

/// An expression as a tree.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Expr {
    /// A whole number, never negative.
    Num(i64),
    /// `a ○ b`.
    Bin(Op, Box<Expr>, Box<Expr>),
    /// `a²`.
    Square(Box<Expr>),
    /// `½ of a`.
    Half(Box<Expr>),
    /// `(a)`: brackets kept for reading, even where precedence does not
    /// need them, as in `(2×3)+4`. Worth what `a` is worth.
    Group(Box<Expr>),
}

impl Expr {
    pub fn num(n: i64) -> Expr {
        Expr::Num(n)
    }

    pub fn bin(op: Op, a: Expr, b: Expr) -> Expr {
        Expr::Bin(op, Box::new(a), Box::new(b))
    }

    /// `a ○ b` over two numbers.
    pub fn pair(a: i64, op: Op, b: i64) -> Expr {
        Expr::bin(op, Expr::Num(a), Expr::Num(b))
    }

    pub fn square(a: Expr) -> Expr {
        Expr::Square(Box::new(a))
    }

    pub fn half(a: Expr) -> Expr {
        Expr::Half(Box::new(a))
    }

    /// `a` in brackets that its label always shows.
    pub fn group(a: Expr) -> Expr {
        Expr::Group(Box::new(a))
    }

    /// The exact value, or `None` if any step is negative, inexact or
    /// overflows.
    pub fn eval(&self) -> Option<i64> {
        match self {
            Expr::Num(n) => (*n >= 0).then_some(*n),
            Expr::Bin(op, a, b) => op.apply(a.eval()?, b.eval()?),
            Expr::Square(a) => {
                let a = a.eval()?;
                a.checked_mul(a)
            }
            Expr::Half(a) => {
                let a = a.eval()?;
                (a % 2 == 0).then_some(a / 2)
            }
            Expr::Group(a) => a.eval(),
        }
    }

    /// How a person works it out: the expression, then each line after
    /// working every innermost part at once (a sign between two numbers,
    /// a square or a half of a number), down to the number it is worth:
    /// `3×(17−4)`, `3×13`, `39`. Empty if it has no value.
    pub fn steps(&self) -> Vec<Expr> {
        /// Works every part whose operands are all numbers; `None` if one
        /// has no value.
        fn work(e: &Expr) -> Option<Expr> {
            let num = |e: &Expr| matches!(e, Expr::Num(_));
            Some(match e {
                Expr::Num(n) => Expr::Num(*n),
                Expr::Bin(_, a, b) if num(a) && num(b) => Expr::Num(e.eval()?),
                Expr::Square(a) | Expr::Half(a) if num(a) => Expr::Num(e.eval()?),
                Expr::Bin(op, a, b) => Expr::bin(*op, work(a)?, work(b)?),
                Expr::Square(a) => Expr::square(work(a)?),
                Expr::Half(a) => Expr::half(work(a)?),
                // Brackets drop once what they hold is a number; a group
                // around a number never reduces, so it must not recurse.
                Expr::Group(a) => match work(a)? {
                    n @ Expr::Num(_) => n,
                    inner => Expr::group(inner),
                },
            })
        }
        if self.eval().is_none() {
            return Vec::new();
        }
        let mut out = vec![self.clone()];
        while let Some(last) = out.last().filter(|e| !matches!(e, Expr::Num(_))) {
            match work(last) {
                Some(next) => out.push(next),
                None => return Vec::new(),
            }
        }
        out
    }

    /// The text a cell shows, e.g. `(2+4)×4`, `5²−1` or `½ of 48`.
    pub fn label(&self) -> String {
        self.to_string()
    }

    /// The label's width in columns.
    pub fn width(&self) -> usize {
        self.label().chars().count()
    }

    /// Every number in the tree, left to right.
    pub fn numbers(&self) -> Vec<i64> {
        let mut out = Vec::new();
        self.walk(&mut |e| {
            if let Expr::Num(n) = e {
                out.push(*n);
            }
        });
        out
    }

    /// Whether a person would write it this way: every number at least
    /// 1, no `×1` or `÷1`, squares of 2 or more, and a value that exists.
    pub fn tidy(&self) -> bool {
        let mut ok = self.eval().is_some();
        self.walk(&mut |e| match e {
            Expr::Num(n) => ok &= *n >= 1,
            Expr::Bin(Op::Mul, a, b) => ok &= **a != Expr::Num(1) && **b != Expr::Num(1),
            Expr::Bin(Op::Div, _, b) => ok &= **b != Expr::Num(1),
            Expr::Square(a) => ok &= a.eval().is_some_and(|v| v >= 2),
            _ => {}
        });
        ok
    }

    /// Calls `f` on every node, parents first.
    pub fn walk(&self, f: &mut impl FnMut(&Expr)) {
        f(self);
        match self {
            Expr::Num(_) => {}
            Expr::Bin(_, a, b) => {
                a.walk(f);
                b.walk(f);
            }
            Expr::Square(a) | Expr::Half(a) | Expr::Group(a) => a.walk(f),
        }
    }

    /// Every node, parents first; an index into this list is a path for
    /// [`Expr::replace`].
    pub(crate) fn nodes(&self) -> Vec<&Expr> {
        let mut out = vec![self];
        match self {
            Expr::Num(_) => {}
            Expr::Bin(_, a, b) => {
                out.extend(a.nodes());
                out.extend(b.nodes());
            }
            Expr::Square(a) | Expr::Half(a) | Expr::Group(a) => out.extend(a.nodes()),
        }
        out
    }

    /// A copy with node `index` (in [`Expr::nodes`] order) replaced by
    /// `with`.
    pub(crate) fn replace(&self, index: usize, with: &Expr) -> Expr {
        // Numbers nodes in the same order as `nodes`; once the target is
        // replaced its subtree is skipped, and every later node has a
        // higher number, so nothing else matches.
        fn go(e: &Expr, target: usize, next: &mut usize, with: &Expr) -> Expr {
            let here = *next;
            *next += 1;
            if here == target {
                return with.clone();
            }
            match e {
                Expr::Num(n) => Expr::Num(*n),
                Expr::Bin(op, a, b) => {
                    let a = go(a, target, next, with);
                    let b = go(b, target, next, with);
                    Expr::bin(*op, a, b)
                }
                Expr::Square(a) => Expr::square(go(a, target, next, with)),
                Expr::Half(a) => Expr::half(go(a, target, next, with)),
                Expr::Group(a) => Expr::group(go(a, target, next, with)),
            }
        }
        go(self, index, &mut 0, with)
    }

    /// How tightly the node holds together when written out: a number or
    /// a square or a group (already in brackets) needs none, `½ of`
    /// always does inside anything.
    fn precedence(&self) -> u8 {
        match self {
            Expr::Num(_) | Expr::Square(_) | Expr::Group(_) => 3,
            Expr::Bin(op, _, _) => op.precedence(),
            Expr::Half(_) => 0,
        }
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fn bracket(f: &mut fmt::Formatter<'_>, e: &Expr, wrap: bool) -> fmt::Result {
            if wrap {
                write!(f, "({e})")
            } else {
                write!(f, "{e}")
            }
        }
        match self {
            Expr::Num(n) => write!(f, "{n}"),
            Expr::Bin(op, a, b) => {
                let p = op.precedence();
                bracket(f, a, a.precedence() < p)?;
                write!(f, "{}", op.symbol())?;
                // On the right an equal binding needs brackets too,
                // 9−(4+2) and 24÷(2×3), except a run of + or of ×, which
                // reads the same either way: 2+2+3.
                let same_run =
                    matches!(**b, Expr::Bin(o, _, _) if o == *op && matches!(o, Op::Add | Op::Mul));
                bracket(
                    f,
                    b,
                    b.precedence() < p || (b.precedence() == p && !same_run),
                )
            }
            Expr::Square(a) => {
                bracket(f, a, !matches!(**a, Expr::Num(_)))?;
                write!(f, "²")
            }
            Expr::Half(a) => {
                write!(f, "½ of ")?;
                bracket(f, a, !matches!(**a, Expr::Num(_)))
            }
            Expr::Group(a) => write!(f, "({a})"),
        }
    }
}

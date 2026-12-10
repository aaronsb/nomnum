//! Reading a cell: its label or form lexed into signs, brackets and
//! number places, parsed the way it is read (in order, left to right, or
//! without brackets), filled with numbers and worked out.

use crate::expr::{Expr, Op};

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
pub(super) enum Tok {
    N,
    Sign(Op),
    Open,
    Close,
}

/// The tokens of a label (`2+3×4`) or pattern (`n+n×n`) and the numbers
/// of a label in order; `None` for anything else (`²`, `½ of`).
pub(super) fn lex(text: &str) -> Option<(Vec<Tok>, Vec<i64>)> {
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
pub(super) enum Shape {
    Slot(usize),
    Bin(Op, Box<Shape>, Box<Shape>),
    Group(Box<Shape>),
}

/// The tree `toks` read as `how` says; `None` if they don't parse.
pub(super) fn shape(toks: &[Tok], how: Reading) -> Option<Shape> {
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
pub(super) fn fill(s: &Shape, nums: &[i64]) -> Expr {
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
pub(super) fn worth(s: &Shape, nums: &[i64], times_max: Option<i64>) -> Option<i64> {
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

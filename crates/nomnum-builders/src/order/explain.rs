//! The Oops text for a wrong Order cell: the order it is worked in,
//! one step at a time.

use std::collections::HashSet;

use crate::expr::{Expr, Op};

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

//! Tables: THE n TIMES TABLE, its products n×1 to n×12, and the near
//! misses a player learning it trips on.

use std::cmp::Ordering;

use nomnum_tuning::MAX_TABLE;

use crate::Builder;

/// Whether `x` is in the `n` times table: n×1 to n×12.
pub(crate) fn contains(n: u32, x: u32) -> bool {
    n > 0 && x > 0 && x.is_multiple_of(n) && x / n <= MAX_TABLE
}

/// The table's products, n×1 to n×12, smallest first.
pub(crate) fn answers(n: u32) -> Vec<u32> {
    (1..=MAX_TABLE).map(|k| n * k).collect()
}

/// The largest wrong number a board of the `n` times table shows: two
/// products past the table (n×14), and for the small tables no less than
/// 24, so the 1 times table has its own wrong numbers, 13 to 24.
fn top(n: u32) -> u32 {
    (n * (MAX_TABLE + 2)).max(2 * MAX_TABLE)
}

/// Every wrong number of `b`'s kind for the `n` times table, each above
/// n and up to [`top`], none in the table; empty for a builder of
/// another mode.
pub(crate) fn misses(b: Builder, n: u32) -> Vec<u32> {
    let products = answers(n);
    let mut out: Vec<u32> = match b {
        // 43 for 6×7 = 42: a product one or two off.
        Builder::TableNear => products
            .iter()
            .flat_map(|p| [p + 1, p + 2, p.saturating_sub(1), p.saturating_sub(2)])
            .collect(),
        // 56 = 7×8 for the 6s: a product of a table next door.
        Builder::TableNeighbour => neighbours(n)
            .flat_map(|m| (2..=MAX_TABLE).map(move |k| m * k))
            .collect(),
        // 78 = 6×13: the next products past ×12; for the 1s, 13 to 24.
        Builder::TablePast => (MAX_TABLE + 1..)
            .map(|k| n * k)
            .take_while(|x| *x <= top(n))
            .collect(),
        // 65 for 7×8 = 56, its digits turned round; 32 for 6×7 = 42, its
        // tens moved and its last digit kept.
        Builder::TableLookalike => products
            .iter()
            .flat_map(|&p| {
                let turned = (10..100)
                    .contains(&p)
                    .then(|| (p % 10) * 10 + p / 10)
                    .filter(|x| *x >= 10);
                [Some(p + 10), p.checked_sub(10), turned]
            })
            .flatten()
            .collect(),
        _ => Vec::new(),
    };
    out.retain(|x| *x > n && *x <= top(n) && !contains(n, *x));
    out.sort_unstable();
    out.dedup();
    out
}

/// The tables next door to the `n` times table, n−1 and n+1, from 2 to
/// 12: never the 1 times table, whose products are every number. Their
/// products from ×2 on are its neighbours' (`7×1` is 7, one past the 6s,
/// a near miss).
fn neighbours(n: u32) -> impl Iterator<Item = u32> {
    [n.saturating_sub(1), n + 1]
        .into_iter()
        .filter(|m| (2..=MAX_TABLE).contains(m))
}

/// Whether `b` makes Tables cells.
pub(crate) fn serves(b: Builder) -> bool {
    matches!(
        b,
        Builder::TableNear | Builder::TableNeighbour | Builder::TablePast | Builder::TableLookalike
    )
}

/// Why `x` is not in the `n` times table, in a sentence, the first that
/// applies of: a multiple of n past ×12 says where the table stops ("78
/// is 6×13, past the 6 times table's 6×12 = 72."); a product of another
/// table names it ("56 is 7×8, not in the 6 times table.", and past the
/// end "77 is 7×11"); any other number past the end says so ("73 is not
/// in the 6 times table: 6×12 = 72 is the last."); and a number within
/// the table's range names the product it misses ("43 is not 6×anything:
/// 6×7 = 42."), both when it sits half way. The 1 times table, whose
/// products are 1 to 12, says "is the last" for every number past 12.
pub(crate) fn explain(n: u32, x: u32) -> String {
    let last = n * MAX_TABLE;
    if x > last && n > 1 && x.is_multiple_of(n) {
        return format!(
            "{x} is {n}×{}, past the {n} times table's {n}×{MAX_TABLE} = {last}.",
            x / n
        );
    }
    if let Some((m, k)) = (n > 1).then(|| product(n, x)).flatten() {
        return format!("{x} is {m}×{k}, not in the {n} times table.");
    }
    if x > last {
        return format!("{x} is not in the {n} times table: {n}×{MAX_TABLE} = {last} is the last.");
    }
    let fact = |k: u32| format!("{n}×{k} = {}", n * k);
    let below = x / n;
    let near = if below == 0 {
        fact(1)
    } else {
        match (x - n * below).cmp(&(n * (below + 1) - x)) {
            Ordering::Less => fact(below),
            Ordering::Greater => fact(below + 1),
            Ordering::Equal => format!("{} and {}", fact(below), fact(below + 1)),
        }
    };
    format!("{x} is not {n}×anything: {near}.")
}

/// `x` as a product of another table, m×k with both from 2 to 12: a
/// table next door first (56 = 7×8 for the 6s), else, past the `n`
/// times table's end only, the table nearest n (100 = 10×10 for the 7s).
/// Within the table's range a number of a far table (32 = 4×8 for the
/// 6s) is left to the product of n it misses, which teaches the table.
fn product(n: u32, x: u32) -> Option<(u32, u32)> {
    let fits = |m: u32| contains(m, x) && x / m >= 2;
    neighbours(n)
        .find(|&m| fits(m))
        .or_else(|| {
            (x > n * MAX_TABLE)
                .then(|| {
                    (2..=MAX_TABLE)
                        .filter(|&m| m != n && fits(m))
                        .min_by_key(|m| m.abs_diff(n))
                })
                .flatten()
        })
        .map(|m| (m, x / m))
}

/// Why `x`, in the `n` times table, fits: the fact, "42 = 6×7", after a
/// longer form that names the table.
pub(crate) fn why_right(n: u32, x: u32) -> Vec<String> {
    let fact = format!("{x} = {n}×{}", x / n);
    vec![format!("{fact}, in the {n} times table"), fact]
}

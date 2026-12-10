//! Tables: a board's right cells are the table's products n×1 to n×12,
//! each once; its wrong cells are near misses of the table, never in it
//! and in the same range; the Oops text says where a number comes from.

use super::*;
use crate::tables;

/// Every table the mode plays, the 1 times table among them.
const TABLES: std::ops::RangeInclusive<u32> = 1..=MAX_TABLE;

/// The numbers a board of `n` deals: `right` right cells, then wrong
/// ones up to `cells`, from the dealer as a board fills.
fn deal(n: u32, level: u32, seed: u64, right: usize, cells: usize) -> Vec<(bool, u32)> {
    let rule = Rule::Table(n);
    let mut r = rng(seed);
    let mut d = Dealer::new(&rule, level, &T, &mut r);
    d.plan(right);
    (0..cells)
        .map(|i| {
            let correct = i < right;
            let Value::Num(x) = d.cell(correct, &mut r) else {
                panic!("an expression on a Tables board")
            };
            (correct, x)
        })
        .collect()
}

/// A right cell is a product of the table, n×1 to n×12, never one past
/// ×12; every product shows before any shows twice, so a board of
/// twelve right cells shows the whole table.
#[test]
fn right_cells_are_the_table_within_times_twelve() {
    for n in TABLES {
        for (level, seed) in [(1, 1), (6, 2), (14, 3)] {
            let cells = deal(n, level, seed, 12, 30);
            let right: BTreeSet<u32> = cells.iter().filter(|c| c.0).map(|c| c.1).collect();
            let table: BTreeSet<u32> = (1..=MAX_TABLE).map(|k| n * k).collect();
            assert_eq!(right, table, "the {n} times table, seed {seed}");
        }
        for seed in 0..40 {
            for (correct, x) in deal(n, 5, seed, 9, 9) {
                assert!(correct, "{x}");
                assert!(
                    x % n == 0 && (1..=MAX_TABLE).contains(&(x / n)),
                    "{x} for {n}"
                );
            }
        }
    }
}

/// A wrong cell is never in the table, and keeps to its range: above n,
/// and no further past n×12 than two more products (24 for the 1 times
/// table, whose wrong numbers are 13 to 24).
#[test]
fn wrong_cells_are_never_in_the_table() {
    for n in TABLES {
        let top = (n * (MAX_TABLE + 2)).max(2 * MAX_TABLE);
        for level in [1, 5, 13] {
            for seed in 0..30 {
                for (correct, x) in deal(n, level, seed, 10, 30) {
                    let in_table = x % n == 0 && x / n <= MAX_TABLE;
                    assert_eq!(correct, in_table, "{x} for the {n} times table");
                    assert_eq!(Rule::Table(n).fits(&Value::Num(x)), correct, "{x}");
                    if !correct {
                        assert!(x > n && x <= top, "{x} for the {n} times table");
                    }
                }
            }
        }
    }
    // The 1 times table has wrong numbers: those just past 12.
    let ones: BTreeSet<u32> = (0..20)
        .flat_map(|s| deal(1, 1, s, 10, 30))
        .filter(|c| !c.0)
        .map(|c| c.1)
        .collect();
    assert!(ones.iter().all(|x| (13..=24).contains(x)), "{ones:?}");
    assert!(ones.len() >= 8, "{ones:?}");
}

/// Each kind of wrong number holds its trap, for the 6 times table: one
/// or two off a product (43), a product next door (56 = 7×8, 35 = 5×7),
/// past ×12 (78, 84), the digits turned round or the tens moved (32 for
/// 42); for the 7s, 65 for 56.
#[test]
fn each_builder_holds_its_trap() {
    use Builder::*;
    let has = |b, n, x: u32| tables::misses(b, n).contains(&x);
    for x in [41, 43, 44, 70, 71, 73, 74] {
        assert!(has(TableNear, 6, x), "{x}");
    }
    for x in [56, 35, 70, 77, 50] {
        assert!(has(TableNeighbour, 6, x), "{x}");
    }
    assert_eq!(tables::misses(TablePast, 6), [78, 84]);
    assert_eq!(tables::misses(TablePast, 1), (13..=24).collect::<Vec<_>>());
    for x in [32, 52, 63, 27] {
        assert!(has(TableLookalike, 6, x), "{x}");
    }
    assert!(has(TableLookalike, 7, 65));
    // The 1 times table is no table next door: 5 is no slip for the 2s;
    // and a neighbour's ×1 is a near miss, not its product: 8 for the 7s.
    assert!(!has(TableNeighbour, 2, 5));
    assert!(!has(TableNeighbour, 7, 8));
    assert!(has(TableNear, 7, 8));
    for n in TABLES {
        for b in [TableNear, TableNeighbour, TablePast, TableLookalike] {
            assert!(
                tables::misses(b, n)
                    .iter()
                    .all(|x| !tables::contains(n, *x)),
                "{b:?} for {n}"
            );
        }
        // A builder of another mode has none.
        assert!(tables::misses(MultipleNear, n).is_empty());
    }
}

/// A board shows several kinds of wrong number, not one over and over.
#[test]
fn a_board_mixes_its_wrong_numbers() {
    for n in [3, 6, 7, 9, 12] {
        for seed in 0..10 {
            let wrong: Vec<u32> = deal(n, 6, seed, 12, 30)
                .into_iter()
                .filter(|c| !c.0)
                .map(|c| c.1)
                .collect();
            let distinct: BTreeSet<u32> = wrong.iter().copied().collect();
            assert!(distinct.len() >= 12, "{n}: {wrong:?}");
            let kinds = [
                Builder::TableNear,
                Builder::TableNeighbour,
                Builder::TablePast,
            ]
            .into_iter()
            .filter(|b| wrong.iter().any(|x| tables::misses(*b, n).contains(x)))
            .count();
            assert!(kinds >= 2, "{n}: {wrong:?}");
        }
    }
}

/// No wrong number shows more than twice on a board of thirty cells,
/// the 1 times table's included, whose near misses are 13 and 14 alone;
/// a larger board than its wrong numbers can fill twice shows them as
/// evenly as they go.
#[test]
fn no_wrong_number_shows_more_than_twice() {
    for n in TABLES {
        for (level, seed) in (1..=14).zip(0..) {
            for (right, cells) in [(10, 30), (12, 70)] {
                let mut counts: HashMap<u32, usize> = HashMap::new();
                for (_, x) in deal(n, level, seed, right, cells)
                    .into_iter()
                    .filter(|c| !c.0)
                {
                    *counts.entry(x).or_default() += 1;
                }
                let most = counts.values().max().copied().unwrap_or(0);
                let least = counts.values().min().copied().unwrap_or(0);
                if cells == 30 {
                    assert!(most <= 2, "the {n} times table: {counts:?}");
                } else {
                    assert!(
                        most <= (least + 1).max(2),
                        "the {n} times table: {counts:?}"
                    );
                }
            }
        }
    }
}

/// The Oops text says which table a number is in, where the table
/// stops, or the product it misses.
#[test]
fn a_wrong_number_says_where_it_comes_from() {
    let why = |n, x| Rule::Table(n).explain(&Value::Num(x));
    assert_eq!(why(6, 56), "56 is 7×8, not in the 6 times table.");
    assert_eq!(why(6, 35), "35 is 5×7, not in the 6 times table.");
    assert_eq!(why(6, 43), "43 is not 6×anything: 6×7 = 42.");
    assert_eq!(why(7, 8), "8 is not 7×anything: 7×1 = 7.");
    assert_eq!(why(6, 47), "47 is not 6×anything: 6×8 = 48.");
    assert_eq!(why(6, 33), "33 is not 6×anything: 6×5 = 30 and 6×6 = 36.");
    assert_eq!(
        why(6, 78),
        "78 is 6×13, past the 6 times table's 6×12 = 72."
    );
    assert_eq!(
        why(6, 73),
        "73 is not in the 6 times table: 6×12 = 72 is the last."
    );
    assert_eq!(
        why(1, 13),
        "13 is not in the 1 times table: 1×12 = 12 is the last."
    );
    assert_eq!(
        why(1, 20),
        "20 is not in the 1 times table: 1×12 = 12 is the last."
    );
    // Past the end, a product of another table is named before the end
    // is: 77 = 7×11 on the 6s, 121 = 11×11 on the 10s, 100 = 10×10 on
    // the 7s; within the range a far table's product is left to the
    // product of n it misses, which teaches the table.
    assert_eq!(why(6, 77), "77 is 7×11, not in the 6 times table.");
    assert_eq!(why(10, 121), "121 is 11×11, not in the 10 times table.");
    assert_eq!(why(7, 100), "100 is 10×10, not in the 7 times table.");
    assert_eq!(why(6, 32), "32 is not 6×anything: 6×5 = 30.");
    // Every wrong number a board can show has a sentence of its own,
    // which fits two lines of the Oops box's 52 columns.
    for n in TABLES {
        for b in Builder::ALL.into_iter().filter(|b| b.is_table()) {
            for x in tables::misses(b, n) {
                let text = why(n, x);
                assert!(text.starts_with(&format!("{x} is ")), "{text}");
                assert!(!text.contains("does not fit"), "{text}");
                assert!(text.chars().count() <= 104, "{text}");
            }
        }
    }
}

/// A right eat's line teaches the fact: "42 = 6×7", after a longer form
/// that names the table.
#[test]
fn a_right_number_shows_its_fact() {
    let why = |n, x| Rule::Table(n).why_right(&Value::Num(x));
    assert_eq!(why(6, 42), ["42 = 6×7, in the 6 times table", "42 = 6×7"]);
    assert_eq!(why(1, 12), ["12 = 1×12, in the 1 times table", "12 = 1×12"]);
    assert!(why(6, 78).is_empty());
    assert_eq!(Rule::Table(6).title(), "THE 6 TIMES TABLE");
    assert_eq!(Rule::Table(6).badge(), "×6");
}

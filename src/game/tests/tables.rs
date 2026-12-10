//! Tables in play: one times table a level, 1 to 12 in order, then a
//! review that never plays the same table twice running; boards of the
//! table's products, each once, among near misses never in the table; a
//! wrong eat's box that says where the number comes from and a right
//! eat's line that teaches the fact.

use std::collections::{BTreeSet, HashMap};

use super::*;

/// Eats `p` as the player.
fn eat(g: &mut Game, p: Pos) {
    put_nommer(g, p);
    g.handle(Action::Eat);
}

/// The table a Tables game's rule asks for.
fn table(g: &Game) -> u32 {
    let &[Rule::Table(n)] = g.rules() else {
        panic!("{:?}", g.rules())
    };
    n
}

/// Level 1 plays the 1 times table, level 2 the 2 times table, and so
/// on up to level 12 and the 12 times table, whatever the seed.
#[test]
fn the_tables_follow_the_level() {
    for seed in 0..10 {
        for level in 1..=12 {
            let mut rng = StdRng::seed_from_u64(seed);
            let rules = rules_for_level(Mode::Tables, level, &T, &mut rng);
            assert_eq!(rules, Rules::One(Rule::Table(level)), "seed {seed}");
            assert_eq!(rules.list()[0].kind(), RuleKind::Tables);
        }
    }
    let g = playing_without_gates(Mode::Tables, 1, 3);
    assert_eq!(g.rules(), [Rule::Table(1)]);
    assert_eq!(g.rules()[0].title(), "THE 1 TIMES TABLE");
}

/// After the 12 times table each level reviews one from 2 to 12, never
/// the one the level before played, the hard ones (7, 8, 9, 12) more
/// often than 2, 5 and 10.
#[test]
fn the_review_never_repeats_and_leans_on_the_hard_tables() {
    let mut rng = StdRng::seed_from_u64(12);
    let mut prev = Rules::One(Rule::Table(12));
    let mut seen: HashMap<u32, u32> = HashMap::new();
    for level in 13..=2012 {
        let next = rules::rules_after(&prev, Mode::Tables, level, &T, &mut rng);
        let Rules::One(Rule::Table(n)) = next else {
            panic!("{next:?}")
        };
        assert_ne!(next, prev, "level {level}");
        assert!((2..=12).contains(&n), "level {level}: {n}");
        *seen.entry(n).or_default() += 1;
        prev = next;
    }
    assert_eq!(seen.len(), 11, "{seen:?}");
    for hard in [7, 8, 9, 12] {
        for easy in [2, 5, 10] {
            assert!(seen[&hard] > seen[&easy], "{hard} against {easy}: {seen:?}");
        }
    }
}

/// Every table's boards, small and large, show its products, n×1 to
/// n×12, at least five different ones and each once before any shows
/// twice, so a board of twelve right cells or fewer repeats none; and
/// wrong numbers never in the table.
#[test]
fn boards_show_different_products_and_no_wrong_one_in_the_table() {
    for level in 1..=16 {
        for seed in 0..6 {
            let mut rng = StdRng::seed_from_u64(seed * 1000 + u64::from(level));
            let rules = rules_for_level(Mode::Tables, level, &T, &mut rng);
            let &Rules::One(rule @ Rule::Table(n)) = &rules else {
                panic!("{rules:?}")
            };
            for (w, h) in [(6, 5), (8, 6), (10, 7)] {
                let board = Board::generate(&rules, level, w, h, &T, &mut rng);
                let mut right = Vec::new();
                for (_, s) in board.slots() {
                    assert!(s.cell.badge.is_none());
                    let Value::Num(x) = s.value else {
                        panic!("an expression: {:?}", s.value)
                    };
                    let in_table = x % n == 0 && (1..=12).contains(&(x / n));
                    assert_eq!(s.cell.correct, in_table, "{x} for {rule:?}");
                    if in_table {
                        right.push(x);
                    }
                }
                // Every product shows before any shows twice.
                let distinct: BTreeSet<u32> = right.iter().copied().collect();
                assert_eq!(distinct.len(), right.len().min(12), "{w}×{h}: {right:?}");
                assert!(distinct.len() >= 5, "{w}×{h} {rule:?}: {right:?}");
                let most = distinct
                    .iter()
                    .map(|x| right.iter().filter(|y| *y == x).count())
                    .max();
                assert!(most <= Some(right.len().div_ceil(12)), "{right:?}");
            }
        }
    }
}

/// A wrong eat's box says where the number comes from: a table next
/// door, past the table's end, or the product it misses.
#[test]
fn a_wrong_eat_says_where_the_number_comes_from() {
    let mut kinds = BTreeSet::new();
    for seed in 0..16 {
        for level in [1, 6, 9] {
            let mut g = playing_without_gates(Mode::Tables, level, seed);
            let n = table(&g);
            let Some((p, s)) = cells(&g).into_iter().find(|(_, s)| !s.cell.correct) else {
                continue;
            };
            let Value::Num(x) = s.value else { panic!() };
            eat(&mut g, p);
            let Phase::Explaining(text) = g.phase().clone() else {
                panic!("no box for {x}")
            };
            assert_eq!(text, Rule::Table(n).explain(&s.value));
            assert!(text.starts_with(&format!("{x} is ")), "{text}");
            let kind = [
                (format!("not in the {n} times table."), "neighbour"),
                (format!("past the {n} times table's"), "past"),
                (format!("{n}×12 = {} is the last.", n * 12), "past"),
                (format!("is not {n}×anything"), "near"),
            ]
            .into_iter()
            .find(|(t, _)| text.contains(t.as_str()));
            assert!(kind.is_some(), "{text}");
            kinds.insert(kind.unwrap().1);
        }
    }
    assert_eq!(kinds.len(), 3, "{kinds:?}");
}

/// A right eat's line teaches the fact: "42 = 6×7".
#[test]
fn a_right_eat_teaches_the_fact() {
    for seed in 0..6 {
        let mut g = playing_without_gates(Mode::Tables, 6, seed);
        let (p, s) = cells(&g).into_iter().find(|(_, s)| s.cell.correct).unwrap();
        let Value::Num(x) = s.value else { panic!() };
        eat(&mut g, p);
        let why = g.explainer().expect("an explainer");
        assert_eq!(why.forms.last().unwrap(), &format!("{x} = 6×{}", x / 6));
        assert_eq!(
            why.forms[0],
            format!("{x} = 6×{}, in the 6 times table", x / 6)
        );
    }
}

/// Clearing the 1 times table's board leads to the 2 times table's.
#[test]
fn a_cleared_table_leads_to_the_next() {
    let mut g = playing_without_gates(Mode::Tables, 1, 9);
    eat_all_correct(&mut g);
    for _ in 0..2000 {
        if g.level() == 2 {
            break;
        }
        g.handle(Action::Continue);
        g.tick(FRAME);
    }
    assert_eq!(g.level(), 2);
    assert_eq!(g.rules(), [Rule::Table(2)]);
    assert!(g.remaining() > 0);
}

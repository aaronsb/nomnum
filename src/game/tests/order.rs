//! Order of operations in play: one rule, MAKE t, boards of cells that
//! mix operations, a wrong eat's box that walks the order, a right eat's
//! line that shows the steps, and levels that clear into harder ones.

use std::collections::HashSet;

use super::*;

/// Eats `p` as the player.
fn eat(g: &mut Game, p: Pos) {
    put_nommer(g, p);
    g.handle(Action::Eat);
}

/// The steps a person works `e` in, as labels.
fn steps(e: &Expr) -> Vec<String> {
    e.steps().iter().map(Expr::label).collect()
}

/// Over levels 1 to 20 Order deals one rule, MAKE t, with no badges, and
/// boards whose right cells are worth the target, wrong cells something
/// else, every label in a cell and of two signs or more, and at least
/// five different right labels.
#[test]
fn order_boards_mix_operations_and_vary() {
    for level in 1..=20 {
        for seed in 0..8 {
            let mut rng = StdRng::seed_from_u64(seed * 1000 + u64::from(level));
            let rules = rules_for_level(Mode::Order, level, &T, &mut rng);
            let Rules::One(rule @ Rule::Order(t)) = rules else {
                panic!("{rules:?}")
            };
            assert_eq!(rule.title(), format!("MAKE {t}"));
            assert_eq!(rule.kind(), RuleKind::Order);
            let board = Board::generate(&rules, level, 6, 5, &T, &mut rng);
            let mut right = HashSet::new();
            for (_, s) in board.slots() {
                assert!(s.cell.badge.is_none());
                assert!(s.cell.label.chars().count() <= 9, "{}", s.cell.label);
                let Value::Expr(e) = &s.value else {
                    panic!("a bare number: {:?}", s.value)
                };
                assert!(steps(e).len() >= 3, "{}: one sign", e.label());
                assert_eq!(e.eval() == Some(t), s.cell.correct, "{} for {t}", e.label());
                if s.cell.correct {
                    right.insert(s.cell.label.clone());
                }
            }
            assert!(right.len() >= 5, "level {level} seed {seed}: {right:?}");
        }
    }
}

/// A wrong eat's box walks the order the cell is worked in, each step
/// as the right answer's line would show it, and ends on the target it
/// missed: "Multiply first: 3×4 = 12, then 2+12 = 14, not 20."
#[test]
fn a_wrong_eat_walks_the_order() {
    let mut seen = HashSet::new();
    for seed in 0..12 {
        for level in [2, 6, 12] {
            let mut g = playing_without_gates(Mode::Order, level, seed);
            let &[Rule::Order(t)] = g.rules() else {
                panic!("{:?}", g.rules())
            };
            let wrong = cells(&g).into_iter().find(|(_, s)| !s.cell.correct);
            let Some((
                p,
                Slot {
                    value: Value::Expr(e),
                    ..
                },
            )) = wrong
            else {
                continue;
            };
            eat(&mut g, p);
            let Phase::Explaining(text) = g.phase().clone() else {
                panic!("no box for {}", e.label())
            };
            let first = ["Brackets first: ", "Multiply first: ", "Divide first: "];
            let lead = first.iter().find(|f| text.starts_with(**f));
            assert!(lead.is_some(), "{text}");
            seen.insert(*lead.unwrap());
            assert!(text.ends_with(&format!(", not {t}.")), "{text}");
            let worked = steps(&e);
            let value = worked.last().unwrap();
            assert!(text.contains(&format!(" = {value}, not")), "{text}");
            assert_eq!(text.matches("then ").count(), worked.len() - 2, "{text}");
        }
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}

/// A right eat's line shows the steps: "2+3×4 = 2+12 = 14".
#[test]
fn a_right_eat_shows_the_steps() {
    for seed in 0..6 {
        let mut g = playing_without_gates(Mode::Order, 3, seed);
        let (p, s) = cells(&g).into_iter().find(|(_, s)| s.cell.correct).unwrap();
        let Value::Expr(e) = &s.value else { panic!() };
        eat(&mut g, p);
        let why = g.explainer().expect("an explainer");
        assert_eq!(why.forms[0], steps(e).join(" = "));
        assert_eq!(why.forms.len(), 2, "{:?}", why.forms);
    }
}

/// Clearing an Order board leads to the next level's, still MAKE t.
#[test]
fn an_order_board_clears_into_the_next() {
    let mut g = playing_without_gates(Mode::Order, 1, 9);
    eat_all_correct(&mut g);
    for _ in 0..2000 {
        if g.level() == 2 {
            break;
        }
        g.handle(Action::Continue);
        g.tick(FRAME);
    }
    assert_eq!(g.level(), 2);
    assert!(matches!(g.rules(), [Rule::Order(_)]), "{:?}", g.rules());
    assert!(g.remaining() > 0);
}

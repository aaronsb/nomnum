//! The right-answer explainer: why each right eat of the player's was
//! right, for ten seconds of play or until the next one.

use super::gates::{clear_board, gate_game};
use super::*;
use crate::game::gates::Helper;

/// The right and wrong cells of `g`, in reading order.
fn right_and_wrong(g: &Game) -> (Vec<Pos>, Vec<Pos>) {
    let (right, wrong): (Vec<_>, Vec<_>) = cells(g).into_iter().partition(|(_, s)| s.cell.correct);
    let pos = |v: Vec<(Pos, Slot)>| v.into_iter().map(|(p, _)| p).collect();
    (pos(right), pos(wrong))
}

/// Eats `p` as the player.
fn eat(g: &mut Game, p: Pos) {
    put_nommer(g, p);
    g.handle(Action::Eat);
}

/// A right eat says why it was right: the cell's rule's reasons, the
/// longest first, for the tuning's time.
#[test]
fn a_right_eat_explains_itself() {
    let mut g = playing_without_gates(Mode::Multiples, 3, 5);
    assert_eq!(g.explainer(), None);
    let (right, _) = right_and_wrong(&g);
    let slot = g.board.get(right[0]).unwrap().clone();
    let Rule::MultiplesOf(n) = slot.rule else {
        panic!("{:?}", slot.rule);
    };
    let Value::Num(x) = slot.value else {
        panic!("{:?}", slot.value);
    };
    eat(&mut g, right[0]);
    let why = g.explainer().expect("an explainer");
    assert_eq!(
        why.forms,
        [
            format!("{x} = {n}×{}, a multiple of {n}", x / n),
            format!("{x} = {n}×{}", x / n),
        ]
    );
    assert_eq!(why.secs_left, T.timings.explainer_secs);
    assert_eq!(T.timings.explainer_secs, 10.0);
}

/// It lasts ten seconds of play, then goes; the next right eat replaces
/// it with its own reason and a fresh ten seconds.
#[test]
fn it_lasts_ten_seconds_or_until_the_next_right_eat() {
    let mut g = playing_without_gates(Mode::Factors, 2, 3);
    let (right, _) = right_and_wrong(&g);
    eat(&mut g, right[0]);
    run(&mut g, 9.9);
    assert!(g.explainer().is_some(), "still there at 9.9 s");
    run(&mut g, 0.2);
    assert_eq!(g.explainer(), None, "gone after 10 s");

    eat(&mut g, right[1]);
    let first = g.explainer().unwrap().forms.clone();
    run(&mut g, 6.0);
    eat(&mut g, right[2]);
    let next = g.explainer().unwrap();
    assert_ne!(next.forms, first);
    assert_eq!(next.secs_left, T.timings.explainer_secs);
    let Rule::FactorsOf(t) = g.rules()[0] else {
        panic!()
    };
    assert!(
        next.forms[0].contains(&format!("a factor of {t}: ")),
        "{next:?}"
    );
}

/// A pause, a wrong eat's box and a Snark's catch hold its clock; it
/// carries on afterwards with the time it had.
#[test]
fn pauses_and_boxes_hold_it() {
    let mut g = playing_without_gates(Mode::Primes, 2, 4);
    let (right, wrong) = right_and_wrong(&g);
    eat(&mut g, right[0]);
    run(&mut g, 2.0);
    let left = g.explainer().unwrap().secs_left;
    g.handle(Action::TogglePause);
    run(&mut g, 30.0);
    assert_eq!(g.explainer().unwrap().secs_left, left, "paused");
    g.handle(Action::TogglePause);

    eat(&mut g, wrong[0]);
    assert!(matches!(g.phase(), Phase::Explaining(_)));
    run(&mut g, 30.0);
    assert_eq!(g.explainer().unwrap().secs_left, left, "under the box");
    g.handle(Action::Continue);
    assert_eq!(g.phase(), &Phase::Playing);
    run(&mut g, 1.0);
    let after = g.explainer().unwrap().secs_left;
    assert!((after - (left - 1.0)).abs() < 0.02, "{after} after {left}");

    // A Snark's catch freezes play the same way.
    g.caught(SnarkKind::Stalker, None);
    assert!(matches!(g.phase(), Phase::Explaining(_)));
    run(&mut g, 30.0);
    assert_eq!(g.explainer().unwrap().secs_left, after, "under the catch");
    g.handle(Action::Continue);
    assert_eq!(g.phase(), &Phase::Playing);
    run(&mut g, 1.0);
    let end = g.explainer().unwrap().secs_left;
    assert!((end - (after - 1.0)).abs() < 0.02, "{end} after {after}");
}

/// Eating the last right answer clears the board, and the explainer
/// goes with the level, straight into the level clear or into a bonus
/// dash, where grabbing power-ups brings none.
#[test]
fn a_cleared_board_clears_it() {
    let mut g = playing_without_gates(Mode::Multiples, 2, 6);
    let (right, _) = right_and_wrong(&g);
    let (last, rest) = right.split_last().unwrap();
    for p in rest {
        eat(&mut g, *p);
    }
    assert!(g.explainer().is_some());
    eat(&mut g, *last);
    assert_eq!(g.phase(), &Phase::LevelClear);
    assert_eq!(g.explainer(), None);

    let mut g = gate_game(1);
    clear_board(&mut g);
    assert_eq!(g.phase(), &Phase::BonusDash);
    assert_eq!(g.explainer(), None);
    for _ in 0..60 * 20 {
        if let Some(d) = super::gates::gates_move(&g) {
            g.handle(Action::Move(d));
        }
        g.tick(FRAME);
        assert_eq!(g.explainer(), None, "{:?}", g.phase());
        if g.phase() != &Phase::BonusDash {
            break;
        }
    }
}

/// The Helper's friend's eats are not the player's: they leave the
/// explainer as it was, or with none, none.
#[test]
fn the_helpers_eats_explain_nothing() {
    for eat_first in [false, true] {
        let mut g = playing_without_gates(Mode::Multiples, 3, 2);
        let (right, _) = right_and_wrong(&g);
        if eat_first {
            eat(&mut g, right[0]);
        }
        let before = g.explainer().cloned();
        let at = right[right.len() - 1];
        g.helpers.push(Helper {
            pos: at,
            motion: still(at),
            elapsed: 0.0,
            frame: 0,
            left: 1,
            leaving: false,
        });
        let mut ate = false;
        for _ in 0..30 {
            g.tick(FRAME);
            ate |= g.take_events().contains(&GameEvent::HelperAte);
        }
        assert!(ate, "the friend ate");
        let after = g.explainer().cloned();
        match before {
            None => assert_eq!(after, None),
            Some(b) => assert_eq!(after.unwrap().forms, b.forms),
        }
    }
}

/// On a Mixed board each cell explains itself by its own badge, the
/// badge named first, with a last, shortest form that goes without.
#[test]
fn mixed_cells_explain_by_their_badge() {
    let mut kinds = HashMap::new();
    for seed in 0..6 {
        for level in [1, 3, 5, 8] {
            let g = playing_without_gates(Mode::Mixed, level, seed);
            for (_, s) in cells(&g).into_iter().filter(|(_, s)| s.cell.correct) {
                let badge = s.cell.badge.expect("a badge").badge();
                let forms = rules::right_text(&s.rule, &s.value, true);
                assert!(
                    forms[0].starts_with(&format!("{badge} badge: ")),
                    "{forms:?}"
                );
                let own = s.rule.why_right(&s.value);
                assert_eq!(forms.len(), own.len() + 1, "{forms:?}");
                assert_eq!(forms.last(), own.last(), "{forms:?}");
                *kinds.entry(s.rule.kind()).or_insert(0) += 1;
            }
        }
    }
    assert_eq!(kinds.len(), 4, "every kind explained: {kinds:?}");
    // The design's example.
    let forms = rules::right_text(&Rule::FactorsOf(36), &Value::Num(9), true);
    assert_eq!(
        forms,
        [
            "÷36 badge: 9 is a factor of 36: 36÷9 = 4",
            "÷36 badge: 36÷9 = 4",
            "36÷9 = 4",
        ]
    );
}

/// The widest power-ups' line, which the explainer shares the message
/// line with: every effect at once, at its longest.
const EFFECTS: &str = "  ·  Freeze 5 s  ·  Peek 5 s  ·  Shield up";

/// Every right answer on the boards of every mode, Mixed's badges
/// included, at levels 1 to 20, explains itself whole on a 6×5 board's
/// message line (60 columns) after its `✓ `, and its shortest form fits
/// beside every power-up at once.
#[test]
fn every_explanation_fits_the_message_line() {
    let w = |s: &str| s.chars().count();
    let mut widest = (0, String::new());
    for mode in Mode::ALL {
        for level in 1..=20 {
            for seed in 0..4 {
                let g = Game::new(cfg(mode, level, seed));
                for (_, s) in cells(&g).into_iter().filter(|(_, s)| s.cell.correct) {
                    let forms = rules::right_text(&s.rule, &s.value, s.cell.badge.is_some());
                    let (long, short) = (&forms[0], forms.last().unwrap());
                    assert!(2 + w(long) <= 60, "{mode:?} {level}: {long}");
                    assert!(2 + w(short) + w(EFFECTS) <= 60, "{mode:?} {level}: {short}");
                    if w(long) > widest.0 {
                        widest = (w(long), long.clone());
                    }
                }
            }
        }
    }
    // Long ones turn up, so the bound is tested near its edge.
    assert!(widest.0 >= 40, "{widest:?}");
}

/// Eating a wrong two-step cell opens the Oops box with its steps shown.
#[test]
fn a_wrong_two_step_eat_shows_its_steps() {
    let mut seen = 0;
    for seed in 0..20 {
        let mut g = playing_without_gates(Mode::Multiplication, 5, seed);
        let (_, wrong) = right_and_wrong(&g);
        for p in wrong {
            let Some(Value::Expr(e)) = g.board.get(p).map(|s| s.value.clone()) else {
                continue;
            };
            let labels: Vec<String> = e.steps().iter().map(Expr::label).collect();
            if labels.len() < 3 {
                continue;
            }
            eat(&mut g, p);
            let Phase::Explaining(text) = g.phase().clone() else {
                panic!("no box for {}", e.label())
            };
            assert!(text.starts_with(&labels.join(" = ")), "{text}");
            assert!(text.ends_with('.'), "{text}");
            seen += 1;
            break;
        }
    }
    assert!(seen >= 5, "{seen}");
}

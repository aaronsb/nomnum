//! The operation modes in play: each deals one rule naming its
//! operation, boards whose every cell uses it, wrong eats that say what
//! the cell was worth, and later levels that clear into harder ones.

use super::*;

/// Each operation mode and the sign every one of its cells shows.
const OPERATIONS: [(Mode, char); 4] = [
    (Mode::Addition, '+'),
    (Mode::Subtraction, '−'),
    (Mode::Multiplication, '×'),
    (Mode::Division, '÷'),
];

/// The modes list the four operation modes after the five rule modes,
/// then Order and Tables, and Mixed deals none of their rules.
#[test]
fn the_operation_modes_follow_the_rule_modes() {
    let ops: Vec<Mode> = Mode::ALL.into_iter().filter(|m| m.is_operation()).collect();
    assert_eq!(
        ops,
        [
            Mode::Addition,
            Mode::Subtraction,
            Mode::Multiplication,
            Mode::Division
        ]
    );
    assert_eq!(&Mode::ALL[5..9], ops.as_slice());
    assert_eq!(&Mode::ALL[9..], [Mode::Order, Mode::Tables]);
    for level in 1..=20 {
        let mut rng = StdRng::seed_from_u64(u64::from(level));
        let rules = rules_for_level(Mode::Mixed, level, &T, &mut rng);
        assert!(
            rules
                .list()
                .iter()
                .all(|r| !matches!(r, Rule::Using(..) | Rule::Order(_) | Rule::Table(_))),
            "{rules:?}"
        );
    }
}

/// Over levels 1 to 20 each operation mode deals one rule of its
/// operation, with no badges, and boards whose every cell shows that
/// operation's sign and no other, but for a × or ÷ two-step cell, its
/// fact in brackets and then one + or − (`(2×3)+4`): right cells worth
/// the target, wrong ones a third of it to about twice it, enough right
/// cells, and every label within a cell.
#[test]
fn operation_boards_keep_to_their_operation() {
    for (mode, sign) in OPERATIONS {
        for level in 1..=20 {
            for seed in 0..8 {
                let mut rng = StdRng::seed_from_u64(seed * 1000 + u64::from(level));
                let rules = rules_for_level(mode, level, &T, &mut rng);
                let Rules::One(rule @ Rule::Using(op, t)) = rules else {
                    panic!("{mode:?}: {rules:?}")
                };
                assert_eq!(op.symbol(), sign);
                assert_eq!(rule.kind(), mode.kind().unwrap());
                let board = Board::generate(&rules, level, 6, 5, &T, &mut rng);
                assert!(board.remaining() >= 7, "{mode:?} L{level}");
                for (_, s) in board.slots() {
                    let label = &s.cell.label;
                    let signs: Vec<char> = label.chars().filter(|c| !c.is_ascii_digit()).collect();
                    let two_step = matches!(sign, '×' | '÷')
                        && (signs == ['(', sign, ')', '+'] || signs == ['(', sign, ')', '−']);
                    assert!(signs == [sign] || two_step, "{mode:?} L{level}: {label}");
                    assert!(label.chars().count() <= 9, "{label}");
                    assert_eq!(s.cell.badge, None);
                    let Value::Expr(e) = &s.value else { panic!() };
                    let v = e.eval().unwrap();
                    assert_eq!(s.cell.correct, v == t, "{label} for {t}");
                    if !s.cell.correct {
                        assert!(
                            (t / 3..=2 * t + 5).contains(&v),
                            "{mode:?} L{level}: {label} = {v} for {t}"
                        );
                    }
                }
            }
        }
    }
}

/// A wrong eat on an operation board says what the cell was worth, with
/// no badge to name.
#[test]
fn a_wrong_eat_says_what_the_cell_was_worth() {
    for (mode, _) in OPERATIONS {
        let mut g = playing(mode, 1, 5);
        let [Rule::Using(_, t)] = g.rules() else {
            panic!("{:?}", g.rules())
        };
        let t = *t;
        let (p, s) = cells(&g)
            .into_iter()
            .find(|(_, s)| !s.cell.correct)
            .unwrap();
        put_nommer(&mut g, p);
        g.handle(Action::Eat);
        let Phase::Explaining(text) = g.phase().clone() else {
            panic!()
        };
        let Value::Expr(e) = &s.value else { panic!() };
        let want = format!("{} = {}, not {t}.", s.cell.label, e.eval().unwrap());
        assert_eq!(text, want, "{mode:?}");
    }
}

/// Clearing a level of an operation mode deals the next level's rule,
/// of the same operation, and a board for it.
#[test]
fn clearing_a_level_keeps_the_operation() {
    for (mode, sign) in OPERATIONS {
        let mut g = playing(mode, 1, 9);
        eat_all_correct(&mut g);
        for _ in 0..600 {
            if g.level() == 2 {
                break;
            }
            g.handle(Action::Continue);
            g.tick(FRAME);
        }
        assert_eq!(g.level(), 2, "{mode:?}");
        let [Rule::Using(op, _)] = g.rules() else {
            panic!("{:?}", g.rules())
        };
        assert_eq!(op.symbol(), sign);
        assert!(g.remaining() > 0);
    }
}

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

use nomnum_builders::{Expr, Op, Value, is_prime};
use nomnum_tuning::{RuleKind, Tuning};
use rand::SeedableRng;
use rand::rngs::StdRng;

use super::board::{Board, Slot, correct_count};
use super::bot::{Script, scripted_move};
use super::hints;
use super::rules::{self, Rules, rule_for_level, rules_for_level};
use super::snark::Snark;
use super::*;

/// Maze walls: generation, blocking, Snark movement and hint reach.
mod maze;

/// Mixed boards: kinds per level, badges on cells.
mod mixed;

/// Snark abilities: each extra's moves, badges, recipes by level.
mod abilities;

/// The Reviver: when it comes, where it flies, what it restores.
mod reviver;

/// Difficulty: ability tables, the Reviver by difficulty, and hatching.
mod difficulty;

/// The computer player of demo games and `--autoplay`.
mod bot;
/// Gates, pockets, power-ups and the bonus dash.
pub(super) mod gates;

/// Footsteps: what each step on the board notes for its sound.
mod footsteps;

/// The operation modes: one operation a board, explanations, levels.
mod operations;

/// Order of operations: mixed signs, the order walked, levels.
mod order;

/// Tables: one times table a level, then a review; the Oops texts.
mod tables;

/// The marks bonus: crosses on wrong numbers raise a multiplier.
mod mark_bonus;

/// The right-answer explainer on the message line.
mod explainer;

const FRAME: Duration = Duration::from_nanos(16_666_667);

/// The game as designed.
static T: LazyLock<Tuning> = LazyLock::new(Tuning::default);

fn cfg(mode: Mode, level: u32, seed: u64) -> GameConfig {
    GameConfig {
        mode,
        start_level: level,
        seed,
        grid_w: 6,
        grid_h: 5,
        tuning: Tuning::default(),
        hints: true,
        difficulty: Challenge::Normal,
    }
}

/// A game past its level intro, with no Snark due for a long while.
fn playing(mode: Mode, level: u32, seed: u64) -> Game {
    playing_on(Challenge::Normal, mode, level, seed)
}

/// The game as designed with gates tuned away, and so their pockets,
/// power-ups and bonus dash: for tests of something else on a level that
/// would have them.
fn no_gates() -> Tuning {
    let mut t = Tuning::default();
    t.gates.from_level = 99;
    t
}

/// [`playing`] with gates tuned away ([`no_gates`]).
fn playing_without_gates(mode: Mode, level: u32, seed: u64) -> Game {
    let mut g = Game::new(GameConfig {
        tuning: no_gates(),
        ..cfg(mode, level, seed)
    });
    g.carry_on();
    g.spawn_secs = 1e9;
    g.take_events();
    g
}

/// [`playing`] on `difficulty`.
fn playing_on(difficulty: Challenge, mode: Mode, level: u32, seed: u64) -> Game {
    let mut g = Game::new(GameConfig {
        difficulty,
        ..cfg(mode, level, seed)
    });
    g.carry_on();
    assert_eq!(g.phase(), &Phase::Playing);
    g.spawn_secs = 1e9;
    g.take_events();
    g
}

fn run(g: &mut Game, secs: f32) {
    for _ in 0..(secs * 60.0).round() as usize {
        g.tick(FRAME);
    }
}

fn put_nommer(g: &mut Game, p: Pos) {
    g.nommer = still(p);
}

fn cells(g: &Game) -> Vec<(Pos, Slot)> {
    g.board.slots().map(|(p, s)| (p, s.clone())).collect()
}

fn eat_all_correct(g: &mut Game) {
    for (p, s) in cells(g) {
        if s.cell.correct && g.phase() == &Phase::Playing {
            put_nommer(g, p);
            g.handle(Action::Eat);
        }
    }
}

// ---- rules ----

#[test]
fn titles() {
    assert_eq!(Rule::MultiplesOf(7).title(), "MULTIPLES OF 7");
    assert_eq!(Rule::FactorsOf(36).title(), "FACTORS OF 36");
    assert_eq!(Rule::Primes.title(), "PRIMES");
    assert_eq!(Rule::Equals(12).title(), "EQUALS 12");
}

#[test]
fn multiples_fit() {
    let r = Rule::MultiplesOf(7);
    assert!(r.fits(&Value::Num(21)));
    assert!(r.fits(&Value::Num(56)));
    assert!(!r.fits(&Value::Num(15)));
    assert!(!r.fits(&Value::Num(0)));
}

#[test]
fn factors_fit() {
    let r = Rule::FactorsOf(36);
    for x in [1, 4, 9, 18, 36] {
        assert!(r.fits(&Value::Num(x)), "{x}");
    }
    for x in [5, 8, 20, 72] {
        assert!(!r.fits(&Value::Num(x)), "{x}");
    }
}

#[test]
fn primes_fit() {
    let r = Rule::Primes;
    assert!(!r.fits(&Value::Num(1)), "1 is not prime");
    assert!(r.fits(&Value::Num(2)), "2 is prime");
    for p in [3, 13, 29, 97, 149] {
        assert!(r.fits(&Value::Num(p)), "{p}");
    }
    for c in [0, 4, 9, 15, 91, 121, 143] {
        assert!(!r.fits(&Value::Num(c)), "{c}");
    }
    let count = (1..=150).filter(|n| is_prime(*n)).count();
    assert_eq!(count, 35);
}

fn expr(a: i64, op: Op, b: i64) -> Value {
    Value::Expr(Expr::pair(a, op, b))
}

#[test]
fn equals_fit() {
    let r = Rule::Equals(12);
    assert!(r.fits(&expr(7, Op::Add, 5)));
    assert!(r.fits(&expr(3, Op::Mul, 4)));
    assert!(r.fits(&expr(36, Op::Div, 3)));
    assert!(r.fits(&expr(20, Op::Sub, 8)));
    assert!(!r.fits(&expr(8, Op::Add, 5)));
    assert!(!r.fits(&Value::Num(12)), "Equals cells are expressions");
    assert_eq!(expr(36, Op::Div, 3).label(), "36÷3");
    assert_eq!(expr(20, Op::Sub, 8).label(), "20−8");
    assert_eq!(expr(3, Op::Mul, 4).label(), "3×4");
}

#[test]
fn rule_ranges_per_level() {
    let mut rng = StdRng::seed_from_u64(1);
    let factors = |t: u32| (1..=t).filter(|d| t.is_multiple_of(*d)).count();
    for _ in 0..200 {
        let Rule::MultiplesOf(n) = rule_for_level(RuleKind::Multiples, 1, &T, &mut rng) else {
            panic!()
        };
        assert!((2..=5).contains(&n));
        let Rule::MultiplesOf(n) = rule_for_level(RuleKind::Multiples, 30, &T, &mut rng) else {
            panic!()
        };
        assert!(n <= 12);
        // Factors targets have enough factors for a varied board.
        let Rule::FactorsOf(t) = rule_for_level(RuleKind::Factors, 1, &T, &mut rng) else {
            panic!()
        };
        assert!((24..=48).contains(&t) && factors(t) >= 8, "{t}");
        let Rule::FactorsOf(t) = rule_for_level(RuleKind::Factors, 30, &T, &mut rng) else {
            panic!()
        };
        assert!(t <= 100 && factors(t) >= 8, "{t}");
    }
    assert_eq!(T.primes_max(1), 29);
    assert_eq!(T.primes_max(50), 150);
}

/// Tables whose multiples show by a digit pattern (2, 5, 10, 11) are
/// warm-ups: from level 3 they make up no more than the tuning's share
/// of Multiples boards, in Mixed too. Every table still turns up.
#[test]
fn pattern_tables_are_rare_after_the_warm_up() {
    let m = &T.multiples;
    let mut seen = std::collections::BTreeSet::new();
    let (mut pattern, mut total) = (0, 0);
    for seed in 0..150 {
        let mut rng = StdRng::seed_from_u64(seed);
        for level in 1..=30 {
            let Rule::MultiplesOf(n) = rule_for_level(RuleKind::Multiples, level, &T, &mut rng)
            else {
                panic!()
            };
            seen.insert(n);
            if level >= m.pattern_rare_from {
                total += 1;
                pattern += usize::from(m.pattern_tables.contains(&n));
            }
        }
        // Mixed draws its ×n badges the same way.
        for level in (5..=29).step_by(4) {
            let rules = rules_for_level(Mode::Mixed, level, &T, &mut rng);
            let Some(Rule::MultiplesOf(n)) = rules.list().first().copied() else {
                panic!("level {level}: {rules:?}")
            };
            total += 1;
            pattern += usize::from(m.pattern_tables.contains(&n));
        }
    }
    let share = pattern as f64 / total as f64;
    assert!(share <= m.pattern_share_max, "{share:.3}");
    assert_eq!(seen, (2..=12).collect(), "every table turns up");
    // On the warm-up levels the pattern tables are common.
    let warm = (0..200)
        .filter(|s| {
            let mut rng = StdRng::seed_from_u64(*s);
            matches!(
                rule_for_level(RuleKind::Multiples, 1, &T, &mut rng),
                Rule::MultiplesOf(2 | 5)
            )
        })
        .count();
    assert!(warm > 60, "{warm} of 200");
}

/// Each tier of builders joins at its level: + − × ÷ from level 1, three
/// numbers and brackets from tier 3, squares and halves from tier 4.
#[test]
fn equals_tiers_unlock_by_level() {
    let mut late = 0;
    for level in 1..=8 {
        for seed in 0..40 {
            let mut rng = StdRng::seed_from_u64(seed);
            let rule = rule_for_level(RuleKind::Equals, level, &T, &mut rng);
            let board = Board::generate(&Rules::One(rule), level, 6, 5, &T, &mut rng);
            for (_, s) in board.slots() {
                let Value::Expr(e) = &s.value else {
                    panic!("number on an Equals board")
                };
                let label = e.label();
                let has = |cs: &str| label.chars().any(|c| cs.contains(c));
                if level < 5 {
                    assert!(!has("()²½") && e.numbers().len() <= 2, "{label} at {level}");
                }
                if level < 7 {
                    assert!(!has("²½"), "{label} at level {level}");
                } else if has("²½") {
                    late += 1;
                }
            }
        }
    }
    assert!(late > 0, "squares and halves from level 7");
}

// ---- boards ----

#[test]
fn boards_hold_enough_correct_cells_and_valid_labels() {
    for (w, h) in [(6, 5), (7, 5), (8, 6), (10, 7), (13, 9)] {
        let n = (w * h) as usize;
        let floor = (7 * n).div_ceil(30);
        for mode in Mode::ALL {
            for level in 1..=14 {
                for seed in 0..12 {
                    let mut rng = StdRng::seed_from_u64(seed * 1000 + level as u64);
                    let rules = rules_for_level(mode, level, &T, &mut rng);
                    let board = Board::generate(&rules, level, w, h, &T, &mut rng);
                    assert_eq!(board.slots().count(), n);
                    assert!(board.remaining() >= floor, "{mode:?} L{level} {w}x{h}");
                    for (_, s) in board.slots() {
                        assert!(rules.list().contains(&s.rule), "{s:?}");
                        assert_eq!(s.cell.correct, s.rule.fits(&s.value));
                        let badge = rules.badged().then_some(s.rule);
                        assert_eq!(s.cell.badge, badge, "{mode:?}");
                        assert_eq!(s.cell.label, s.value.label());
                        assert!(s.cell.label.chars().count() <= 9, "{}", s.cell.label);
                        if let Value::Expr(e) = &s.value {
                            assert!(e.tidy(), "{e}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn correct_share_is_about_forty_percent() {
    let mut rng = StdRng::seed_from_u64(9);
    for _ in 0..100 {
        let c = correct_count(30, &T, &mut rng);
        assert!((11..=13).contains(&c), "{c}");
    }
    assert!(correct_count(5, &T, &mut rng) >= 2);
}

/// Wrong Equals cells are worth something else, close enough to pass for
/// the target, unless the slip is doubling for halving or squaring.
#[test]
fn equals_wrong_answers_tempt() {
    for level in 1..=12 {
        for seed in 0..30 {
            let mut rng = StdRng::seed_from_u64(seed);
            let rule = rule_for_level(RuleKind::Equals, level, &T, &mut rng);
            let Rule::Equals(t) = rule else { panic!() };
            let board = Board::generate(&Rules::One(rule), level, 6, 5, &T, &mut rng);
            for (_, s) in board.slots().filter(|(_, s)| !s.cell.correct) {
                let Value::Expr(e) = &s.value else { panic!() };
                let v = e.eval().unwrap();
                assert_ne!(v, t, "{e}");
                let doubling = match e {
                    Expr::Half(a) | Expr::Square(a) => a.eval() == Some(t / 2),
                    _ => false,
                };
                assert!(
                    doubling || (t / 3..=2 * t + 5).contains(&v),
                    "{e} = {v} for {t}"
                );
            }
        }
    }
}

/// The right answers on a board, value by value, with how often each is
/// shown.
fn right_answers(board: &Board) -> HashMap<u32, usize> {
    let mut times = HashMap::new();
    for (_, s) in board.slots().filter(|(_, s)| s.cell.correct) {
        let Value::Num(x) = s.value else { panic!() };
        *times.entry(x).or_default() += 1;
    }
    times
}

/// A Factors board shows different factors, big ones too: at least 6
/// distinct, none more than twice, 1 at most once and the target never.
#[test]
fn factors_boards_show_different_factors() {
    for level in 1..=14 {
        for seed in 0..40 {
            let mut rng = StdRng::seed_from_u64(seed * 100 + u64::from(level));
            let rule = rule_for_level(RuleKind::Factors, level, &T, &mut rng);
            let Rule::FactorsOf(t) = rule else { panic!() };
            let board = Board::generate(&Rules::One(rule), level, 6, 5, &T, &mut rng);
            let times = right_answers(&board);
            assert!(times.len() >= 6, "{t}: {times:?}");
            // On a 6×5 board no factor repeats: 1 joins the deck when the
            // target's other factors fall short of the board's minimum.
            assert!(times.values().all(|n| *n == 1), "{t}: {times:?}");
            assert!(times.get(&1).copied().unwrap_or(0) <= 1, "{t}: {times:?}");
            assert!(!times.contains_key(&t), "{t}: {times:?}");
            assert!(times.keys().any(|x| *x >= 10), "{t}: {times:?}");
        }
    }
}

/// A Multiples board shows each multiple once before any repeats.
#[test]
fn multiples_boards_show_different_multiples() {
    for level in 1..=14 {
        for seed in 0..40 {
            let mut rng = StdRng::seed_from_u64(seed * 100 + u64::from(level));
            let rule = rule_for_level(RuleKind::Multiples, level, &T, &mut rng);
            let board = Board::generate(&Rules::One(rule), level, 6, 5, &T, &mut rng);
            let times = right_answers(&board);
            assert!(times.len() >= 6, "{rule:?}: {times:?}");
            assert!(times.values().all(|n| *n <= 1), "{rule:?}: {times:?}");
        }
    }
}

#[test]
fn same_seed_same_game() {
    let play = |seed| {
        let mut g = Game::new(cfg(Mode::Mixed, 4, seed));
        g.carry_on();
        let mut trace = Vec::new();
        for i in 0..1200 {
            if i % 20 == 0 {
                g.handle(Action::Move(
                    [Dir::Up, Dir::Left, Dir::Down, Dir::Right][i / 20 % 4],
                ));
            }
            g.tick(FRAME);
            if g.phase() != &Phase::Playing {
                g.carry_on();
            }
            trace.push(format!("{:?}{:?}", g.snarks(), g.warnings()));
        }
        let cells: Vec<(String, Option<Rule>)> = g
            .board
            .slots()
            .map(|(_, s)| (s.cell.label.clone(), s.cell.badge))
            .collect();
        (g.rules().to_vec(), cells, trace)
    };
    assert_eq!(play(42), play(42));
    assert_ne!(play(42).1, play(43).1);
}

/// Prints sample boards to eyeball the variety:
/// `cargo test sample_boards -- --ignored --nocapture`.
#[test]
#[ignore]
fn sample_boards() {
    let show = |rules: Rules, level: u32, rng: &mut StdRng| {
        let board = Board::generate(&rules, level, 6, 5, &T, rng);
        let titles: Vec<String> = rules.list().iter().map(Rule::title).collect();
        println!("level {level}: {}", titles.join(" · "));
        for y in 0..board.h {
            let row: Vec<String> = (0..board.w)
                .map(|x| {
                    let s = board.get(Pos { x, y }).unwrap();
                    let mark = if s.cell.correct { '*' } else { ' ' };
                    let badge = s.cell.badge.map(|r| r.badge()).unwrap_or_default();
                    format!("{badge:>4}{:>9}{mark}", s.cell.label)
                })
                .collect();
            println!("  {}", row.join(" "));
        }
    };
    let print = |mode: Mode, level: u32, seed: u64| {
        let mut rng = StdRng::seed_from_u64(seed);
        let rules = rules_for_level(mode, level, &T, &mut rng);
        show(rules, level, &mut rng);
    };
    println!("MULTIPLY TO MAKE 10 on level 1, once only 2×5 and 5×2");
    show(
        Rules::One(Rule::Using(Op::Mul, 10)),
        1,
        &mut StdRng::seed_from_u64(10),
    );
    println!("MULTIPLY TO MAKE 25 on level 1, whose one plain fact is 5×5");
    show(
        Rules::One(Rule::Using(Op::Mul, 25)),
        1,
        &mut StdRng::seed_from_u64(25),
    );
    println!("MULTIPLY TO MAKE 6 on level 1, with few right answers to pick from");
    show(
        Rules::One(Rule::Using(Op::Mul, 6)),
        1,
        &mut StdRng::seed_from_u64(6),
    );
    println!("Equals (* marks a right answer)");
    for (i, level) in [1, 2, 3, 4, 5, 6, 7, 8, 10, 12].into_iter().enumerate() {
        print(Mode::Equals, level, 100 + i as u64);
    }
    println!("Factors");
    for (i, level) in [1, 3, 6, 10].into_iter().enumerate() {
        print(Mode::Factors, level, 200 + i as u64);
    }
    println!("Mixed, each cell after its badge");
    for (i, level) in [1, 3, 5, 10].into_iter().enumerate() {
        print(Mode::Mixed, level, 400 + i as u64);
    }
    println!("Multiples tables, levels 1-10, one run per line");
    for seed in 0..8 {
        let mut rng = StdRng::seed_from_u64(300 + seed);
        let titles: Vec<String> = (1..=10)
            .map(
                |l| match rule_for_level(RuleKind::Multiples, l, &T, &mut rng) {
                    Rule::MultiplesOf(n) => format!("{n:>2}"),
                    r => r.title(),
                },
            )
            .collect();
        println!("  {}", titles.join(" "));
    }
    for (m, mode) in Mode::ALL
        .into_iter()
        .filter(|m| m.is_operation())
        .enumerate()
    {
        println!("{} (* marks a right answer)", mode.name());
        for (i, level) in [1, 4, 8, 12].into_iter().enumerate() {
            print(mode, level, 500 + 10 * m as u64 + i as u64);
        }
    }
}

// ---- explanations ----

#[test]
fn explanations_match_the_design() {
    let n = |x| Value::Num(x);
    assert_eq!(
        Rule::MultiplesOf(4).explain(&n(15)),
        "15 is not a multiple of 4: 4×3 = 12 and 4×4 = 16."
    );
    assert_eq!(
        Rule::FactorsOf(36).explain(&n(20)),
        "20 is not a factor of 36: 36 ÷ 20 = 1 remainder 16."
    );
    assert_eq!(
        Rule::Primes.explain(&n(1)),
        "1 is not prime: a prime has exactly two factors, 1 and itself."
    );
    assert_eq!(Rule::Primes.explain(&n(9)), "9 is not prime: 9 = 3×3.");
    assert_eq!(Rule::Primes.explain(&n(91)), "91 is not prime: 91 = 7×13.");
    assert_eq!(
        Rule::Equals(12).explain(&expr(8, Op::Add, 5)),
        "8+5 = 13, not 12."
    );
}

#[test]
fn explanations_are_short() {
    for mode in Mode::ALL {
        for level in 1..=12 {
            let mut rng = StdRng::seed_from_u64(level as u64);
            let rules = rules_for_level(mode, level, &T, &mut rng);
            for _ in 0..3 {
                let board = Board::generate(&rules, level, 6, 5, &T, &mut rng);
                for (_, s) in board.slots().filter(|(_, s)| !s.cell.correct) {
                    let text = rules::wrong_text(&s.rule, &s.value, s.cell.badge.is_some());
                    assert!(text.chars().count() <= 100, "{text}");
                }
            }
        }
    }
    for kind in SnarkKind::ALL {
        for badge in std::iter::once(None).chain(Ability::ALL.map(Some)) {
            let text = rules::caught_text(kind, badge);
            assert!(text.chars().count() <= 100, "{text}");
        }
    }
}

// ---- nommer, eating, scoring ----

#[test]
fn starts_in_level_intro_with_five_lives() {
    let mut g = Game::new(cfg(Mode::Multiples, 1, 1));
    assert_eq!(g.phase(), &Phase::LevelIntro);
    assert_eq!((g.lives(), g.score(), g.level()), (5, 0, 1));
    assert_eq!(g.nommer(), still(Pos { x: 3, y: 2 }));
    run(&mut g, 2.6);
    assert_eq!(g.phase(), &Phase::Playing);
}

#[test]
fn moves_animate_and_stop_at_edges() {
    let mut g = playing(Mode::Primes, 1, 2);
    g.handle(Action::Move(Dir::Right));
    let m = g.nommer();
    assert_eq!(
        (m.from, m.to, m.progress),
        (Pos { x: 3, y: 2 }, Pos { x: 4, y: 2 }, 0.0)
    );
    assert_eq!(g.take_events(), [GameEvent::Moved]);
    run(&mut g, 0.05);
    assert!((0.4..0.6).contains(&g.nommer().progress));
    run(&mut g, 0.06);
    assert_eq!(g.nommer().progress, 1.0);
    for _ in 0..5 {
        g.handle(Action::Move(Dir::Right));
    }
    assert_eq!(g.nommer().to, Pos { x: 5, y: 2 });

    g.handle(Action::TogglePause);
    assert_eq!(g.phase(), &Phase::Paused);
    g.handle(Action::Move(Dir::Left));
    assert_eq!(g.nommer().to, Pos { x: 5, y: 2 });
    g.handle(Action::TogglePause);
    assert_eq!(g.phase(), &Phase::Playing);
}

#[test]
fn correct_eat_scores_and_chomps() {
    let mut g = playing(Mode::Multiples, 3, 5);
    let (p, _) = cells(&g).into_iter().find(|(_, s)| s.cell.correct).unwrap();
    let before = g.remaining();
    put_nommer(&mut g, p);
    g.handle(Action::Eat);
    assert_eq!(g.score(), 15);
    assert_eq!(g.remaining(), before - 1);
    assert_eq!(g.cell(p), None);
    assert!(g.nommer_chomping());
    assert_eq!(g.take_events(), [GameEvent::CorrectEat]);
    run(&mut g, 0.25);
    assert!(!g.nommer_chomping());
    g.handle(Action::Eat); // empty cell: nothing happens
    assert_eq!(g.score(), 15);
    assert!(g.take_events().is_empty());
}

#[test]
fn wrong_eat_explains_and_costs_a_life() {
    let mut g = playing(Mode::Primes, 1, 5);
    let (p, s) = cells(&g)
        .into_iter()
        .find(|(_, s)| !s.cell.correct)
        .unwrap();
    put_nommer(&mut g, p);
    g.handle(Action::Eat);
    assert_eq!(g.lives(), 4);
    assert_eq!(g.take_events(), [GameEvent::WrongEat]);
    let Phase::Explaining(text) = g.phase().clone() else {
        panic!()
    };
    assert_eq!(text, Rule::Primes.explain(&s.value));
    assert_eq!(g.cell(p), Some(&s.cell), "the wrong value stays");
    assert_eq!(s.cell.badge, None, "one rule, no badges");
    g.carry_on();
    assert_eq!(g.phase(), &Phase::Playing);
}

/// A box ignores the keypress that opened it: a Continue (the Space that
/// ate, or its key repeat) the instant a box is up changes nothing, and
/// one after `timings.box_guard_secs` of frames dismisses it.
fn assert_box_guarded(g: &mut Game) {
    let guard = T.timings.box_guard_secs;
    assert!(guard > 0.0, "the guard is on");
    assert!(matches!(g.phase(), Phase::Explaining(_)), "{:?}", g.phase());
    let up = g.phase().clone();
    g.handle(Action::Continue);
    assert_eq!(g.phase(), &up, "the same frame");
    run(g, guard * 0.5);
    g.handle(Action::Continue);
    assert_eq!(g.phase(), &up, "inside the guard");
    run(g, guard * 0.5 + 2.0 / 60.0);
    g.handle(Action::Continue);
    assert!(
        !matches!(g.phase(), Phase::Explaining(_)),
        "after the guard"
    );
}

#[test]
fn a_catch_ignores_continue_until_the_box_guard_is_over() {
    let mut g = playing(Mode::Multiples, 1, 15);
    put_nommer(&mut g, Pos { x: 2, y: 0 });
    let mut rng = StdRng::seed_from_u64(0);
    g.snarks.push(Snark::enter(
        SnarkKind::Drifter,
        Pos { x: 0, y: 0 },
        Dir::Left,
        0.5,
        &T,
        &mut rng,
    ));
    run(&mut g, 1.05);
    assert!(g.take_events().contains(&GameEvent::Caught));
    assert_box_guarded(&mut g);
    assert_eq!(g.phase(), &Phase::Playing);
}

#[test]
fn a_shielded_catch_ignores_continue_until_the_box_guard_is_over() {
    let mut g = playing(Mode::Multiples, 1, 15);
    g.effects.shield = true;
    g.caught(SnarkKind::Stalker, None);
    assert_eq!(g.take_events(), [GameEvent::Shielded]);
    assert_box_guarded(&mut g);
    assert_eq!(g.phase(), &Phase::Playing);
}

#[test]
fn a_wrong_eat_ignores_continue_until_the_box_guard_is_over() {
    let mut g = playing(Mode::Primes, 1, 5);
    let (p, _) = cells(&g)
        .into_iter()
        .find(|(_, s)| !s.cell.correct)
        .unwrap();
    put_nommer(&mut g, p);
    g.handle(Action::Eat);
    assert_eq!(g.take_events(), [GameEvent::WrongEat]);
    assert_box_guarded(&mut g);
    assert_eq!(g.phase(), &Phase::Playing);
}

/// The guard starts afresh with each box: a second box, opened long after
/// the first, is guarded again.
#[test]
fn each_box_starts_its_own_guard() {
    let mut g = playing(Mode::Multiples, 1, 15);
    g.caught(SnarkKind::Stalker, None);
    run(&mut g, 2.0);
    g.handle(Action::Continue);
    assert_eq!(g.phase(), &Phase::Playing);
    g.caught(SnarkKind::Stalker, None);
    assert_box_guarded(&mut g);
}

/// The last life's box guards too, so the key that ate cannot fly past it
/// into the game over.
#[test]
fn the_last_lifes_box_is_guarded_before_the_game_over() {
    let mut g = playing(Mode::Multiples, 1, 15);
    g.lives = 1;
    g.caught(SnarkKind::Stalker, None);
    g.handle(Action::Continue);
    assert!(matches!(g.phase(), Phase::Explaining(_)));
    run(&mut g, T.timings.box_guard_secs + 0.05);
    g.handle(Action::Continue);
    assert_eq!(g.phase(), &Phase::GameOver);
}

#[test]
fn game_over_after_the_last_life() {
    let mut g = playing(Mode::Primes, 1, 6);
    g.lives = 1;
    let (p, _) = cells(&g)
        .into_iter()
        .find(|(_, s)| !s.cell.correct)
        .unwrap();
    put_nommer(&mut g, p);
    g.handle(Action::Eat);
    assert!(matches!(g.phase(), Phase::Explaining(_)));
    g.take_events();
    g.carry_on();
    assert_eq!(g.phase(), &Phase::GameOver);
    assert_eq!(g.take_events(), [GameEvent::GameOver]);
    g.carry_on();
    run(&mut g, 1.0);
    assert_eq!(g.phase(), &Phase::GameOver);
}

#[test]
fn extra_life_every_thousand_points_up_to_eight() {
    let mut g = playing(Mode::Primes, 1, 7);
    g.add_score(999);
    assert_eq!(g.lives(), 5);
    g.add_score(1);
    assert_eq!(g.lives(), 6);
    assert_eq!(g.take_events(), [GameEvent::ExtraLife]);
    g.add_score(3000);
    assert_eq!(g.lives(), 8);
    g.add_score(5000);
    assert_eq!(g.lives(), 8);
    assert_eq!(g.next_life_at, 10_000);
}

// ---- levels ----

#[test]
fn clearing_a_level_gives_a_bonus_and_moves_on() {
    let mut g = playing(Mode::Factors, 2, 8);
    let correct = g.remaining() as u64;
    eat_all_correct(&mut g);
    assert_eq!(g.phase(), &Phase::LevelClear);
    assert_eq!(g.score(), correct * 10 + 50);
    assert!(g.take_events().contains(&GameEvent::LevelClear));
    run(&mut g, 1.4);
    assert_eq!(g.phase(), &Phase::LevelClear);
    run(&mut g, 0.2);
    assert_eq!(g.phase(), &Phase::LevelIntro);
    assert_eq!(g.level(), 3);
    assert!(g.remaining() > 0);
    assert_eq!(g.nommer(), still(Pos { x: 3, y: 2 }));
}

#[test]
fn intermission_after_every_third_level() {
    let mut g = playing_without_gates(Mode::Mixed, 3, 9);
    eat_all_correct(&mut g);
    g.take_events();
    run(&mut g, 1.6);
    assert_eq!(g.phase(), &Phase::Intermission);
    assert_eq!(g.take_events(), [GameEvent::Intermission]);
    assert_eq!(g.level(), 3);
    run(&mut g, 6.1);
    assert_eq!(g.phase(), &Phase::LevelIntro);
    assert_eq!(g.level(), 4);
    let kinds: Vec<RuleKind> = g.rules().iter().map(Rule::kind).collect();
    assert_eq!(kinds, T.mixed_kinds(4), "level 4 deals its own kinds");

    // Continue skips it, and levels 4 and 5 go straight on.
    for level in 4..=6 {
        g.carry_on();
        g.spawn_secs = 1e9;
        eat_all_correct(&mut g);
        run(&mut g, 1.6);
        if level == 6 {
            assert_eq!(g.phase(), &Phase::Intermission);
            g.carry_on();
        }
        assert_eq!(g.phase(), &Phase::LevelIntro);
        assert_eq!(g.level(), level + 1);
    }
}

// ---- snarks ----

#[test]
fn difficulty_formulas() {
    let close = |a: f32, b: f32| (a - b).abs() < 1e-4;
    let table = [
        (1, 1, 7.4, 1.03),
        (4, 3, 5.6, 0.82),
        (8, 5, 3.2, 0.54),
        (12, 5, 2.5, 0.35),
    ];
    for (level, max, gap, step) in table {
        assert_eq!(T.max_snarks(level), max, "L{level}");
        assert!(close(T.spawn_gap(level), gap), "L{level}");
        assert!(close(T.step_secs(level), step), "L{level}");
    }
    let mut rng = StdRng::seed_from_u64(1);
    for _ in 0..100 {
        let g = rules::jittered_gap(&T, 4, &mut rng);
        assert!((5.6 * 0.8 - 1e-4..=5.6 * 1.2 + 1e-4).contains(&g));
    }
    let s = Snark::enter(
        SnarkKind::Stalker,
        Pos::default(),
        Dir::Up,
        0.5,
        &T,
        &mut rng,
    );
    assert!(close(s.step_secs, 0.7));
}

#[test]
fn snark_kinds_join_level_by_level() {
    for level in 1..=4 {
        let mut g = playing(Mode::Primes, level, 10);
        g.try_spawn();
        let w = g.warnings()[0];
        assert_eq!(w.kind.first_level(&T), level);
        for _ in 0..30 {
            g.warnings.clear();
            g.try_spawn();
            assert!(g.warnings()[0].kind.first_level(&T) <= level);
        }
    }
}

#[test]
fn warning_never_at_the_nommer() {
    let mut g = playing(Mode::Multiples, 20, 11);
    let edge: Vec<Pos> = (0..6)
        .flat_map(|x| [Pos { x, y: 0 }, Pos { x, y: 4 }])
        .chain((0..5).flat_map(|y| [Pos { x: 0, y }, Pos { x: 5, y }]))
        .collect();
    for _ in 0..20 {
        for &p in &edge {
            put_nommer(&mut g, p);
            g.warnings.clear();
            g.snarks.clear();
            g.try_spawn();
            assert_eq!(g.take_events(), [GameEvent::SnarkWarning]);
            let w = g.warnings()[0];
            assert_ne!(w.cell, p);
            let on_edge = match w.edge {
                Dir::Up => w.cell.y == 0,
                Dir::Down => w.cell.y == 4,
                Dir::Left => w.cell.x == 0,
                Dir::Right => w.cell.x == 5,
            };
            assert!(on_edge, "{w:?}");
        }
    }
}

#[test]
fn spawns_respect_the_cap() {
    let mut g = playing(Mode::Multiples, 1, 12);
    g.try_spawn();
    g.try_spawn();
    assert_eq!(g.warnings().len(), 1);
}

#[test]
fn drifter_enters_crosses_and_leaves() {
    let mut g = playing(Mode::Multiples, 1, 13);
    put_nommer(&mut g, Pos { x: 3, y: 4 });
    g.warnings.push(Warning {
        cell: Pos { x: 0, y: 1 },
        edge: Dir::Left,
        kind: SnarkKind::Drifter,
        remaining: 1.5,
    });
    run(&mut g, 1.45);
    assert!(g.snarks().is_empty());
    run(&mut g, 0.1);
    let s = g.snarks()[0];
    assert_eq!(s.motion.from, Pos { x: -1, y: 1 });
    assert_eq!(s.motion.to, Pos { x: 0, y: 1 });
    assert!(g.warnings().is_empty());
    let step = T.step_secs(1);
    run(&mut g, step);
    let s = g.snarks()[0];
    assert_eq!(
        (s.motion.from, s.motion.to),
        (Pos { x: 0, y: 1 }, Pos { x: 1, y: 1 })
    );
    assert_eq!(s.frame, 1);
    run(&mut g, step * 5.0);
    assert_eq!(
        g.snarks()[0].motion.to,
        Pos { x: 6, y: 1 },
        "steps off the board"
    );
    run(&mut g, step);
    assert!(g.snarks().is_empty(), "removed once gone");
    assert_eq!(g.phase(), &Phase::Playing);
}

#[test]
fn snarks_freeze_outside_playing() {
    let mut g = playing(Mode::Multiples, 1, 14);
    put_nommer(&mut g, Pos { x: 3, y: 4 });
    g.snarks.push(Snark::enter(
        SnarkKind::Drifter,
        Pos { x: 0, y: 0 },
        Dir::Left,
        1.0,
        &T,
        &mut StdRng::seed_from_u64(0),
    ));
    run(&mut g, 0.5);
    let before = g.snarks();
    g.handle(Action::TogglePause);
    run(&mut g, 3.0);
    assert_eq!(g.snarks(), before);
}

#[test]
fn snark_stepping_onto_the_nommer_costs_a_life() {
    let mut g = playing(Mode::Multiples, 1, 15);
    put_nommer(&mut g, Pos { x: 2, y: 0 });
    let mut rng = StdRng::seed_from_u64(0);
    g.snarks.push(Snark::enter(
        SnarkKind::Drifter,
        Pos { x: 0, y: 0 },
        Dir::Left,
        0.5,
        &T,
        &mut rng,
    ));
    g.warnings.push(Warning {
        cell: Pos { x: 5, y: 4 },
        edge: Dir::Right,
        kind: SnarkKind::Drifter,
        remaining: 9.0,
    });
    run(&mut g, 1.05);
    assert_eq!(g.lives(), 4);
    assert!(g.take_events().contains(&GameEvent::Caught));
    assert!(g.snarks().is_empty() && g.warnings().is_empty());
    assert!(g.spawn_secs < 10.0, "spawn timer restarted");
    let Phase::Explaining(text) = g.phase() else {
        panic!()
    };
    assert!(text.contains("Drifter"));
    g.carry_on();
    assert_eq!(g.phase(), &Phase::Playing);
}

#[test]
fn walking_into_a_snark_costs_a_life() {
    let mut g = playing(Mode::Multiples, 1, 16);
    put_nommer(&mut g, Pos { x: 2, y: 2 });
    let mut rng = StdRng::seed_from_u64(0);
    g.snarks.push(Snark::enter(
        SnarkKind::Hopper,
        Pos { x: 3, y: 2 },
        Dir::Up,
        5.0,
        &T,
        &mut rng,
    ));
    g.handle(Action::Move(Dir::Right));
    assert_eq!(g.lives(), 4);
    assert_eq!(g.take_events(), [GameEvent::Moved, GameEvent::Caught]);
    assert!(g.snarks().is_empty());
}

#[test]
fn stalker_closes_in() {
    let mut g = playing(Mode::Multiples, 3, 17);
    put_nommer(&mut g, Pos { x: 5, y: 4 });
    let mut rng = StdRng::seed_from_u64(0);
    g.snarks.push(Snark::enter(
        SnarkKind::Stalker,
        Pos { x: 0, y: 0 },
        Dir::Up,
        0.5,
        &T,
        &mut rng,
    ));
    run(&mut g, 20.0);
    assert_eq!(g.lives(), 4, "a Stalker left alone catches a still Nommer");
}

#[test]
fn hopper_and_scrambler_eventually_leave() {
    for kind in [SnarkKind::Hopper, SnarkKind::Scrambler] {
        let mut g = playing(Mode::Multiples, 4, 18);
        // Keep the Nommer out of the way in a far corner.
        put_nommer(&mut g, Pos { x: 5, y: 4 });
        let mut rng = StdRng::seed_from_u64(1);
        g.snarks.push(Snark::enter(
            kind,
            Pos { x: 0, y: 0 },
            Dir::Up,
            0.4,
            &T,
            &mut rng,
        ));
        run(&mut g, 15.0);
        assert!(g.snarks().is_empty() || g.lives() < 5, "{kind:?}");
    }
}

#[test]
fn scrambler_replaces_values_it_leaves() {
    let mut g = playing(Mode::Primes, 4, 19);
    put_nommer(&mut g, Pos { x: 5, y: 4 });
    let left = Pos { x: 0, y: 0 };
    // 1000 is beyond any PRIMES board, so a fresh draw can't repeat it.
    g.board
        .set(left, Slot::new(&Rule::Primes, Value::Num(1000)));
    let mut rng = StdRng::seed_from_u64(2);
    g.snarks.push(Snark::enter(
        SnarkKind::Scrambler,
        left,
        Dir::Up,
        0.5,
        &T,
        &mut rng,
    ));
    run(&mut g, 0.55);
    assert_eq!(g.phase(), &Phase::Playing);
    assert_ne!(g.snarks()[0].motion.to, left, "it has stepped on");
    let new = g.board.get(left).unwrap();
    assert_ne!(new.cell.label, "1000");
    assert_eq!(new.cell.correct, Rule::Primes.fits(&new.value));

    // An eaten cell stays empty when a Scrambler leaves it.
    let mut g = playing(Mode::Primes, 4, 20);
    put_nommer(&mut g, Pos { x: 5, y: 4 });
    g.board.take(left);
    g.snarks.push(Snark::enter(
        SnarkKind::Scrambler,
        left,
        Dir::Up,
        0.5,
        &T,
        &mut rng,
    ));
    run(&mut g, 0.55);
    assert_eq!(g.cell(left), None);
}

#[test]
fn scrambling_away_the_last_correct_cell_clears_the_level() {
    let start = Pos { x: 0, y: 0 };
    // The replacement is correct 40% of the time: try seeds until one
    // draws a wrong value, and check both outcomes on the way.
    let mut cleared = false;
    for seed in 0..20 {
        let mut g = playing_without_gates(Mode::Primes, 4, seed);
        put_nommer(&mut g, Pos { x: 5, y: 4 });
        // Leave a single correct cell, where the Scrambler starts.
        for (p, s) in cells(&g) {
            if s.cell.correct {
                g.board.take(p);
            }
        }
        g.board.set(start, Slot::new(&Rule::Primes, Value::Num(7)));
        assert_eq!(g.remaining(), 1);
        let mut rng = StdRng::seed_from_u64(seed);
        g.snarks.push(Snark::enter(
            SnarkKind::Scrambler,
            start,
            Dir::Up,
            0.5,
            &T,
            &mut rng,
        ));
        run(&mut g, 0.55);
        if g.remaining() == 0 {
            assert_eq!(g.phase(), &Phase::LevelClear);
            assert!(g.take_events().contains(&GameEvent::LevelClear));
            cleared = true;
        } else {
            assert_eq!(g.phase(), &Phase::Playing, "a new correct cell counts");
        }
    }
    assert!(cleared);
}

#[test]
fn spawning_happens_in_play() {
    let mut g = Game::new(cfg(Mode::Multiples, 6, 22));
    g.carry_on();
    let mut warned = false;
    for _ in 0..(60 * 30) {
        g.tick(FRAME);
        if g.take_events().contains(&GameEvent::SnarkWarning) {
            warned = true;
        }
        if g.phase() != &Phase::Playing {
            g.carry_on();
        }
    }
    assert!(warned);
}

// ---- hints ----

/// A PRIMES game in play with the Nommer at (2, 2) and only `correct`
/// cells fitting the rule; every other cell holds 4.
fn hint_game(correct: &[Pos]) -> Game {
    let mut g = playing(Mode::Primes, 1, 40);
    put_nommer(&mut g, Pos { x: 2, y: 2 });
    for (p, _) in cells(&g) {
        let v = if correct.contains(&p) { 7 } else { 4 };
        g.board.set(p, Slot::new(&Rule::Primes, Value::Num(v)));
    }
    g
}

/// Runs until just past the current wait.
fn wait_out(g: &mut Game) {
    let left = g.gaze.delay - g.gaze.still_secs;
    run(g, left + 0.05);
}

#[test]
fn hint_delay_is_two_to_five_seconds() {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for seed in 0..400 {
        let mut g = Game::new(cfg(Mode::Primes, 1, seed));
        for _ in 0..5 {
            let d = g.gaze.delay;
            assert!((2.0..=5.0).contains(&d), "seed {seed}: {d}");
            (lo, hi) = (lo.min(d), hi.max(d));
            g.gaze.restart(&T);
        }
    }
    // Spread over the whole range, not stuck at one value.
    assert!(lo < 2.1 && hi > 4.9, "{lo}..{hi}");
}

#[test]
fn gaze_comes_after_the_delay() {
    let mut g = hint_game(&[Pos { x: 4, y: 2 }]);
    let delay = g.gaze.delay;
    run(&mut g, delay - 0.1);
    assert_eq!(g.nommer_gaze(), None);
    run(&mut g, 0.15);
    assert_eq!(g.nommer_gaze(), Some(Dir::Right));
}

#[test]
fn every_move_resets_the_gaze() {
    let mut g = hint_game(&[Pos { x: 2, y: 4 }]);
    wait_out(&mut g);
    assert_eq!(g.nommer_gaze(), Some(Dir::Down));
    let before = g.gaze.delay;
    g.handle(Action::Move(Dir::Left));
    assert_eq!(g.nommer_gaze(), None);
    assert_eq!(g.gaze.still_secs, 0.0);
    // The new wait is drawn afresh, and counts only once the slide ends.
    assert_ne!(g.gaze.delay, before);
    run(&mut g, 0.08);
    assert_eq!(g.gaze.still_secs, 0.0);
    run(&mut g, 0.05);
    assert!(g.gaze.still_secs > 0.0);

    // A move blocked at the edge resets it too.
    put_nommer(&mut g, Pos { x: 0, y: 4 });
    wait_out(&mut g);
    assert_eq!(g.nommer_gaze(), Some(Dir::Right));
    g.handle(Action::Move(Dir::Left));
    assert_eq!(g.nommer().to, Pos { x: 0, y: 4 }, "blocked");
    assert_eq!(g.nommer_gaze(), None);
    assert_eq!(g.gaze.still_secs, 0.0);
}

#[test]
fn eating_resets_the_gaze() {
    let target = Pos { x: 3, y: 2 };
    let mut g = hint_game(&[Pos { x: 2, y: 2 }, target]);
    wait_out(&mut g);
    assert_eq!(
        g.nommer_gaze(),
        Some(Dir::Down),
        "standing on a right answer"
    );
    g.handle(Action::Eat);
    assert_eq!(g.take_events(), [GameEvent::CorrectEat]);
    assert_eq!(g.nommer_gaze(), None);
    // The next peek goes to the cell that is left.
    wait_out(&mut g);
    assert_eq!(g.nommer_gaze(), Some(Dir::Right));
}

#[test]
fn gaze_only_reaches_three_moves() {
    // (5, 3) is 4 moves away; (5, 2) is 3.
    let mut g = hint_game(&[Pos { x: 5, y: 3 }]);
    wait_out(&mut g);
    run(&mut g, 3.0);
    assert_eq!(g.nommer_gaze(), None);
    let mut g = hint_game(&[Pos { x: 5, y: 2 }]);
    wait_out(&mut g);
    assert_eq!(g.nommer_gaze(), Some(Dir::Right));
}

#[test]
fn gaze_looks_along_the_farther_axis() {
    let at = Pos { x: 2, y: 2 };
    let look = |dx, dy| {
        hints::look(
            at,
            Pos {
                x: 2 + dx,
                y: 2 + dy,
            },
        )
    };
    assert_eq!(look(0, 0), Dir::Down);
    assert_eq!(look(2, 1), Dir::Right);
    assert_eq!(look(-1, -3), Dir::Up);
    assert_eq!(look(0, 2), Dir::Down);
    assert_eq!(look(-2, 0), Dir::Left);
    // A true diagonal looks sideways.
    assert_eq!(look(1, 1), Dir::Right);
    assert_eq!(look(-1, -1), Dir::Left);
}

#[test]
fn a_tie_keeps_the_current_target() {
    let (left, right) = (Pos { x: 1, y: 2 }, Pos { x: 3, y: 2 });
    let mut g = hint_game(&[right]);
    wait_out(&mut g);
    assert_eq!(g.nommer_gaze(), Some(Dir::Right));
    // A cell just as near turns correct (as a Scrambler might make it):
    // the eyes stay where they are.
    g.board.set(left, Slot::new(&Rule::Primes, Value::Num(7)));
    run(&mut g, 0.5);
    assert_eq!(g.nommer_gaze(), Some(Dir::Right));
    // The target turns wrong: the eyes move to the one left.
    g.board.set(right, Slot::new(&Rule::Primes, Value::Num(4)));
    run(&mut g, 0.05);
    assert_eq!(g.nommer_gaze(), Some(Dir::Left));
    // None left in reach: straight ahead again.
    g.board.set(left, Slot::new(&Rule::Primes, Value::Num(4)));
    run(&mut g, 0.05);
    assert_eq!(g.nommer_gaze(), None);

    // With no current target, a tie goes to the first in reading order.
    let (up, down) = (Pos { x: 2, y: 1 }, Pos { x: 2, y: 3 });
    let mut g = hint_game(&[down, right, up, left]);
    wait_out(&mut g);
    assert_eq!(g.nommer_gaze(), Some(Dir::Up));
}

#[test]
fn a_nearer_answer_wins() {
    let mut g = hint_game(&[Pos { x: 2, y: 0 }, Pos { x: 3, y: 3 }]);
    wait_out(&mut g);
    // Both are 2 moves away: reading order picks (2, 0), above.
    assert_eq!(g.nommer_gaze(), Some(Dir::Up));
    let mut g = hint_game(&[Pos { x: 2, y: 0 }, Pos { x: 3, y: 2 }]);
    wait_out(&mut g);
    // (3, 2) is 1 move away, nearer than (2, 0).
    assert_eq!(g.nommer_gaze(), Some(Dir::Right));
}

#[test]
fn the_gaze_timer_freezes_outside_playing() {
    let mut g = hint_game(&[Pos { x: 2, y: 3 }]);
    let delay = g.gaze.delay;
    run(&mut g, delay / 2.0);
    let waited = g.gaze.still_secs;
    g.handle(Action::TogglePause);
    run(&mut g, 10.0);
    assert_eq!(g.gaze.still_secs, waited);
    g.handle(Action::TogglePause);
    assert_eq!(g.nommer_gaze(), None);
    wait_out(&mut g);
    assert_eq!(g.nommer_gaze(), Some(Dir::Down));
}

#[test]
fn hints_off_never_gaze() {
    let mut g = hint_game(&[Pos { x: 2, y: 2 }, Pos { x: 3, y: 2 }]);
    g.cfg.hints = false;
    run(&mut g, 12.0);
    assert_eq!(g.nommer_gaze(), None);
    assert_eq!(g.gaze.still_secs, 0.0, "the timer does not run");
}

// ---- marks ----

/// A PRIMES game in play at `level`, the Nommer on a wrong 4 at (2, 2)
/// beside a right 7 at (3, 2).
fn mark_game(level: u32) -> Game {
    let mut g = playing(Mode::Primes, level, 50);
    put_nommer(&mut g, Pos { x: 2, y: 2 });
    g.board
        .set(Pos { x: 2, y: 2 }, Slot::new(&Rule::Primes, Value::Num(4)));
    g.board
        .set(Pos { x: 3, y: 2 }, Slot::new(&Rule::Primes, Value::Num(7)));
    g
}

#[test]
fn x_toggles_a_guess_mark() {
    let mut g = mark_game(1);
    let here = Pos { x: 2, y: 2 };
    assert_eq!(g.mark(here), None);
    g.handle(Action::ToggleMark);
    assert_eq!(g.mark(here), Some(Mark::Guess));
    assert!(g.marked(here));
    assert_eq!(g.take_events(), [GameEvent::Marked]);
    g.handle(Action::ToggleMark);
    assert_eq!(g.mark(here), None);
    assert_eq!(g.take_events(), [GameEvent::Unmarked]);
    assert_eq!((g.lives(), g.score()), (5, 0), "marking is free");
}

#[test]
fn a_marked_cell_cannot_be_eaten() {
    for (cell, correct) in [(Pos { x: 2, y: 2 }, false), (Pos { x: 3, y: 2 }, true)] {
        let mut g = mark_game(1);
        put_nommer(&mut g, cell);
        g.handle(Action::ToggleMark);
        g.take_events();
        let (left, cell_before) = (g.remaining(), g.cell(cell).cloned());
        g.handle(Action::Eat);
        assert!(g.take_events().is_empty(), "correct={correct}");
        assert_eq!(g.phase(), &Phase::Playing);
        assert_eq!((g.lives(), g.score(), g.remaining()), (5, 0, left));
        assert_eq!(g.cell(cell).cloned(), cell_before);
        assert!(!g.nommer_chomping());
        assert_eq!(g.mark(cell), Some(Mark::Guess));
    }
}

#[test]
fn marking_an_empty_cell_does_nothing() {
    let mut g = mark_game(1);
    let here = Pos { x: 2, y: 2 };
    g.board.take(here);
    g.handle(Action::ToggleMark);
    assert_eq!(g.mark(here), None);
    assert!(g.take_events().is_empty());
}

#[test]
fn marks_freeze_outside_playing() {
    let mut g = mark_game(1);
    let here = Pos { x: 2, y: 2 };
    g.handle(Action::TogglePause);
    g.handle(Action::ToggleMark);
    assert_eq!(g.mark(here), None);
    g.handle(Action::TogglePause);
    g.handle(Action::ToggleMark);
    g.handle(Action::TogglePause);
    g.handle(Action::ToggleMark);
    assert_eq!(g.mark(here), Some(Mark::Guess));
    assert_eq!(g.take_events(), [GameEvent::Marked]);
}

#[test]
fn a_scrambler_clears_either_mark() {
    for mark in [Mark::Guess, Mark::Proven] {
        let mut g = playing(Mode::Primes, 4, 19);
        put_nommer(&mut g, Pos { x: 5, y: 4 });
        let left = Pos { x: 0, y: 0 };
        g.board
            .set(left, Slot::new(&Rule::Primes, Value::Num(1000)));
        g.board.set_mark(left, Some(mark));
        assert_eq!(g.mark(left), Some(mark));
        let mut rng = StdRng::seed_from_u64(2);
        g.snarks.push(Snark::enter(
            SnarkKind::Scrambler,
            left,
            Dir::Up,
            0.5,
            &T,
            &mut rng,
        ));
        run(&mut g, 0.55);
        assert_ne!(g.cell(left).unwrap().label, "1000", "a new value");
        assert_eq!(g.mark(left), None, "{mark:?}");
    }
}

#[test]
fn a_level_clear_clears_all_marks() {
    let mut g = playing(Mode::Factors, 2, 8);
    let wrong: Vec<Pos> = cells(&g)
        .into_iter()
        .filter(|(_, s)| !s.cell.correct)
        .map(|(p, _)| p)
        .take(2)
        .collect();
    for &p in &wrong {
        put_nommer(&mut g, p);
        g.handle(Action::ToggleMark);
    }
    g.board.set_mark(wrong[1], Some(Mark::Proven));
    eat_all_correct(&mut g);
    assert_eq!(g.phase(), &Phase::LevelClear);
    for p in wrong {
        assert!(g.cell(p).is_some(), "the wrong values stay");
        assert_eq!(g.mark(p), None);
    }
}

#[test]
fn a_wrong_eat_proves_the_mark_through_level_five() {
    let here = Pos { x: 2, y: 2 };
    let mut g = mark_game(5);
    g.handle(Action::Eat);
    assert_eq!(g.take_events(), [GameEvent::WrongEat]);
    assert_eq!(g.mark(here), None, "not while the box is up");
    g.carry_on();
    assert_eq!(g.mark(here), Some(Mark::Proven));

    // Locked: X does nothing, and it can't be eaten.
    g.handle(Action::ToggleMark);
    assert_eq!(g.mark(here), Some(Mark::Proven));
    g.handle(Action::Eat);
    assert!(g.take_events().is_empty());
    assert_eq!((g.phase(), g.lives()), (&Phase::Playing, 4));
}

#[test]
fn no_proven_mark_after_level_five() {
    let here = Pos { x: 2, y: 2 };
    let mut g = mark_game(6);
    g.handle(Action::Eat);
    g.carry_on();
    assert_eq!(g.phase(), &Phase::Playing);
    assert_eq!(g.mark(here), None);
    // The player's own cross still works.
    g.take_events();
    g.handle(Action::ToggleMark);
    assert_eq!(g.mark(here), Some(Mark::Guess));
    assert_eq!(g.take_events(), [GameEvent::Marked]);
}

#[test]
fn a_caught_nommer_proves_nothing() {
    // Only a wrong eat proves a number wrong; a Snark catch leaves the
    // cell under the Nommer as it was.
    let here = Pos { x: 2, y: 2 };
    let mut g = mark_game(1);
    g.snarks.push(Snark::enter(
        SnarkKind::Hopper,
        Pos { x: 3, y: 2 },
        Dir::Up,
        5.0,
        &T,
        &mut StdRng::seed_from_u64(0),
    ));
    g.handle(Action::Move(Dir::Right));
    g.carry_on();
    assert_eq!(g.mark(here), None);
    assert_eq!(g.mark(Pos { x: 3, y: 2 }), None);
}

#[test]
fn a_marked_right_answer_can_still_draw_the_gaze() {
    let right = Pos { x: 3, y: 2 };
    let mut g = hint_game(&[right]);
    g.board.set_mark(right, Some(Mark::Guess));
    wait_out(&mut g);
    assert_eq!(g.nommer_gaze(), Some(Dir::Right));
}

// ---- legs ----

/// The default leg linger, `Timings::legs_linger_secs`, in seconds.
const LINGER: f32 = 0.3;

#[test]
fn legs_come_out_while_moving_then_tuck_away() {
    let mut g = playing(Mode::Primes, 1, 2);
    assert_eq!(g.nommer_legs(), None, "tucked at the start");
    g.handle(Action::Move(Dir::Right));
    let frame = g.nommer_legs();
    assert!(frame.is_some(), "out as soon as it moves");
    run(&mut g, 0.05);
    assert_eq!(g.nommer_legs(), frame, "mid-slide");
    // The slide ends at 0.1 s; the legs linger 0.3 s after that.
    run(&mut g, 0.05 + LINGER - 0.05);
    assert_eq!(g.nommer_legs(), frame, "still lingering");
    run(&mut g, 0.1);
    assert_eq!(g.nommer_legs(), None, "tucked away");
}

#[test]
fn a_move_during_the_linger_keeps_the_legs_out() {
    let mut g = playing(Mode::Primes, 1, 2);
    g.handle(Action::Move(Dir::Right));
    let first = g.nommer_legs().unwrap();
    run(&mut g, 0.1 + LINGER - 0.1);
    g.handle(Action::Move(Dir::Left));
    let second = g.nommer_legs().unwrap();
    assert_ne!(first, second, "the other foot forward");
    run(&mut g, 0.1 + LINGER - 0.05);
    assert_eq!(g.nommer_legs(), Some(second), "the linger restarted");
    run(&mut g, 0.1);
    assert_eq!(g.nommer_legs(), None);
}

#[test]
fn a_blocked_move_puts_no_legs_out() {
    let mut g = playing(Mode::Primes, 1, 2);
    put_nommer(&mut g, Pos { x: 5, y: 2 });
    g.handle(Action::Move(Dir::Right));
    assert_eq!(g.nommer_legs(), None);
}

#[test]
fn legs_freeze_outside_playing() {
    let mut g = playing(Mode::Primes, 1, 2);
    g.handle(Action::Move(Dir::Down));
    run(&mut g, 0.2);
    let frame = g.nommer_legs();
    g.handle(Action::TogglePause);
    run(&mut g, 5.0);
    assert_eq!(g.nommer_legs(), frame);
    g.handle(Action::TogglePause);
    run(&mut g, LINGER);
    assert_eq!(g.nommer_legs(), None);
}

#[test]
fn eating_leaves_the_legs_alone() {
    // Onto the right 7 at (3, 2), legs out: eating keeps them out.
    let mut g = mark_game(1);
    g.handle(Action::Move(Dir::Right));
    run(&mut g, 0.15);
    let frame = g.nommer_legs();
    assert!(frame.is_some());
    g.handle(Action::Eat);
    assert_eq!(g.take_events(), [GameEvent::Moved, GameEvent::CorrectEat]);
    assert_eq!(g.nommer_legs(), frame);
    // And once tucked, eating does not bring them out.
    run(&mut g, LINGER);
    assert_eq!(g.nommer_legs(), None);
    put_nommer(&mut g, Pos { x: 3, y: 3 });
    g.board
        .set(Pos { x: 3, y: 3 }, Slot::new(&Rule::Primes, Value::Num(11)));
    g.handle(Action::Eat);
    assert_eq!(g.nommer_legs(), None);
}

#[test]
fn a_new_level_starts_with_legs_tucked() {
    let mut g = playing(Mode::Factors, 2, 8);
    g.handle(Action::Move(Dir::Up));
    eat_all_correct(&mut g);
    run(&mut g, 1.6);
    assert_eq!(g.phase(), &Phase::LevelIntro);
    assert_eq!(g.nommer_legs(), None);
}

// ---- ghosts ----

/// A PRIMES game in play with the Nommer on a 7 at (2, 2), another 7 at
/// (3, 2) and 4 everywhere else.
fn ghost_game() -> Game {
    hint_game(&[Pos { x: 2, y: 2 }, Pos { x: 3, y: 2 }])
}

#[test]
fn a_correct_eat_leaves_a_ghost_of_its_label() {
    let here = Pos { x: 2, y: 2 };
    let mut g = ghost_game();
    assert_eq!(g.ghost(here), None);
    g.handle(Action::Eat);
    assert_eq!(g.take_events(), [GameEvent::CorrectEat]);
    assert_eq!(g.cell(here), None);
    assert_eq!(g.ghost(here), Some("7"));
    // The slot behind it is kept whole for a Reviver.
    let kept = g.board.ghost_slot(here).unwrap();
    assert!(kept.cell.correct);
    assert_eq!(kept.value, Value::Num(7));
    // Only the eaten cell has one.
    assert_eq!(g.ghost(Pos { x: 3, y: 2 }), None);
    assert_eq!(g.ghost(Pos { x: 0, y: 0 }), None);
}

#[test]
fn a_wrong_eat_leaves_no_ghost() {
    let here = Pos { x: 2, y: 2 };
    let mut g = ghost_game();
    g.board.set(here, Slot::new(&Rule::Primes, Value::Num(4)));
    g.handle(Action::Eat);
    assert_eq!(g.take_events(), [GameEvent::WrongEat]);
    g.carry_on();
    assert_eq!(g.ghost(here), None);
    assert!(g.cell(here).is_some());
}

#[test]
fn a_ghost_cannot_be_eaten_and_is_not_remaining() {
    let here = Pos { x: 2, y: 2 };
    let mut g = ghost_game();
    g.handle(Action::Eat);
    g.take_events();
    assert_eq!(g.remaining(), 1);
    let score = g.score();
    g.handle(Action::Eat);
    assert!(g.take_events().is_empty());
    assert_eq!((g.score(), g.remaining(), g.lives()), (score, 1, 5));
    assert_eq!(g.ghost(here), Some("7"));
    // Nor can it be crossed out.
    g.handle(Action::ToggleMark);
    assert!(g.take_events().is_empty());
}

#[test]
fn hints_ignore_ghosts() {
    let mut g = ghost_game();
    g.handle(Action::Eat);
    wait_out(&mut g);
    // The ghost underfoot is nearest at distance 0, but the eyes go to
    // the live cell next door.
    assert_eq!(g.gaze.target, Some(Pos { x: 3, y: 2 }));
    assert_eq!(g.nommer_gaze(), Some(Dir::Right));
}

#[test]
fn clearing_the_level_clears_the_ghosts() {
    let mut g = ghost_game();
    g.handle(Action::Eat);
    put_nommer(&mut g, Pos { x: 3, y: 2 });
    g.handle(Action::Eat);
    assert_eq!(g.phase(), &Phase::LevelClear);
    for p in grid_cells(&g) {
        assert_eq!(g.ghost(p), None, "{p:?}");
    }
    g.carry_on();
    g.carry_on();
    for p in grid_cells(&g) {
        assert_eq!(g.ghost(p), None, "{p:?}");
    }
}

#[test]
fn a_scrambler_leaves_a_ghost_cell_empty() {
    let left = Pos { x: 0, y: 0 };
    let mut g = playing(Mode::Primes, 4, 21);
    put_nommer(&mut g, Pos { x: 5, y: 4 });
    g.board.set(left, Slot::new(&Rule::Primes, Value::Num(7)));
    g.board.eat_correct(left);
    assert_eq!(g.ghost(left), Some("7"));
    let mut rng = StdRng::seed_from_u64(2);
    g.snarks.push(Snark::enter(
        SnarkKind::Scrambler,
        left,
        Dir::Up,
        0.5,
        &T,
        &mut rng,
    ));
    run(&mut g, 0.55);
    assert_ne!(
        g.snarks()[0].motion.to,
        left,
        "the Scrambler must have stepped off"
    );
    assert_eq!(g.cell(left), None);
    assert_eq!(g.ghost(left), Some("7"));
}

// ---- determinism ----

/// FNV-1a over bytes: a digest that stays the same across Rust versions,
/// unlike `DefaultHasher`.
fn fnv1a(hash: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *hash ^= u64::from(*b);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn grid_cells(g: &Game) -> Vec<Pos> {
    let (w, h) = g.grid_size();
    (0..i32::from(h))
        .flat_map(|y| (0..i32::from(w)).map(move |x| Pos { x, y }))
        .collect()
}

fn manhattan(a: Pos, b: Pos) -> i32 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}

/// Plays `ticks` frames of a seeded game with a scripted player that
/// moves every `pace` frames, and returns a digest of the whole state
/// after every frame: phase, level, score, lives, every rule, every label
/// with the badge it wears on a Mixed board, the Nommer, the Snarks, the
/// warnings and the events. A board with one rule writes each line as it
/// did before badges.
fn state_digest(g: &mut Game, ticks: usize, pace: usize, script: Script) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for i in 0..ticks {
        scripted_frame(g, i, pace, script);
        let labels: Vec<Option<String>> = grid_cells(g)
            .into_iter()
            .map(|p| {
                g.cell(p).map(|c| {
                    let badge = c.badge.map(|r| r.badge()).unwrap_or_default();
                    format!("{}{}{badge}", c.label, c.correct)
                })
            })
            .collect();
        let rules: Vec<String> = g.rules().iter().map(Rule::title).collect();
        let events = g.take_events();
        let line = format!(
            "{i}|{:?}|{}|{}|{}|{}|{}|{:?}|{:?}|{}|{:?}|{:?}|{events:?}{}{}{}\n",
            g.phase(),
            g.level(),
            g.score(),
            g.lives(),
            rules.join(" · "),
            g.remaining(),
            labels,
            g.nommer(),
            g.nommer_chomping(),
            g.snarks(),
            g.warnings(),
            reviver_part(g),
            hatch_part(g),
            gates::gate_part(g),
        );
        fnv1a(&mut hash, line.as_bytes());
    }
    hash
}

/// Frame `i` of [`state_digest`]'s script: the bot's move every `pace`
/// frames, an eat of what fits half way between, one wrong eat early on,
/// a pause, then the tick, and Continue past every box.
fn scripted_frame(g: &mut Game, i: usize, pace: usize, script: Script) {
    if i.is_multiple_of(pace)
        && let Some(dir) = scripted_move(g, script)
    {
        g.handle(Action::Move(dir));
    }
    if i % pace == pace / 2 {
        // Eat what fits, and one wrong value early on.
        let here = g.nommer().to;
        if g.cell(here).is_some_and(|c| c.correct) || i == 306 {
            g.handle(Action::Eat);
        }
    }
    if i == 700 || i == 760 {
        g.handle(Action::TogglePause);
    }
    g.tick(FRAME);
    if gates::box_waits(g) {
        return;
    }
    if !matches!(g.phase(), Phase::Playing | Phase::Paused | Phase::BonusDash) {
        g.carry_on();
    }
}

/// The armed cells for a digest line, when there are any (Extra hard):
/// nothing otherwise, so a game on Normal or Hard hashes as it did
/// before hatching.
fn hatch_part(g: &Game) -> String {
    if g.hatches.is_empty() {
        String::new()
    } else {
        format!("|{:?}", g.hatches)
    }
}

/// The Reviver for a digest line, when one is flying (its position to
/// three decimals, so the last bit of a platform's libm cannot move the
/// digest): nothing at all
/// otherwise, so a game that never meets one hashes as it did before
/// there were Revivers.
fn reviver_part(g: &Game) -> String {
    g.reviver()
        .map(|r| format!("|{:.3},{:.3}", r.x, r.y))
        .unwrap_or_default()
}

/// The seeded games the digest plays: mode, start level, seed, frames
/// per move, the scripted player and the difficulty.
const DIGEST_GAMES: [(Mode, u32, u64, usize, Script, Challenge); 12] = [
    (Mode::Mixed, 3, 2024, 12, Script::Seek, Challenge::Normal),
    (Mode::Equals, 4, 99, 12, Script::Seek, Challenge::Normal),
    (Mode::Multiples, 1, 7, 12, Script::Seek, Challenge::Normal),
    (Mode::Primes, 5, 31, 50, Script::Seek, Challenge::Normal),
    (Mode::Primes, 4, 5, 20, Script::Dodge, Challenge::Normal),
    (Mode::Factors, 8, 11, 20, Script::Dodge, Challenge::Normal),
    (Mode::Factors, 8, 11, 20, Script::Dodge, Challenge::Hard),
    (
        Mode::Multiples,
        3,
        5,
        12,
        Script::Seek,
        Challenge::ExtraHard,
    ),
    (Mode::Multiples, 4, 2, 12, Script::Gates, Challenge::Normal),
    (Mode::Addition, 3, 41, 12, Script::Seek, Challenge::Normal),
    (Mode::Order, 3, 17, 12, Script::Seek, Challenge::Normal),
    (Mode::Tables, 1, 13, 12, Script::Seek, Challenge::Normal),
];

/// Digests of [`DIGEST_GAMES`], 3600 frames each. The twelfth, a Tables
/// game from level 1, the 1 times table, was added with Tables; the
/// other eleven kept their digests, and so did every board-blind one,
/// since Tables leaves the other modes' rules, boards and random streams
/// as they were. The eleventh, an Order
/// game from level 3, was added with Order; the other ten kept their
/// digests, and so did every board-blind one, since Order leaves the
/// other modes' rules, boards and random streams as they were.
/// When an Order board stopped showing one wrong label more than twice,
/// all eleven held: no wrong label of the Order game's boards came up a
/// third time. When the Equals carry slip went one way only (a sum ten over, a
/// difference ten under), the Mixed and Equals digests moved, since both deal
/// Equals boards; the other nine and every board-blind digest held. The tenth, an Addition
/// game from level 3, was added with the operation modes; the other nine
/// kept their digests, since the operation modes leave the other modes'
/// rules, boards and random streams as they were. The tenth was recorded
/// again when a carry slip went one way only (+ ten over, − ten under)
/// and a target became the first draw with enough right answers instead
/// of the best of eight, which moves the Addition board and its random
/// stream; the first nine and every board-blind digest stayed as they
/// were. Seven were recorded
/// again when gates, pockets, power-ups and the bonus dash came at level
/// 4 (`gates.from_level`): every game that plays level 4 or above moved,
/// since a pocket's walls and shut gates turn the bots and the Snarks,
/// and a cleared board with a power-up left runs a bonus dash before the
/// level clears. That is the Mixed game from level 3 and the Extra hard
/// Multiples game from level 3, which both reach level 4, and the five
/// that start at level 4 or above. The Multiples level 1 game, which
/// stays below level 4, kept its digest, and with gates tuned away
/// (`gates.from_level` past every level played) all eight came out as
/// before. The digest line now ends with the gates, the power-ups, the
/// effects, the gate box and the Helpers' friends while there are any
/// ([`gate_part`]), and with nothing otherwise. The ninth game was added
/// then: a Multiples game from level 4 whose player ([`Script::Gates`])
/// bumps every shut gate, misses once at each and then opens it, and
/// takes every power-up, all five kinds among them. Before that, two were recorded again
/// when the difficulty setting came and the Reviver left Normal: the
/// Equals game (levels 4 to 12) and the Factors level 8 game, the two
/// Normal games that reach level 7, where the Reviver's clock used to
/// draw from the Snark stream. With the Reviver tuned back onto Normal
/// (`reviver.from_difficulty`) both came out as before, and so did the
/// Factors game on Hard with Normal's ability table. That Hard game and
/// the Extra hard Multiples game, whose wrong eat at frame 306 arms a
/// cell that hatches, were added then; the digest line ends with the
/// armed cells while there are any, and with nothing otherwise. Before
/// that, three were recorded
/// again when Snarks took extra abilities from level 6 and the Reviver
/// came from level 7: the Equals game (levels 4 to 12) and the Factors
/// game (level 8), which meet both, and the Primes level 5 game, which
/// reaches level 6 and meets extras only. The digest line now ends with
/// the Reviver while one flies, and with nothing otherwise. The games that
/// stay below level 6 (Mixed from 3, Multiples from 1, Primes from 4)
/// kept theirs, and with the ability table cut to its level-1 stage and
/// the Reviver tuned past every level played all six came out as before.
/// The Factors game was recorded again when the Reviver's position went
/// into the line to three decimals instead of raw floats (libm may differ
/// in the last bit); the other five did not move. The Hard Factors game
/// was recorded again when the Reviver's position went to three decimals
/// and a Jumper's leap began to catch the Nommer on the cell it jumps over;
/// the Normal Factors game, with no Reviver, kept its digest.
/// The Mixed game was recorded again when Mixed boards took a badge on every cell, three or
/// four kinds of rule a board instead of one rule a level; its digest now
/// also sees each cell's badge and every rule on the board. The five games
/// of one mode kept theirs, and so did every board-blind digest, the Mixed
/// one included. The others were recorded when maze
/// walls arrived from level 2: every game that starts past level 1 moved,
/// since walls turn the bots and every Snark. The Multiples level 1 game
/// kept its digest: level 1 has no walls, and on levels 2 and 3, which it
/// reaches, no wall happens to stand across a move it or a Snark makes.
/// With the walls tuned away (`walls.from_level` past every level played)
/// all six came out as before, so the walls alone moved them. Before that
/// they were recorded when the problem builders took over board
/// generation.
/// When the lives went to five at the start and eight at most, all eleven moved
/// and every board-blind digest with them, since the lives are part of the
/// state and a game over comes later; with the lives tuned back to 3 and 6
/// all of them came out as before.
/// When an explanation box began to ignore Continue for its first
/// `timings.box_guard_secs`, every digest held: the scripted players wait
/// out the guard, in which nothing but the box's clock runs.
const DIGESTS: [u64; 12] = [
    0x6250_2913_3bbf_7bbf,
    0x18be_5421_411f_0c7d,
    0x6d12_cc18_3acc_71ab,
    0xef91_74de_7f24_86eb,
    0x3c47_c3ca_ba48_7aff,
    0xf799_8940_d9c5_f524,
    0xfa95_a2f5_c9f7_87bd,
    0xe420_264a_8eba_4a32,
    0xe27f_7a39_2a72_b518,
    0xc2eb_56e4_bdd6_271a,
    0xb006_a5e2_34d0_f6dd,
    0x46c2_092f_cf26_6d8b,
];

fn digests(hints: bool) -> Vec<u64> {
    DIGEST_GAMES
        .into_iter()
        .map(|(mode, level, seed, pace, script, difficulty)| {
            let mut g = Game::new(GameConfig {
                hints,
                difficulty,
                ..cfg(mode, level, seed)
            });
            state_digest(&mut g, 3600, pace, script)
        })
        .collect()
}

/// A fixed seed with scripted input gives the recorded digest: the same
/// boards, values, Snark moves and timings.
/// Hints are on here: their random stream is separate from the game's.
#[test]
fn fixed_seed_digest_is_unchanged() {
    let digests = digests(true);
    println!("digests: {digests:#018x?}");
    assert_eq!(digests, DIGESTS);
}

/// With hints off the same games give the same digests too.
#[test]
fn hints_off_keeps_the_digest() {
    assert_eq!(digests(false), DIGESTS);
}

/// Like [`state_digest`], but blind to the board: the scripted player
/// only dodges and never eats, and the digest leaves out the rule, every
/// label and the count of right answers. What is left (phase, level,
/// score, lives, the Nommer, the Snarks, the warnings and the events)
/// does not depend on how boards are made, since boards draw from their
/// own random stream. So a change to how cells are dealt alone leaves
/// these digests as they are. Walls are part of the board too, but they
/// steer every move, so these digests do see them.
fn blind_digest(g: &mut Game, ticks: usize, pace: usize) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for i in 0..ticks {
        if i % pace == 0
            && let Some(dir) = scripted_move(g, Script::Dodge)
        {
            g.handle(Action::Move(dir));
        }
        if i == 700 || i == 760 {
            g.handle(Action::TogglePause);
        }
        g.tick(FRAME);
        if !matches!(g.phase(), Phase::Playing | Phase::Paused) {
            g.carry_on();
        }
        let events = g.take_events();
        let line = format!(
            "{i}|{:?}|{}|{}|{}|{:?}|{}|{:?}|{:?}|{events:?}{}{}\n",
            g.phase(),
            g.level(),
            g.score(),
            g.lives(),
            g.nommer(),
            g.nommer_chomping(),
            g.snarks(),
            g.warnings(),
            reviver_part(g),
            gates::gate_part(g),
        );
        fnv1a(&mut hash, line.as_bytes());
    }
    hash
}

/// The seeded games the blind digest plays, 3600 frames each, a move
/// every 20: mode, start level and seed. Level 4 on brings Scramblers.
const BLIND_GAMES: [(Mode, u32, u64); 5] = [
    (Mode::Multiples, 4, 8),
    (Mode::Factors, 8, 11),
    (Mode::Primes, 4, 5),
    (Mode::Equals, 6, 3),
    (Mode::Mixed, 5, 2024),
];

/// Digests of [`BLIND_GAMES`], all on Normal. All five were recorded
/// again when gates came at level 4, since each starts at level 4 or
/// above, where pockets add walls and shut gates that steer the Nommer
/// and the Snarks; pockets are dealt from the wrong cells only, so these
/// digests see the board through them from level 4 on. With gates tuned
/// away all five came out as before. The blind player never bumps a gate
/// (it only takes open steps) and never eats, so it never opens one or
/// clears a board. Before that, the Factors level 8 game
/// was recorded again when the Reviver left Normal; it came out as
/// before with the Reviver tuned back onto Normal. The Equals level 6
/// game never reaches level 7 and kept its digest. The blind player never
/// eats, so it never arms a cell to hatch. Before that, the Factors level
/// 8 game and the Equals
/// level 6 game were recorded again when Snarks took extra abilities from
/// level 6 and the Reviver came from level 7 (the Equals game meets the
/// extras only); the three that stay below level 6 kept theirs, and with
/// both tuned away all five came out as before. Before that they were
/// recorded when maze walls arrived: walls
/// change where the Nommer and the Snarks can go, so all five games, each
/// past level 1, moved; with the walls tuned away all five came out as
/// before. Before that they were recorded when boards moved to a random
/// stream of their own.
const BLIND_DIGESTS: [u64; 5] = [
    0xb99f_bb1f_7415_a8e2,
    0xa7d7_ecdf_671e_3c91,
    0x9c6e_ddcd_d0a2_fb8b,
    0xb40a_45e8_4a17_441c,
    0x1ea1_783b_4927_2002,
];

/// The Snarks, the Nommer, the score and the phases are untouched by a
/// change to how boards are made.
#[test]
fn board_blind_digest_is_unchanged() {
    let digests: Vec<u64> = BLIND_GAMES
        .into_iter()
        .map(|(mode, level, seed)| blind_digest(&mut Game::new(cfg(mode, level, seed)), 3600, 20))
        .collect();
    println!("blind digests: {digests:#018x?}");
    assert_eq!(digests, BLIND_DIGESTS);
}

/// A cell that stops being a right answer under the Nommer's gaze, as when
/// a Scrambler rewrites the last one and the level clears in the same step,
/// is never looked at: the eyes go straight ahead at once, before any tick
/// re-checks the target.
#[test]
fn gaze_drops_a_target_that_is_no_longer_right() {
    let target = Pos { x: 4, y: 2 };
    let mut g = hint_game(&[target]);
    wait_out(&mut g);
    assert_eq!(g.nommer_gaze(), Some(Dir::Right));
    // 8 is not prime: the cell is now a wrong answer.
    g.board.set(target, Slot::new(&Rule::Primes, Value::Num(8)));
    assert_eq!(g.nommer_gaze(), None);
}

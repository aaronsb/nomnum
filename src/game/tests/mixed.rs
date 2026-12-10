//! Mixed boards: the kinds a level deals, a badge on every cell, and how
//! the cells are shared between the kinds.

use super::*;

/// A Mixed board deals the kinds the tuning lists for its level, in that
/// order, one rule each: two kinds at first, four from level 5. A single
/// mode deals its one rule, with no badges.
#[test]
fn mixed_deals_the_kinds_its_level_lists() {
    let mut rng = StdRng::seed_from_u64(3);
    let kinds = |rules: &Rules| -> Vec<RuleKind> { rules.list().iter().map(Rule::kind).collect() };
    use RuleKind::*;
    for (level, want) in [
        (1, vec![Multiples, Equals]),
        (2, vec![Multiples, Equals]),
        (3, vec![Multiples, Factors, Equals]),
        (4, vec![Multiples, Factors, Equals]),
        (5, vec![Multiples, Factors, Primes, Equals]),
        (30, vec![Multiples, Factors, Primes, Equals]),
    ] {
        let rules = rules_for_level(Mode::Mixed, level, &T, &mut rng);
        assert!(rules.badged(), "level {level}");
        assert_eq!(kinds(&rules), want, "level {level}");
        assert_eq!(T.mixed_kinds(level), want.as_slice(), "level {level}");
    }
    // Another tuning, another deal.
    let mut t = Tuning::default();
    t.mixed.stages[0].kinds = vec![Primes, Factors];
    assert_eq!(t.validate(), Ok(()));
    let rules = rules_for_level(Mode::Mixed, 1, &t, &mut rng);
    assert_eq!(kinds(&rules), [Primes, Factors]);
    for mode in [Mode::Multiples, Mode::Factors, Mode::Primes, Mode::Equals] {
        let rules = rules_for_level(mode, 7, &T, &mut rng);
        assert!(!rules.badged());
        assert_eq!(kinds(&rules), [mode.kind().unwrap()]);
    }
}

/// A badge has room for two digits, so Mixed draws FACTORS OF t from the
/// targets up to `mixed.badge_max`: never 100, which Factors itself
/// draws on its late levels.
#[test]
fn mixed_badges_keep_to_two_digits() {
    let mut factors_100 = false;
    for seed in 0..300 {
        let mut rng = StdRng::seed_from_u64(seed);
        for level in [10, 20, 30] {
            let rules = rules_for_level(Mode::Mixed, level, &T, &mut rng);
            for rule in rules.list() {
                let n = match *rule {
                    Rule::MultiplesOf(n) | Rule::FactorsOf(n) => n,
                    Rule::Equals(t) => t as u32,
                    Rule::Primes => continue,
                    Rule::Using(..) => panic!("an operation rule in Mixed: {rule:?}"),
                    Rule::Order(_) => panic!("an Order rule in Mixed: {rule:?}"),
                    Rule::Table(_) => panic!("a Tables rule in Mixed: {rule:?}"),
                };
                assert!(n <= T.mixed.badge_max, "{rule:?} at level {level}");
            }
            factors_100 |=
                rule_for_level(RuleKind::Factors, level, &T, &mut rng) == Rule::FactorsOf(100);
        }
    }
    assert!(factors_100, "Factors alone still draws 100");
}

// ---- Mixed: a badge on every cell ----

/// On a Mixed board each cell fits its own badge, of every kind: 21 is
/// right on a ×7 cell and wrong on a ÷36 cell or a P cell, and 3×7 is
/// right on a =21 cell. Eating counts each by its own rule, and the
/// explanation names the eaten cell's own badge and rule.
#[test]
fn each_cell_fits_its_own_badge() {
    let mut g = playing(Mode::Mixed, 5, 4);
    let at = |x| Pos { x, y: 0 };
    let three_sevens = Value::Expr(Expr::pair(3, Op::Mul, 7));
    let cases = [
        (Rule::MultiplesOf(7), Value::Num(21), true),
        (Rule::FactorsOf(36), Value::Num(21), false),
        (Rule::Primes, Value::Num(21), false),
        (Rule::Equals(21), three_sevens, true),
        (Rule::Primes, Value::Num(23), true),
        (
            Rule::Equals(20),
            Value::Expr(Expr::pair(3, Op::Mul, 7)),
            false,
        ),
    ];
    for (x, (rule, value, right)) in cases.iter().enumerate() {
        g.board
            .set(at(x as i32), Slot::dealt(rule, value.clone(), true));
        let cell = g.cell(at(x as i32)).unwrap();
        assert_eq!(cell.correct, *right, "{rule:?} {value:?}");
        assert_eq!(cell.badge, Some(*rule));
    }
    let explain = |g: &mut Game, x: i32| -> Option<String> {
        put_nommer(g, at(x));
        g.handle(Action::Eat);
        let text = match g.phase() {
            Phase::Explaining(text) => Some(text.clone()),
            _ => None,
        };
        g.handle(Action::Continue);
        text
    };
    assert_eq!(explain(&mut g, 0), None, "21 fits ×7");
    assert_eq!(g.ghost(at(0)), Some("21"));
    assert_eq!(
        explain(&mut g, 1).as_deref(),
        Some("÷36 badge: 21 is not a factor of 36: 36 ÷ 21 = 1 remainder 15.")
    );
    assert_eq!(
        explain(&mut g, 2).as_deref(),
        Some("P badge: 21 is not prime: 21 = 3×7.")
    );
    assert_eq!(explain(&mut g, 3), None, "3×7 fits =21");
    assert_eq!(explain(&mut g, 4), None, "23 fits P");
    assert_eq!(
        explain(&mut g, 5).as_deref(),
        Some("=20 badge: 3×7 = 21, not 20.")
    );
    assert_eq!(g.lives(), 0);
}

/// A Mixed board shares its cells out between its kinds as evenly as they
/// divide, and each kind gets right answers (at least the minimum for its
/// share of the board) and wrong ones, so every badge matters.
#[test]
fn mixed_boards_share_cells_between_kinds() {
    for (w, h) in [(6, 5), (13, 9)] {
        for level in 1..=14 {
            for seed in 0..20 {
                let mut rng = StdRng::seed_from_u64(seed * 31 + u64::from(level));
                let rules = rules_for_level(Mode::Mixed, level, &T, &mut rng);
                let board = Board::generate(&rules, level, w, h, &T, &mut rng);
                let n = (w * h) as usize;
                let k = rules.list().len();
                for rule in rules.list() {
                    let cells: Vec<&Slot> = board
                        .slots()
                        .map(|(_, s)| s)
                        .filter(|s| s.rule == *rule)
                        .collect();
                    assert!(
                        cells.len().abs_diff(n / k) <= 1,
                        "{rule:?} L{level}: {}",
                        cells.len()
                    );
                    let right = cells.iter().filter(|s| s.cell.correct).count();
                    assert!(
                        right >= T.min_correct(cells.len()),
                        "{rule:?} L{level}: {right}"
                    );
                    assert!(right < cells.len(), "{rule:?} L{level}: no wrong cell");
                }
            }
        }
    }
}

/// A Scrambler rewrites a Mixed cell under the same badge.
#[test]
fn a_scrambler_keeps_the_badge() {
    let mut g = playing(Mode::Mixed, 5, 19);
    put_nommer(&mut g, Pos { x: 5, y: 4 });
    let left = Pos { x: 0, y: 0 };
    let rule = Rule::FactorsOf(36);
    g.board
        .set(left, Slot::dealt(&rule, Value::Num(1000), true));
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
    assert_ne!(g.snarks()[0].motion.to, left, "it has stepped on");
    let new = g.board.get(left).unwrap();
    assert_ne!(new.cell.label, "1000");
    assert_eq!((new.rule, new.cell.badge), (rule, Some(rule)));
    assert_eq!(new.cell.correct, rule.fits(&new.value));
}

/// A Mixed board does not deal a kind's number twice running: ×3 on one
/// level is not ×3 on the next, as Multiples alone avoids it. PRIMES has
/// no number to change and is left out.
#[test]
fn mixed_kinds_do_not_repeat_their_number_on_the_next_level() {
    for seed in 0..200 {
        let mut g = Game::new(cfg(Mode::Mixed, 5, seed));
        for _ in 0..12 {
            let before = g.rules().to_vec();
            g.next_level();
            for (old, new) in before.iter().zip(g.rules()) {
                assert!(
                    *new == Rule::Primes || old != new,
                    "seed {seed}, level {}: {new:?} twice running",
                    g.level()
                );
            }
        }
    }
}

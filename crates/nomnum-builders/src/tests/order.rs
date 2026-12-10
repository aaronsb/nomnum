//! Order of operations: right cells are worth the target worked in
//! order and something else misread; wrong cells are mostly misreadings
//! worth the target; levels ramp from + and × to − and ÷ to three signs;
//! the Oops text walks the order; every board shows five different right
//! cells.

use super::*;
use crate::order::{self, Reading, Slip};

/// A label worked out apart from the builders' own parser, as a witness:
/// in order (brackets, then × and ÷, then + and −, each left to right),
/// left to right whatever the signs, or with the brackets left out.
/// `None` if a step goes below zero or a ÷ is not exact.
fn reference(label: &str, how: Reading) -> Option<i64> {
    #[derive(Clone, Copy, PartialEq)]
    enum T {
        N(i64),
        S(char),
    }
    let mut toks = Vec::new();
    let mut n: Option<i64> = None;
    for ch in label.chars() {
        if let Some(d) = ch.to_digit(10) {
            n = Some(n.unwrap_or(0) * 10 + i64::from(d));
            continue;
        }
        if let Some(x) = n.take() {
            toks.push(T::N(x));
        }
        if how == Reading::NoBrackets && (ch == '(' || ch == ')') {
            continue;
        }
        toks.push(T::S(ch));
    }
    if let Some(x) = n {
        toks.push(T::N(x));
    }
    fn apply(a: i64, s: char, b: i64) -> Option<i64> {
        match s {
            '+' => Some(a + b),
            '−' => (a >= b).then_some(a - b),
            '×' => Some(a * b),
            '÷' => (b != 0 && a % b == 0).then(|| a / b),
            _ => None,
        }
    }
    // A number, or a bracketed part worked the same way.
    fn atom(t: &[T], i: &mut usize, ltr: bool) -> Option<i64> {
        match t.get(*i)? {
            T::N(x) => {
                *i += 1;
                Some(*x)
            }
            T::S('(') => {
                *i += 1;
                let v = if ltr { chain(t, i) } else { sum(t, i) }?;
                (t.get(*i) == Some(&T::S(')'))).then_some(())?;
                *i += 1;
                Some(v)
            }
            _ => None,
        }
    }
    fn product(t: &[T], i: &mut usize) -> Option<i64> {
        let mut v = atom(t, i, false)?;
        while let Some(T::S(s @ ('×' | '÷'))) = t.get(*i).copied() {
            *i += 1;
            v = apply(v, s, atom(t, i, false)?)?;
        }
        Some(v)
    }
    fn sum(t: &[T], i: &mut usize) -> Option<i64> {
        let mut v = product(t, i)?;
        while let Some(T::S(s @ ('+' | '−'))) = t.get(*i).copied() {
            *i += 1;
            v = apply(v, s, product(t, i)?)?;
        }
        Some(v)
    }
    fn chain(t: &[T], i: &mut usize) -> Option<i64> {
        let mut v = atom(t, i, true)?;
        while let Some(T::S(s @ ('+' | '−' | '×' | '÷'))) = t.get(*i).copied() {
            *i += 1;
            v = apply(v, s, atom(t, i, true)?)?;
        }
        Some(v)
    }
    let mut i = 0;
    let v = if how == Reading::LeftToRight {
        chain(&toks, &mut i)
    } else {
        sum(&toks, &mut i)
    }?;
    (i == toks.len()).then_some(v)
}

/// The way a label is misread: left to right, or without its brackets.
fn misreading(label: &str) -> Reading {
    if label.contains('(') {
        Reading::NoBrackets
    } else {
        Reading::LeftToRight
    }
}

/// A board's worth of cells at `level`, as the game deals one: the
/// target and 30 cells, `right` of them right and spread through it.
fn board(level: u32, seed: u64, right: usize) -> (i64, Vec<(Expr, bool)>) {
    let mut r = rng(seed);
    let t = order_target(level, &T, &mut r);
    (t, deal_for(level, t, seed, right))
}

/// The cells of a 30-cell board for `t` at `level`, `right` of them
/// right and spread through it, dealt as the game does.
fn deal_for(level: u32, t: i64, seed: u64, right: usize) -> Vec<(Expr, bool)> {
    let mut r = rng(seed ^ 0x5eed);
    let rule = Rule::Order(t);
    let mut dealer = Dealer::new(&rule, level, &T, &mut r);
    dealer.plan(right);
    (0..30)
        .map(|i| {
            let correct = (i * right) / 30 != ((i + 1) * right) / 30;
            let Value::Expr(e) = dealer.cell(correct, &mut r) else {
                panic!("a bare number on an Order board")
            };
            (e, correct)
        })
        .collect()
}

/// How many signs a label has.
fn signs(label: &str) -> usize {
    label.chars().filter(|c| "+−×÷".contains(*c)).count()
}

/// Precedence, worked in order and misread, on the examples the design
/// gives: × and ÷ before + and −, brackets before both, equal signs left
/// to right. The builders' reading and the witness above agree.
#[test]
fn precedence_is_worked_in_order() {
    use Reading::*;
    let cases = [
        ("2+3×4", InOrder, Some(14)),
        ("2+3×4", LeftToRight, Some(20)),
        ("(2+3)×4", InOrder, Some(20)),
        ("(2+3)×4", NoBrackets, Some(14)),
        ("20−12÷4", InOrder, Some(17)),
        ("20−12÷4", LeftToRight, Some(2)),
        ("2+3×4−5", InOrder, Some(9)),
        ("2+3×4−5", LeftToRight, Some(15)),
        ("2×3+4×5", InOrder, Some(26)),
        ("2×3+4×5", LeftToRight, Some(50)),
        ("(2+3)×4−1", NoBrackets, Some(13)),
        ("20−(3+4)", InOrder, Some(13)),
        ("20−(3+4)", NoBrackets, Some(21)),
        ("8−2−3", InOrder, Some(3)),
        ("24÷4÷2", InOrder, Some(3)),
        ("2−3×4", InOrder, None),
        ("7+5÷2", InOrder, None),
    ];
    for (label, how, want) in cases {
        assert_eq!(reference(label, how), want, "witness: {label} {how:?}");
    }
    // The builders' cells, read their way, agree with the witness.
    for (label, how, want) in cases {
        let e = order::parse(label).unwrap();
        assert_eq!(order::read(&e, how), want, "{label} {how:?}");
        if how == InOrder {
            assert_eq!(e.eval(), want, "{label}");
        }
    }
}

/// Every right cell of every board, levels 1 to 20, is worth the target
/// worked in order (by the witness as by the tree) and something else
/// misread, so the order matters: `2+3×4` for 14, never `3×4+2`. Every
/// cell fits 9 columns and steps through whole numbers, never below
/// zero, every ÷ exact.
#[test]
fn right_cells_are_worth_the_target_only_in_order() {
    for level in 1..=20 {
        for seed in 0..12 {
            let (t, cells) = board(level, seed * 100 + u64::from(level), 12);
            for (e, correct) in cells {
                let label = e.label();
                check_label(&e);
                assert_eq!(reference(&label, Reading::InOrder), e.eval(), "{label}");
                if correct {
                    assert_eq!(e.eval(), Some(t), "{label} for {t}");
                    let misread = reference(&label, misreading(&label));
                    assert_ne!(misread, Some(t), "{label} reads as {t} either way");
                } else {
                    assert_ne!(e.eval(), Some(t), "{label} for {t}");
                }
            }
        }
    }
}

/// Each slip makes its own kind of wrong cell: left to right, a cell
/// without brackets that only the left-to-right reading makes the target
/// (`2+3×4` for 20); without brackets, a bracketed cell that only the
/// reading without them makes it (`(2+3)×4` for 14); a near miss, a cell
/// of a right cell's signs worth a little off the target.
#[test]
fn each_slip_makes_its_kind_of_wrong_cell() {
    let mut made = HashMap::new();
    for level in [1, 3, 5, 8, 11, 15] {
        let ctx = order::Ctx::new(level, &T);
        for seed in 0..6 {
            let t = order_target(level, &T, &mut rng(seed + 40));
            let builders = Builder::ALL.into_iter().filter(|b| b.is_order());
            for b in builders.filter(|b| {
                T.recipes
                    .order()
                    .1
                    .iter()
                    .any(|s| s.from_level <= level && s.builders.contains_key(b.name()))
            }) {
                let shapes: HashSet<String> = order::right_candidates(b, t, &ctx)
                    .iter()
                    .map(|e| e.label().replace(|c: char| c.is_ascii_digit(), "n"))
                    .map(|l| l.split('n').filter(|s| !s.is_empty()).collect())
                    .collect();
                for slip in [Slip::LeftToRight, Slip::NoBrackets, Slip::NearMiss] {
                    for e in order::slips(slip, b, t, &ctx) {
                        let label = e.label();
                        let v = e.eval().unwrap();
                        assert_ne!(v, t, "{slip:?} {label} for {t}");
                        assert!(order::in_stage(&e, &ctx), "{label}");
                        match slip {
                            Slip::LeftToRight => {
                                assert!(!label.contains('('), "{label}");
                                let ltr = reference(&label, Reading::LeftToRight);
                                assert_eq!(ltr, Some(t), "{label} left to right");
                            }
                            Slip::NoBrackets => {
                                assert!(label.contains('('), "{label}");
                                let flat = reference(&label, Reading::NoBrackets);
                                assert_eq!(flat, Some(t), "{label} without brackets");
                            }
                            Slip::NearMiss => {
                                assert!(((t / 3).max(2)..=2 * t + 5).contains(&v), "{label}");
                                let signs: String = label
                                    .replace(|c: char| c.is_ascii_digit(), "n")
                                    .split('n')
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                assert!(shapes.contains(&signs), "{label}: {shapes:?}");
                            }
                        }
                        *made.entry(slip).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    for slip in [Slip::LeftToRight, Slip::NoBrackets, Slip::NearMiss] {
        assert!(
            made.get(&slip).is_some_and(|n| *n > 100),
            "{slip:?}: {made:?}"
        );
    }
}

/// The wrong cells on a board are mostly misreadings worth the target
/// (left to right, or without brackets), as the tuning weighs them: 4 to
/// a near miss's 1 for a builder that has one kind of misreading, so
/// about four in five; every other wrong cell is a near miss.
#[test]
fn wrong_cells_are_mostly_misreadings() {
    let (mut misread, mut near, mut all) = (0, 0, 0);
    for level in 1..=20 {
        for seed in 0..10 {
            let (t, cells) = board(level, seed * 31 + u64::from(level), 12);
            for (e, _) in cells.into_iter().filter(|(_, c)| !c) {
                let label = e.label();
                let v = e.eval().unwrap();
                all += 1;
                if reference(&label, misreading(&label)) == Some(t) {
                    misread += 1;
                } else {
                    assert!(((t / 3).max(2)..=2 * t + 5).contains(&v), "{label} for {t}");
                    near += 1;
                }
            }
        }
    }
    let share = f64::from(misread) / f64::from(all);
    assert!(
        (0.7..0.9).contains(&share),
        "{misread} of {all} misread, {near} near"
    );
}

/// The levels ramp: + and × alone, two signs a cell, with brackets and
/// without, on levels 1 to 4; − and ÷ join from level 5; three signs a
/// cell join from level 11, about half the right cells there. The
/// targets grow too.
#[test]
fn levels_ramp_from_plus_and_times_to_three_signs() {
    let mut seen: HashMap<u32, (HashSet<char>, usize, usize, usize, i64)> = HashMap::new();
    for level in 1..=20 {
        for seed in 0..10 {
            let (t, cells) = board(level, seed * 7 + u64::from(level), 12);
            let entry = seen.entry(level).or_default();
            entry.4 += t;
            for (e, correct) in cells {
                let label = e.label();
                entry
                    .0
                    .extend(label.chars().filter(|c| "+−×÷(".contains(*c)));
                let n = signs(&label);
                match level {
                    1..=10 => assert_eq!(n, 2, "level {level}: {label}"),
                    _ => assert!((2..=3).contains(&n), "level {level}: {label}"),
                }
                if correct {
                    entry.1 += 1;
                    if n == 3 {
                        entry.2 += 1;
                    }
                    if label.contains('(') {
                        entry.3 += 1;
                    }
                }
            }
        }
    }
    for level in 1..=20 {
        let (chars, right, three, bracketed, _) = &seen[&level];
        let has = |c| chars.contains(&c);
        match level {
            1..=4 => {
                assert!(!has('−') && !has('÷'), "level {level}: {chars:?}");
                assert!(has('+') && has('×') && has('('), "level {level}: {chars:?}");
            }
            _ => assert!(has('−') && has('÷') && has('('), "level {level}: {chars:?}"),
        }
        let share = *three as f64 / *right as f64;
        if level >= 11 {
            assert!((0.3..0.7).contains(&share), "level {level}: {share}");
        }
        assert!(
            *bracketed * 6 > *right,
            "level {level}: {bracketed} of {right}"
        );
    }
    let mean = |level| seen[&level].4 as f64 / 10.0;
    assert!(
        mean(1) < mean(5) && mean(5) < mean(15),
        "{} {} {}",
        mean(1),
        mean(5),
        mean(15)
    );
}

/// A wrong eat's Oops text walks the order, one step at a time, and ends
/// on the target the cell is not: brackets first, then × and ÷, then +
/// and −. A right eat's line shows the same steps.
#[test]
fn the_oops_text_walks_the_order() {
    let say = |t, label: &str| Rule::Order(t).explain(&Value::Expr(order::parse(label).unwrap()));
    assert_eq!(
        say(20, "2+3×4"),
        "Multiply first: 3×4 = 12, then 2+12 = 14, not 20."
    );
    assert_eq!(
        say(14, "(2+3)×4"),
        "Brackets first: 2+3 = 5, then 5×4 = 20, not 14."
    );
    assert_eq!(
        say(2, "20−12÷4"),
        "Divide first: 12÷4 = 3, then 20−3 = 17, not 2."
    );
    assert_eq!(
        say(21, "20−(3+4)"),
        "Brackets first: 3+4 = 7, then 20−7 = 13, not 21."
    );
    assert_eq!(
        say(15, "2+3×4−5"),
        "Multiply first: 3×4 = 12, then 2+12 = 14, then 14−5 = 9, not 15."
    );
    assert_eq!(
        say(13, "(2+3)×4−1"),
        "Brackets first: 2+3 = 5, then 5×4 = 20, then 20−1 = 19, not 13."
    );
    assert_eq!(
        say(50, "2×3+4×5"),
        "Multiply first: 2×3 = 6 and 4×5 = 20, then 6+20 = 26, not 50."
    );
    let why = |t, label: &str| Rule::Order(t).why_right(&Value::Expr(order::parse(label).unwrap()));
    assert_eq!(why(14, "2+3×4"), ["2+3×4 = 2+12 = 14", "2+3×4 = 14"]);
    assert_eq!(why(20, "(2+3)×4"), ["(2+3)×4 = 5×4 = 20", "(2+3)×4 = 20"]);

    // Every wrong cell dealt, levels 1 to 20: the text names what comes
    // first, has a "then" for each step after, ends on the value and the
    // target, and fits two lines of the Oops box's 52 columns.
    let leads = ["Brackets first: ", "Multiply first: ", "Divide first: "];
    let mut led = HashSet::new();
    for level in 1..=20 {
        for seed in 0..6 {
            let (t, cells) = board(level, seed * 13 + u64::from(level), 12);
            for (e, _) in cells.into_iter().filter(|(_, c)| !c) {
                let text = Rule::Order(t).explain(&Value::Expr(e.clone()));
                let lead = leads.iter().find(|l| text.starts_with(**l));
                assert!(lead.is_some(), "{text}");
                led.insert(*lead.unwrap());
                let steps = e.steps();
                assert_eq!(text.matches("then ").count(), steps.len() - 2, "{text}");
                let v = e.eval().unwrap();
                assert!(text.ends_with(&format!(" = {v}, not {t}.")), "{text}");
                assert!(text.chars().count() <= 104, "{text}");
            }
        }
    }
    assert_eq!(led.len(), 3, "{led:?}");
}

/// The 5-distinct guarantee: every Order board, levels 1 to 20, over many
/// seeds and with 7, 12 or 18 right cells, shows at least five different
/// right labels, and no label more than `ceil(right cells ÷ 5)` times.
/// The targets with the fewest right cells at each stage (10 at level 1,
/// with nine) are dealt on their own over more seeds.
#[test]
fn boards_show_five_different_right_cells() {
    let check = |level, t, seed, right: usize| {
        let labels: Vec<String> = deal_for(level, t, seed, right)
            .into_iter()
            .filter(|(_, c)| *c)
            .map(|(e, _)| e.label())
            .collect();
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for l in &labels {
            *counts.entry(l).or_insert(0) += 1;
        }
        let most = counts.values().copied().max().unwrap_or(0);
        assert!(
            counts.len() >= 5,
            "level {level}, {t}, seed {seed}: {labels:?}"
        );
        assert!(
            most <= right.div_ceil(5),
            "level {level}, {t}, seed {seed}: {labels:?}"
        );
    };
    for level in 1..=20 {
        for seed in 0..25 {
            let t = order_target(level, &T, &mut rng(seed * 1009 + u64::from(level)));
            for right in [7, 12, 18] {
                check(level, t, seed, right);
            }
        }
    }
    for level in [1, 3, 5, 8, 11] {
        let ctx = order::Ctx::new(level, &T);
        let fewest = ctx
            .answers()
            .filter_map(|t| order::variety(t, &ctx).map(|n| (n, t)))
            .min()
            .unwrap();
        assert!(fewest.0 >= 5, "level {level}: {fewest:?}");
        for seed in 0..150 {
            for right in [7, 12, 18] {
                check(level, fewest.1, seed, right);
            }
        }
    }
}

/// Every different wrong label the stage's builders make for `t`.
fn wrong_pool(ctx: &order::Ctx, t: i64) -> HashSet<String> {
    let stage = ctx.stage.unwrap();
    Builder::ALL
        .into_iter()
        .filter(|b| stage.builders.contains_key(b.name()))
        .flat_map(|b| order::wrong_candidates(b, t, ctx, &mut rng(0)))
        .flatten()
        .map(|e| e.label())
        .collect()
}

/// No wrong label shows more than twice on an Order board, over levels 1
/// to 20 and many seeds, with 7, 12 or 18 right cells of 30, whenever the
/// builders make enough different wrong cells; where they make too few,
/// the repeats spread as evenly as they go. Every board fills, every
/// wrong cell missing the target. MAKE 10 on level 1, the smallest
/// target, is dealt on its own over more seeds.
#[test]
fn wrong_labels_repeat_at_most_twice() {
    let check = |level: u32, t: i64, seed: u64, right: usize, pool: usize| {
        let cells = deal_for(level, t, seed, right);
        assert_eq!(cells.len(), 30);
        let mut counts: HashMap<String, usize> = HashMap::new();
        for (e, _) in cells.iter().filter(|(_, c)| !c) {
            assert_ne!(e.eval(), Some(t), "{e}");
            *counts.entry(e.label()).or_insert(0) += 1;
        }
        let wrong = 30 - right;
        let most = counts.values().copied().max().unwrap_or(0);
        let cap = if pool * 2 >= wrong {
            2
        } else {
            wrong.div_ceil(pool)
        };
        assert!(
            most <= cap,
            "level {level}, {t}, seed {seed}, {right} right, {pool} wrong labels: {counts:?}"
        );
    };
    for level in 1..=20 {
        for seed in 0..20 {
            let t = order_target(level, &T, &mut rng(seed * 7919 + u64::from(level)));
            let pool = wrong_pool(&order::Ctx::new(level, &T), t).len();
            for right in [7, 12, 18] {
                check(level, t, seed, right, pool);
            }
        }
    }
    let pool = wrong_pool(&order::Ctx::new(1, &T), 10).len();
    assert!(pool * 2 >= 23, "MAKE 10 has {pool} wrong labels");
    for seed in 0..150 {
        for right in [7, 12, 18] {
            check(1, 10, seed, right, pool);
        }
    }
}

/// A board whose builders make only a few wrong cells still fills, its
/// wrong labels shown as evenly as they go: with every × held to 2, MAKE
/// 6 on level 1 has four wrong labels for 23 wrong cells, so six each at
/// most.
#[test]
fn few_wrong_labels_still_fill_the_board() {
    let mut tuning = Tuning::default();
    tuning.recipes.order[0].times_max = 2;
    let ctx = order::Ctx::new(1, &tuning);
    let pool = wrong_pool(&ctx, 6);
    assert!((2..12).contains(&pool.len()), "{pool:?}");
    let rule = Rule::Order(6);
    for seed in 0..40 {
        let mut r = rng(seed);
        let mut dealer = Dealer::new(&rule, 1, &tuning, &mut r);
        dealer.plan(7);
        let mut counts: HashMap<String, usize> = HashMap::new();
        for i in 0..30 {
            let correct = i % 4 == 0 && i < 28;
            let v = dealer.cell(correct, &mut r);
            assert_eq!(rule.fits(&v), correct, "{v:?}");
            if !correct {
                assert!(pool.contains(&v.label()), "{v:?}");
                *counts.entry(v.label()).or_insert(0) += 1;
            }
        }
        let most = counts.values().copied().max().unwrap();
        assert!(
            most <= 23usize.div_ceil(pool.len()),
            "seed {seed}: {counts:?}"
        );
    }
}

/// A target is never one with fewer than five right cells, nor one a
/// builder of the stage has none for: a prime has no bracketed product,
/// so the first stages never ask for 13.
#[test]
fn drawn_targets_teach_every_lesson_of_the_stage() {
    for level in 1..=20 {
        let ctx = order::Ctx::new(level, &T);
        for seed in 0..60 {
            let t = order_target(level, &T, &mut rng(seed));
            assert!(ctx.answers().contains(&t), "level {level}: {t}");
            let n = order::variety(t, &ctx);
            assert!(n.is_some_and(|n| n >= 5), "level {level}, {t}: {n:?}");
            if level < 5 {
                assert!(!is_prime(t as u32), "level {level}: {t}");
            }
        }
    }
}

/// A stage none of whose targets has enough right cells settles, after
/// its draws, on the best target it drew, not the last: one every
/// builder has a cell for, with the most right cells. Here no target can
/// have a hundred thousand, so every draw falls short.
#[test]
fn a_stage_with_no_target_good_enough_takes_the_best() {
    let mut tuning = Tuning::default();
    tuning.operations.variety = 100_000;
    let ctx = order::Ctx::new(1, &tuning);
    let best = ctx.answers().map(|t| order::suits(t, &ctx)).max().unwrap();
    assert!(best.0, "{best:?}");
    for seed in 0..8 {
        let t = order_target(1, &tuning, &mut rng(seed));
        assert_eq!(order::suits(t, &ctx), best, "seed {seed}: {t}");
    }
}

/// A few boards' cells, to look at: `cargo test print_order_samples --
/// --ignored --nocapture`.
#[test]
#[ignore]
fn print_order_samples() {
    for level in [1, 3, 5, 8, 11, 15] {
        let (t, cells) = board(level, u64::from(level), 12);
        let show = |right: bool| -> Vec<String> {
            cells
                .iter()
                .filter(|c| c.1 == right)
                .map(|c| c.0.label())
                .collect()
        };
        println!("level {level} MAKE {t}");
        println!("  right {:?}", show(true));
        println!("  wrong {:?}", show(false));
        for (e, _) in cells.iter().filter(|c| !c.1).take(3) {
            println!("  {}", Rule::Order(t).explain(&Value::Expr(e.clone())));
        }
    }
}

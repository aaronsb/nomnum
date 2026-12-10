//! Property tests over many seeds, targets and levels.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use nomnum_tuning::{
    ADDITION_BUILDERS, DIVISION_BUILDERS, EQUALS_BUILDERS, FACTORS_BUILDERS, MAX_TABLE,
    MULTIPLES_BUILDERS, MULTIPLICATION_BUILDERS, ORDER_BUILDERS, PRIMES_BUILDERS, Recipes,
    SUBTRACTION_BUILDERS, TABLES_BUILDERS, Tuning,
};
use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::equals::{self, Slip};
use crate::*;

/// The operation modes: one operation a board, near misses, growth.
mod operations;

/// Order of operations: precedence, misreadings, the Oops steps.
mod order;

/// Tables: the products of one table, its near misses, the Oops texts.
mod tables;

static T: LazyLock<Tuning> = LazyLock::new(Tuning::default);

fn rng(seed: u64) -> StdRng {
    StdRng::seed_from_u64(seed)
}

fn equals_builders() -> Vec<Builder> {
    Builder::ALL.into_iter().filter(|b| b.is_equals()).collect()
}

fn ask(rule: &Rule, level: u32, tier: u8) -> Ask<'_> {
    Ask {
        rule,
        level,
        tier,
        tuning: &T,
    }
}

/// Every node's value, worked out with no guards at all: signed, wide,
/// and with ÷ and ½ rounding toward zero, so a guard the evaluator should
/// have applied shows up as a negative or inexact step here.
fn steps(e: &Expr, out: &mut Vec<(i128, bool)>) -> i128 {
    let v = match e {
        Expr::Num(n) => i128::from(*n),
        Expr::Bin(op, a, b) => {
            let (a, b) = (steps(a, out), steps(b, out));
            match op {
                Op::Add => a + b,
                Op::Sub => a - b,
                Op::Mul => a * b,
                Op::Div => {
                    out.push((a / b, a % b == 0));
                    a / b
                }
            }
        }
        Expr::Square(a) => {
            let a = steps(a, out);
            a * a
        }
        Expr::Half(a) => {
            let a = steps(a, out);
            out.push((a / 2, a % 2 == 0));
            a / 2
        }
        Expr::Group(a) => steps(a, out),
    };
    out.push((v, true));
    v
}

/// Every intermediate result is whole and not negative.
fn whole_all_the_way(e: &Expr) -> bool {
    let mut out = Vec::new();
    steps(e, &mut out);
    out.iter().all(|(v, exact)| *v >= 0 && *exact)
}

fn check_label(e: &Expr) {
    assert!(e.width() <= MAX_LABEL, "too wide: {e}");
    assert!(whole_all_the_way(e), "negative or inexact step: {e}");
    assert!(e.tidy(), "untidy: {e}");
}

// ---- expressions ----

#[test]
fn labels_use_the_game_glyphs_and_minimal_brackets() {
    use Op::*;
    let n = Expr::num;
    let cases = [
        (Expr::pair(16, Add, 8), "16+8", 24),
        (Expr::pair(30, Sub, 6), "30−6", 24),
        (Expr::pair(72, Div, 3), "72÷3", 24),
        (Expr::bin(Add, Expr::pair(10, Add, 10), n(4)), "10+10+4", 24),
        (Expr::bin(Add, Expr::pair(30, Sub, 8), n(2)), "30−8+2", 24),
        (Expr::bin(Add, Expr::pair(5, Mul, 4), n(4)), "5×4+4", 24),
        (Expr::bin(Mul, Expr::pair(2, Add, 4), n(4)), "(2+4)×4", 24),
        (Expr::bin(Mul, n(4), Expr::pair(2, Add, 4)), "4×(2+4)", 24),
        (Expr::bin(Sub, n(9), Expr::pair(4, Add, 2)), "9−(4+2)", 3),
        (Expr::bin(Add, n(2), Expr::pair(2, Add, 3)), "2+2+3", 7),
        (Expr::bin(Mul, n(2), Expr::pair(6, Div, 3)), "2×(6÷3)", 4),
        (Expr::bin(Sub, Expr::square(n(5)), n(1)), "5²−1", 24),
        (Expr::half(n(48)), "½ of 48", 24),
        (Expr::square(Expr::pair(2, Add, 3)), "(2+3)²", 25),
    ];
    for (e, label, value) in cases {
        assert_eq!(e.label(), label);
        assert_eq!(e.eval(), Some(value), "{label}");
    }
}

/// Brackets a builder keeps (`Expr::group`) show even where precedence
/// does not need them, and change nothing else: `(2×3)+4` is worth what
/// `2×3+4` is, which Equals still writes without them.
#[test]
fn kept_brackets_always_show() {
    use Op::*;
    let n = Expr::num;
    let cases = [
        (
            Expr::bin(Add, Expr::group(Expr::pair(2, Mul, 3)), n(4)),
            "(2×3)+4",
            10,
        ),
        (
            Expr::bin(Sub, Expr::group(Expr::pair(3, Mul, 4)), n(2)),
            "(3×4)−2",
            10,
        ),
        (
            Expr::bin(Add, Expr::group(Expr::pair(30, Div, 5)), n(4)),
            "(30÷5)+4",
            10,
        ),
        (
            Expr::bin(Sub, Expr::group(Expr::pair(12, Div, 3)), n(2)),
            "(12÷3)−2",
            2,
        ),
        (
            Expr::bin(Sub, n(9), Expr::group(Expr::pair(4, Add, 2))),
            "9−(4+2)",
            3,
        ),
        (Expr::group(Expr::pair(2, Mul, 3)), "(2×3)", 6),
    ];
    for (e, label, value) in cases {
        assert_eq!(e.label(), label);
        assert_eq!(e.width(), label.chars().count());
        assert_eq!(e.eval(), Some(value), "{label}");
        assert!(e.tidy(), "{label}");
        check_label(&e);
    }
    let bare = Expr::bin(Add, Expr::pair(2, Mul, 3), n(4));
    assert_eq!(bare.label(), "2×3+4");
    // A negative or inexact step inside the brackets is still refused.
    assert_eq!(
        Expr::bin(Add, Expr::group(Expr::pair(2, Sub, 3)), n(4)).eval(),
        None
    );
    assert_eq!(
        Expr::bin(Add, Expr::group(Expr::pair(7, Div, 2)), n(4)).eval(),
        None
    );
}

#[test]
fn evaluation_is_exact_and_never_negative() {
    use Op::*;
    assert_eq!(Expr::pair(3, Sub, 5).eval(), None);
    assert_eq!(Expr::pair(7, Div, 2).eval(), None);
    assert_eq!(Expr::pair(7, Div, 0).eval(), None);
    assert_eq!(Expr::half(Expr::num(7)).eval(), None);
    // A negative step fails even when the end result would be positive.
    let dip = Expr::bin(Add, Expr::pair(3, Sub, 5), Expr::num(10));
    assert_eq!(dip.eval(), None);
    assert_eq!(Expr::pair(i64::MAX, Add, 1).eval(), None);
    assert!(!Expr::pair(1, Mul, 24).tidy());
    assert!(!Expr::pair(24, Div, 1).tidy());
    assert!(!Expr::pair(24, Add, 0).tidy());
    assert!(Expr::pair(4, Mul, 6).tidy());
}

// ---- Equals builders ----

/// Every right answer evaluates exactly to its target, fits a cell and
/// steps through whole numbers only.
#[test]
fn every_correct_label_is_its_target() {
    for b in equals_builders() {
        for t in 1..=150 {
            for tier in 1..=4 {
                for seed in 0..6 {
                    let rule = Rule::Equals(t);
                    let Some(v) = b.correct(&ask(&rule, 1, tier), &mut rng(seed)) else {
                        assert!(!equals::reaches(b, t, tier, &T), "{b:?} {t}");
                        continue;
                    };
                    let Value::Expr(e) = &v else { panic!("{v:?}") };
                    assert_eq!(e.eval(), Some(t), "{b:?}: {e}");
                    assert!(rule.fits(&v));
                    check_label(e);
                }
            }
        }
    }
}

/// No wrong answer is worth the target, and each fits a cell.
#[test]
fn no_distractor_is_its_target() {
    for b in equals_builders() {
        for t in 1..=150 {
            for tier in 1..=4 {
                for seed in 0..6 {
                    let rule = Rule::Equals(t);
                    let Some(v) = b.distractor(&ask(&rule, 1, tier), &mut rng(seed)) else {
                        continue;
                    };
                    let Value::Expr(e) = &v else { panic!("{v:?}") };
                    assert_ne!(e.eval(), Some(t), "{b:?}: {e}");
                    assert!(e.eval().is_some(), "{b:?}: {e}");
                    assert!(!rule.fits(&v));
                    check_label(e);
                }
            }
        }
    }
}

/// Across the targets the game uses, each builder writes every one of
/// its forms, and has a wrong answer for nearly every target.
#[test]
fn each_builder_produces_each_of_its_forms() {
    for b in equals_builders() {
        let mut seen = BTreeSet::new();
        let mut wrong = 0;
        for t in 5..=60 {
            for seed in 0..10 {
                if let Some((_, form)) = equals::build(b, t, 4, &T, &mut rng(seed)) {
                    seen.insert(form);
                }
            }
            let rule = Rule::Equals(t);
            if b.distractor(&ask(&rule, 1, 4), &mut rng(t as u64))
                .is_some()
            {
                wrong += 1;
            }
        }
        let all: BTreeSet<&str> = equals::forms(b).iter().copied().collect();
        assert_eq!(seen, all, "{b:?}");
        assert!(
            wrong >= 50,
            "{b:?} has wrong answers for only {wrong} of 56 targets"
        );
    }
}

/// The examples from the design, for 24.
#[test]
fn the_design_examples_for_24() {
    let mut labels: HashMap<Builder, HashSet<String>> = HashMap::new();
    for b in equals_builders() {
        for seed in 0..400 {
            if let Some((e, _)) = equals::build(b, 24, 4, &T, &mut rng(seed)) {
                labels.entry(b).or_default().insert(e.label());
            }
        }
    }
    let has = |b: Builder, label: &str| {
        assert!(
            labels[&b].contains(label),
            "{b:?} never wrote {label}: {:?}",
            labels[&b]
        );
    };
    has(Builder::MakeTen, "16+8");
    has(Builder::NearDoubles, "12+12");
    has(Builder::NearDoubles, "11+13");
    has(Builder::SubtractTo, "30−6");
    has(Builder::Compensation, "19+5");
    has(Builder::Compensation, "29−5");
    has(Builder::Compensation, "33−9");
    has(Builder::TimesFact, "4×6");
    has(Builder::TimesFact, "3×8");
    has(Builder::DivisionFact, "72÷3");
    has(Builder::ThreeTerms, "10+10+4");
    has(Builder::ThreeTerms, "30−8+2");
    has(Builder::MultiplyAdd, "5×4+4");
    has(Builder::Brackets, "(2+4)×4");
    has(Builder::SquaresHalves, "5²−1");
    has(Builder::SquaresHalves, "½ of 48");
}

/// Every kind of slip turns up, and each is the kind it says.
#[test]
fn each_slip_makes_its_kind_of_wrong_answer() {
    let mut seen = HashSet::new();
    for b in equals_builders() {
        for t in 5..=60 {
            for seed in 0..6 {
                let Some((e, slip)) = equals::distractor_with_slip(b, t, 4, &T, &mut rng(seed))
                else {
                    continue;
                };
                let v = e.eval().unwrap();
                match slip {
                    Slip::Carry => {
                        assert!(equals::carries(&e), "{e}");
                        // Only one way is a slip: a sum dropped a carry (a
                        // ten over), a difference made no borrow (a ten under).
                        let Expr::Bin(op, _, _) = &e else {
                            panic!("{e}")
                        };
                        let ten = if *op == Op::Add { 10 } else { -10 };
                        assert_eq!(v - t, ten, "{e} for {t}");
                    }
                    Slip::DoubleHalf => {
                        let (Expr::Half(a) | Expr::Square(a)) = &e else {
                            panic!("{e}")
                        };
                        assert_eq!(a.eval().map(|x| 2 * x), Some(t), "{e} for {t}");
                    }
                    Slip::OperandOff | Slip::SwapOp => {}
                }
                seen.insert(slip);
            }
        }
    }
    let all = [
        Slip::OperandOff,
        Slip::SwapOp,
        Slip::Carry,
        Slip::DoubleHalf,
    ];
    assert_eq!(seen, HashSet::from(all));

    // 4+6 for 24 is a swap of 4×6; 39+5 (44) is a carry slip for 34.
    let mut swaps = HashSet::new();
    let mut carries = HashSet::new();
    for seed in 0..600 {
        if let Some((e, Slip::SwapOp)) =
            equals::distractor_with_slip(Builder::TimesFact, 24, 2, &T, &mut rng(seed))
        {
            swaps.insert(e.label());
        }
        if let Some((e, Slip::Carry)) =
            equals::distractor_with_slip(Builder::Compensation, 34, 2, &T, &mut rng(seed))
        {
            carries.insert(e.label());
        }
    }
    assert!(swaps.contains("4+6"), "{swaps:?}");
    assert!(carries.contains("39+5"), "{carries:?}");
}

#[test]
fn equals_explanations_cover_every_form() {
    use Op::*;
    let n = Expr::num;
    let say = |t: i64, e: Expr| Rule::Equals(t).explain(&Value::Expr(e));
    assert_eq!(say(12, Expr::pair(8, Add, 5)), "8+5 = 13, not 12.");
    assert_eq!(
        say(20, Expr::bin(Mul, Expr::pair(2, Add, 4), n(4))),
        "(2+4)×4 = 6×4 = 24, not 20."
    );
    assert_eq!(say(25, Expr::half(n(48))), "½ of 48 = 24, not 25.");
    assert_eq!(
        say(24, Expr::half(n(12))),
        "½ of 12 = 6, not 24. Half of 12 is 6; doubling it gives 24."
    );
    assert_eq!(
        say(10, Expr::square(n(5))),
        "5² = 25, not 10. 5² means 5×5, not 5×2."
    );
    assert_eq!(say(34, Expr::pair(19, Add, 5)), "19+5 = 24, not 34.");
    // Every wrong answer the builders make explains itself briefly.
    for b in equals_builders() {
        for t in 5..=60 {
            let rule = Rule::Equals(t);
            if let Some(v) = b.distractor(&ask(&rule, 1, 4), &mut rng(t as u64)) {
                let text = rule.explain(&v);
                assert!(text.starts_with(&format!("{} = ", v.label())), "{text}");
                assert!(text.chars().count() <= 100, "{text}");
            }
        }
    }
}

// ---- targets and recipes ----

/// The builder names in the tuning are exactly the builders here.
#[test]
fn recipe_names_are_the_builders() {
    let names = |pred: fn(&str) -> bool| -> BTreeSet<&str> {
        Builder::ALL
            .iter()
            .map(|b| b.name())
            .filter(|n| pred(n))
            .collect()
    };
    let all: BTreeSet<&str> = Builder::ALL.iter().map(|b| b.name()).collect();
    let listed: BTreeSet<&str> = EQUALS_BUILDERS
        .iter()
        .chain(&MULTIPLES_BUILDERS)
        .chain(&FACTORS_BUILDERS)
        .chain(&PRIMES_BUILDERS)
        .chain(&ADDITION_BUILDERS)
        .chain(&SUBTRACTION_BUILDERS)
        .chain(&MULTIPLICATION_BUILDERS)
        .chain(&DIVISION_BUILDERS)
        .chain(&ORDER_BUILDERS)
        .chain(&TABLES_BUILDERS)
        .copied()
        .collect();
    assert_eq!(all, listed);
    assert_eq!(
        names(|n| TABLES_BUILDERS.contains(&n)),
        Builder::ALL
            .iter()
            .filter(|b| b.is_table())
            .map(|b| b.name())
            .collect()
    );
    assert_eq!(
        names(|n| ORDER_BUILDERS.contains(&n)),
        Builder::ALL
            .iter()
            .filter(|b| b.is_order())
            .map(|b| b.name())
            .collect()
    );
    assert_eq!(
        names(|n| EQUALS_BUILDERS.contains(&n)),
        Builder::ALL
            .iter()
            .filter(|b| b.is_equals())
            .map(|b| b.name())
            .collect()
    );
    // Each operation mode's names are the builders that serve its
    // operation, reused Equals ones among them.
    for (op, list) in [
        (Op::Add, &ADDITION_BUILDERS[..]),
        (Op::Sub, &SUBTRACTION_BUILDERS),
        (Op::Mul, &MULTIPLICATION_BUILDERS),
        (Op::Div, &DIVISION_BUILDERS),
    ] {
        let serving: BTreeSet<&str> = Builder::ALL
            .iter()
            .filter(|b| b.op() == Some(op))
            .map(|b| b.name())
            .collect();
        assert_eq!(serving, list.iter().copied().collect(), "{op:?}");
    }
    for b in Builder::ALL {
        assert_eq!(Builder::from_name(b.name()), Some(b));
    }
}

/// Every builder appears in its mode's recipe at some level.
#[test]
fn every_builder_is_reachable_at_some_level() {
    let recipes = T
        .recipes
        .modes()
        .into_iter()
        .chain(T.recipes.operations())
        .chain([T.recipes.order(), T.recipes.tables()]);
    let recipes: Vec<_> = recipes.collect();
    for b in Builder::ALL {
        let found = recipes.iter().any(|(_, stages, _)| {
            stages
                .iter()
                .any(|s| s.builders.get(b.name()).is_some_and(|w| *w > 0))
        });
        assert!(found, "{b:?} is in no recipe");
    }
}

/// Every Equals level draws from at least two kinds of builder, and the
/// chosen target lets at least two of them make right answers.
#[test]
fn every_equals_level_mixes_two_kinds() {
    for level in 1..=40 {
        let stage = Recipes::stage(&T.recipes.equals, level).unwrap();
        assert!(stage.builders.len() >= 2, "level {level}");
        for seed in 0..40 {
            let t = equals_target(level, &T, &mut rng(seed));
            let reach = stage
                .builders
                .keys()
                .filter(|n| equals::reaches(Builder::from_name(n).unwrap(), t, stage.tier, &T))
                .count();
            assert!(reach >= 2, "level {level}, target {t}: {reach}");
        }
    }
    // Level 1 has the four basics: make-ten, near doubles,
    // subtract-to-target, and the times and division facts.
    let first: BTreeSet<&str> = Recipes::stage(&T.recipes.equals, 1)
        .unwrap()
        .builders
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        first,
        BTreeSet::from([
            "division_fact",
            "make_ten",
            "near_doubles",
            "subtract_to",
            "times_fact"
        ])
    );
}

/// From the first level, an Equals board can ask for any of + − × ÷, in
/// its right answers and in its wrong ones.
#[test]
fn level_one_uses_all_four_operations() {
    let mut right = BTreeSet::new();
    let mut wrong = BTreeSet::new();
    for seed in 0..200 {
        let mut r = rng(seed);
        let rule = Rule::Equals(equals_target(1, &T, &mut r));
        let mut dealer = Dealer::new(&rule, 1, &T, &mut r);
        for i in 0..30 {
            let correct = i % 3 == 0;
            let label = dealer.cell(correct, &mut r).label();
            let ops = if correct { &mut right } else { &mut wrong };
            ops.extend(label.chars().filter(|c| "+−×÷".contains(*c)));
        }
    }
    let all = BTreeSet::from(['+', '−', '×', '÷']);
    assert_eq!(right, all, "right answers");
    assert_eq!(wrong, all, "wrong answers");
}

/// The newest tier of each stage weighs the most.
#[test]
fn the_newest_tier_weighs_most() {
    for (mode, stages, _) in T.recipes.modes() {
        for pair in stages.windows(2) {
            let (old, new) = (&pair[0], &pair[1]);
            let fresh: Vec<u32> = new
                .builders
                .iter()
                .filter(|(n, _)| !old.builders.contains_key(*n))
                .map(|(_, w)| *w)
                .collect();
            let kept = new
                .builders
                .iter()
                .filter(|(n, _)| old.builders.contains_key(*n))
                .map(|(_, w)| *w)
                .max()
                .unwrap_or(0);
            assert!(!fresh.is_empty(), "{mode} from {}", new.from_level);
            assert!(
                fresh.iter().all(|w| *w > kept),
                "{mode} from {}: new {fresh:?}, old up to {kept}",
                new.from_level
            );
        }
    }
}

#[test]
fn validate_catches_a_broken_recipe() {
    let mut t = Tuning::default();
    t.recipes.equals[0]
        .builders
        .insert("brackets_and_braces".into(), 1);
    let errs = t.validate().unwrap_err();
    assert!(
        errs.iter().any(|e| e.contains("brackets_and_braces")),
        "{errs:?}"
    );
    // A ×1 table makes every number a right answer, and its near-misses
    // underflow: a multiples range must start at 2.
    let mut t = Tuning::default();
    t.multiples.n_low_first = 1;
    t.multiples.n_spread = 1;
    let errs = t.validate().unwrap_err();
    assert!(
        errs.iter()
            .any(|e| e.contains("multiples range starts below 2")),
        "{errs:?}"
    );
}

// ---- bare numbers ----

fn bare_rules(level: u32) -> Vec<Rule> {
    let mut rules: Vec<Rule> = (2..=12).map(Rule::MultiplesOf).collect();
    rules.extend(
        T.factors_targets(level)
            .into_iter()
            .map(|(t, _)| Rule::FactorsOf(t)),
    );
    rules.push(Rule::Primes);
    rules
}

/// Right answers fit, wrong ones don't, for every bare-number builder.
#[test]
fn bare_numbers_fit_or_miss_as_asked() {
    for level in [1, 3, 6, 12] {
        for rule in bare_rules(level) {
            for b in Builder::ALL.into_iter().filter(|b| !b.is_equals()) {
                for seed in 0..8 {
                    let a = ask(&rule, level, 2);
                    if let Some(v) = b.correct(&a, &mut rng(seed)) {
                        assert!(rule.fits(&v), "{rule:?} {v:?}");
                    }
                    if let Some(v) = b.distractor(&a, &mut rng(seed)) {
                        assert!(!rule.fits(&v), "{b:?} {rule:?} {v:?}");
                        assert!(v.label().chars().count() <= MAX_LABEL);
                    }
                }
            }
        }
    }
}

/// The tempting near-misses from the design.
#[test]
fn bare_near_misses_from_the_design() {
    let made = |b: Builder, rule: Rule, level: u32| -> BTreeSet<u32> {
        (0..300)
            .filter_map(|s| match b.distractor(&ask(&rule, level, 2), &mut rng(s)) {
                Some(Value::Num(x)) => Some(x),
                _ => None,
            })
            .collect()
    };
    let near = made(Builder::MultipleNear, Rule::MultiplesOf(7), 1);
    assert!(near.contains(&27) && near.contains(&44), "{near:?}");
    // Nothing smaller than the table itself: 5 can't pass for a 7.
    for n in 2..=12 {
        let near = made(Builder::MultipleNear, Rule::MultiplesOf(n), 1);
        assert!(near.iter().all(|x| *x > n), "×{n}: {near:?}");
    }
    assert!(made(Builder::MultipleOtherTable, Rule::MultiplesOf(7), 3).contains(&48));
    assert!(made(Builder::FactorOfNeighbour, Rule::FactorsOf(36), 3).contains(&8));
    assert!(made(Builder::FactorMultiple, Rule::FactorsOf(36), 1).contains(&24));
    let odd = made(Builder::PrimeOddComposite, Rule::Primes, 12);
    for x in [21, 27, 51, 91] {
        assert!(odd.contains(&x), "{x}: {odd:?}");
    }
    assert!(!odd.contains(&49), "a prime's square is its own kind");
    assert!(made(Builder::PrimeSquare, Rule::Primes, 12).contains(&49));
    assert_eq!(
        made(Builder::PrimeOne, Rule::Primes, 1),
        BTreeSet::from([1])
    );
}

#[test]
fn bare_explanations_keep_their_style() {
    let n = Value::Num;
    assert_eq!(
        Rule::MultiplesOf(7).explain(&n(27)),
        "27 is not a multiple of 7: 7×3 = 21 and 7×4 = 28."
    );
    assert_eq!(
        Rule::FactorsOf(36).explain(&n(8)),
        "8 is not a factor of 36: 36 ÷ 8 = 4 remainder 4."
    );
    assert_eq!(Rule::Primes.explain(&n(91)), "91 is not prime: 91 = 7×13.");
}

/// A right answer says why it is right, long form first, then a short
/// one; a value that does not fit has nothing to say.
#[test]
fn right_answers_say_why() {
    use Op::*;
    let n = Value::Num;
    let say = |rule: Rule, v: Value| rule.why_right(&v);
    assert_eq!(
        say(Rule::MultiplesOf(3), n(24)),
        ["24 = 3×8, a multiple of 3", "24 = 3×8"]
    );
    assert_eq!(
        say(Rule::FactorsOf(36), n(9)),
        ["9 is a factor of 36: 36÷9 = 4", "36÷9 = 4"]
    );
    assert_eq!(
        say(Rule::FactorsOf(36), n(1)),
        ["1 is a factor of 36: 36÷1 = 36", "36÷1 = 36"]
    );
    assert_eq!(
        say(Rule::Primes, n(13)),
        ["13 is prime: only 1 and 13 divide it", "13 is prime"]
    );
    assert_eq!(
        say(Rule::Primes, n(2)),
        ["2 is prime: only 1 and 2 divide it", "2 is prime"]
    );
    let e = |x: Expr| Value::Expr(x);
    // One operation is one step: a single form.
    assert_eq!(
        say(Rule::Using(Add, 12), e(Expr::pair(7, Add, 5))),
        ["7+5 = 12"]
    );
    // Two operations show the step between.
    let two = Expr::bin(Mul, Expr::num(3), Expr::pair(17, Sub, 4));
    assert_eq!(
        say(Rule::Equals(39), e(two.clone())),
        ["3×(17−4) = 3×13 = 39", "3×(17−4) = 39"]
    );
    // The shape the operation modes' two-step cells take: Expr::group
    // keeps the brackets round the fact.
    let plus = Expr::bin(Add, Expr::group(Expr::pair(4, Mul, 5)), Expr::num(3));
    assert_eq!(
        say(Rule::Using(Mul, 23), e(plus)),
        ["(4×5)+3 = 20+3 = 23", "(4×5)+3 = 23"]
    );
    let plus = Expr::bin(Add, Expr::group(Expr::pair(2, Mul, 3)), Expr::num(4));
    assert_eq!(
        say(Rule::Using(Mul, 10), e(plus)),
        ["(2×3)+4 = 6+4 = 10", "(2×3)+4 = 10"]
    );
    // Parts side by side are worked together.
    let both = Expr::bin(Mul, Expr::pair(2, Add, 4), Expr::pair(3, Add, 1));
    assert_eq!(
        say(Rule::Equals(24), e(both)),
        ["(2+4)×(3+1) = 6×4 = 24", "(2+4)×(3+1) = 24"]
    );
    let sq = Expr::bin(Sub, Expr::square(Expr::num(5)), Expr::num(1));
    assert_eq!(
        say(Rule::Equals(24), e(sq)),
        ["5²−1 = 25−1 = 24", "5²−1 = 24"]
    );
    assert_eq!(
        say(Rule::Equals(24), e(Expr::half(Expr::num(48)))),
        ["½ of 48 = 24"]
    );
    let half = Expr::half(Expr::pair(20, Add, 8));
    assert_eq!(
        say(Rule::Equals(14), e(half)),
        ["½ of (20+8) = ½ of 28 = 14", "½ of (20+8) = 14"]
    );
    // Wrong answers get nothing.
    assert!(say(Rule::MultiplesOf(3), n(25)).is_empty());
    assert!(say(Rule::Primes, n(1)).is_empty());
    assert!(say(Rule::Equals(40), e(two)).is_empty());
}

/// `steps` ends on a number for expressions with brackets kept round a
/// part (a group round a number never reduces, so it must not loop).
#[test]
fn steps_end_with_groups() {
    use Op::*;
    let show = |e: &Expr| e.steps().iter().map(Expr::label).collect::<Vec<_>>();
    let e = Expr::bin(Add, Expr::group(Expr::pair(2, Mul, 3)), Expr::num(4));
    assert_eq!(show(&e), ["(2×3)+4", "6+4", "10"]);
    let g = Expr::group(Expr::pair(2, Mul, 3));
    assert_eq!(show(&g), ["(2×3)", "6"]);
    let nested = Expr::bin(
        Sub,
        Expr::group(Expr::group(Expr::pair(2, Add, 3))),
        Expr::num(1),
    );
    assert_eq!(show(&nested), ["((2+3))−1", "5−1", "4"]);
}

/// Every right answer the builders make, of every kind, at every level,
/// explains itself in a line that fits the message line under a 6×5
/// board (60 columns) after its ✓, long form and all; and every form
/// after the first is shorter than the one before.
#[test]
fn right_answers_fit_the_message_line() {
    let kinds = [
        nomnum_tuning::RuleKind::Multiples,
        nomnum_tuning::RuleKind::Factors,
        nomnum_tuning::RuleKind::Primes,
        nomnum_tuning::RuleKind::Equals,
        nomnum_tuning::RuleKind::Addition,
        nomnum_tuning::RuleKind::Subtraction,
        nomnum_tuning::RuleKind::Multiplication,
        nomnum_tuning::RuleKind::Division,
        nomnum_tuning::RuleKind::Order,
        nomnum_tuning::RuleKind::Tables,
    ];
    let mut widest = (0, String::new());
    for level in 1..=20 {
        for seed in 0..12u64 {
            for kind in kinds {
                let mut r = rng(seed * 31 + u64::from(level));
                let rule = match kind {
                    nomnum_tuning::RuleKind::Multiples => {
                        Rule::MultiplesOf(T.multiples_range(level).1)
                    }
                    nomnum_tuning::RuleKind::Factors => Rule::FactorsOf(T.factors.target_high_max),
                    nomnum_tuning::RuleKind::Primes => Rule::Primes,
                    nomnum_tuning::RuleKind::Equals => {
                        Rule::Equals(equals_target(level, &T, &mut r))
                    }
                    nomnum_tuning::RuleKind::Order => Rule::Order(order_target(level, &T, &mut r)),
                    nomnum_tuning::RuleKind::Tables => Rule::Table(MAX_TABLE),
                    other => {
                        let op = kind_op(other).unwrap();
                        Rule::Using(op, operation_target(op, level, &T, &mut r))
                    }
                };
                let mut d = Dealer::new(&rule, level, &T, &mut r);
                for _ in 0..12 {
                    let v = d.cell(true, &mut r);
                    let forms = rule.why_right(&v);
                    assert!(!forms.is_empty(), "{rule:?} {v:?}");
                    let w = |s: &String| s.chars().count();
                    for pair in forms.windows(2) {
                        assert!(w(&pair[1]) < w(&pair[0]), "{forms:?}");
                    }
                    let long = 2 + w(&forms[0]);
                    assert!(long <= 60, "{long}: {forms:?}");
                    if long > widest.0 {
                        widest = (long, forms[0].clone());
                    }
                }
            }
        }
    }
    // The widest kinds turn up: a three-digit prime, a factor of 100.
    assert!(widest.0 >= 30, "{widest:?}");
}

/// A wrong eat's explanation shows each step of a two-operation cell,
/// and each of those fits the Oops box's 52 columns of text on one line, even badged as
/// on a Mixed board (a one-operation note on doubling may wrap, as it always did).
#[test]
fn wrong_answers_show_their_steps_and_fit_the_box() {
    use Op::*;
    let why = |t, e| Rule::Using(Mul, t).explain(&Value::Expr(e));
    let e = Expr::bin(Add, Expr::group(Expr::pair(2, Mul, 4)), Expr::num(4));
    assert_eq!(why(10, e), "(2×4)+4 = 8+4 = 12, not 10.");
    let e = Expr::bin(Sub, Expr::group(Expr::pair(30, Div, 5)), Expr::num(2));
    assert_eq!(
        Rule::Using(Div, 7).explain(&Value::Expr(e)),
        "(30÷5)−2 = 6−2 = 4, not 7."
    );
    // One operation keeps its one-line text.
    assert_eq!(why(24, Expr::pair(4, Mul, 7)), "4×7 = 28, not 24.");

    let kinds = [
        nomnum_tuning::RuleKind::Equals,
        nomnum_tuning::RuleKind::Addition,
        nomnum_tuning::RuleKind::Subtraction,
        nomnum_tuning::RuleKind::Multiplication,
        nomnum_tuning::RuleKind::Division,
    ];
    let (mut steps, mut widest) = (0, 0);
    for level in 1..=20 {
        for seed in 0..12u64 {
            for kind in kinds {
                let mut r = rng(seed * 17 + u64::from(level));
                let rule = match kind {
                    nomnum_tuning::RuleKind::Equals => {
                        Rule::Equals(equals_target(level, &T, &mut r))
                    }
                    other => {
                        let op = kind_op(other).unwrap();
                        Rule::Using(op, operation_target(op, level, &T, &mut r))
                    }
                };
                let mut d = Dealer::new(&rule, level, &T, &mut r);
                for _ in 0..12 {
                    let v = d.cell(false, &mut r);
                    let text = rule.explain(&v);
                    if let Value::Expr(x) = &v
                        && x.steps().len() > 2
                    {
                        steps += 1;
                        // On a Mixed board the text is badged: `=20 badge: `.
                        let badged = format!("{} badge: {text}", rule.badge());
                        let width = badged.chars().count();
                        assert!(width <= 52, "{width}: {badged}");
                        widest = widest.max(width);
                        let worked = x.steps().iter().map(Expr::label).collect::<Vec<_>>();
                        assert!(text.starts_with(&worked.join(" = ")), "{text}");
                    }
                }
            }
        }
    }
    assert!(steps > 100, "two-operation wrong cells turn up: {steps}");
    assert!(widest >= 25, "{widest}");
}

/// Deals `count` right answers for a board of `rule` at `level`.
fn deal(rule: &Rule, level: u32, count: usize, seed: u64) -> Vec<u32> {
    let mut r = rng(seed);
    let mut d = Dealer::new(rule, level, &T, &mut r);
    (0..count)
        .map(|_| match d.cell(true, &mut r) {
            Value::Num(x) => x,
            v => panic!("{v:?}"),
        })
        .collect()
}

/// A board's right answers are distinct first; a value repeats only once
/// every one has been dealt, and then at most twice. 1 joins a Factors
/// board at most once, and the target never does.
#[test]
fn bare_right_answers_are_distinct_first() {
    let mut saw_one = false;
    for level in 1..=14 {
        for seed in 0..30 {
            let mut rules = bare_rules(level);
            rules.retain(|r| !matches!(r, Rule::MultiplesOf(_)) || seed < 11);
            for rule in rules {
                let mut r = rng(seed);
                let distinct = Dealer::new(&rule, level, &T, &mut r)
                    .distinct_correct()
                    .unwrap();
                // A normal board: about 12 right answers, never under 7.
                let count = 12.min(distinct.max(7));
                let got = deal(&rule, level, count, seed);
                let mut times: HashMap<u32, usize> = HashMap::new();
                for x in &got {
                    *times.entry(*x).or_default() += 1;
                }
                let most = times.values().max().copied().unwrap_or(0);
                assert!(most <= 2, "{rule:?} L{level}: {got:?}");
                if count <= distinct {
                    assert_eq!(most, 1, "{rule:?} L{level}: {got:?}");
                }
                if let Rule::FactorsOf(t) = rule {
                    assert!(!got.contains(&t), "{t}: {got:?}");
                    assert!(times.get(&1).copied().unwrap_or(0) <= 1, "{got:?}");
                    saw_one |= got.contains(&1);
                    assert!(times.len() >= distinct.min(6), "{t}: {got:?}");
                }
                if let Rule::MultiplesOf(_) = rule {
                    assert!(times.len() >= 6, "{got:?}");
                }
            }
        }
    }
    assert!(saw_one, "1 should turn up now and then as a lesson");
}

/// Big factors stay in the mix, not only the small ones.
#[test]
fn factor_boards_show_big_factors() {
    let got = deal(&Rule::FactorsOf(36), 1, 8, 3);
    assert!(got.iter().any(|x| *x >= 12), "{got:?}");
}

/// Prints each builder's right and wrong answers for a few targets, to
/// eyeball: `cargo test -p nomnum-builders samples -- --ignored --nocapture`.
#[test]
#[ignore]
fn print_builder_samples() {
    for t in [10, 24, 37] {
        println!("EQUALS {t}");
        let rule = Rule::Equals(t);
        for b in equals_builders() {
            let a = ask(&rule, 7, 4);
            let right: Vec<String> = (0..5)
                .filter_map(|s| b.correct(&a, &mut rng(s)).map(|v| v.label()))
                .collect();
            let wrong: Vec<String> = (0..6)
                .filter_map(|s| b.distractor(&a, &mut rng(s)).map(|v| v.label()))
                .collect();
            println!("  {:<15} right {right:?}  wrong {wrong:?}", b.name());
        }
    }
}

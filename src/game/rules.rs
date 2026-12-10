//! Rules: choosing a level's rules, and the texts for right and wrong
//! eats and Snark catches. What fits a rule, why a value fits it or
//! misses it and how cells are built live in the `nomnum-builders` crate.

use nomnum_builders::{Op, Value, equals_target, operation_target, order_target, pick_weighted};
use nomnum_tuning::{RuleKind, Tuning};
use rand::rngs::StdRng;
use rand::{Rng, RngExt};

use super::{Ability, Mode, Rule, SnarkKind, badge_glyph};

/// What a board deals: one rule for every cell, or on a Mixed board a
/// badge on each cell with the rule that cell must fit, one rule for each
/// kind the level deals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Rules {
    One(Rule),
    Badges(Vec<Rule>),
}

impl Rules {
    /// Every rule on the board, in legend order.
    pub(crate) fn list(&self) -> &[Rule] {
        match self {
            Rules::One(rule) => std::slice::from_ref(rule),
            Rules::Badges(rules) => rules,
        }
    }

    /// Whether each cell wears a badge with its own rule.
    pub(crate) fn badged(&self) -> bool {
        matches!(self, Rules::Badges(_))
    }
}

/// The rules for `level` (1-based) of `mode`: the mode's own rule, or in
/// Mixed one rule for each kind the tuning deals at that level, drawn as
/// that kind's own mode draws it but with a number its badge can show.
pub(crate) fn rules_for_level(mode: Mode, level: u32, tuning: &Tuning, rng: &mut StdRng) -> Rules {
    match mode.kind() {
        Some(kind) => Rules::One(rule_for_level(kind, level, tuning, rng)),
        None => Rules::Badges(
            tuning
                .mixed_kinds(level.max(1))
                .iter()
                .map(|&kind| rule_up_to(kind, level, tuning.mixed.badge_max, tuning, rng))
                .collect(),
        ),
    }
}

/// The rules for `level` of `mode`, avoiding the rules of the level before
/// (`prev`) when there is a choice, with a few redraws at most. A single
/// mode redraws its rule while it repeats. A Mixed board redraws each kind
/// on its own while that kind keeps the rule it had, so no badge's number
/// comes round again just because another kind's changed; PRIMES has no
/// number to change and is left as it is.
pub(crate) fn rules_after(
    prev: &Rules,
    mode: Mode,
    level: u32,
    tuning: &Tuning,
    rng: &mut StdRng,
) -> Rules {
    let mut next = rules_for_level(mode, level, tuning, rng);
    let taken = prev.list();
    match (&mut next, mode.kind()) {
        (Rules::Badges(rules), None) => {
            let kinds = tuning.mixed_kinds(level.max(1));
            for (rule, &kind) in rules.iter_mut().zip(kinds) {
                let max = tuning.mixed.badge_max;
                *rule = avoid_repeat(
                    *rule,
                    taken,
                    |r| r == Rule::Primes,
                    |rng| rule_up_to(kind, level, max, tuning, rng),
                    |rng| fresh_rule(kind, level, max, taken, tuning, rng),
                    rng,
                );
            }
        }
        (Rules::One(rule), Some(kind)) => {
            *rule = avoid_repeat(
                *rule,
                taken,
                |_| false,
                |rng| rule_for_level(kind, level, tuning, rng),
                |rng| fresh_rule(kind, level, u32::MAX, taken, tuning, rng),
                rng,
            );
        }
        _ => {}
    }
    next
}

/// `rule`, redrawn up to four times while `taken` holds it (`exempt` rules
/// stay as they are), and when every redraw repeats, a rule from `fresh`,
/// if the kind has one: a last resort, so a repeat does not depend on the
/// luck of the redraws.
fn avoid_repeat(
    rule: Rule,
    taken: &[Rule],
    exempt: impl Fn(Rule) -> bool,
    mut redraw: impl FnMut(&mut StdRng) -> Rule,
    fresh: impl FnOnce(&mut StdRng) -> Option<Rule>,
    rng: &mut StdRng,
) -> Rule {
    let mut rule = rule;
    for _ in 0..4 {
        if exempt(rule) || !taken.contains(&rule) {
            return rule;
        }
        rule = redraw(rng);
    }
    if exempt(rule) || !taken.contains(&rule) {
        return rule;
    }
    fresh(rng).unwrap_or(rule)
}

/// A rule of `kind` for `level` drawn from the kind's own list with the
/// numbers of `avoid` taken out: MULTIPLES OF n, FACTORS OF t and THE n
/// TIMES TABLE only, and `None` for them too when no other number is
/// left (as for a Tables level in order, which has one table).
fn fresh_rule(
    kind: RuleKind,
    level: u32,
    max: u32,
    avoid: &[Rule],
    tuning: &Tuning,
    rng: &mut StdRng,
) -> Option<Rule> {
    let level = level.max(1);
    let (all, make) = match kind {
        RuleKind::Multiples => (
            tuning.multiples_tables(level),
            Rule::MultiplesOf as fn(u32) -> Rule,
        ),
        RuleKind::Factors => (
            tuning.factors_targets(level),
            Rule::FactorsOf as fn(u32) -> Rule,
        ),
        RuleKind::Tables => (tuning.tables_choices(level), Rule::Table as fn(u32) -> Rule),
        _ => return None,
    };
    let fresh: Vec<(u32, u32)> = all
        .into_iter()
        .filter(|&(n, _)| n <= max && !avoid.contains(&make(n)))
        .collect();
    pick_weighted(&fresh, rng).map(make)
}

/// A rule of `kind` for `level` (1-based). The table in MULTIPLES OF n
/// and the target in FACTORS OF t are drawn by the level's recipe weights;
/// an Equals target is one the recipe's builders can reach. THE n TIMES
/// TABLE goes up one table a level, then draws one for review by weight.
pub(crate) fn rule_for_level(
    kind: RuleKind,
    level: u32,
    tuning: &Tuning,
    rng: &mut StdRng,
) -> Rule {
    rule_up_to(kind, level, u32::MAX, tuning, rng)
}

/// [`rule_for_level`], drawing the table in MULTIPLES OF n and the target
/// in FACTORS OF t from those up to `max` alone. An Equals target never
/// passes the tuning's `mixed.badge_max` ([`Tuning::validate`] checks).
fn rule_up_to(kind: RuleKind, level: u32, max: u32, tuning: &Tuning, rng: &mut StdRng) -> Rule {
    let level = level.max(1);
    let up_to = |choices: Vec<(u32, u32)>| -> Vec<(u32, u32)> {
        choices.into_iter().filter(|&(n, _)| n <= max).collect()
    };
    match kind {
        RuleKind::Multiples => {
            let (lo, _) = tuning.multiples_range(level);
            let tables = up_to(tuning.multiples_tables(level));
            Rule::MultiplesOf(pick_weighted(&tables, rng).unwrap_or(lo))
        }
        RuleKind::Factors => Rule::FactorsOf(
            pick_weighted(&up_to(tuning.factors_targets(level)), rng)
                .unwrap_or(tuning.factors.fallback_target),
        ),
        RuleKind::Primes => Rule::Primes,
        RuleKind::Equals => Rule::Equals(equals_target(level, tuning, rng)),
        RuleKind::Addition => operation(Op::Add, level, tuning, rng),
        RuleKind::Subtraction => operation(Op::Sub, level, tuning, rng),
        RuleKind::Multiplication => operation(Op::Mul, level, tuning, rng),
        RuleKind::Division => operation(Op::Div, level, tuning, rng),
        RuleKind::Order => Rule::Order(order_target(level, tuning, rng)),
        RuleKind::Tables => Rule::Table(
            pick_weighted(&up_to(tuning.tables_choices(level)), rng).unwrap_or(tuning.tables.last),
        ),
    }
}

/// An operation mode's rule for `level`: a target its recipe's builders
/// can reach with `op` alone.
fn operation(op: Op, level: u32, tuning: &Tuning, rng: &mut StdRng) -> Rule {
    Rule::Using(op, operation_target(op, level, tuning, rng))
}

/// What the box says after a wrong eat of `value`, which misses `rule`.
/// A badged cell names its badge first, since the same number may fit
/// another cell's.
pub(crate) fn wrong_text(rule: &Rule, value: &Value, badged: bool) -> String {
    let why = rule.explain(value);
    if badged {
        format!("{} badge: {why}", rule.badge())
    } else {
        why
    }
}

/// What the message line says after a right eat of `value`, which fits
/// `rule`: [`Rule::why_right`]'s forms, longest first, for the line to
/// pick the longest that fits. A badged cell names its badge first, as
/// [`wrong_text`] does, and its last form, the shortest, goes without.
pub(crate) fn right_text(rule: &Rule, value: &Value, badged: bool) -> Vec<String> {
    let why = rule.why_right(value);
    if !badged {
        return why;
    }
    let badge = rule.badge();
    let mut forms: Vec<String> = why.iter().map(|w| format!("{badge} badge: {w}")).collect();
    forms.extend(why.last().cloned());
    forms
}

/// What the box says after a Snark of `kind` catches the Nommer: its
/// kind's way, or with an extra, the one its `badge` shows.
pub(crate) fn caught_text(kind: SnarkKind, badge: Option<Ability>) -> String {
    if let Some(ability) = badge {
        let why = match ability {
            Ability::Jumper => "crouch, then leap two cells, even over a wall.",
            Ability::Chaser => "often chase you, round the walls.",
            Ability::Scrambling => "change the numbers they walk over.",
            Ability::Wanderer => "wander off their usual path.",
        };
        let g = badge_glyph(ability);
        return format!("A {kind:?} with {g} got you! Snarks with {g} {why}");
    }
    match kind {
        SnarkKind::Drifter => "A Drifter got you! Drifters go straight and turn right at walls.",
        SnarkKind::Hopper => {
            "A Hopper got you! Hoppers jump at random, so keep a cell or two away."
        }
        SnarkKind::Stalker => {
            "A Stalker got you! Stalkers follow you, but they are slow. Keep moving."
        }
        SnarkKind::Scrambler => {
            "A Scrambler got you! Scramblers change the numbers they walk over."
        }
    }
    .to_string()
}

/// What the box says when a shield takes a catch by a Snark of `kind`.
pub(crate) fn shielded_text(kind: SnarkKind) -> String {
    format!("Your shield saved you! The {kind:?} bounced off, and you keep your life.")
}

/// A spawn gap for `level`, with the tuning's jitter.
pub(crate) fn jittered_gap<R: Rng>(tuning: &Tuning, level: u32, rng: &mut R) -> f32 {
    tuning.spawn_gap(level) * rng.random_range(tuning.spawn_jitter_range())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    /// When every redraw lands on the number just played, the fallback
    /// still gives another: a repeat does not wait on the redraws' luck.
    #[test]
    fn a_repeat_that_survives_every_redraw_takes_the_fallback() {
        let t = Tuning::default();
        let mut rng = StdRng::seed_from_u64(1);
        let taken = [Rule::MultiplesOf(6)];
        let mut redraws = 0;
        let got = avoid_repeat(
            Rule::MultiplesOf(6),
            &taken,
            |_| false,
            |_| {
                redraws += 1;
                Rule::MultiplesOf(6)
            },
            |r| fresh_rule(RuleKind::Multiples, 14, u32::MAX, &taken, &t, r),
            &mut rng,
        );
        assert_eq!(redraws, 4);
        assert_ne!(got, Rule::MultiplesOf(6));
        assert!(matches!(got, Rule::MultiplesOf(_)));

        // A Tables review level does the same with its review tables.
        let taken = [Rule::Table(7)];
        let got = avoid_repeat(
            Rule::Table(7),
            &taken,
            |_| false,
            |_| Rule::Table(7),
            |r| fresh_rule(RuleKind::Tables, 13, u32::MAX, &taken, &t, r),
            &mut rng,
        );
        assert!(
            matches!(got, Rule::Table(n) if n != 7 && (2..=12).contains(&n)),
            "{got:?}"
        );
    }

    /// The fallback never hands back a number taken, nor one past `max`,
    /// for Multiples, Factors and a Tables review alike; a Tables level
    /// in order has its one table and no other, and other kinds have none.
    #[test]
    fn fresh_rule_leaves_out_the_numbers_taken() {
        let t = Tuning::default();
        for seed in 0..200 {
            let mut rng = StdRng::seed_from_u64(seed);
            let taken = [Rule::MultiplesOf(6)];
            let m = fresh_rule(RuleKind::Multiples, 14, 9, &taken, &t, &mut rng);
            assert!(
                matches!(m, Some(Rule::MultiplesOf(n)) if n != 6 && n <= 9),
                "{m:?}"
            );
            let aim = t.factors_targets(14)[0].0;
            let taken = [Rule::FactorsOf(aim)];
            let f = fresh_rule(RuleKind::Factors, 14, u32::MAX, &taken, &t, &mut rng);
            assert!(matches!(f, Some(Rule::FactorsOf(n)) if n != aim), "{f:?}");
            let taken = [Rule::Table(7)];
            let r = fresh_rule(RuleKind::Tables, 13, u32::MAX, &taken, &t, &mut rng);
            assert!(
                matches!(r, Some(Rule::Table(n)) if n != 7 && (2..=12).contains(&n)),
                "{r:?}"
            );
            let taken = [Rule::Table(6)];
            let o = fresh_rule(RuleKind::Tables, 6, u32::MAX, &taken, &t, &mut rng);
            assert_eq!(o, None, "level 6 has the 6 times table alone");
        }

        let mut rng = StdRng::seed_from_u64(0);
        assert_eq!(fresh_rule(RuleKind::Equals, 14, 9, &[], &t, &mut rng), None);
    }
}

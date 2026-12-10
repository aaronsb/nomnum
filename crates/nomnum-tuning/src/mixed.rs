//! Mixed boards: the kinds of rule a level deals, one badge each, and the
//! checks that every badge has a number it can show.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::Tuning;

/// A kind of rule: one for each single mode, and the ones Mixed lists
/// for its boards to deal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleKind {
    Multiples,
    Factors,
    Primes,
    Equals,
    /// The operation modes: a target, and cells that use one operation.
    Addition,
    Subtraction,
    Multiplication,
    Division,
    /// Order of operations: a target, and cells that mix operations,
    /// some with brackets, worth it only when worked in order.
    Order,
    /// Tables: one times table a level, its products n×1 to n×12.
    Tables,
}

impl RuleKind {
    pub const ALL: [RuleKind; 10] = [
        RuleKind::Multiples,
        RuleKind::Factors,
        RuleKind::Primes,
        RuleKind::Equals,
        RuleKind::Addition,
        RuleKind::Subtraction,
        RuleKind::Multiplication,
        RuleKind::Division,
        RuleKind::Order,
        RuleKind::Tables,
    ];

    /// The kinds a Mixed board may deal. The operation modes and Order
    /// stay out of Mixed: an `=t` badge already asks for any operation.
    /// So does Tables: a `×n` badge already asks for multiples, and
    /// Tables is a drill of one table, not a mix.
    pub const MIXED: [RuleKind; 4] = [
        RuleKind::Multiples,
        RuleKind::Factors,
        RuleKind::Primes,
        RuleKind::Equals,
    ];
}

/// Mixed: every cell wears a badge with the rule it must fit, and one
/// board deals several kinds of rule, each with one number for the whole
/// board (one ×n, one ÷t, one =t).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mixed {
    /// The kinds a board deals, by level: the first stage starts at
    /// level 1 and each lasts until the next one's `from_level`. Each
    /// lists two to four different kinds, in the order the rule line's
    /// legend shows them.
    pub stages: Vec<MixedStage>,
    /// Largest number a badge shows. A badge has room for two digits
    /// beside a resting sprite, so a Mixed board draws each rule's number
    /// as that rule's own mode does, from the choices up to this one. The
    /// defaults leave out only FACTORS OF 100.
    pub badge_max: u32,
}

/// The kinds of rule a Mixed board deals from one level on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MixedStage {
    /// First level the stage applies to.
    pub from_level: u32,
    pub kinds: Vec<RuleKind>,
}

impl Default for Mixed {
    fn default() -> Self {
        use RuleKind::*;
        let stage = |from_level, kinds: &[RuleKind]| MixedStage {
            from_level,
            kinds: kinds.to_vec(),
        };
        Mixed {
            stages: vec![
                stage(1, &[Multiples, Equals]),
                stage(3, &[Multiples, Factors, Equals]),
                stage(5, &[Multiples, Factors, Primes, Equals]),
            ],
            badge_max: MAX_BADGE,
        }
    }
}

/// Fewest and most kinds of rule one Mixed board deals.
pub const MIXED_KINDS: RangeInclusive<usize> = 2..=4;

/// Largest `mixed.badge_max` [`Tuning::validate`] accepts: two digits.
pub const MAX_BADGE: u32 = 99;

impl Tuning {
    /// Checks the Mixed stages: they start at level 1 and run in rising
    /// order, and each deals two to four different kinds; and that a
    /// badge's number has two digits at most.
    pub(crate) fn check_mixed(&self, bad: &mut Vec<String>) {
        if self.mixed.badge_max > MAX_BADGE {
            bad.push(format!(
                "mixed.badge_max must be at most {MAX_BADGE}: a badge has room for two digits"
            ));
        }
        if self.factors.fallback_target > self.mixed.badge_max {
            bad.push("factors.fallback_target must not exceed mixed.badge_max".to_string());
        }
        let stages = &self.mixed.stages;
        if stages.first().map(|s| s.from_level) != Some(1) {
            bad.push("mixed.stages must start at level 1".to_string());
        }
        if stages
            .windows(2)
            .any(|p| p[1].from_level <= p[0].from_level)
        {
            bad.push("mixed.stages must start at rising levels".to_string());
        }
        for s in stages {
            let at = format!("mixed.stages from level {}", s.from_level);
            if !MIXED_KINDS.contains(&s.kinds.len()) {
                bad.push(format!(
                    "{at}: deals {} kinds, not {} to {}",
                    s.kinds.len(),
                    MIXED_KINDS.start(),
                    MIXED_KINDS.end()
                ));
            }
            if s.kinds
                .iter()
                .enumerate()
                .any(|(i, k)| s.kinds[..i].contains(k))
            {
                bad.push(format!("{at}: a kind is listed twice"));
            }
            for kind in s.kinds.iter().filter(|k| !RuleKind::MIXED.contains(k)) {
                bad.push(format!("{at}: Mixed does not deal {kind:?}"));
            }
        }
    }

    /// Checks that every kind a Mixed board deals at `level` has a number
    /// its badge can show: a table and a fallback up to `mixed.badge_max`
    /// for Multiples; a target up to it that its recipe can draw for
    /// Factors; and Equals targets that never pass it, since an Equals
    /// target is drawn by what the builders can reach.
    /// `factors.fallback_target` is checked once.
    pub(crate) fn check_badges(&self, level: u32, bad: &mut Vec<String>) {
        let max = self.mixed.badge_max;
        for kind in self.mixed_kinds(level) {
            let ok = match kind {
                RuleKind::Multiples => {
                    self.multiples_range(level).0 <= max
                        && self
                            .multiples_tables(level)
                            .iter()
                            .any(|&(n, w)| n <= max && w > 0)
                }
                RuleKind::Equals => self.equals_range(level).1 <= i64::from(max),
                RuleKind::Factors => self
                    .factors_targets(level)
                    .iter()
                    .any(|&(t, w)| t <= max && w > 0),
                // Not dealt in Mixed: `check_mixed` refuses them.
                RuleKind::Primes
                | RuleKind::Addition
                | RuleKind::Subtraction
                | RuleKind::Multiplication
                | RuleKind::Division
                | RuleKind::Order
                | RuleKind::Tables => true,
            };
            if !ok {
                bad.push(format!(
                    "mixed.badge_max leaves {kind:?} no number at level {level}"
                ));
            }
        }
    }

    /// The kinds of rule a Mixed board deals at `level` (≥ 1), in legend
    /// order. Empty only for stages [`Tuning::validate`] refuses.
    pub fn mixed_kinds(&self, level: u32) -> &[RuleKind] {
        self.mixed
            .stages
            .iter()
            .rev()
            .find(|s| s.from_level <= level)
            .map_or(&[], |s| &s.kinds)
    }
}

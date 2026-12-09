//! Rules: choosing a rule for a level, and the texts for Snark catches.
//! What fits a rule, why a value misses it and how cells are built live
//! in the `nomnum-builders` crate.

use nomnum_builders::{equals_target, pick_weighted};
use nomnum_tuning::Tuning;
use rand::rngs::StdRng;
use rand::{Rng, RngExt};

use super::{Mode, Rule, SnarkKind};

/// The mode a level uses: Mixed rotates Multiples → Factors → Primes →
/// Equals, one per level.
pub(crate) fn mode_for_level(mode: Mode, level: u32) -> Mode {
    match mode {
        Mode::Mixed => [Mode::Multiples, Mode::Factors, Mode::Primes, Mode::Equals]
            [((level.max(1) - 1) % 4) as usize],
        m => m,
    }
}

/// A rule for `level` (1-based) of `mode`. The table in MULTIPLES OF n and
/// the target in FACTORS OF t are drawn by the level's recipe weights; an
/// Equals target is one the recipe's builders can reach.
pub(crate) fn rule_for_level(mode: Mode, level: u32, tuning: &Tuning, rng: &mut StdRng) -> Rule {
    let level = level.max(1);
    match mode_for_level(mode, level) {
        Mode::Multiples => {
            let (lo, _) = tuning.multiples_range(level);
            Rule::MultiplesOf(pick_weighted(&tuning.multiples_tables(level), rng).unwrap_or(lo))
        }
        Mode::Factors => Rule::FactorsOf(
            pick_weighted(&tuning.factors_targets(level), rng)
                .unwrap_or(tuning.factors.fallback_target),
        ),
        Mode::Primes => Rule::Primes,
        Mode::Equals | Mode::Mixed => Rule::Equals(equals_target(level, tuning, rng)),
    }
}

/// What the box says after a Snark catches the Nommer.
pub(crate) fn caught_text(kind: SnarkKind) -> String {
    match kind {
        SnarkKind::Drifter => {
            "A Drifter got you! Drifters fly straight across. Watch the flashing edges."
        }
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

/// A spawn gap for `level`, with the tuning's jitter.
pub(crate) fn jittered_gap<R: Rng>(tuning: &Tuning, level: u32, rng: &mut R) -> f32 {
    tuning.spawn_gap(level) * rng.random_range(tuning.spawn_jitter_range())
}

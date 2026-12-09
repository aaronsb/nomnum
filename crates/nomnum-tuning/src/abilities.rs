//! Snark abilities: the extras a Snark may carry on top of its own kind's
//! behaviour, by level, and the Reviver, which brings an eaten number back.

use serde::{Deserialize, Serialize};

use super::{Span, Tuning};

/// An extra ability a Snark may carry, shown as a badge on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ability {
    /// `^`: crouches for one step, then leaps two cells in a line, over
    /// a cell and any wall.
    Jumper,
    /// `!`: some of its steps go toward the Nommer, round the walls.
    Chaser,
    /// `~`: changes the number of each cell it leaves.
    Scrambling,
    /// `?`: some of its steps are random open moves.
    Wanderer,
}

impl Ability {
    /// Every ability, the most dangerous first: the order a Snark with
    /// several picks the one badge it shows by.
    pub const ALL: [Ability; 4] = [
        Ability::Jumper,
        Ability::Chaser,
        Ability::Scrambling,
        Ability::Wanderer,
    ];
}

/// Which extras the Snarks that enter get, from one level on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AbilityStage {
    /// First level the stage applies to.
    pub from_level: u32,
    /// Chance (0–1) that a Snark entering gets any extra.
    pub chance: f64,
    /// The extras it may get. A kind never gets its own behaviour as an
    /// extra, so a kind may find fewer here than are listed.
    pub abilities: Vec<Ability>,
    /// Most extras one Snark gets: one up to this many, drawn evenly,
    /// never more than its kind can take from `abilities`.
    pub most: u32,
}

/// Snark abilities: a table of stages by level, and how often each
/// ability acts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Abilities {
    /// The stages the game deals extras by: the first starts at level 1
    /// and each lasts until the next one's `from_level`. It is the table
    /// for the one difficulty there is; a difficulty setting would add a
    /// table of its own beside it and pick one with
    /// [`Tuning::ability_stage`].
    pub normal: Vec<AbilityStage>,
    /// Chance (0–1) that a Jumper's step is a crouch, the step before a
    /// leap.
    pub jump_chance: f64,
    /// Chance (0–1) that a Chaser's step goes toward the Nommer instead
    /// of its own kind's way.
    pub chase_chance: f64,
    /// Chance (0–1) that a Wanderer's step is a random open move instead
    /// of its own kind's way.
    pub wander_chance: f64,
}

impl Default for Abilities {
    fn default() -> Self {
        use Ability::*;
        let stage = |from_level, chance, abilities: &[Ability], most| AbilityStage {
            from_level,
            chance,
            abilities: abilities.to_vec(),
            most,
        };
        Abilities {
            normal: vec![
                stage(1, 0.0, &[], 1),
                stage(6, 0.3, &[Wanderer], 1),
                stage(7, 0.4, &[Wanderer, Scrambling], 1),
                stage(8, 0.5, &[Wanderer, Scrambling, Chaser], 1),
                stage(9, 0.5, &Ability::ALL, 1),
                stage(11, 0.6, &Ability::ALL, 2),
                stage(14, 0.75, &Ability::ALL, 2),
            ],
            jump_chance: 0.25,
            chase_chance: 0.5,
            wander_chance: 0.4,
        }
    }
}

/// The Reviver: a harmless Snark that floats in over cells and walls to
/// the nearest ghost, makes it a live right answer again, and floats off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reviver {
    /// First level a Reviver comes.
    pub from_level: u32,
    /// Its speed in cells per second.
    pub cells_per_sec: f32,
    /// Seconds between one chance of a Reviver and the next, drawn
    /// evenly each time.
    pub gap_secs: Span<f32>,
}

impl Default for Reviver {
    fn default() -> Self {
        Reviver {
            from_level: 7,
            cells_per_sec: 1.5,
            gap_secs: Span::new(15.0, 25.0),
        }
    }
}

impl Tuning {
    /// The ability stage at `level` in `table`, such as
    /// `abilities.normal`. `None` only for a table [`Tuning::validate`]
    /// refuses.
    pub fn ability_stage(table: &[AbilityStage], level: u32) -> Option<&AbilityStage> {
        table.iter().rev().find(|s| s.from_level <= level)
    }

    /// Checks the ability table and chances, and the Reviver's numbers.
    pub(crate) fn check_abilities(&self, bad: &mut Vec<String>) {
        let a = &self.abilities;
        let chance = |x: f64| (0.0..=1.0).contains(&x);
        for (x, name) in [
            (a.jump_chance, "abilities.jump_chance"),
            (a.chase_chance, "abilities.chase_chance"),
            (a.wander_chance, "abilities.wander_chance"),
        ] {
            if !chance(x) {
                bad.push(format!("{name} must lie in 0..=1"));
            }
        }
        let table = &a.normal;
        if table.first().map(|s| s.from_level) != Some(1) {
            bad.push("abilities.normal must start at level 1".to_string());
        }
        if table.windows(2).any(|p| p[1].from_level <= p[0].from_level) {
            bad.push("abilities.normal must start at rising levels".to_string());
        }
        for s in table {
            let at = format!("abilities.normal from level {}", s.from_level);
            if !chance(s.chance) {
                bad.push(format!("{at}: chance must lie in 0..=1"));
            }
            if s.chance > 0.0 && s.abilities.is_empty() {
                bad.push(format!("{at}: a chance above 0 needs abilities"));
            }
            if s.abilities
                .iter()
                .enumerate()
                .any(|(i, k)| s.abilities[..i].contains(k))
            {
                bad.push(format!("{at}: an ability is listed twice"));
            }
            if !(1..=Ability::ALL.len() as u32).contains(&s.most) {
                bad.push(format!("{at}: most must lie in 1..=4"));
            }
        }
        let r = &self.reviver;
        if r.from_level < 1 {
            bad.push("reviver.from_level must be at least 1".to_string());
        }
        if !(r.cells_per_sec.is_finite() && r.cells_per_sec > 0.0) {
            bad.push("reviver.cells_per_sec must be above 0".to_string());
        }
        // Written so a NaN fails each check too.
        use std::cmp::Ordering::{Equal, Greater, Less};
        let gap = &r.gap_secs;
        if !(gap.min.is_finite() && gap.max.is_finite()) {
            bad.push("reviver.gap_secs must be finite".to_string());
        } else if !matches!(gap.min.partial_cmp(&gap.max), Some(Less | Equal)) {
            bad.push("reviver.gap_secs: min above max".to_string());
        }
        if !matches!(gap.min.partial_cmp(&0.0), Some(Greater)) {
            bad.push("reviver.gap_secs must be above 0".to_string());
        }
    }
}

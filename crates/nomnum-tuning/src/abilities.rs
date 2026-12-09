//! Snark abilities: the extras a Snark may carry on top of its own kind's
//! behaviour, by level and difficulty; the Reviver, which brings an eaten
//! number back; and hatching, where a wrong answer hatches a Snark.

use serde::{Deserialize, Serialize};

use super::{Span, Tuning};

/// The difficulty setting: Normal, Hard or Extra hard. Each picks its own
/// ability table ([`Abilities::table`]); the Reviver comes from
/// [`Reviver::from_difficulty`] up, and hatching from
/// [`Hatching::from_difficulty`] up. Ordered easiest first.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Challenge {
    #[default]
    Normal,
    Hard,
    ExtraHard,
}

impl Challenge {
    /// Every difficulty, easiest first.
    pub const ALL: [Challenge; 3] = [Challenge::Normal, Challenge::Hard, Challenge::ExtraHard];

    /// Its name on screen: "Normal", "Hard", "Extra hard".
    pub fn name(self) -> &'static str {
        match self {
            Challenge::Normal => "Normal",
            Challenge::Hard => "Hard",
            Challenge::ExtraHard => "Extra hard",
        }
    }

    /// Its key in a file: "normal", "hard", "extra_hard".
    pub fn key(self) -> &'static str {
        match self {
            Challenge::Normal => "normal",
            Challenge::Hard => "hard",
            Challenge::ExtraHard => "extra_hard",
        }
    }
}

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
    /// The stages the game deals extras by on Normal: the first starts
    /// at level 1 and each lasts until the next one's `from_level`.
    pub normal: Vec<AbilityStage>,
    /// The stages on Hard: extras sooner and more often.
    pub hard: Vec<AbilityStage>,
    /// The stages on Extra hard: sooner and more often still.
    pub extra_hard: Vec<AbilityStage>,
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
            hard: vec![
                stage(1, 0.0, &[], 1),
                stage(4, 0.3, &[Wanderer], 1),
                stage(5, 0.4, &[Wanderer, Scrambling], 1),
                stage(6, 0.5, &[Wanderer, Scrambling, Chaser], 1),
                stage(7, 0.6, &Ability::ALL, 1),
                stage(9, 0.7, &Ability::ALL, 2),
                stage(12, 0.85, &Ability::ALL, 3),
            ],
            extra_hard: vec![
                stage(1, 0.0, &[], 1),
                stage(3, 0.35, &[Wanderer], 1),
                stage(4, 0.5, &[Wanderer, Scrambling], 1),
                stage(5, 0.6, &[Wanderer, Scrambling, Chaser], 1),
                stage(6, 0.7, &Ability::ALL, 2),
                stage(8, 0.8, &Ability::ALL, 2),
                stage(10, 0.9, &Ability::ALL, 3),
            ],
            jump_chance: 0.25,
            chase_chance: 0.5,
            wander_chance: 0.4,
        }
    }
}

impl Abilities {
    /// The ability table for `difficulty`, to pass to
    /// [`Tuning::ability_stage`].
    pub fn table(&self, difficulty: Challenge) -> &[AbilityStage] {
        match difficulty {
            Challenge::Normal => &self.normal,
            Challenge::Hard => &self.hard,
            Challenge::ExtraHard => &self.extra_hard,
        }
    }
}

/// The Reviver: a harmless Snark that floats in over cells and walls to
/// the nearest ghost, makes it a live right answer again, and floats off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reviver {
    /// The easiest difficulty a Reviver comes on; below it, never.
    pub from_difficulty: Challenge,
    /// First level a Reviver comes, on a difficulty it comes on.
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
            from_difficulty: Challenge::Hard,
            from_level: 7,
            cells_per_sec: 1.5,
            gap_secs: Span::new(15.0, 25.0),
        }
    }
}

/// Hatching: a wrong eat arms its cell, and a while after the Nommer
/// leaves it the wrong number hatches into a Snark.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hatching {
    /// The easiest difficulty cells hatch on; below it a wrong eat only
    /// costs a life, as it always has.
    pub from_difficulty: Challenge,
    /// Seconds from the Nommer leaving an armed cell until it hatches,
    /// drawn evenly for each cell.
    pub secs: Span<f32>,
    /// Seconds before hatching that the cell's label starts to wobble.
    pub wobble_secs: f32,
}

impl Default for Hatching {
    fn default() -> Self {
        Hatching {
            from_difficulty: Challenge::ExtraHard,
            secs: Span::new(2.0, 10.0),
            wobble_secs: 1.5,
        }
    }
}

impl Tuning {
    /// The first level a Reviver comes at on `difficulty`, or `None` if
    /// it never comes on it.
    pub fn reviver_from(&self, difficulty: Challenge) -> Option<u32> {
        (difficulty >= self.reviver.from_difficulty).then_some(self.reviver.from_level)
    }

    /// Whether a wrong eat arms its cell to hatch on `difficulty`.
    pub fn hatches(&self, difficulty: Challenge) -> bool {
        difficulty >= self.hatching.from_difficulty
    }

    /// The ability stage at `level` in `table`, such as
    /// `abilities.table(difficulty)`. `None` only for a table [`Tuning::validate`]
    /// refuses.
    pub fn ability_stage(table: &[AbilityStage], level: u32) -> Option<&AbilityStage> {
        table.iter().rev().find(|s| s.from_level <= level)
    }

    /// Checks the ability tables and chances, and the Reviver's and
    /// hatching's numbers.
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
        for difficulty in Challenge::ALL {
            let name = format!("abilities.{}", difficulty.key());
            check_table(a.table(difficulty), &name, bad);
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
        let h = &self.hatching;
        if !(h.secs.min.is_finite() && h.secs.max.is_finite()) {
            bad.push("hatching.secs must be finite".to_string());
        } else if !matches!(h.secs.min.partial_cmp(&h.secs.max), Some(Less | Equal)) {
            bad.push("hatching.secs: min above max".to_string());
        }
        if !matches!(h.secs.min.partial_cmp(&0.0), Some(Greater)) {
            bad.push("hatching.secs must be above 0".to_string());
        }
        if !(h.wobble_secs.is_finite() && h.wobble_secs >= 0.0) {
            bad.push("hatching.wobble_secs must be 0 or more".to_string());
        }
    }
}

/// Checks one ability table, named `name` in its messages.
fn check_table(table: &[AbilityStage], name: &str, bad: &mut Vec<String>) {
    let chance = |x: f64| (0.0..=1.0).contains(&x);
    if table.first().map(|s| s.from_level) != Some(1) {
        bad.push(format!("{name} must start at level 1"));
    }
    if table.windows(2).any(|p| p[1].from_level <= p[0].from_level) {
        bad.push(format!("{name} must start at rising levels"));
    }
    for s in table {
        let at = format!("{name} from level {}", s.from_level);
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
}

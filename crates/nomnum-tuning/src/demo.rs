//! The computer player: when the attract mode starts a demo game, how
//! long a demo lasts, which games it shows, and how the bot that plays
//! them (and `--autoplay`) paces itself.

use serde::{Deserialize, Serialize};

use super::{Span, Tuning};

/// The most the bot's `dodge_radius` may be: far past any board's reach,
/// and small enough to stay a plain `i32`.
const MAX_DODGE_RADIUS: u32 = 10;

/// Attract mode and the bot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Demo {
    /// Seconds without a key press on the title or a menu screen before
    /// a demo game starts.
    pub idle_secs: f32,
    /// Seconds of game time a demo plays before it goes back to the
    /// screen it came from.
    pub time_limit_secs: f32,
    /// Seconds the game-over box shows before a demo goes back, or
    /// `--autoplay` starts its next game.
    pub game_over_secs: f32,
    /// The levels demo games start at, in turn. The modes go round in
    /// their own order beside them, so with a list whose length shares no
    /// factor with the eleven modes every pairing comes up.
    pub levels: Vec<u32>,
    /// Seconds between the bot's steps, drawn afresh after each.
    pub step_secs: Span<f32>,
    /// Chance (0–1) that the bot, arrived on a right answer, stops on it
    /// a while before eating.
    pub linger_chance: f64,
    /// How long it stops, in seconds.
    pub linger_secs: Span<f32>,
    /// Chance (0–1) that the bot eats a wrong number it steps onto.
    pub wrong_eat_chance: f64,
    /// Seconds the bot reads a box (level intro, explanation,
    /// intermission, pause) before it closes it.
    pub read_secs: f32,
    /// A cell this many moves or fewer from a Snark (straight-line moves,
    /// walls aside), or from a cell a Snark is about to enter, counts as
    /// near one.
    pub dodge_radius: u32,
    /// Chance (0–1), at each step, that the bot steers clear of a cell
    /// near a Snark. It never steps onto a Snark when it has a choice.
    pub dodge_chance: f64,
    /// Steps the bot may wait in a row before it moves anyway, to a
    /// random open neighbour, so it never stands still for long.
    pub stuck_steps: u32,
    /// Seconds after a demo ends during which key presses are ignored, so
    /// a key held down (which terminals without key releases send as
    /// repeated presses) does not go on to move the menu.
    pub key_quiet_secs: f32,
}

impl Default for Demo {
    fn default() -> Self {
        Demo {
            idle_secs: 30.0,
            time_limit_secs: 90.0,
            game_over_secs: 3.0,
            levels: vec![3, 6, 2, 5, 3, 6, 4],
            step_secs: Span::new(0.25, 0.4),
            linger_chance: 0.25,
            linger_secs: Span::new(0.4, 1.2),
            wrong_eat_chance: 0.02,
            read_secs: 2.0,
            dodge_radius: 1,
            dodge_chance: 0.9,
            stuck_steps: 4,
            key_quiet_secs: 0.15,
        }
    }
}

impl Tuning {
    pub(crate) fn check_demo(&self, bad: &mut Vec<String>) {
        let d = &self.demo;
        // Written so a NaN fails each check too.
        let positive = |x: f32| x.is_finite() && x > 0.0;
        let chance = |x: f64| (0.0..=1.0).contains(&x);
        let span = |s: &Span<f32>| s.min.is_finite() && s.max.is_finite() && s.min <= s.max;
        for (x, name) in [
            (d.idle_secs, "demo.idle_secs"),
            (d.time_limit_secs, "demo.time_limit_secs"),
        ] {
            if !positive(x) {
                bad.push(format!("{name} must be above 0"));
            }
        }
        for (x, name) in [
            (d.game_over_secs, "demo.game_over_secs"),
            (d.read_secs, "demo.read_secs"),
            (d.key_quiet_secs, "demo.key_quiet_secs"),
        ] {
            if !(x.is_finite() && x >= 0.0) {
                bad.push(format!("{name} must be 0 or more"));
            }
        }
        if d.levels.is_empty() || d.levels.iter().any(|l| !(1..=99).contains(l)) {
            bad.push("demo.levels must list levels from 1 to 99".to_string());
        }
        if !span(&d.step_secs) || !positive(d.step_secs.min) {
            bad.push("demo.step_secs must run from above 0, min not above max".to_string());
        }
        if !span(&d.linger_secs) || d.linger_secs.min < 0.0 {
            bad.push("demo.linger_secs must run from 0 or more, min not above max".to_string());
        }
        for (x, name) in [
            (d.linger_chance, "demo.linger_chance"),
            (d.wrong_eat_chance, "demo.wrong_eat_chance"),
            (d.dodge_chance, "demo.dodge_chance"),
        ] {
            if !chance(x) {
                bad.push(format!("{name} must lie in 0..=1"));
            }
        }
        if d.dodge_radius > MAX_DODGE_RADIUS {
            bad.push(format!(
                "demo.dodge_radius must be {MAX_DODGE_RADIUS} or less"
            ));
        }
        if d.stuck_steps == 0 {
            bad.push("demo.stuck_steps must be above 0".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unplayable_demo_values_are_named() {
        let fails = |edit: fn(&mut Tuning), field: &str| {
            let mut t = Tuning::default();
            edit(&mut t);
            let errs = t.validate().expect_err(field);
            assert!(errs.iter().any(|e| e.contains(field)), "{field}: {errs:?}");
        };
        fails(|t| t.demo.idle_secs = 0.0, "demo.idle_secs");
        fails(|t| t.demo.idle_secs = f32::NAN, "demo.idle_secs");
        fails(|t| t.demo.time_limit_secs = -1.0, "demo.time_limit_secs");
        fails(|t| t.demo.game_over_secs = -1.0, "demo.game_over_secs");
        fails(|t| t.demo.read_secs = f32::INFINITY, "demo.read_secs");
        fails(|t| t.demo.levels.clear(), "demo.levels");
        fails(|t| t.demo.levels = vec![0], "demo.levels");
        fails(|t| t.demo.levels = vec![3, 100], "demo.levels");
        fails(|t| t.demo.step_secs = Span::new(0.0, 0.4), "demo.step_secs");
        fails(|t| t.demo.step_secs = Span::new(0.5, 0.4), "demo.step_secs");
        fails(
            |t| t.demo.linger_secs = Span::new(1.0, 0.5),
            "demo.linger_secs",
        );
        fails(|t| t.demo.linger_chance = 1.5, "demo.linger_chance");
        fails(|t| t.demo.wrong_eat_chance = -0.1, "demo.wrong_eat_chance");
        fails(|t| t.demo.dodge_chance = f64::NAN, "demo.dodge_chance");
        fails(|t| t.demo.stuck_steps = 0, "demo.stuck_steps");
        fails(|t| t.demo.dodge_radius = 11, "demo.dodge_radius");
        fails(|t| t.demo.dodge_radius = u32::MAX, "demo.dodge_radius");
        fails(|t| t.demo.key_quiet_secs = -0.1, "demo.key_quiet_secs");
        fails(|t| t.demo.key_quiet_secs = f32::NAN, "demo.key_quiet_secs");
    }

    /// The demo shows walls, so it starts past level 1 at least once, and
    /// its levels pair with every mode.
    #[test]
    fn the_default_demo_shows_walls_and_every_pairing() {
        let d = Demo::default();
        assert!(
            d.levels
                .iter()
                .any(|&l| l >= Tuning::default().walls.from_level)
        );
        let gcd = |mut a: usize, mut b: usize| {
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a
        };
        // A mode for each kind of rule, and Mixed: eleven.
        let modes = crate::RuleKind::ALL.len() + 1;
        assert_eq!(gcd(d.levels.len(), modes), 1);
    }
}

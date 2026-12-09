//! A stretch of real play rendered offline for `--dump-sfx`: the
//! computer plays a seeded level with Snarks of every kind about, and
//! each effect and step it makes goes through the whole mix over the
//! level's music, as the game would send them.

use std::path::Path;
use std::time::Duration;

use nomnum_tuning::Tuning;

use crate::app::{sfx_for, step_sound_for};
use crate::audio::{self, Mixdown, Sfx, Track};
use crate::game::{Bot, Challenge, Footstep, Game, GameConfig, Mode};

/// The game the mix plays: a Hard level where all four kinds, a Jumper
/// and the Reviver come by, and nobody is caught.
const MODE: Mode = Mode::Multiples;
const LEVEL: u32 = 10;
const SEED: u64 = 7;
const DIFFICULTY: Challenge = Challenge::Hard;
/// Seconds played in silence first, so the Snarks are on the board.
const WARM_UP: f32 = 10.0;
/// Seconds written.
const MIX_SECS: f32 = 12.0;
const FRAME: Duration = Duration::from_micros(16_667);

fn frames(secs: f32) -> usize {
    (secs / FRAME.as_secs_f32()).round() as usize
}

/// The play behind the mix: the effects and steps each frame of
/// `MIX_SECS` makes, after the warm-up.
fn play() -> Vec<(Vec<Sfx>, Vec<Footstep>)> {
    let tuning = Tuning::default();
    let grid = tuning.board.normal_grid;
    let mut game = Game::new(GameConfig {
        mode: MODE,
        start_level: LEVEL,
        seed: SEED,
        grid_w: grid.w,
        grid_h: grid.h,
        hints: true,
        difficulty: DIFFICULTY,
        tuning: tuning.clone(),
    });
    let mut bot = Bot::new(SEED, &tuning.demo);
    let mut out = Vec::new();
    for i in 0..frames(WARM_UP + MIX_SECS) {
        if let Some(action) = bot.act(&game, FRAME) {
            game.handle(action);
        }
        game.tick(FRAME);
        let events = game.take_events();
        let steps = game.take_footsteps();
        if i >= frames(WARM_UP) {
            out.push((events.into_iter().filter_map(sfx_for).collect(), steps));
        }
    }
    out
}

fn render() -> Vec<f32> {
    let mut mix = Mixdown::new(Track::Play(SEED));
    for (sfx, steps) in play() {
        for s in sfx {
            mix.play(s);
        }
        for step in steps {
            mix.play_step(step_sound_for(step));
        }
        mix.run(FRAME.as_secs_f32());
    }
    mix.samples().to_vec()
}

/// Write `snark_steps_mix.wav` into `dir`.
pub fn write_snark_mix(dir: &Path) -> std::io::Result<()> {
    audio::write_wav(dir, "snark_steps_mix", &render())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::SnarkKind;

    /// The mix's game still has what it was picked for: every kind, a
    /// Jumper's crouch and leap, and the Reviver, and no catch or wrong
    /// eat to drown them. A tuning change that moves this needs a new
    /// level or seed.
    #[test]
    fn the_mix_plays_every_snark() {
        let play = play();
        let steps: Vec<Footstep> = play.iter().flat_map(|(_, s)| s.clone()).collect();
        for want in [
            Footstep::Snark(SnarkKind::Drifter),
            Footstep::Snark(SnarkKind::Hopper),
            Footstep::Snark(SnarkKind::Stalker),
            Footstep::Snark(SnarkKind::Scrambler),
            Footstep::Crouch,
            Footstep::Leap,
            Footstep::Reviver,
        ] {
            assert!(steps.contains(&want), "{want:?} missing from {steps:?}");
        }
        let effects: Vec<Sfx> = play.into_iter().flat_map(|(s, _)| s).collect();
        assert!(!effects.contains(&Sfx::Caught) && !effects.contains(&Sfx::Wrong));
    }

    #[test]
    fn the_mix_renders_sanely() {
        let mix = render();
        let want = frames(MIX_SECS) as f32 * FRAME.as_secs_f32();
        assert!((mix.len() as f32 / 44_100.0 - want).abs() < 0.01);
        assert!(mix.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        assert!(mix.iter().any(|x| x.abs() > 0.05));
    }
}

//! The Snarks' step sounds: short, quiet one-voice sequences on voices
//! of their own, so a board full of Snarks never cuts off an eat or a
//! buzz.

use super::StepSound;
use super::synth::{Step, Track};

/// The mixing numbers. They shape the sound, not the game, so they live
/// here rather than in the tuning crate.
pub mod params {
    /// Step sounds that may sound at once; one more is dropped, not
    /// queued, so five Snarks stepping together make two small sounds.
    pub const VOICES: usize = 2;
    /// The same sound is dropped if it last started less than this long
    /// ago, in seconds: Snarks of one kind step on the same beat.
    pub const COOLDOWN: f32 = 0.09;
    /// Each step's pitch is scaled by a factor drawn evenly from
    /// 1 - SPREAD to 1 + SPREAD.
    pub const SPREAD: f32 = 0.05;
}

use super::synth::Wave::{Noise, Pulse, Square, Triangle};

/// A soft glide: a triangle sliding up a fourth and settling.
const DRIFTER: Track = Track {
    level: 0.11,
    steps: &[
        Step::sweep(Triangle, 440.0, 590.0, 35.0),
        Step::sweep(Triangle, 590.0, 520.0, 25.0),
    ],
};

/// A small boing: up, then down past where it started.
const HOPPER: Track = Track {
    level: 0.09,
    steps: &[
        Step::sweep(Pulse, 260.0, 620.0, 22.0).duty(0.25),
        Step::sweep(Pulse, 620.0, 300.0, 48.0).duty(0.25),
    ],
};

/// A low tick: a narrow pulse dropping a little, very short.
const STALKER: Track = Track {
    level: 0.09,
    steps: &[Step::sweep(Pulse, 150.0, 115.0, 18.0).duty(0.125)],
};

/// A scratchy blip: noise, a squeak, noise.
const SCRAMBLER: Track = Track {
    level: 0.07,
    steps: &[
        Step::note(Noise, 7000.0, 12.0),
        Step::sweep(Square, 1400.0, 1100.0, 10.0),
        Step::note(Noise, 3000.0, 16.0),
    ],
};

/// A Jumper winding down into its crouch.
const CROUCH: Track = Track {
    level: 0.09,
    steps: &[Step::sweep(Square, 420.0, 170.0, 70.0)],
};

/// The leap: a quick spring upward.
const LEAP: Track = Track {
    level: 0.1,
    steps: &[
        Step::sweep(Pulse, 200.0, 900.0, 80.0).duty(0.25),
        Step::note(Pulse, 900.0, 20.0).duty(0.125),
    ],
};

/// The Reviver's faint shimmer: a high triangle twinkle.
const SHIMMER: Track = Track {
    level: 0.06,
    steps: &[
        Step::note(Triangle, 1975.5, 28.0),
        Step::note(Triangle, 2637.0, 28.0),
        Step::note(Triangle, 2349.3, 28.0),
        Step::note(Triangle, 3136.0, 28.0),
        Step::note(Triangle, 2637.0, 28.0),
        Step::note(Triangle, 3520.0, 60.0),
    ],
};

/// The Helper's friend: a friendly little up-chirp.
const CHIRP: Track = Track {
    level: 0.08,
    steps: &[
        Step::sweep(Square, 784.0, 1046.5, 30.0),
        Step::rest(12.0),
        Step::note(Square, 1318.5, 35.0),
    ],
};

pub fn track(sound: StepSound) -> Track {
    match sound {
        StepSound::Drifter => DRIFTER,
        StepSound::Hopper => HOPPER,
        StepSound::Stalker => STALKER,
        StepSound::Scrambler => SCRAMBLER,
        StepSound::Crouch => CROUCH,
        StepSound::Leap => LEAP,
        StepSound::Shimmer => SHIMMER,
        StepSound::Chirp => CHIRP,
    }
}

#[cfg(test)]
mod tests {
    use super::super::Sfx;
    use super::super::synth::{RENDER_RATE, Synth, render, render_step};
    use super::*;

    fn peak(b: &[f32]) -> f32 {
        b.iter().fold(0.0f32, |m, x| m.max(x.abs()))
    }

    fn rms(b: &[f32]) -> f32 {
        (b.iter().map(|x| x * x).sum::<f32>() / b.len().max(1) as f32).sqrt()
    }

    fn secs(n: f32) -> usize {
        (n * RENDER_RATE as f32) as usize
    }

    /// Every step sound is short, sounds, and is well under an eat or a
    /// buzz, in peak and in loudness; and each is its own.
    #[test]
    fn steps_are_short_and_quiet() {
        let eats = [render(Sfx::Correct), render(Sfx::Wrong)];
        let eat_peak = eats.iter().map(|b| peak(b)).fold(1.0f32, f32::min);
        let eat_rms = eats.iter().map(|b| rms(b)).fold(1.0f32, f32::min);
        for step in StepSound::ALL {
            let b = render_step(step);
            let ms = b.len() as f32 * 1000.0 / RENDER_RATE as f32;
            assert!((15.0..=200.0).contains(&ms), "{step:?} {ms} ms");
            assert!(b.iter().all(|x| x.is_finite()), "{step:?}");
            let (p, r) = (peak(&b), rms(&b));
            assert!(p > 0.02, "{step:?} silent");
            assert!(p < eat_peak * 0.35, "{step:?} peak {p} vs {eat_peak}");
            assert!(r < eat_rms * 0.35, "{step:?} rms {r} vs {eat_rms}");
        }
        for (i, a) in StepSound::ALL.iter().enumerate() {
            for b in &StepSound::ALL[i + 1..] {
                assert_ne!(render_step(*a), render_step(*b), "{a:?} {b:?}");
            }
        }
    }

    /// The same sound again within the cooldown is dropped; after it, it
    /// plays.
    #[test]
    fn a_sound_waits_out_its_cooldown() {
        let mut s = Synth::new(RENDER_RATE);
        s.trigger_step(StepSound::Stalker);
        assert_eq!(s.steps_sounding(), 1);
        for _ in 0..secs(0.03) {
            s.next_sample();
        }
        // The tick is over, but its cooldown is not.
        assert_eq!(s.steps_sounding(), 0);
        s.trigger_step(StepSound::Stalker);
        assert_eq!(s.steps_sounding(), 0, "played inside its cooldown");
        s.trigger_step(StepSound::Hopper);
        assert_eq!(s.steps_sounding(), 1, "another sound waits for nothing");
        for _ in 0..secs(params::COOLDOWN) {
            s.next_sample();
        }
        s.trigger_step(StepSound::Stalker);
        assert_eq!(s.steps_sounding(), 1);
    }

    /// At most `VOICES` step sounds play at once, the rest are dropped,
    /// and none of them takes an effect's voice.
    #[test]
    fn steps_never_crowd_out_the_effects() {
        let mut s = Synth::new(RENDER_RATE);
        for step in StepSound::ALL {
            s.trigger_step(step);
        }
        assert_eq!(s.steps_sounding(), 2);
        assert!(!s.active(), "a step took an effect voice");
        // Four effects fill the effect voices with the steps still on.
        for sfx in [Sfx::Correct, Sfx::Wrong, Sfx::Warning] {
            s.trigger(sfx);
        }
        assert_eq!(s.steps_sounding(), 2);
        let mut alone = Synth::new(RENDER_RATE);
        for sfx in [Sfx::Correct, Sfx::Wrong, Sfx::Warning] {
            alone.trigger(sfx);
        }
        // Once the steps are over, the effects sound exactly as alone.
        let n = secs(0.25);
        let a: Vec<f32> = (0..n).map(|_| alone.next_sample()).collect();
        let b: Vec<f32> = (0..n).map(|_| s.next_sample()).collect();
        assert_eq!(s.steps_sounding(), 0);
        assert_eq!(a[secs(0.2)..], b[secs(0.2)..]);
    }

    /// Five Snarks stepping together, a step a third of a second, for
    /// ten seconds: never more than two sounds at once, and the whole
    /// stays well under one eat.
    #[test]
    fn five_snarks_are_not_a_racket() {
        let mut s = Synth::new(RENDER_RATE);
        let kinds = [
            StepSound::Drifter,
            StepSound::Hopper,
            StepSound::Stalker,
            StepSound::Scrambler,
            StepSound::Hopper,
        ];
        let beat = secs(1.0 / 3.0);
        let mut out = Vec::new();
        let mut most = 0;
        for i in 0..secs(10.0) {
            if i % beat == 0 {
                for k in kinds {
                    s.trigger_step(k);
                }
            }
            most = most.max(s.steps_sounding());
            out.push(s.next_sample());
        }
        assert_eq!(most, 2, "two step sounds at most");
        let eat = peak(&render(Sfx::Correct));
        assert!(peak(&out) < eat * 0.5, "{} vs {eat}", peak(&out));
    }

    /// Each step's pitch moves a little from the last, the same way on
    /// every run.
    #[test]
    fn pitch_varies_deterministically() {
        let run = || {
            let mut s = Synth::new(RENDER_RATE);
            let mut out = Vec::new();
            for _ in 0..4 {
                s.trigger_step(StepSound::Drifter);
                out.push((0..secs(0.2)).map(|_| s.next_sample()).collect::<Vec<_>>());
            }
            out
        };
        let a = run();
        assert_eq!(a, run());
        assert!(a.windows(2).all(|w| w[0] != w[1]), "the same pitch twice");
    }

    /// The Effects mute and the master mute silence the steps too.
    #[test]
    fn the_effects_mute_covers_the_steps() {
        let mut s = Synth::new(RENDER_RATE);
        s.sfx_muted = true;
        s.trigger_step(StepSound::Hopper);
        assert_eq!(s.steps_sounding(), 0);
        let mut s = Synth::new(RENDER_RATE);
        s.muted = true;
        s.trigger_step(StepSound::Hopper);
        assert!((0..secs(0.1)).all(|_| s.next_sample() == 0.0));
    }
}

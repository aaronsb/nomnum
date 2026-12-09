//! Retro sound: a tiny hard-edged synth fed by a lock-free queue and
//! played through cpal.
//!
//! The public items in this file are the contract `app` and `ui` code
//! against. Keep their names and signatures; add submodules freely.

#![allow(dead_code)]

mod ambience;
mod director;
mod music;
#[cfg(test)]
mod music_tests;
mod output;
mod reflect;
mod sfx;
mod steps;
mod synth;
mod tunes;
mod wav;

use std::path::Path;
use std::sync::atomic::Ordering;

/// One sound effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Move,
    Correct,
    Wrong,
    Warning,
    Caught,
    LevelClear,
    ExtraLife,
    Intermission,
}

impl Sfx {
    pub const ALL: [Sfx; 8] = [
        Sfx::Move,
        Sfx::Correct,
        Sfx::Wrong,
        Sfx::Warning,
        Sfx::Caught,
        Sfx::LevelClear,
        Sfx::ExtraLife,
        Sfx::Intermission,
    ];

    /// File-name stem for `--dump-sfx`, e.g. "level_clear".
    pub fn name(self) -> &'static str {
        match self {
            Sfx::Move => "move",
            Sfx::Correct => "correct",
            Sfx::Wrong => "wrong",
            Sfx::Warning => "warning",
            Sfx::Caught => "caught",
            Sfx::LevelClear => "level_clear",
            Sfx::ExtraLife => "extra_life",
            Sfx::Intermission => "intermission",
        }
    }
}

/// A step on the board: each Snark kind's own, a Jumper's crouch and
/// leap, the Reviver's shimmer and the Helper's friend's chirp. Quieter
/// than the effects, on voices of their own (see `steps`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepSound {
    Drifter,
    Hopper,
    Stalker,
    Scrambler,
    Crouch,
    Leap,
    Shimmer,
    Chirp,
}

impl StepSound {
    pub const ALL: [StepSound; 8] = [
        StepSound::Drifter,
        StepSound::Hopper,
        StepSound::Stalker,
        StepSound::Scrambler,
        StepSound::Crouch,
        StepSound::Leap,
        StepSound::Shimmer,
        StepSound::Chirp,
    ];

    /// File-name stem for `--dump-sfx`, e.g. "step_hopper".
    pub fn name(self) -> &'static str {
        match self {
            StepSound::Drifter => "step_drifter",
            StepSound::Hopper => "step_hopper",
            StepSound::Stalker => "step_stalker",
            StepSound::Scrambler => "step_scrambler",
            StepSound::Crouch => "step_jumper_crouch",
            StepSound::Leap => "step_jumper_leap",
            StepSound::Shimmer => "step_reviver",
            StepSound::Chirp => "step_helper_friend",
        }
    }
}

/// A background music track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Track {
    /// The title-screen tune, looped.
    Title,
    /// A level's music, chosen from this seed: a tune played once or
    /// twice, a quiet ambient stretch, a different tune, and so on. A new
    /// seed starts afresh with a tune, so send one per level.
    Play(u64),
}

/// How urgent the music sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Intensity {
    Calm,
    /// About 20% faster, with an arpeggio layer and busier hats.
    Hurry,
}

/// Output device names, default device first, deduplicated. Empty when none.
pub fn list_devices() -> Vec<String> {
    output::list_devices()
}

/// Seed of the level written as `music_level_sample.wav`.
const SAMPLE_LEVEL_SEED: u64 = 1;
/// Length of `music_level_sample.wav` and `music_ambient.wav`, seconds.
const SAMPLE_LEVEL_SECS: f32 = 180.0;
const SAMPLE_AMBIENT_SECS: f32 = 30.0;
/// Length of `music_reflect.wav`, and when in it the box is dismissed.
const SAMPLE_REFLECT_SECS: f32 = 20.0;
const SAMPLE_REFLECT_DISMISS: f32 = 17.0;

/// Write `samples` into `dir` as `<name>.wav`, 16-bit mono at the
/// offline rate.
pub fn write_wav(dir: &Path, name: &str, samples: &[f32]) -> std::io::Result<()> {
    let bytes = wav::wav_bytes(samples, synth::RENDER_RATE);
    std::fs::write(dir.join(format!("{name}.wav")), bytes)
}

/// Write every effect, step sound and the music as 16-bit mono WAVs
/// into `dir` (created if needed): the title tune, each level tune calm
/// and hurried, 30 s of ambience, 3 minutes of one level's director, and
/// 20 s of a wrong eat: the buzz, the reflect cue, and the level resuming.
pub fn dump_sfx(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let write = |name: String, samples: &[f32]| write_wav(dir, &name, samples);
    for sfx in Sfx::ALL {
        write(sfx.name().to_string(), &synth::render(sfx))?;
    }
    for step in StepSound::ALL {
        write(step.name().to_string(), &synth::render_step(step))?;
    }
    let title = music::MusicCmd::Play(Track::Title);
    write("music_title".into(), &music::render(title, false, 2))?;
    for n in 0..tunes::POOL.len() {
        for (suffix, hurry) in [("calm", false), ("hurry", true)] {
            let samples = music::render(music::MusicCmd::Loop(n), hurry, 2);
            write(format!("music_play_{n}_{suffix}"), &samples)?;
        }
    }
    let ambient = music::render_ambient(0, SAMPLE_LEVEL_SEED, SAMPLE_AMBIENT_SECS, false);
    write("music_ambient".into(), &ambient)?;
    let level = music::render_level(SAMPLE_LEVEL_SEED, SAMPLE_LEVEL_SECS);
    write("music_level_sample".into(), &level)?;
    write("music_reflect".into(), &render_wrong_eat())?;
    Ok(())
}

/// What a wrong eat sounds like through the whole mix: the Wrong buzz as
/// the level's music holds and the reflect cue begins, then the box is
/// dismissed and the level's music resumes.
fn render_wrong_eat() -> Vec<f32> {
    use music::MusicCmd::{Pause, Play, Reflect};
    let rate = synth::RENDER_RATE as f32;
    let mut s = synth::Synth::new(synth::RENDER_RATE);
    s.music_command(Play(Track::Play(SAMPLE_LEVEL_SEED)));
    s.music_command(Pause(true));
    s.music_command(Reflect(true));
    s.trigger(Sfx::Wrong);
    let dismiss = (SAMPLE_REFLECT_DISMISS * rate) as usize;
    (0..(SAMPLE_REFLECT_SECS * rate) as usize)
        .map(|i| {
            if i == dismiss {
                s.music_command(Reflect(false));
                s.music_command(Pause(false));
            }
            s.next_sample()
        })
        .collect()
}

/// The whole mix rendered offline, fed a game frame at a time: what a
/// stretch of play sounds like, for `--dump-sfx`.
pub struct Mixdown {
    synth: synth::Synth,
    out: Vec<f32>,
}

impl Mixdown {
    /// A mix playing `track`, with every sound on.
    pub fn new(track: Track) -> Mixdown {
        let mut synth = synth::Synth::new(synth::RENDER_RATE);
        synth.music_command(music::MusicCmd::Play(track));
        Mixdown {
            synth,
            out: Vec::new(),
        }
    }

    pub fn play(&mut self, sfx: Sfx) {
        self.synth.trigger(sfx);
    }

    pub fn play_step(&mut self, step: StepSound) {
        self.synth.trigger_step(step);
    }

    /// Render the next `secs`.
    pub fn run(&mut self, secs: f32) {
        let n = (secs * synth::RENDER_RATE as f32).round() as usize;
        for _ in 0..n {
            self.out.push(self.synth.next_sample());
        }
    }

    pub fn samples(&self) -> &[f32] {
        &self.out
    }
}

/// The running audio output. Never fails to construct: with no device it
/// is silent and `available()` is false.
pub struct Audio {
    out: Option<output::Output>,
    volume: f32,
    muted: bool,
    music_muted: bool,
    ambience_muted: bool,
    sfx_muted: bool,
}

impl Audio {
    /// Open `device` by name, or the default device when `None` or not
    /// found, with the music, the ambience and the effects all on.
    /// Prints nothing to stdout or stderr (stderr is pointed at
    /// /dev/null while probing).
    pub fn start(device: Option<&str>, volume: f32, muted: bool) -> Audio {
        let volume = volume.clamp(0.0, 1.0);
        Audio {
            out: output::open(device, volume, muted),
            volume,
            muted,
            music_muted: false,
            ambience_muted: false,
            sfx_muted: false,
        }
    }

    /// An `Audio` with no device: `available()` is false and every method
    /// is a no-op (the setters still remember their values).
    pub fn silent() -> Audio {
        Audio {
            out: None,
            volume: 1.0,
            muted: false,
            music_muted: false,
            ambience_muted: false,
            sfx_muted: false,
        }
    }

    fn send(&mut self, ev: output::Event) {
        if let Some(o) = &mut self.out {
            let _ = o.tx.push(ev);
        }
    }

    /// Start a track, or switch to it at the next bar line if a tune is
    /// playing (at once during ambience or a pause). It runs until
    /// `stop_music`. Sending the track already playing changes nothing.
    pub fn play_music(&mut self, track: Track) {
        self.send(output::Event::Music(music::MusicCmd::Play(track)));
    }

    pub fn stop_music(&mut self) {
        self.send(output::Event::Music(music::MusicCmd::Stop));
    }

    /// In a tune, Hurry changes the tempo and layers at the next beat and
    /// the tune keeps its place; in ambience the blips come faster.
    pub fn set_intensity(&mut self, i: Intensity) {
        let hurry = i == Intensity::Hurry;
        self.send(output::Event::Music(music::MusicCmd::Hurry(hurry)));
    }

    /// Hold the music in place (pause screen) and resume where it left
    /// off, mid-tune or mid-ambience.
    pub fn set_music_paused(&mut self, paused: bool) {
        self.send(output::Event::Music(music::MusicCmd::Pause(paused)));
    }

    /// The quiet cue under the explanation box. On, the level's music
    /// holds still and, once the effects have been quiet for half a
    /// second, a slow soft loop fades in; off, the loop stops within
    /// 30 ms and the level's music resumes where it was. It is music:
    /// the music mute silences it. Hurry does not change it.
    pub fn set_reflect(&mut self, on: bool) {
        self.send(output::Event::Music(music::MusicCmd::Reflect(on)));
    }

    /// Mute the tunes, the title's included, and the reflect cue. The
    /// director keeps time while muted.
    pub fn set_music_muted(&mut self, muted: bool) {
        self.music_muted = muted;
        if let Some(o) = &self.out {
            o.flags.music_muted.store(muted, Ordering::Relaxed);
        }
    }
    pub fn music_muted(&self) -> bool {
        self.music_muted
    }
    /// Mute the ambience the director plays between a level's tunes.
    pub fn set_ambience_muted(&mut self, muted: bool) {
        self.ambience_muted = muted;
        if let Some(o) = &self.out {
            o.flags.ambience_muted.store(muted, Ordering::Relaxed);
        }
    }
    pub fn ambience_muted(&self) -> bool {
        self.ambience_muted
    }
    /// Mute the effects and the step sounds.
    pub fn set_sfx_muted(&mut self, muted: bool) {
        self.sfx_muted = muted;
        if let Some(o) = &self.out {
            o.flags.sfx_muted.store(muted, Ordering::Relaxed);
        }
    }
    pub fn sfx_muted(&self) -> bool {
        self.sfx_muted
    }

    /// Queue an effect. Never blocks; drops the event if the queue is full.
    pub fn play(&mut self, sfx: Sfx) {
        self.send(output::Event::Sfx(sfx));
    }

    /// Queue a step sound, like `play`. The synth drops it if the same
    /// sound has just started or both step voices are busy.
    pub fn play_step(&mut self, step: StepSound) {
        self.send(output::Event::Step(step));
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if let Some(o) = &self.out {
            o.flags.muted.store(muted, Ordering::Relaxed);
        }
    }
    pub fn muted(&self) -> bool {
        self.muted
    }
    /// 0.0-1.0.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if let Some(o) = &self.out {
            o.flags
                .volume
                .store(self.volume.to_bits(), Ordering::Relaxed);
        }
    }
    /// False when no output device could be opened.
    pub fn available(&self) -> bool {
        self.out.is_some()
    }
    /// The opened device's name, if any.
    pub fn device_name(&self) -> Option<&str> {
        self.out.as_ref().map(|o| o.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::synth::{RENDER_RATE, render, render_with};
    use super::*;

    fn ms(n: usize) -> f32 {
        n as f32 * 1000.0 / RENDER_RATE as f32
    }

    #[test]
    fn effects_render_sanely() {
        for sfx in Sfx::ALL {
            let b = render(sfx);
            assert!(!b.is_empty(), "{sfx:?} empty");
            assert!(ms(b.len()) < 3000.0, "{sfx:?} too long");
            assert!(b.iter().all(|x| x.is_finite()), "{sfx:?} NaN");
            let peak = b.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak <= 1.0, "{sfx:?} peak {peak}");
            assert!(peak > 0.05, "{sfx:?} silent");
        }
    }

    #[test]
    fn lengths() {
        assert!((ms(render(Sfx::Wrong).len()) - 300.0).abs() < 15.0);
        assert!(ms(render(Sfx::Move).len()) < 60.0);
        assert!(ms(render(Sfx::Caught).len()) > 600.0);
        assert!(ms(render(Sfx::Intermission).len()) > 1500.0);
    }

    #[test]
    fn mute_and_volume() {
        let muted = render_with(Sfx::Correct, 1.0, true);
        assert!(!muted.is_empty() && muted.iter().all(|&x| x == 0.0));
        let full = render_with(Sfx::Correct, 1.0, false);
        let half = render_with(Sfx::Correct, 0.5, false);
        assert_eq!(full.len(), half.len());
        for (a, b) in full.iter().zip(&half) {
            assert!((a * 0.5 - b).abs() < 1e-5);
        }
    }

    #[test]
    fn voices_overlap_without_clipping() {
        let mut s = synth::Synth::new(RENDER_RATE);
        for sfx in Sfx::ALL {
            s.trigger(sfx);
        }
        for _ in 0..RENDER_RATE * 3 {
            assert!(s.next_sample().abs() <= 1.0);
        }
    }

    #[test]
    fn wav_header_valid() {
        let b = wav::wav_bytes(&[0.0, 0.5, -0.5], 44_100);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()), 36 + 6);
        assert_eq!(&b[8..16], b"WAVEfmt ");
        assert_eq!(u16::from_le_bytes(b[20..22].try_into().unwrap()), 1);
        assert_eq!(u16::from_le_bytes(b[22..24].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(b[24..28].try_into().unwrap()), 44_100);
        assert_eq!(u16::from_le_bytes(b[34..36].try_into().unwrap()), 16);
        assert_eq!(&b[36..40], b"data");
        assert_eq!(u32::from_le_bytes(b[40..44].try_into().unwrap()), 6);
        assert_eq!(b.len(), 50);
    }

    /// Second-difference energy: aliasing shows up as extra content at
    /// the top of the spectrum.
    fn hf_energy(f: impl Fn(f32, f32) -> f32) -> f32 {
        let dt = 3_150.0 / 44_100.0;
        let mut phase = 0.0f32;
        let mut buf = Vec::new();
        for _ in 0..8192 {
            buf.push(f(phase, dt));
            phase = (phase + dt).fract();
        }
        buf.windows(3)
            .map(|w| (w[2] - 2.0 * w[1] + w[0]).powi(2))
            .sum()
    }

    #[test]
    fn polyblep_reduces_high_frequency_energy() {
        let naive = hf_energy(|p, dt| synth::pulse(p, dt, 0.5, false));
        let blep = hf_energy(|p, dt| synth::pulse(p, dt, 0.5, true));
        assert!(blep < naive * 0.7, "blep {blep} naive {naive}");
    }

    #[test]
    fn dump_writes_files() {
        let dir = std::env::temp_dir().join(format!("nomnum-sfx-{}", std::process::id()));
        dump_sfx(&dir).unwrap();
        let effects = Sfx::ALL.map(Sfx::name);
        let steps = StepSound::ALL.map(StepSound::name);
        for name in effects.iter().chain(&steps) {
            let p = dir.join(format!("{name}.wav"));
            let b = std::fs::read(&p).unwrap();
            assert!(b.len() > 44 && &b[0..4] == b"RIFF", "{p:?}");
        }
        let mut names = vec!["music_title".to_string()];
        for n in 0..tunes::POOL.len() {
            names.push(format!("music_play_{n}_calm"));
            names.push(format!("music_play_{n}_hurry"));
        }
        names.push("music_ambient".into());
        names.push("music_level_sample".into());
        names.push("music_reflect".into());
        for name in names {
            let b = std::fs::read(dir.join(format!("{name}.wav"))).unwrap();
            assert!(b.len() > 44 && &b[0..4] == b"RIFF", "{name}");
        }
        let secs = |name: &str| {
            let len = std::fs::metadata(dir.join(format!("{name}.wav")))
                .unwrap()
                .len();
            (len - 44) as f32 / 2.0 / RENDER_RATE as f32
        };
        assert!((secs("music_ambient") - SAMPLE_AMBIENT_SECS).abs() < 0.1);
        assert!((secs("music_level_sample") - SAMPLE_LEVEL_SECS).abs() < 0.1);
        assert!((secs("music_reflect") - SAMPLE_REFLECT_SECS).abs() < 0.1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "needs an audio device"]
    fn device_opens() {
        let mut a = Audio::start(None, 0.3, false);
        assert!(a.available(), "no device");
        a.play(Sfx::Correct);
        std::thread::sleep(std::time::Duration::from_millis(300));
        let _ = list_devices();
    }

    #[test]
    fn silent_audio_is_inert() {
        let mut a = Audio::silent();
        assert!(!a.available());
        assert!(a.device_name().is_none());
        a.play(Sfx::Move);
        a.play_step(StepSound::Hopper);
        a.play_music(Track::Title);
        a.set_intensity(Intensity::Hurry);
        a.set_music_paused(true);
        a.set_reflect(true);
        a.stop_music();
        a.set_music_muted(true);
        assert!(a.music_muted() && !a.ambience_muted() && !a.sfx_muted() && !a.muted());
        a.set_ambience_muted(true);
        assert!(a.music_muted() && a.ambience_muted() && !a.sfx_muted());
    }

    /// Checksums of the effect renders as the operator approved them.
    #[test]
    fn effects_unchanged() {
        const GOLD: &str = "move 206358543acfa1a0\n\
        correct 2191d0dada132806\n\
        wrong bc1f632aa47ecfdb\n\
        warning 8a92499dd6d15130\n\
        caught b77591174d2c1b1c\n\
        level_clear 35733329287bfb9e\n\
        extra_life 1d50d903ad8dba04\n\
        intermission 33c4363daad691b4";
        for line in GOLD.lines() {
            let (name, want) = line.split_once(' ').unwrap();
            let sfx = Sfx::ALL.into_iter().find(|s| s.name() == name).unwrap();
            let mut h: u64 = 0xcbf29ce484222325;
            for s in render(sfx) {
                for b in s.to_bits().to_le_bytes() {
                    h = (h ^ b as u64).wrapping_mul(0x100000001b3);
                }
            }
            assert_eq!(format!("{h:016x}"), want, "{name} changed");
        }
    }
}

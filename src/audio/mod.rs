//! Retro sound: a tiny hard-edged synth fed by a lock-free queue and
//! played through cpal.
//!
//! The public items in this file are the contract `app` and `ui` code
//! against. Keep their names and signatures; add submodules freely.

#![allow(dead_code)]

mod music;
mod output;
mod sfx;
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

/// A background music track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Track {
    /// The title-screen tune.
    Title,
    /// One of three in-game loops; the number is taken modulo 3.
    Play(u8),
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

/// Write every effect as a 16-bit mono WAV into `dir` (created if needed).
pub fn dump_sfx(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let write = |name: String, samples: &[f32]| {
        let bytes = wav::wav_bytes(samples, synth::RENDER_RATE);
        std::fs::write(dir.join(format!("{name}.wav")), bytes)
    };
    for sfx in Sfx::ALL {
        write(sfx.name().to_string(), &synth::render(sfx))?;
    }
    write("music_title".into(), &music::render(Track::Title, false, 2))?;
    for n in 0..3u8 {
        for (suffix, hurry) in [("calm", false), ("hurry", true)] {
            let samples = music::render(Track::Play(n), hurry, 2);
            write(format!("music_play_{n}_{suffix}"), &samples)?;
        }
    }
    Ok(())
}

/// The running audio output. Never fails to construct: with no device it
/// is silent and `available()` is false.
pub struct Audio {
    out: Option<output::Output>,
    volume: f32,
    muted: bool,
    music_muted: bool,
    sfx_muted: bool,
}

impl Audio {
    /// Open `device` by name, or the default device when `None` or not
    /// found. Prints nothing to stdout or stderr (stderr is pointed at
    /// /dev/null while probing).
    pub fn start(device: Option<&str>, volume: f32, muted: bool) -> Audio {
        let volume = volume.clamp(0.0, 1.0);
        Audio {
            out: output::open(device, volume, muted, false, false),
            volume,
            muted,
            music_muted: false,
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
            sfx_muted: false,
        }
    }

    fn send(&mut self, ev: output::Event) {
        if let Some(o) = &mut self.out {
            let _ = o.tx.push(ev);
        }
    }

    /// Start a loop, or switch to it at the next bar if music is playing.
    /// It repeats until `stop_music`.
    pub fn play_music(&mut self, track: Track) {
        self.send(output::Event::Music(music::MusicCmd::Play(track)));
    }

    pub fn stop_music(&mut self) {
        self.send(output::Event::Music(music::MusicCmd::Stop));
    }

    /// Hurry changes the tempo and layers at the next beat; the loop keeps
    /// its place.
    pub fn set_intensity(&mut self, i: Intensity) {
        let hurry = i == Intensity::Hurry;
        self.send(output::Event::Music(music::MusicCmd::Hurry(hurry)));
    }

    /// Hold the music in place (pause screen) and resume where it left off.
    pub fn set_music_paused(&mut self, paused: bool) {
        self.send(output::Event::Music(music::MusicCmd::Pause(paused)));
    }

    pub fn set_music_muted(&mut self, muted: bool) {
        self.music_muted = muted;
        if let Some(o) = &self.out {
            o.flags.music_muted.store(muted, Ordering::Relaxed);
        }
    }
    pub fn music_muted(&self) -> bool {
        self.music_muted
    }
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
        if let Some(o) = &mut self.out {
            let _ = o.tx.push(output::Event::Sfx(sfx));
        }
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
        for sfx in Sfx::ALL {
            let p = dir.join(format!("{}.wav", sfx.name()));
            let b = std::fs::read(&p).unwrap();
            assert!(b.len() > 44 && &b[0..4] == b"RIFF", "{p:?}");
        }
        let mut names = vec!["music_title".to_string()];
        for n in 0..3 {
            names.push(format!("music_play_{n}_calm"));
            names.push(format!("music_play_{n}_hurry"));
        }
        for name in names {
            let b = std::fs::read(dir.join(format!("{name}.wav"))).unwrap();
            assert!(b.len() > 44 && &b[0..4] == b"RIFF", "{name}");
        }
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

    fn all_tracks() -> Vec<Track> {
        vec![Track::Title, Track::Play(0), Track::Play(1), Track::Play(2)]
    }

    #[test]
    fn tunes_are_well_formed() {
        for t in all_tracks() {
            let l = music::loop_for(t);
            let total: usize = l.lead.iter().map(|&(_, n)| n as usize).sum();
            assert_eq!(total, l.bars * 16, "{t:?} lead length");
            assert_eq!(l.chords.len(), l.bars);
            assert_eq!(l.bass.len(), 16);
            assert!(l.drums.iter().all(|d| d.len() == 16));
            assert!((110.0..=140.0).contains(&l.bpm));
        }
        assert!(std::ptr::eq(
            music::loop_for(Track::Play(4)),
            music::loop_for(Track::Play(1))
        ));
    }

    #[test]
    fn music_renders_sanely() {
        for t in all_tracks() {
            for hurry in [false, true] {
                let b = music::render(t, hurry, 2);
                assert!(b.iter().all(|x| x.is_finite()), "{t:?}");
                let peak = b.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(peak > 0.05 && peak <= 1.0, "{t:?} peak {peak}");
            }
        }
    }

    #[test]
    fn hurry_is_shorter() {
        for t in all_tracks() {
            let calm = music::render(t, false, 1).len() as f32;
            let hurry = music::render(t, true, 1).len() as f32;
            let ratio = calm / hurry;
            assert!((ratio - 1.2).abs() < 0.01, "{t:?} ratio {ratio}");
        }
    }

    fn mix(music_muted: bool, sfx_muted: bool, with_music: bool, with_sfx: bool) -> Vec<f32> {
        let mut s = synth::Synth::new(RENDER_RATE);
        s.music_muted = music_muted;
        s.sfx_muted = sfx_muted;
        if with_music {
            s.music_command(music::MusicCmd::Play(Track::Play(0)));
        }
        let mut out = Vec::new();
        for i in 0..RENDER_RATE {
            if with_sfx && i % 4000 == 0 {
                s.trigger(Sfx::Caught);
                s.trigger(Sfx::Intermission);
            }
            out.push(s.next_sample());
        }
        out
    }

    #[test]
    fn music_and_sfx_mutes_are_independent() {
        let sfx_only = mix(false, false, false, true);
        assert_eq!(mix(true, false, true, true), sfx_only);
        let music_only = mix(false, false, true, false);
        assert_eq!(mix(false, true, true, true), music_only);
        assert!(music_only.iter().any(|&x| x != 0.0));
        let both = mix(true, true, true, true);
        assert!(both.iter().all(|&x| x == 0.0));
        let all = mix(false, false, true, true);
        assert!(all.iter().all(|x| x.abs() <= 1.0 && x.is_finite()));
    }

    #[test]
    fn pause_holds_and_resumes() {
        let mut a = music::Music::new(RENDER_RATE);
        a.command(music::MusicCmd::Play(Track::Title));
        let mut b = music::Music::new(RENDER_RATE);
        b.command(music::MusicCmd::Play(Track::Title));
        let first: Vec<f32> = (0..5000).map(|_| a.next_sample()).collect();
        let _: Vec<f32> = (0..5000).map(|_| b.next_sample()).collect();
        b.command(music::MusicCmd::Pause(true));
        assert!((0..3000).all(|_| b.next_sample() == 0.0));
        b.command(music::MusicCmd::Pause(false));
        let rest_a: Vec<f32> = (0..5000).map(|_| a.next_sample()).collect();
        let rest_b: Vec<f32> = (0..5000).map(|_| b.next_sample()).collect();
        assert!(!first.is_empty());
        assert_eq!(rest_a, rest_b);
    }

    #[test]
    fn silent_audio_is_inert() {
        let mut a = Audio::silent();
        assert!(!a.available());
        assert!(a.device_name().is_none());
        a.play(Sfx::Move);
        a.play_music(Track::Title);
        a.set_intensity(Intensity::Hurry);
        a.set_music_paused(true);
        a.stop_music();
        a.set_music_muted(true);
        assert!(a.music_muted() && !a.sfx_muted() && !a.muted());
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

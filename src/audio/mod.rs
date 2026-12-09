//! Retro sound: a tiny hard-edged synth fed by a lock-free queue and
//! played through cpal.
//!
//! The public items in this file are the contract `app` and `ui` code
//! against. Keep their names and signatures; add submodules freely.

#![allow(dead_code)]

mod output;
mod sfx;
mod synth;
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

/// Output device names, default device first, deduplicated. Empty when none.
pub fn list_devices() -> Vec<String> {
    output::list_devices()
}

/// Write every effect as a 16-bit mono WAV into `dir` (created if needed).
pub fn dump_sfx(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for sfx in Sfx::ALL {
        let bytes = wav::wav_bytes(&synth::render(sfx), synth::RENDER_RATE);
        std::fs::write(dir.join(format!("{}.wav", sfx.name())), bytes)?;
    }
    Ok(())
}

/// The running audio output. Never fails to construct: with no device it
/// is silent and `available()` is false.
pub struct Audio {
    out: Option<output::Output>,
    volume: f32,
    muted: bool,
}

impl Audio {
    /// Open `device` by name, or the default device when `None` or not
    /// found. Prints nothing to stdout or stderr (stderr is pointed at
    /// /dev/null while probing).
    pub fn start(device: Option<&str>, volume: f32, muted: bool) -> Audio {
        let volume = volume.clamp(0.0, 1.0);
        Audio {
            out: output::open(device, volume, muted),
            volume,
            muted,
        }
    }

    /// Queue an effect. Never blocks; drops the event if the queue is full.
    pub fn play(&mut self, sfx: Sfx) {
        if let Some(o) = &mut self.out {
            let _ = o.tx.push(sfx);
        }
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if let Some(o) = &self.out {
            o.muted.store(muted, Ordering::Relaxed);
        }
    }
    pub fn muted(&self) -> bool {
        self.muted
    }
    /// 0.0-1.0.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        if let Some(o) = &self.out {
            o.volume.store(self.volume.to_bits(), Ordering::Relaxed);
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
}

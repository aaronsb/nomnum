//! Retro sound: a tiny hard-edged synth fed by a lock-free queue and
//! played through cpal.
//!
//! The public items in this file are the contract `app` and `ui` code
//! against. Keep their names and signatures; add submodules freely.

use std::path::Path;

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

/// Output device names, default device first. Empty when none.
pub fn list_devices() -> Vec<String> {
    todo!("audio: list_devices")
}

/// Write every effect as a 16-bit mono WAV into `dir` (created if needed).
pub fn dump_sfx(dir: &Path) -> std::io::Result<()> {
    let _ = dir;
    todo!("audio: dump_sfx")
}

/// The running audio output. Never fails to construct: with no device it
/// is silent and `available()` is false.
pub struct Audio {}

impl Audio {
    /// Open `device` by name, or the default device when `None` or not
    /// found. Must not print to stdout/stderr (the TUI owns the screen).
    pub fn start(device: Option<&str>, volume: f32, muted: bool) -> Audio {
        let _ = (device, volume, muted);
        todo!("audio: Audio::start")
    }

    /// Queue an effect. Never blocks; drops the event if the queue is full.
    pub fn play(&mut self, sfx: Sfx) {
        let _ = sfx;
        todo!("audio: Audio::play")
    }

    pub fn set_muted(&mut self, muted: bool) {
        let _ = muted;
        todo!("audio: Audio::set_muted")
    }
    pub fn muted(&self) -> bool {
        todo!("audio: Audio::muted")
    }
    /// 0.0–1.0.
    pub fn set_volume(&mut self, volume: f32) {
        let _ = volume;
        todo!("audio: Audio::set_volume")
    }
    /// False when no output device could be opened.
    pub fn available(&self) -> bool {
        todo!("audio: Audio::available")
    }
    /// The opened device's name, if any.
    pub fn device_name(&self) -> Option<&str> {
        todo!("audio: Audio::device_name")
    }
}

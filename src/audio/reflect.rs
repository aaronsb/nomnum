//! The reflect cue: a quiet loop under the explanation box, so the game
//! does not fall silent while the player reads why an eat was wrong.
//!
//! A slow triangle arpeggio in F major over a held triangle bass, 76 BPM,
//! eight bars of I–vi–IV–V–I–iii–IV–V. It waits until the effects have
//! been quiet for half a second, so the Wrong buzz ends cleanly, then
//! steps its first notes up to full level. Turned off, it fades out in
//! a few milliseconds. It has two music voices of its own, so the level
//! director under it keeps its notes and resumes exactly where it was.
//! Hurry does not touch it. Like the rest of `music`, it runs inside the
//! audio callback with no allocation.

use super::music::{MVoice, midi_hz};
use super::synth::Wave;

/// The cue's numbers: times in seconds, levels as voice gains (a tune's
/// lead plays at 0.28 and the ambience's drone at 0.11).
pub mod params {
    /// Quarter notes per minute; the arpeggio moves in eighths.
    pub const BPM: f32 = 76.0;
    /// Quiet after the last effect before the cue starts.
    pub const DELAY: f32 = 0.5;
    /// The first notes step up to full level over this many eighths.
    pub const FADE_NOTES: u32 = 6;
    /// Turned off, the cue fades to silence over this long.
    pub const STOP: f32 = 0.03;
    pub const ARP_LEVEL: f32 = 0.075;
    /// Each arpeggio note sounds for this fraction of its eighth.
    pub const ARP_GATE: f32 = 0.85;
    pub const BASS_LEVEL: f32 = 0.065;
    /// The bass holds this fraction of its bar.
    pub const BASS_GATE: f32 = 0.95;
}

use params::*;

/// Per bar: bass note (MIDI) and whether the chord is major. F major:
/// F, Dm, Bb, C, F, Am, Bb, C.
const CHORDS: [(u8, bool); 8] = [
    (53, true),
    (50, false),
    (46, true),
    (48, true),
    (53, true),
    (45, false),
    (46, true),
    (48, true),
];

/// The eighths of each bar, as chord tones an octave above the bass:
/// 0 root, 1 third, 2 fifth, 3 octave, 4 the third above it.
const FIGURE: [usize; 8] = [0, 2, 3, 4, 3, 2, 1, 2];

const STEPS: usize = CHORDS.len() * FIGURE.len();
const ARP: usize = 0;
const BASS: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Off,
    /// Counting samples of quiet from the effects.
    Waiting {
        quiet: u32,
    },
    Playing,
    /// Fading out; samples left.
    Stopping {
        left: u32,
    },
}

pub struct Reflect {
    sr: f32,
    /// Asked for: the box is up.
    wanted: bool,
    state: State,
    step: usize,
    countdown: f32,
    /// Eighths played since the cue began, for the fade-in.
    notes: u32,
    voices: [MVoice; 2],
}

impl Reflect {
    pub fn new(sr: f32) -> Reflect {
        Reflect {
            sr,
            wanted: false,
            state: State::Off,
            step: 0,
            countdown: 0.0,
            notes: 0,
            voices: [MVoice::IDLE; 2],
        }
    }

    /// Ask for the cue or let it go. On, it waits for quiet first; off,
    /// it fades out at once.
    pub fn set(&mut self, on: bool) {
        self.wanted = on;
        self.state = match (on, self.state) {
            (true, State::Off) => State::Waiting { quiet: 0 },
            (false, State::Waiting { .. }) => State::Off,
            (false, State::Playing) => State::Stopping {
                left: self.stop_len(),
            },
            (_, s) => s,
        };
    }

    /// Whether the cue is asked for; the director holds still while it is.
    pub fn wanted(&self) -> bool {
        self.wanted
    }

    /// True when the cue is neither waiting, playing nor fading out.
    pub fn off(&self) -> bool {
        self.state == State::Off
    }

    /// True once notes are sounding, until the fade-out ends.
    pub fn sounding(&self) -> bool {
        matches!(self.state, State::Playing | State::Stopping { .. })
    }

    fn stop_len(&self) -> u32 {
        ((STOP * self.sr) as u32).max(1)
    }

    fn eighth(&self) -> f32 {
        self.sr * 30.0 / BPM
    }

    fn trigger(&mut self) {
        let (bass, major) = CHORDS[self.step / FIGURE.len()];
        let in_bar = self.step % FIGURE.len();
        let third = if major { 4 } else { 3 };
        let tones = [0, third, 7, 12, 12 + third];
        let fade = (self.notes + 1).min(FADE_NOTES) as f32 / FADE_NOTES as f32;
        let eighth = self.eighth();
        let f = midi_hz(bass + 12 + tones[FIGURE[in_bar]]);
        let len = (eighth * ARP_GATE) as u32;
        self.voices[ARP].start(Wave::Triangle, f, f, 0.5, ARP_LEVEL * fade, len);
        if in_bar == 0 {
            let f = midi_hz(bass);
            let len = (eighth * FIGURE.len() as f32 * BASS_GATE) as u32;
            self.voices[BASS].start(Wave::Triangle, f, f, 0.5, BASS_LEVEL * fade, len);
        }
        self.notes = self.notes.saturating_add(1);
        self.step = (self.step + 1) % STEPS;
    }

    /// Advance one sample. `effects_busy` says whether an effect is
    /// sounding, which keeps the cue waiting.
    pub fn next(&mut self, effects_busy: bool) -> f32 {
        let gain = match self.state {
            State::Off => return 0.0,
            State::Waiting { quiet } => {
                let quiet = if effects_busy { 0 } else { quiet + 1 };
                if quiet as f32 >= DELAY * self.sr {
                    self.state = State::Playing;
                    self.step = 0;
                    self.countdown = 0.0;
                    self.notes = 0;
                    self.voices = [MVoice::IDLE; 2];
                } else {
                    self.state = State::Waiting { quiet };
                }
                return 0.0;
            }
            State::Playing => 1.0,
            State::Stopping { left: 0 } => {
                self.voices = [MVoice::IDLE; 2];
                self.state = if self.wanted {
                    State::Waiting { quiet: 0 }
                } else {
                    State::Off
                };
                return 0.0;
            }
            State::Stopping { left } => {
                self.state = State::Stopping { left: left - 1 };
                left as f32 / self.stop_len() as f32
            }
        };
        if self.countdown <= 0.0 {
            self.trigger();
            self.countdown += self.eighth();
        }
        self.countdown -= 1.0;
        let sr = self.sr;
        let sum: f32 = self.voices.iter_mut().map(|v| v.next(sr)).sum();
        sum * gain
    }
}

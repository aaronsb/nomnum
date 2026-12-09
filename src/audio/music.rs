//! Step sequencer for the background music. It owns four voices (lead,
//! bass, drums, arpeggio) separate from the effect pool, and runs inside
//! the audio callback without locks or allocation.

use super::Track;
use super::synth::{Osc, RENDER_RATE, Wave, guard_gain};
use super::tunes::{self, Loop};

/// Hurry plays this much faster than Calm.
pub const HURRY_SPEEDUP: f32 = 1.2;
/// Music level relative to the effects.
pub const MUSIC_GAIN: f32 = 0.5;

/// Commands from the game thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MusicCmd {
    Play(Track),
    Stop,
    Hurry(bool),
    Pause(bool),
}

pub fn loop_for(track: Track) -> &'static Loop {
    match track {
        Track::Title => &tunes::TITLE,
        Track::Play(n) => tunes::PLAY[(n % 3) as usize],
    }
}

fn midi_hz(m: u8) -> f32 {
    440.0 * ((m as f32 - 69.0) / 12.0).exp2()
}

#[derive(Clone, Copy)]
struct MVoice {
    osc: Osc,
    wave: Wave,
    f0: f32,
    f1: f32,
    duty: f32,
    level: f32,
    len: u32,
    pos: u32,
}

impl MVoice {
    const IDLE: MVoice = MVoice {
        osc: Osc::NEW,
        wave: Wave::Square,
        f0: 0.0,
        f1: 0.0,
        duty: 0.5,
        level: 0.0,
        len: 0,
        pos: 0,
    };

    #[allow(clippy::too_many_arguments)]
    fn start(&mut self, wave: Wave, f0: f32, f1: f32, duty: f32, level: f32, len: u32) {
        self.osc.restart();
        self.wave = wave;
        self.f0 = f0;
        self.f1 = f1;
        self.duty = duty;
        self.level = level;
        self.len = len.max(1);
        self.pos = 0;
    }

    fn next(&mut self, sr: f32) -> f32 {
        if self.pos >= self.len {
            return 0.0;
        }
        let frac = self.pos as f32 / self.len as f32;
        let f = self.f0 + (self.f1 - self.f0) * frac;
        let g = guard_gain(self.pos, self.len, sr);
        self.pos += 1;
        self.osc.sample(self.wave, f, self.duty, sr) * self.level * g
    }
}

const LEAD: usize = 0;
const BASS: usize = 1;
const DRUM: usize = 2;
const ARP: usize = 3;

pub struct Music {
    sr: f32,
    cur: Option<&'static Loop>,
    next: Option<&'static Loop>,
    step: usize,
    countdown: f32,
    hurry: bool,
    pending_hurry: bool,
    paused: bool,
    /// Completed passes through the current loop (for offline rendering).
    pub passes: u32,
    voices: [MVoice; 4],
}

impl Music {
    pub fn new(sample_rate: u32) -> Music {
        Music {
            sr: sample_rate as f32,
            cur: None,
            next: None,
            step: 0,
            countdown: 0.0,
            hurry: false,
            pending_hurry: false,
            paused: false,
            passes: 0,
            voices: [MVoice::IDLE; 4],
        }
    }

    pub fn command(&mut self, cmd: MusicCmd) {
        match cmd {
            MusicCmd::Play(track) => {
                let l = loop_for(track);
                match self.cur {
                    None => {
                        self.cur = Some(l);
                        self.next = None;
                        self.step = 0;
                        self.countdown = 0.0;
                        self.passes = 0;
                    }
                    Some(c) if std::ptr::eq(c, l) => self.next = None,
                    Some(_) => self.next = Some(l),
                }
            }
            MusicCmd::Stop => {
                self.cur = None;
                self.next = None;
                self.voices = [MVoice::IDLE; 4];
            }
            MusicCmd::Hurry(h) => self.pending_hurry = h,
            MusicCmd::Pause(p) => self.paused = p,
        }
    }

    fn step_len(&self) -> f32 {
        let Some(l) = self.cur else { return 0.0 };
        let mut s = self.sr * 60.0 / (l.bpm * 4.0);
        if self.hurry {
            s /= HURRY_SPEEDUP;
        }
        s
    }

    fn samples(&self, steps: f32) -> u32 {
        (steps * self.step_len()) as u32
    }

    fn trigger_step(&mut self, l: &'static Loop, step: usize) {
        let bar = step / 16;
        let in_bar = step % 16;
        // Lead.
        let mut at = 0usize;
        for &(note, len) in l.lead {
            if at == step {
                if note != 0 {
                    let len = self.samples(len as f32 * 0.9);
                    let f = midi_hz(note);
                    self.voices[LEAD].start(Wave::Pulse, f, f, l.duty, 0.28, len);
                }
                break;
            }
            at += len as usize;
            if at > step {
                break;
            }
        }
        let (root, major) = l.chords[bar % l.chords.len()];
        // Bass.
        let b = l.bass.as_bytes()[in_bar];
        let off = match b {
            b'r' => Some(0),
            b'o' => Some(12),
            b'f' => Some(7),
            _ => None,
        };
        if let Some(off) = off {
            let f = midi_hz(root + off);
            let len = self.samples(1.9);
            self.voices[BASS].start(Wave::Triangle, f, f, 0.5, 0.45, len);
        }
        // Drums.
        let pat = l.drums[bar % l.drums.len()].as_bytes()[in_bar];
        let pat = if self.hurry && pat == b'.' && in_bar % 2 == 1 {
            b'h'
        } else {
            pat
        };
        let sr = self.sr;
        let ms = |ms: f32| (ms * 0.001 * sr) as u32;
        match pat {
            b'k' => {
                let n = ms(90.0);
                self.voices[DRUM].start(Wave::Triangle, 150.0, 45.0, 0.5, 0.55, n);
            }
            b's' => {
                let n = ms(80.0);
                self.voices[DRUM].start(Wave::Noise, 8000.0, 4000.0, 0.5, 0.3, n);
            }
            b'h' => {
                let n = ms(20.0);
                self.voices[DRUM].start(Wave::Noise, 14000.0, 14000.0, 0.5, 0.14, n);
            }
            _ => {}
        }
        // Arpeggio layer (Hurry only).
        if self.hurry {
            let third = if major { 4 } else { 3 };
            let tone = [0, third, 7, 12][in_bar % 4];
            let f = midi_hz(root + 24 + tone);
            let len = self.samples(0.8);
            self.voices[ARP].start(Wave::Pulse, f, f, 0.125, 0.12, len);
        }
    }

    pub fn next_sample(&mut self) -> f32 {
        let Some(mut l) = self.cur else { return 0.0 };
        if self.paused {
            return 0.0;
        }
        if self.countdown <= 0.0 {
            if self.step >= l.bars * 16 {
                self.step = 0;
                self.passes += 1;
            }
            if self.step.is_multiple_of(16)
                && let Some(n) = self.next.take()
            {
                self.cur = Some(n);
                l = n;
                self.step = 0;
                self.passes = 0;
            }
            if self.step.is_multiple_of(4) {
                self.hurry = self.pending_hurry;
            }
            self.trigger_step(l, self.step);
            self.countdown += self.step_len();
            self.step += 1;
        }
        self.countdown -= 1.0;
        let mut sum = 0.0;
        for v in &mut self.voices {
            sum += v.next(self.sr);
        }
        sum
    }
}

/// Render `passes` passes of a loop offline, music only, at full level.
pub fn render(track: Track, hurry: bool, passes: u32) -> Vec<f32> {
    let mut m = Music::new(RENDER_RATE);
    m.command(MusicCmd::Hurry(hurry));
    m.command(MusicCmd::Play(track));
    let mut out = Vec::new();
    loop {
        let s = m.next_sample();
        if m.passes >= passes {
            break;
        }
        out.push(s * MUSIC_GAIN);
    }
    out
}

//! Oscillators and the voice pool. Everything here is allocation-free so
//! it can run inside the audio callback.

use super::StepSound;
use super::director::Rng;
use super::music::{MUSIC_GAIN, Music, MusicCmd, Now};
use super::steps;

/// Sample rate used for offline rendering and WAV dumps.
pub const RENDER_RATE: u32 = 44_100;
/// Number of simultaneous voices.
pub const VOICES: usize = 4;
/// Click guard at step boundaries, in seconds.
const RAMP_SECS: f32 = 0.0015;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    Square,
    Pulse,
    Saw,
    Triangle,
    Noise,
}

/// One note: fixed pitch (`f0 == f1`) or a linear sweep. `f0 <= 0` is a rest.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub wave: Wave,
    pub f0: f32,
    pub f1: f32,
    pub duty: f32,
    pub ms: f32,
}

impl Step {
    pub const fn note(wave: Wave, hz: f32, ms: f32) -> Step {
        Step {
            wave,
            f0: hz,
            f1: hz,
            duty: 0.5,
            ms,
        }
    }
    pub const fn sweep(wave: Wave, from: f32, to: f32, ms: f32) -> Step {
        Step {
            wave,
            f0: from,
            f1: to,
            duty: 0.5,
            ms,
        }
    }
    pub const fn duty(self, duty: f32) -> Step {
        Step { duty, ..self }
    }
    pub const fn rest(ms: f32) -> Step {
        Step::note(Wave::Square, 0.0, ms)
    }
}

/// A sequence of steps played on one voice at a fixed level.
#[derive(Clone, Copy, Debug)]
pub struct Track {
    pub level: f32,
    pub steps: &'static [Step],
}

/// Two-sided PolyBLEP residual for a unit step discontinuity at phase 0.
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        2.0 * x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}

/// Pulse wave with optional band-limiting (`bl`), phase in 0..1.
pub fn pulse(phase: f32, dt: f32, duty: f32, bl: bool) -> f32 {
    let mut v = if phase < duty { 1.0 } else { -1.0 };
    if bl {
        v += blep(phase, dt);
        v -= blep((phase - duty).rem_euclid(1.0), dt);
    }
    v
}

fn saw(phase: f32, dt: f32) -> f32 {
    2.0 * phase - 1.0 - blep(phase, dt)
}

fn triangle(phase: f32) -> f32 {
    4.0 * (phase - 0.5).abs() - 1.0
}

/// Phase accumulator and waveform generator shared by effect and music
/// voices.
#[derive(Clone, Copy)]
pub struct Osc {
    phase: f32,
    noise: u32,
    noise_val: f32,
    fresh: bool,
}

impl Osc {
    pub const NEW: Osc = Osc {
        phase: 0.0,
        noise: 0x1234_5678,
        noise_val: 0.0,
        fresh: true,
    };

    /// Restart at phase zero; the noise generator state carries on.
    pub fn restart(&mut self) {
        self.phase = 0.0;
        self.fresh = true;
    }

    pub fn sample(&mut self, wave: Wave, f: f32, duty: f32, sr: f32) -> f32 {
        let dt = (f / sr).min(0.5);
        self.phase += dt;
        let wrapped = self.phase >= 1.0;
        if wrapped {
            self.phase -= 1.0;
        }
        let p = self.phase;
        let v = match wave {
            Wave::Square => pulse(p, dt, 0.5, true),
            Wave::Pulse => pulse(p, dt, duty.clamp(0.05, 0.95), true),
            Wave::Saw => saw(p, dt),
            Wave::Triangle => triangle(p),
            Wave::Noise => {
                if wrapped || self.fresh {
                    self.noise ^= self.noise << 13;
                    self.noise ^= self.noise >> 17;
                    self.noise ^= self.noise << 5;
                    self.noise_val = (self.noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
                }
                self.noise_val
            }
        };
        self.fresh = false;
        v
    }
}

/// Click guard gain for sample `pos` of a note `len` samples long.
pub fn guard_gain(pos: u32, len: u32, sr: f32) -> f32 {
    let ramp = (RAMP_SECS * sr).min(len as f32 * 0.5).max(1.0);
    ((pos as f32 + 1.0) / ramp)
        .min((len - pos) as f32 / ramp)
        .min(1.0)
}

#[derive(Clone, Copy)]
struct Voice {
    track: Option<Track>,
    step: usize,
    pos: u32,
    step_len: u32,
    osc: Osc,
    age: u32,
    /// Every step's pitch is multiplied by this: 1 for the effects.
    pitch: f32,
}

impl Voice {
    const IDLE: Voice = Voice {
        track: None,
        step: 0,
        pos: 0,
        step_len: 0,
        osc: Osc::NEW,
        age: 0,
        pitch: 1.0,
    };

    fn start(&mut self, track: Track, pitch: f32, sr: f32) {
        self.track = Some(track);
        self.step = 0;
        self.pos = 0;
        self.age = 0;
        self.pitch = pitch;
        self.osc.restart();
        self.step_len = Self::len(&track.steps[0], sr);
    }

    fn len(step: &Step, sr: f32) -> u32 {
        ((step.ms * 0.001 * sr) as u32).max(1)
    }

    fn next(&mut self, sr: f32) -> f32 {
        let Some(track) = self.track else {
            return 0.0;
        };
        if self.pos >= self.step_len {
            self.step += 1;
            self.pos = 0;
            match track.steps.get(self.step) {
                Some(s) => self.step_len = Self::len(s, sr),
                None => {
                    self.track = None;
                    return 0.0;
                }
            }
        }
        let step = track.steps[self.step];
        let frac = self.pos as f32 / self.step_len as f32;
        let f = (step.f0 + (step.f1 - step.f0) * frac) * self.pitch;
        let gain = guard_gain(self.pos, self.step_len, sr);
        self.pos += 1;
        self.age += 1;
        if f <= 0.0 {
            return 0.0;
        }
        self.osc.sample(step.wave, f, step.duty, sr) * track.level * gain
    }
}

/// Keeps the mix inside +-1: linear below 0.8, smooth saturation above.
fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.8 {
        x
    } else {
        x.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh())
    }
}

/// Mixed into the step sounds' pitch generator's seed, so its numbers
/// are its own.
const STEP_STREAM: u64 = 0x7374_6570_5f70_6974;

/// The voice pool plus master controls.
pub struct Synth {
    voices: [Voice; VOICES],
    /// The Snarks' step sounds, apart from the effects (see `steps`).
    steps: [Voice; steps::params::VOICES],
    /// Samples until each step sound may start again.
    step_wait: [u32; StepSound::ALL.len()],
    /// Draws each step's pitch; no game stream is touched.
    step_rng: Rng,
    sample_rate: f32,
    music: Music,
    pub volume: f32,
    /// Master mute: silences everything.
    pub muted: bool,
    /// The tunes, the title's included, and the reflect cue.
    pub music_muted: bool,
    /// The ambience the director plays between tunes.
    pub ambience_muted: bool,
    /// The effects and the step sounds.
    pub sfx_muted: bool,
}

impl Synth {
    pub fn new(sample_rate: u32) -> Synth {
        Synth {
            voices: [Voice::IDLE; VOICES],
            steps: [Voice::IDLE; steps::params::VOICES],
            step_wait: [0; StepSound::ALL.len()],
            step_rng: Rng::new(STEP_STREAM),
            sample_rate: sample_rate as f32,
            music: Music::new(sample_rate),
            volume: 1.0,
            muted: false,
            music_muted: false,
            ambience_muted: false,
            sfx_muted: false,
        }
    }

    pub fn music_command(&mut self, cmd: MusicCmd) {
        self.music.command(cmd);
    }

    pub fn music_now(&self) -> Now {
        self.music.now()
    }

    /// Whether the reflect cue's notes are sounding.
    pub fn music_reflecting(&self) -> bool {
        self.music.reflecting()
    }

    /// Start every track of an effect, stealing the oldest voices if full.
    pub fn trigger(&mut self, sfx: super::Sfx) {
        if self.sfx_muted {
            return;
        }
        for track in super::sfx::tracks(sfx) {
            if track.steps.is_empty() {
                continue;
            }
            let idx = self
                .voices
                .iter()
                .position(|v| v.track.is_none())
                .unwrap_or_else(|| (0..VOICES).max_by_key(|&i| self.voices[i].age).unwrap_or(0));
            self.voices[idx].start(*track, 1.0, self.sample_rate);
        }
    }

    /// Start a step sound on a free step voice at a slightly random
    /// pitch, unless the effects are muted, the same sound started less
    /// than `COOLDOWN` ago, or every step voice is busy: then it is
    /// dropped. It never takes a voice from an effect.
    pub fn trigger_step(&mut self, sound: StepSound) {
        let i = sound as usize;
        if self.sfx_muted || self.step_wait[i] > 0 {
            return;
        }
        let Some(voice) = self.steps.iter_mut().find(|v| v.track.is_none()) else {
            return;
        };
        let spread = steps::params::SPREAD;
        let pitch = self.step_rng.range(1.0 - spread, 1.0 + spread);
        voice.start(steps::track(sound), pitch, self.sample_rate);
        self.step_wait[i] = (steps::params::COOLDOWN * self.sample_rate) as u32;
    }

    /// Whether an effect is sounding (not counting the step sounds).
    pub fn active(&self) -> bool {
        self.voices.iter().any(|v| v.track.is_some())
    }

    /// Step sounds sounding now.
    pub fn steps_sounding(&self) -> usize {
        self.steps.iter().filter(|v| v.track.is_some()).count()
    }

    pub fn next_sample(&mut self) -> f32 {
        let mut sum = 0.0;
        for v in &mut self.voices {
            sum += v.next(self.sample_rate);
        }
        // Idle step voices are skipped, so the effects render bit for bit
        // as they did before there were steps.
        for v in &mut self.steps {
            if v.track.is_some() {
                sum += v.next(self.sample_rate);
            }
        }
        for w in &mut self.step_wait {
            *w = w.saturating_sub(1);
        }
        self.music.effects_busy = self.active();
        // The sequencer always advances so it stays in time when muted;
        // the director silences the tunes and the ambience itself.
        self.music.tunes_muted = self.music_muted;
        self.music.ambience_muted = self.ambience_muted;
        let music = self.music.next_sample() * MUSIC_GAIN;
        if self.muted {
            return 0.0;
        }
        if !(self.music_muted && self.ambience_muted) {
            sum += music;
        }
        soft_clip(sum * self.volume.clamp(0.0, 1.0))
    }
}

/// Render one step sound offline at `RENDER_RATE`, at its written pitch.
pub fn render_step(sound: StepSound) -> Vec<f32> {
    let sr = RENDER_RATE as f32;
    let mut v = Voice::IDLE;
    v.start(steps::track(sound), 1.0, sr);
    let mut out = Vec::new();
    while v.track.is_some() {
        out.push(v.next(sr));
    }
    out.pop(); // the sample that found the track over
    out
}

/// Render one effect offline at `RENDER_RATE`, master volume 1.0.
pub fn render(sfx: super::Sfx) -> Vec<f32> {
    render_with(sfx, 1.0, false)
}

pub fn render_with(sfx: super::Sfx, volume: f32, muted: bool) -> Vec<f32> {
    let mut s = Synth::new(RENDER_RATE);
    s.volume = volume;
    s.muted = muted;
    s.trigger(sfx);
    let mut out = Vec::new();
    while s.active() && out.len() < RENDER_RATE as usize * 10 {
        out.push(s.next_sample());
    }
    out
}

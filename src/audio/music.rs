//! The music: a step sequencer for the tunes and, in a level, a director
//! that alternates tunes with ambient stretches (see `director` for the
//! plan and `ambience` for the quiet parts). It owns four voices (lead,
//! bass, drums, arpeggio) separate from the effect pool, plus the reflect
//! cue's two (see `reflect`), and runs inside the audio callback without
//! locks or allocation.

use super::Track;
use super::ambience::Ambience;
use super::director::{AMBIENCE_STREAM, Plan, Rng, Section};
use super::reflect::Reflect;
use super::synth::{Osc, RENDER_RATE, Wave, guard_gain};
use super::tunes::{Loop, POOL, TITLE};

/// Hurry plays this much faster than Calm.
pub const HURRY_SPEEDUP: f32 = 1.2;
/// Music level relative to the effects.
pub const MUSIC_GAIN: f32 = 0.5;
/// Held or resumed, the director's sound fades out or in over this long,
/// so a note cut off mid-way does not click.
pub const HOLD_RAMP: f32 = 0.002;

/// Commands from the game thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MusicCmd {
    Play(Track),
    /// Loop `POOL[n]` (taken modulo the pool size) for ever: for offline
    /// renders and tests.
    Loop(usize),
    Stop,
    Hurry(bool),
    Pause(bool),
    /// The cue under the explanation box, on or off. While it is on the
    /// director holds still, as in a pause.
    Reflect(bool),
}

/// What the music is sounding now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now {
    Silent,
    Title,
    /// `POOL[n]`.
    Tune(usize),
    Ambient,
}

pub fn midi_hz(m: u8) -> f32 {
    440.0 * ((m as f32 - 69.0) / 12.0).exp2()
}

/// One music voice: a hard-edged note, fixed or swept, with an optional
/// pitch wobble. The ambience changes `level` and the pitch while a note
/// sounds.
#[derive(Clone, Copy)]
pub struct MVoice {
    osc: Osc,
    wave: Wave,
    pub f0: f32,
    pub f1: f32,
    duty: f32,
    pub level: f32,
    len: u32,
    pos: u32,
    wobble_depth: f32,
    wobble_hz: f32,
    wobble_phase: f32,
    /// One-pole low-pass cutoff in Hz; 0 leaves the voice as it was.
    lp_hz: f32,
    lp_y: f32,
}

impl MVoice {
    pub const IDLE: MVoice = MVoice {
        osc: Osc::NEW,
        wave: Wave::Square,
        f0: 0.0,
        f1: 0.0,
        duty: 0.5,
        level: 0.0,
        len: 0,
        pos: 0,
        wobble_depth: 0.0,
        wobble_hz: 0.0,
        wobble_phase: 0.0,
        lp_hz: 0.0,
        lp_y: 0.0,
    };

    pub fn start(&mut self, wave: Wave, f0: f32, f1: f32, duty: f32, level: f32, len: u32) {
        self.osc.restart();
        self.wave = wave;
        self.f0 = f0;
        self.f1 = f1;
        self.duty = duty;
        self.level = level;
        self.len = len.max(1);
        self.pos = 0;
        self.wobble_depth = 0.0;
        self.wobble_phase = 0.0;
        self.lp_hz = 0.0;
        self.lp_y = 0.0;
    }

    /// Start a tune's lead note: a pulse pulled toward a square, 4 dB
    /// quieter than it was, through a one-pole low-pass. Allocation-free.
    pub fn start_lead(&mut self, f: f32, duty: f32, len: u32) {
        let duty = duty + (0.5 - duty) * LEAD_DUTY_PULL;
        self.start(Wave::Pulse, f, f, duty, LEAD_LEVEL, len);
        self.lp_hz = LEAD_LP_HZ;
    }

    /// Wobble the pitch of the note just started by `depth` (a fraction)
    /// at `hz`.
    pub fn wobble(&mut self, depth: f32, hz: f32) {
        self.wobble_depth = depth;
        self.wobble_hz = hz;
    }

    /// End the note now; everything else about the voice stays.
    fn cut(&mut self) {
        self.pos = self.len;
    }

    pub fn next(&mut self, sr: f32) -> f32 {
        if self.pos >= self.len {
            return 0.0;
        }
        let frac = self.pos as f32 / self.len as f32;
        let mut f = self.f0 + (self.f1 - self.f0) * frac;
        if self.wobble_depth != 0.0 {
            f *= 1.0 + self.wobble_depth * (self.wobble_phase * std::f32::consts::TAU).sin();
            self.wobble_phase = (self.wobble_phase + self.wobble_hz / sr).fract();
        }
        let g = guard_gain(self.pos, self.len, sr);
        self.pos += 1;
        let x = self.osc.sample(self.wave, f, self.duty, sr) * self.level * g;
        if self.lp_hz > 0.0 {
            let w = self.lp_hz * std::f32::consts::TAU;
            self.lp_y += (x - self.lp_y) * (w / (sr + w));
            return self.lp_y;
        }
        x
    }
}

/// The tunes' lead level: 0.28 before, now 4 dB lower (0.28 * 10^(-4/20)).
const LEAD_LEVEL: f32 = 0.176;
/// How far a tune's pulse duty moves toward 50% (0 keeps it).
const LEAD_DUTY_PULL: f32 = 0.6;
/// The lead's low-pass cutoff, Hz (0 for none).
const LEAD_LP_HZ: f32 = 3000.0;

pub const LEAD: usize = 0;
pub const BASS: usize = 1;
pub const DRUM: usize = 2;
pub const ARP: usize = 3;

/// What was asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    Title,
    /// A level's director with this seed.
    Level(u64),
    Loop(usize),
}

impl Source {
    fn of(track: Track) -> Source {
        match track {
            Track::Title => Source::Title,
            Track::Play(seed) => Source::Level(seed),
        }
    }
}

pub struct Music {
    sr: f32,
    source: Option<Source>,
    /// Waiting for the next bar line of the tune playing now.
    pending: Option<Source>,
    tune: &'static Loop,
    tune_idx: Option<usize>,
    /// Passes before the director moves on; 0 loops for ever.
    passes_wanted: u32,
    /// Completed passes through the current tune (for offline rendering).
    pub passes: u32,
    step: usize,
    countdown: f32,
    ambient: bool,
    hurry: bool,
    pending_hurry: bool,
    paused: bool,
    plan: Plan,
    amb_rng: Rng,
    pub amb: Ambience,
    voices: [MVoice; 4],
    /// The director's level: 0 while held, ramping back to 1 on resume.
    gain: f32,
    /// A copy of the notes sounding when the director was held, played
    /// out under a falling gain while the director itself stays frozen.
    fade: [MVoice; 4],
    /// The fading copy's level, falling to 0.
    fade_gain: f32,
    reflect: Reflect,
    /// Whether an effect is sounding; the reflect cue waits for quiet.
    pub effects_busy: bool,
    /// Silence the tunes (the title's too) and the reflect cue. The
    /// director keeps time either way.
    pub tunes_muted: bool,
    /// Silence the ambient stretches.
    pub ambience_muted: bool,
    /// The level the director's sound is let through at: 0 for a muted
    /// section, 1 for an unmuted one. It ramps over `HOLD_RAMP` where a
    /// section changes, so a tune's last note is not cut with a click,
    /// and snaps when a mute is switched, as a mute always has.
    gate: f32,
    /// The mutes as the last sample saw them.
    gate_mutes: (bool, bool),
}

impl Music {
    pub fn new(sample_rate: u32) -> Music {
        Music {
            sr: sample_rate as f32,
            source: None,
            pending: None,
            tune: &TITLE,
            tune_idx: None,
            passes_wanted: 0,
            passes: 0,
            step: 0,
            countdown: 0.0,
            ambient: false,
            hurry: false,
            pending_hurry: false,
            paused: false,
            plan: Plan::fresh(0),
            amb_rng: Rng::new(0),
            amb: Ambience::IDLE,
            voices: [MVoice::IDLE; 4],
            gain: 1.0,
            fade: [MVoice::IDLE; 4],
            fade_gain: 0.0,
            reflect: Reflect::new(sample_rate as f32),
            effects_busy: false,
            tunes_muted: false,
            ambience_muted: false,
            gate: 1.0,
            gate_mutes: (false, false),
        }
    }

    pub fn command(&mut self, cmd: MusicCmd) {
        match cmd {
            MusicCmd::Play(track) => self.request(Source::of(track)),
            MusicCmd::Loop(n) => self.request(Source::Loop(n % POOL.len())),
            MusicCmd::Stop => {
                self.source = None;
                self.pending = None;
                self.ambient = false;
                self.voices = [MVoice::IDLE; 4];
                self.gain = 1.0;
                self.fade_gain = 0.0;
                // The next game starts with no tunes remembered.
                self.plan = Plan::fresh(0);
                self.reflect.set(false);
            }
            MusicCmd::Hurry(h) => self.pending_hurry = h,
            MusicCmd::Pause(p) => self.paused = p,
            MusicCmd::Reflect(on) => self.reflect.set(on),
        }
    }

    /// Paused, or holding still under the reflect cue.
    fn held(&self) -> bool {
        self.paused || self.reflect.wanted()
    }

    /// Whether the reflect cue's notes are sounding.
    pub fn reflecting(&self) -> bool {
        self.reflect.sounding()
    }

    pub fn now(&self) -> Now {
        match self.source {
            None => Now::Silent,
            Some(_) if self.ambient => Now::Ambient,
            Some(_) => match self.tune_idx {
                Some(n) => Now::Tune(n),
                None => Now::Title,
            },
        }
    }

    /// A tune playing on switches at its next bar line; otherwise the
    /// new music starts at once.
    fn request(&mut self, src: Source) {
        if self.source == Some(src) {
            self.pending = None;
        } else if self.source.is_some() && !self.ambient && !self.held() {
            self.pending = Some(src);
        } else {
            self.voices = [MVoice::IDLE; 4];
            self.countdown = 0.0;
            self.begin(src);
        }
    }

    fn begin(&mut self, src: Source) {
        self.source = Some(src);
        self.pending = None;
        self.ambient = false;
        match src {
            Source::Title => {
                // A new game starts with no tunes remembered, so the same
                // seeds open on the same tunes every game.
                self.plan = Plan::fresh(0);
                self.start_tune(&TITLE, None, 0);
            }
            Source::Loop(n) => self.start_tune(POOL[n], Some(n), 0),
            Source::Level(seed) => {
                // Carry the last tunes over so a level does not open
                // with one the last level played.
                self.plan = Plan::new(seed, self.plan.recent());
                self.amb_rng = Rng::new(seed ^ AMBIENCE_STREAM);
                self.advance();
            }
        }
    }

    fn start_tune(&mut self, tune: &'static Loop, idx: Option<usize>, passes: u32) {
        self.tune = tune;
        self.tune_idx = idx;
        self.passes_wanted = passes;
        self.passes = 0;
        self.step = 0;
        self.ambient = false;
    }

    /// Move a level's director to its next section.
    fn advance(&mut self) {
        match self.plan.next_section() {
            Section::Tune { tune, passes } => self.start_tune(POOL[tune], Some(tune), passes),
            Section::Ambient { secs } => {
                let (root, major) = self.tune.chords[0];
                self.ambient = true;
                if self.tunes_muted {
                    // The tune's last notes still ring; the gate now opens
                    // by the ambience and would let them through.
                    for v in &mut self.voices {
                        v.cut();
                    }
                }
                self.amb
                    .start(secs, root, major, &mut self.amb_rng, self.sr);
            }
        }
    }

    /// Samples in one straight step at the current tempo.
    fn base_step_len(&self) -> f32 {
        let mut s = self.sr * 60.0 / (self.tune.bpm * 4.0);
        if self.hurry {
            s /= HURRY_SPEEDUP;
        }
        s
    }

    /// Samples in `step`, with swing: the first eighth of each beat is
    /// longer, the second shorter, so a beat keeps its length.
    fn step_len(&self, step: usize) -> f32 {
        let s = self.base_step_len();
        let swing = self.tune.swing;
        if swing == 0.0 {
            s
        } else if step % 4 < 2 {
            s * (1.0 + swing)
        } else {
            s * (1.0 - swing)
        }
    }

    fn samples(&self, steps: f32) -> u32 {
        (steps * self.base_step_len()) as u32
    }

    fn trigger_step(&mut self, step: usize) {
        let l = self.tune;
        let bar = step / 16;
        let in_bar = step % 16;
        // Lead.
        let mut at = 0usize;
        for &(note, len) in l.lead {
            if at == step {
                if note != 0 {
                    let len = self.samples(len as f32 * 0.9);
                    let f = midi_hz(note);
                    self.voices[LEAD].start_lead(f, l.duty, len);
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
            b't' => Some(if major { 4 } else { 3 }),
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

    /// Step the tune by one sample. Once a level's tune has played its
    /// passes, the director moves on to the ambience instead, unless a
    /// request is waiting: that starts at the bar line just reached.
    fn tune_sample(&mut self) {
        if self.countdown <= 0.0 {
            if self.step >= self.tune.bars * 16 {
                self.step = 0;
                self.passes += 1;
                if self.pending.is_none()
                    && self.passes_wanted > 0
                    && self.passes >= self.passes_wanted
                {
                    self.advance();
                    return;
                }
            }
            if self.step.is_multiple_of(16)
                && let Some(src) = self.pending.take()
            {
                self.begin(src);
            }
            if self.step.is_multiple_of(4) {
                self.hurry = self.pending_hurry;
            }
            self.trigger_step(self.step);
            self.countdown += self.step_len(self.step);
            self.step += 1;
        }
        self.countdown -= 1.0;
    }

    /// Gain change per sample in a hold or resume ramp.
    fn ramp_step(&self) -> f32 {
        1.0 / (HOLD_RAMP * self.sr).max(1.0)
    }

    /// One sample of the notes fading out after a hold.
    fn fade_sample(&mut self) -> f32 {
        let g = self.fade_gain;
        let mut sum = 0.0;
        for v in &mut self.fade {
            sum += v.next(self.sr);
        }
        self.fade_gain = (g - self.ramp_step()).max(0.0);
        sum * g
    }

    /// `x`, the director's sound this sample, through the mute gate:
    /// open in a section whose mute is off.
    fn gated(&mut self, x: f32) -> f32 {
        let mutes = (self.tunes_muted, self.ambience_muted);
        let open = if self.ambient {
            !self.ambience_muted
        } else {
            !self.tunes_muted
        };
        let target = if open { 1.0 } else { 0.0 };
        if mutes != self.gate_mutes {
            self.gate_mutes = mutes;
            self.gate = target;
        } else if self.gate < target {
            self.gate = (self.gate + self.ramp_step()).min(1.0);
        } else if self.gate > target {
            self.gate = (self.gate - self.ramp_step()).max(0.0);
        }
        // Skipped when open, so the music renders bit for bit as before.
        if self.gate == 1.0 {
            x
        } else if self.gate == 0.0 {
            0.0
        } else {
            x * self.gate
        }
    }

    pub fn next_sample(&mut self) -> f32 {
        let cue = self.reflect.next(self.effects_busy);
        // The cue is music: the music mute silences it.
        let cue = if self.tunes_muted { 0.0 } else { cue };
        if self.source.is_none() {
            return cue;
        }
        if self.held() {
            if self.gain > 0.0 {
                // Fade out a copy of what is sounding; the director
                // itself stays exactly where it is.
                self.fade = self.voices;
                self.fade_gain = self.gain;
                self.gain = 0.0;
            }
            if self.fade_gain > 0.0 {
                let fade = self.fade_sample();
                return self.gated(fade) + cue;
            }
            return cue;
        }
        if !self.ambient {
            // A level's tune may end here and hand over to the ambience.
            self.tune_sample();
        }
        if self.ambient {
            self.hurry = self.pending_hurry;
            if !self
                .amb
                .step(&mut self.voices, &mut self.amb_rng, self.hurry)
            {
                self.advance();
                self.tune_sample();
            }
        }
        let mut sum = 0.0;
        for v in &mut self.voices {
            sum += v.next(self.sr);
        }
        // Ramp back in after a hold. Skipped at full level, so the tunes
        // render bit for bit as before.
        if self.gain < 1.0 {
            self.gain = (self.gain + self.ramp_step()).min(1.0);
            sum *= self.gain;
        }
        if self.fade_gain > 0.0 {
            sum += self.fade_sample();
        }
        let mut sum = self.gated(sum);
        // Left out when off, so the tunes render bit for bit as before.
        if !self.reflect.off() {
            sum += cue;
        }
        sum
    }
}

/// Render `passes` passes of a tune offline, music only, at full level.
/// `cmd` is `Play(Track::Title)` or `Loop(n)`.
pub fn render(cmd: MusicCmd, hurry: bool, passes: u32) -> Vec<f32> {
    let mut m = Music::new(RENDER_RATE);
    m.command(MusicCmd::Hurry(hurry));
    m.command(cmd);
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

/// Render `secs` of ambience in the key of `POOL[tune]`, music only.
pub fn render_ambient(tune: usize, seed: u64, secs: f32, hurry: bool) -> Vec<f32> {
    let sr = RENDER_RATE as f32;
    let mut amb = Ambience::IDLE;
    let mut rng = Rng::new(seed ^ AMBIENCE_STREAM);
    let mut voices = [MVoice::IDLE; 4];
    let (root, major) = POOL[tune].chords[0];
    amb.start(secs, root, major, &mut rng, sr);
    let mut out = Vec::new();
    while amb.step(&mut voices, &mut rng, hurry) {
        let s: f32 = voices.iter_mut().map(|v| v.next(sr)).sum();
        out.push(s * MUSIC_GAIN);
    }
    out
}

/// Render `secs` of a level's director with `seed`, music only.
pub fn render_level(seed: u64, secs: f32) -> Vec<f32> {
    let mut m = Music::new(RENDER_RATE);
    m.command(MusicCmd::Play(Track::Play(seed)));
    let n = (secs * RENDER_RATE as f32) as usize;
    (0..n).map(|_| m.next_sample() * MUSIC_GAIN).collect()
}

/// Render `secs` of the reflect cue alone, music only. It starts after
/// its half second of quiet.
pub fn render_reflect(secs: f32) -> Vec<f32> {
    let mut m = Music::new(RENDER_RATE);
    m.command(MusicCmd::Reflect(true));
    let n = (secs * RENDER_RATE as f32) as usize;
    (0..n).map(|_| m.next_sample() * MUSIC_GAIN).collect()
}

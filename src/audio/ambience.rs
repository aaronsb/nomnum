//! The ambience between tunes: a sparse, quiet bed on the music voices.
//!
//! Four lanes, one per music voice, each a small state machine stepped
//! at a 100 Hz control rate with no allocation:
//!
//! - **drone** (bass voice): a soft triangle on the last tune's tonic, now
//!   and then its fifth, held for seconds and faded in and out in a few
//!   volume steps;
//! - **blips** (lead voice): short arpeggio fragments in the tune's key at
//!   random gaps, and now and then a little chirp. Hurry halves the gaps;
//! - **texture** (drum voice): a wind gust, noise whose sample-and-hold
//!   rate drifts between rumble and hiss under a stepped swell, or a few
//!   footsteps walking by. One at a time, with long gaps;
//! - **creak** (arpeggio voice): rarely, a short wobbly sweep on a narrow
//!   pulse, like a door or a floorboard.
//!
//! Notes still start and stop hard; only the drone and the wind step
//! their volume. Nothing new starts that would run past the end of the
//! stretch, so the next tune begins on a clean slate.

use super::director::Rng;
use super::music::{ARP, BASS, DRUM, LEAD, MVoice, midi_hz};
use super::synth::Wave;

/// The ambience's numbers: times in seconds, levels as voice gains
/// (a tune's lead plays at 0.28 and its bass at 0.45).
pub mod params {
    /// Control rate: the lanes decide and step their levels this often.
    pub const TICK_SECS: f32 = 0.01;
    /// Nothing new starts that would end closer than this to the end.
    pub const END_MARGIN: f32 = 0.5;

    pub const DRONE_LEVEL: f32 = 0.11;
    pub const DRONE_FIRST: (f32, f32) = (0.8, 1.6);
    pub const DRONE_HOLD: (f32, f32) = (5.0, 9.0);
    pub const DRONE_GAP: (f32, f32) = (0.4, 1.5);
    /// Time to fade in and out, in `DRONE_STEPS` volume steps.
    pub const DRONE_FADE: f32 = 1.2;
    pub const DRONE_STEPS: f32 = 4.0;
    /// Chance a hold sits on the fifth (never twice running).
    pub const DRONE_FIFTH: f32 = 0.3;

    pub const BLIP_LEVEL: f32 = 0.06;
    pub const BLIP_DUTY: f32 = 0.25;
    pub const BLIP_FIRST: (f32, f32) = (1.0, 3.0);
    pub const BLIP_GAP: (f32, f32) = (1.0, 4.0);
    pub const BLIP_NOTES: (u32, u32) = (1, 4);
    pub const BLIP_LEN: (f32, f32) = (0.09, 0.14);
    /// Silence after each note of a fragment.
    pub const BLIP_SPACE: (f32, f32) = (0.03, 0.07);
    pub const CHIRP_CHANCE: f32 = 0.12;
    pub const CHIRP_LEN: f32 = 0.035;
    /// Hurry multiplies the gaps between fragments by this…
    pub const HURRY_GAP: f32 = 0.5;
    /// …and divides their note lengths by this.
    pub const HURRY_NOTE: f32 = 1.2;

    pub const TEXTURE_FIRST: (f32, f32) = (2.0, 6.0);
    pub const TEXTURE_GAP: (f32, f32) = (3.0, 9.0);
    /// Chances a texture event is a gust or a walk; otherwise nothing.
    pub const WIND_CHANCE: f32 = 0.45;
    pub const WALK_CHANCE: f32 = 0.45;

    pub const WIND_LEVEL: (f32, f32) = (0.05, 0.08);
    pub const WIND_RISE: (f32, f32) = (1.0, 3.0);
    pub const WIND_HOLD: (f32, f32) = (0.0, 1.0);
    pub const WIND_FALL: (f32, f32) = (1.0, 3.0);
    pub const WIND_STEPS: f32 = 6.0;
    /// Noise sample-and-hold rate, Hz: low rumbles, high hisses.
    pub const WIND_RATE: (f32, f32) = (250.0, 6000.0);
    /// How often the rate picks a new target, and how far (in log
    /// frequency) it glides toward it each tick.
    pub const WIND_RETARGET: (f32, f32) = (0.3, 1.0);
    pub const WIND_GLIDE: f32 = 0.04;

    pub const WALK_STEPS: (u32, u32) = (4, 8);
    pub const WALK_PERIOD: (f32, f32) = (0.45, 0.55);
    /// Chance a walk fades in and out, as if passing by.
    pub const WALK_PASSING: f32 = 0.5;
    /// A step is a low triangle thump or a short noise scuff.
    pub const THUMP_LEVEL: f32 = 0.16;
    pub const THUMP_HZ: (f32, f32) = (110.0, 50.0);
    pub const THUMP_LEN: f32 = 0.07;
    pub const SCUFF_LEVEL: f32 = 0.07;
    pub const SCUFF_HZ: (f32, f32) = (900.0, 250.0);
    pub const SCUFF_LEN: f32 = 0.045;

    pub const CREAK_FIRST: (f32, f32) = (8.0, 25.0);
    pub const CREAK_GAP: (f32, f32) = (15.0, 35.0);
    pub const CREAK_CHANCE: f32 = 0.6;
    pub const CREAK_LEVEL: f32 = 0.05;
    pub const CREAK_LEN: (f32, f32) = (0.3, 0.8);
    pub const CREAK_HZ: (f32, f32) = (160.0, 380.0);
    /// The sweep ends at the start pitch times this.
    pub const CREAK_BEND: (f32, f32) = (0.75, 1.35);
    pub const CREAK_DUTY: (f32, f32) = (0.06, 0.125);
    /// Pitch wobble depth (fraction) and rate (Hz).
    pub const CREAK_WOBBLE: (f32, f32) = (0.03, 0.07);
    pub const CREAK_WOBBLE_HZ: (f32, f32) = (5.0, 11.0);
}

use params::*;

fn ticks(secs: f32) -> u32 {
    (secs / TICK_SECS).round() as u32
}

fn ticks_in(rng: &mut Rng, (lo, hi): (f32, f32)) -> u32 {
    ticks(rng.range(lo, hi))
}

/// Log-uniform in [lo, hi).
fn log_range(rng: &mut Rng, (lo, hi): (f32, f32)) -> f32 {
    lo * (hi / lo).powf(rng.unit())
}

/// One note of a blip fragment, in ticks.
#[derive(Clone, Copy)]
struct Note {
    f0: f32,
    f1: f32,
    len: u32,
    /// Ticks from this note's start to the next one's.
    after: u32,
}

impl Note {
    const NONE: Note = Note {
        f0: 0.0,
        f1: 0.0,
        len: 0,
        after: 0,
    };
}

#[derive(Clone, Copy)]
enum Texture {
    Idle {
        wait: u32,
    },
    Wind {
        t: u32,
        rise: u32,
        hold: u32,
        fall: u32,
        peak: f32,
        rate: f32,
        target: f32,
        retarget: u32,
    },
    Walk {
        left: u32,
        steps: u32,
        wait: u32,
        period: u32,
        thump: bool,
        passing: bool,
    },
}

pub struct Ambience {
    tick_len: f32,
    countdown: f32,
    /// Ticks left in the stretch.
    left: u32,
    /// The key: tonic pitch class and mode.
    tonic: u8,
    major: bool,
    drone_wait: u32,
    drone_t: u32,
    /// Length of the drone note sounding now, 0 when none.
    drone_len: u32,
    drone_fifth: bool,
    /// Ticks to the next fragment, counted faster in Hurry.
    blip_wait: f32,
    frag: [Note; 4],
    frag_n: usize,
    frag_i: usize,
    frag_wait: u32,
    texture: Texture,
    creak_wait: u32,
    /// Events started so far in this stretch (for tests and the report).
    pub counts: Counts,
}

/// How many of each event a stretch has started.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub drones: u32,
    pub fragments: u32,
    pub chirps: u32,
    pub gusts: u32,
    pub walks: u32,
    pub creaks: u32,
}

impl Ambience {
    pub const IDLE: Ambience = Ambience {
        tick_len: 1.0,
        countdown: 0.0,
        left: 0,
        tonic: 0,
        major: true,
        drone_wait: 0,
        drone_t: 0,
        drone_len: 0,
        drone_fifth: false,
        blip_wait: 0.0,
        frag: [Note::NONE; 4],
        frag_n: 0,
        frag_i: 0,
        frag_wait: 0,
        texture: Texture::Idle { wait: 0 },
        creak_wait: 0,
        counts: Counts {
            drones: 0,
            fragments: 0,
            chirps: 0,
            gusts: 0,
            walks: 0,
            creaks: 0,
        },
    };

    /// Begin a stretch of `secs` in the key of `root` (any octave).
    pub fn start(&mut self, secs: f32, root: u8, major: bool, rng: &mut Rng, sr: f32) {
        *self = Ambience {
            tick_len: sr * TICK_SECS,
            left: ticks(secs),
            tonic: root % 12,
            major,
            drone_wait: ticks_in(rng, DRONE_FIRST),
            blip_wait: ticks_in(rng, BLIP_FIRST) as f32,
            texture: Texture::Idle {
                wait: ticks_in(rng, TEXTURE_FIRST),
            },
            creak_wait: ticks_in(rng, CREAK_FIRST),
            ..Ambience::IDLE
        };
    }

    /// Advance one sample. False once the stretch is over.
    pub fn step(&mut self, v: &mut [MVoice; 4], rng: &mut Rng, hurry: bool) -> bool {
        if self.countdown <= 0.0 {
            if self.left == 0 {
                return false;
            }
            self.left -= 1;
            self.drone(v, rng);
            self.blips(v, rng, hurry);
            self.texture(v, rng);
            self.creak(v, rng);
            self.countdown += self.tick_len;
        }
        self.countdown -= 1.0;
        true
    }

    fn samples(&self, ticks: u32) -> u32 {
        (ticks as f32 * self.tick_len) as u32
    }

    /// Whether something `len` ticks long ends before the margin.
    fn fits(&self, len: u32) -> bool {
        len + ticks(END_MARGIN) <= self.left
    }

    fn drone(&mut self, v: &mut [MVoice; 4], rng: &mut Rng) {
        if self.drone_len > 0 {
            self.drone_t += 1;
            if self.drone_t >= self.drone_len {
                self.drone_len = 0;
                self.drone_wait = ticks_in(rng, DRONE_GAP);
                return;
            }
            let fade = ticks(DRONE_FADE) as f32;
            let t = self.drone_t as f32;
            let env = (t / fade).min((self.drone_len as f32 - t) / fade).min(1.0);
            v[BASS].level = DRONE_LEVEL * (env * DRONE_STEPS).floor() / DRONE_STEPS;
        } else if self.drone_wait > 0 {
            self.drone_wait -= 1;
        } else {
            let hold = ticks_in(rng, DRONE_HOLD).min(self.left.saturating_sub(ticks(END_MARGIN)));
            if hold < 2 * ticks(DRONE_FADE) {
                self.drone_wait = u32::MAX;
                return;
            }
            self.drone_fifth = !self.drone_fifth && rng.chance(DRONE_FIFTH);
            let note = 48 + self.tonic + if self.drone_fifth { 7 } else { 0 };
            let f = midi_hz(note);
            let len = self.samples(hold);
            v[BASS].start(Wave::Triangle, f, f, 0.5, 0.0, len);
            self.drone_len = hold;
            self.drone_t = 0;
            self.counts.drones += 1;
        }
    }

    fn blips(&mut self, v: &mut [MVoice; 4], rng: &mut Rng, hurry: bool) {
        if self.frag_i < self.frag_n {
            if self.frag_wait > 0 {
                self.frag_wait -= 1;
                return;
            }
            let n = self.frag[self.frag_i];
            let len = self.samples(n.len);
            v[LEAD].start(Wave::Pulse, n.f0, n.f1, BLIP_DUTY, BLIP_LEVEL, len);
            self.frag_wait = n.after.saturating_sub(1);
            self.frag_i += 1;
            return;
        }
        if self.blip_wait > 0.0 {
            self.blip_wait -= if hurry { 1.0 / HURRY_GAP } else { 1.0 };
            return;
        }
        self.blip_wait = ticks_in(rng, BLIP_GAP) as f32;
        let squeeze = if hurry { HURRY_NOTE } else { 1.0 };
        let mut frag = [Note::NONE; 4];
        let chirp = rng.chance(CHIRP_CHANCE);
        let n = if chirp {
            let f = midi_hz(84 + self.tonic);
            let len = ticks(CHIRP_LEN).max(1);
            let chirp = Note {
                f0: f,
                f1: f * 1.5,
                len,
                after: 2 * len,
            };
            frag[0] = chirp;
            frag[1] = chirp;
            2
        } else {
            let scale: [u8; 5] = if self.major {
                [0, 2, 4, 7, 9]
            } else {
                [0, 3, 5, 7, 10]
            };
            let n = rng.between(BLIP_NOTES.0, BLIP_NOTES.1) as usize;
            // Scale degrees from the tonic at C4; 5..10 is octave five.
            let mut d = 5 + rng.below(5) as i32;
            for note in frag.iter_mut().take(n) {
                let midi = 60 + self.tonic + 12 * (d / 5) as u8 + scale[(d % 5) as usize];
                let f = midi_hz(midi);
                let len = ticks(rng.range(BLIP_LEN.0, BLIP_LEN.1) / squeeze).max(1);
                let space = ticks(rng.range(BLIP_SPACE.0, BLIP_SPACE.1) / squeeze);
                *note = Note {
                    f0: f,
                    f1: f,
                    len,
                    after: len + space,
                };
                let jump = [-2, -1, 1, 2][rng.below(4) as usize];
                d = (d + jump).clamp(3, 11);
            }
            n
        };
        let total: u32 = frag[..n].iter().map(|n| n.after).sum();
        if self.fits(total) {
            self.frag = frag;
            self.frag_n = n;
            self.frag_i = 0;
            self.frag_wait = 0;
            if chirp {
                self.counts.chirps += 1;
            } else {
                self.counts.fragments += 1;
            }
        }
    }

    fn texture(&mut self, v: &mut [MVoice; 4], rng: &mut Rng) {
        let gap = |rng: &mut Rng| Texture::Idle {
            wait: ticks_in(rng, TEXTURE_GAP),
        };
        self.texture = match self.texture {
            Texture::Idle { wait } if wait > 0 => Texture::Idle { wait: wait - 1 },
            Texture::Idle { .. } => {
                let roll = rng.unit();
                if roll < WIND_CHANCE {
                    let rise = ticks_in(rng, WIND_RISE);
                    let hold = ticks_in(rng, WIND_HOLD);
                    let fall = ticks_in(rng, WIND_FALL);
                    let peak = rng.range(WIND_LEVEL.0, WIND_LEVEL.1);
                    let rate = log_range(rng, WIND_RATE);
                    let len = rise + hold + fall;
                    if self.fits(len) {
                        let samples = self.samples(len);
                        v[DRUM].start(Wave::Noise, rate, rate, 0.5, 0.0, samples);
                        self.counts.gusts += 1;
                        Texture::Wind {
                            t: 0,
                            rise,
                            hold,
                            fall,
                            peak,
                            rate,
                            target: rate,
                            retarget: 0,
                        }
                    } else {
                        gap(rng)
                    }
                } else if roll < WIND_CHANCE + WALK_CHANCE {
                    let steps = rng.between(WALK_STEPS.0, WALK_STEPS.1);
                    let period = ticks_in(rng, WALK_PERIOD);
                    let thump = rng.chance(0.5);
                    let passing = rng.chance(WALK_PASSING);
                    if self.fits(steps * period) {
                        self.counts.walks += 1;
                        Texture::Walk {
                            left: steps,
                            steps,
                            wait: 0,
                            period,
                            thump,
                            passing,
                        }
                    } else {
                        gap(rng)
                    }
                } else {
                    gap(rng)
                }
            }
            Texture::Wind {
                t,
                rise,
                hold,
                fall,
                peak,
                rate,
                target,
                retarget,
            } => {
                let t = t + 1;
                if t >= rise + hold + fall {
                    gap(rng)
                } else {
                    let env = if t < rise {
                        t as f32 / rise as f32
                    } else if t < rise + hold {
                        1.0
                    } else {
                        (rise + hold + fall - t) as f32 / fall.max(1) as f32
                    };
                    let (target, retarget) = if retarget == 0 {
                        (log_range(rng, WIND_RATE), ticks_in(rng, WIND_RETARGET))
                    } else {
                        (target, retarget - 1)
                    };
                    let rate = rate * (target / rate).powf(WIND_GLIDE);
                    // Stronger gusts hiss more.
                    let f = rate * (0.6 + 0.8 * env);
                    v[DRUM].level = peak * (env * WIND_STEPS).floor() / WIND_STEPS;
                    v[DRUM].f0 = f;
                    v[DRUM].f1 = f;
                    Texture::Wind {
                        t,
                        rise,
                        hold,
                        fall,
                        peak,
                        rate,
                        target,
                        retarget,
                    }
                }
            }
            Texture::Walk { left: 0, .. } => gap(rng),
            Texture::Walk {
                left,
                steps,
                wait,
                period,
                thump,
                passing,
            } => {
                if wait > 0 {
                    Texture::Walk {
                        left,
                        steps,
                        wait: wait - 1,
                        period,
                        thump,
                        passing,
                    }
                } else {
                    let i = steps - left;
                    let pos = (i as f32 + 0.5) / steps as f32;
                    let near = if passing {
                        0.25 + 0.75 * (1.0 - (2.0 * pos - 1.0).abs())
                    } else {
                        1.0
                    };
                    let foot = if i % 2 == 0 { 1.0 } else { 0.8 };
                    let (wave, (f0, f1), level, secs) = if thump {
                        (Wave::Triangle, THUMP_HZ, THUMP_LEVEL, THUMP_LEN)
                    } else {
                        (Wave::Noise, SCUFF_HZ, SCUFF_LEVEL, SCUFF_LEN)
                    };
                    let len = self.samples(ticks(secs));
                    v[DRUM].start(wave, f0, f1, 0.5, level * near * foot, len);
                    Texture::Walk {
                        left: left - 1,
                        steps,
                        wait: period.saturating_sub(1),
                        period,
                        thump,
                        passing,
                    }
                }
            }
        };
    }

    fn creak(&mut self, v: &mut [MVoice; 4], rng: &mut Rng) {
        if self.creak_wait > 0 {
            self.creak_wait -= 1;
            return;
        }
        self.creak_wait = ticks_in(rng, CREAK_GAP);
        let play = rng.chance(CREAK_CHANCE);
        let len = ticks_in(rng, CREAK_LEN);
        let f0 = rng.range(CREAK_HZ.0, CREAK_HZ.1);
        let f1 = f0 * rng.range(CREAK_BEND.0, CREAK_BEND.1);
        let duty = rng.range(CREAK_DUTY.0, CREAK_DUTY.1);
        let depth = rng.range(CREAK_WOBBLE.0, CREAK_WOBBLE.1);
        let hz = rng.range(CREAK_WOBBLE_HZ.0, CREAK_WOBBLE_HZ.1);
        if play && self.fits(len) {
            let samples = self.samples(len);
            v[ARP].start(Wave::Pulse, f0, f1, duty, CREAK_LEVEL, samples);
            v[ARP].wobble(depth, hz);
            self.counts.creaks += 1;
        }
    }
}

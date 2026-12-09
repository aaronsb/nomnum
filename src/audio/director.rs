//! The music director's plan: which section comes next in a level.
//!
//! A level alternates a tune, played once or twice through, with a quiet
//! ambient stretch, then a different tune, and so on. Every choice comes
//! from a seeded generator, so a seed always gives the same level of
//! music, given the same last tunes to avoid. The plan is plain data
//! with no allocation; `music` steps through it inside the audio
//! callback.

use super::tunes::POOL;

/// The director's numbers. They shape the sound, not the game, so they
/// live here rather than in the tuning crate.
pub mod params {
    /// Fewest and most passes through a tune before the ambience.
    pub const TUNE_PASSES: (u32, u32) = (1, 2);
    /// Shortest and longest ambient stretch, in seconds.
    pub const AMBIENT_SECS: (f32, f32) = (15.0, 40.0);
    /// A new tune is never one of this many tunes played last.
    pub const AVOID_RECENT: usize = 2;
}

const NONE: usize = usize::MAX;
/// Mixed into the level seed so the plan and the ambience draw from
/// separate streams.
const PLAN_STREAM: u64 = 0x6d75_7369_635f_706c;
pub const AMBIENCE_STREAM: u64 = 0x616d_6269_656e_6365;

/// A small seeded generator (SplitMix64): no allocation, same numbers
/// on every platform.
#[derive(Clone, Copy, Debug)]
pub struct Rng(u64);

impl Rng {
    pub const fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform in [lo, hi).
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    /// Uniform in 0..n (n > 0).
    pub fn below(&mut self, n: u32) -> u32 {
        (((self.next_u64() >> 32) * n as u64) >> 32) as u32
    }

    /// Uniform in lo..=hi.
    pub fn between(&mut self, lo: u32, hi: u32) -> u32 {
        lo + self.below(hi - lo + 1)
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
}

/// One stretch of a level's music.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Section {
    /// `POOL[tune]`, played `passes` times through.
    Tune { tune: usize, passes: u32 },
    /// Ambience for this many seconds.
    Ambient { secs: f32 },
}

/// The endless sequence of sections for one level: tune, ambience, tune…
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    rng: Rng,
    /// The last tunes played, newest first.
    recent: [usize; params::AVOID_RECENT],
    tune_next: bool,
}

impl Plan {
    /// A level's plan. `recent` holds the tunes the previous level played
    /// last, newest first, so a new level does not open with one of them.
    pub fn new(seed: u64, recent: [usize; params::AVOID_RECENT]) -> Plan {
        Plan {
            rng: Rng::new(seed ^ PLAN_STREAM),
            recent,
            tune_next: true,
        }
    }

    /// A plan with no history.
    pub fn fresh(seed: u64) -> Plan {
        Plan::new(seed, [NONE; params::AVOID_RECENT])
    }

    pub fn recent(&self) -> [usize; params::AVOID_RECENT] {
        self.recent
    }

    /// Pick uniformly among the tunes not played recently.
    fn pick_tune(&mut self) -> usize {
        let fresh = |i: &usize| !self.recent.contains(i);
        let count = (0..POOL.len()).filter(fresh).count() as u32;
        let k = self.rng.below(count) as usize;
        let tune = (0..POOL.len()).filter(fresh).nth(k).unwrap_or(0);
        self.recent.rotate_right(1);
        self.recent[0] = tune;
        tune
    }

    pub fn next_section(&mut self) -> Section {
        let tune_next = self.tune_next;
        self.tune_next = !tune_next;
        if tune_next {
            let tune = self.pick_tune();
            let (lo, hi) = params::TUNE_PASSES;
            let passes = self.rng.between(lo, hi);
            Section::Tune { tune, passes }
        } else {
            let (lo, hi) = params::AMBIENT_SECS;
            Section::Ambient {
                secs: self.rng.range(lo, hi),
            }
        }
    }
}

impl Iterator for Plan {
    type Item = Section;
    fn next(&mut self) -> Option<Section> {
        Some(self.next_section())
    }
}

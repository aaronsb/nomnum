//! The tunes: original compositions as plain data.
//!
//! A bar is 16 sixteenth-note steps. Chords give the bass root (MIDI
//! note) and quality for each bar; the bass and arpeggio follow them.
//! The first chord is the tune's key, which the ambience after it uses.

/// One tune.
pub struct Loop {
    /// A word or two on the feel, for the docs and the tests' report.
    pub name: &'static str,
    /// Calm tempo in quarter notes per minute.
    pub bpm: f32,
    /// Swing: each beat's first eighth lasts `1 + swing` of its straight
    /// length and the second `1 - swing`. 0.0 plays straight.
    pub swing: f32,
    pub bars: usize,
    /// Lead pulse duty cycle.
    pub duty: f32,
    /// Per bar: bass root (MIDI) and whether the chord is major.
    pub chords: &'static [(u8, bool)],
    /// Lead melody as (MIDI note, length in steps); note 0 is a rest.
    /// Lengths sum to `bars * 16`.
    pub lead: &'static [(u8, u8)],
    /// Bass pattern per bar, 16 chars, cycled: `r` root, `o` octave,
    /// `f` fifth, `t` the chord's third, `.` nothing. Each hit lasts two steps.
    pub bass: &'static str,
    /// Drum patterns, 16 chars each, cycled by bar: `k` kick, `s` snare,
    /// `h` hat, `.` nothing.
    pub drums: &'static [&'static str],
}

const C5: u8 = 72;
const D5: u8 = 74;
const DS5: u8 = 75;
const EB5: u8 = 75;
const E5: u8 = 76;
const F5: u8 = 77;
const FS5: u8 = 78;
const G5: u8 = 79;
const GS5: u8 = 80;
const A5: u8 = 81;
const BB5: u8 = 82;
const B5: u8 = 83;
const C6: u8 = 84;
const CS6: u8 = 85;
const D6: u8 = 86;
const DS6: u8 = 87;
const EB6: u8 = 87;
const E6: u8 = 88;
const F6: u8 = 89;
const FS6: u8 = 90;
const G6: u8 = 91;
const R: u8 = 0;

/// Title screen: F major, relaxed and playful.
pub const TITLE: Loop = Loop {
    name: "relaxed, playful",
    swing: 0.0,
    bpm: 116.0,
    bars: 8,
    duty: 0.5,
    chords: &[
        (41, true),
        (38, false),
        (46, true),
        (36, true),
        (41, true),
        (38, false),
        (46, true),
        (36, true),
    ],
    lead: &[
        (A5, 4),
        (C6, 4),
        (F6, 4),
        (C6, 4),
        (D6, 4),
        (A5, 4),
        (F6, 4),
        (D6, 4),
        (BB5, 2),
        (D6, 2),
        (F6, 4),
        (D6, 4),
        (BB5, 2),
        (D6, 2),
        (C6, 2),
        (E6, 2),
        (G6, 4),
        (E6, 4),
        (C6, 4),
        (F6, 3),
        (E6, 1),
        (F6, 2),
        (C6, 2),
        (A5, 4),
        (C6, 4),
        (D6, 3),
        (C6, 1),
        (D6, 2),
        (A5, 2),
        (F5, 4),
        (A5, 4),
        (BB5, 4),
        (D6, 4),
        (F6, 4),
        (D6, 2),
        (BB5, 2),
        (G5, 2),
        (C6, 2),
        (E6, 4),
        (D6, 2),
        (C6, 2),
        (R, 4),
    ],
    bass: "r.r.o.r.r.r.o.r.",
    drums: &[
        "k.......s.......",
        "k...h...s...h...",
        "k.......s.......",
        "k...h...s.h.h.s.",
    ],
};

/// Level loop 0: C major, bright and driving.
pub const PLAY_0: Loop = Loop {
    name: "bright, driving",
    swing: 0.0,
    bpm: 132.0,
    bars: 8,
    duty: 0.25,
    chords: &[
        (36, true),
        (45, false),
        (41, true),
        (43, true),
        (36, true),
        (45, false),
        (41, true),
        (43, true),
    ],
    lead: &[
        (E5, 2),
        (G5, 2),
        (C6, 4),
        (G5, 2),
        (E5, 2),
        (G5, 4),
        (A5, 2),
        (E5, 2),
        (C6, 4),
        (A5, 2),
        (E5, 2),
        (A5, 4),
        (F5, 2),
        (A5, 2),
        (C6, 4),
        (A5, 2),
        (F5, 2),
        (A5, 4),
        (G5, 2),
        (B5, 2),
        (D6, 4),
        (B5, 2),
        (G5, 2),
        (B5, 4),
        (E6, 4),
        (D6, 2),
        (C6, 2),
        (G5, 4),
        (E5, 4),
        (C6, 4),
        (B5, 2),
        (A5, 2),
        (E5, 4),
        (A5, 4),
        (A5, 2),
        (C6, 2),
        (F6, 4),
        (E6, 2),
        (C6, 2),
        (A5, 4),
        (D6, 2),
        (B5, 2),
        (G5, 2),
        (B5, 2),
        (D6, 4),
        (R, 4),
    ],
    bass: "r.r.o.r.r.r.o.f.",
    drums: &[
        "k.h.s.h.k.h.s.h.",
        "k.h.s.h.k.k.s.h.",
        "k.h.s.h.k.h.s.h.",
        "k.h.s.h.k.h.s.ss",
    ],
};

/// Level loop 1: A minor, bouncy and syncopated.
pub const PLAY_1: Loop = Loop {
    name: "bouncy, syncopated",
    swing: 0.0,
    bpm: 120.0,
    bars: 8,
    duty: 0.125,
    chords: &[
        (45, false),
        (41, true),
        (36, true),
        (43, true),
        (45, false),
        (41, true),
        (38, false),
        (40, true),
    ],
    lead: &[
        (A5, 3),
        (E5, 3),
        (A5, 2),
        (C6, 4),
        (B5, 2),
        (A5, 2),
        (A5, 3),
        (F5, 3),
        (A5, 2),
        (C6, 4),
        (A5, 2),
        (F5, 2),
        (G5, 3),
        (E5, 3),
        (G5, 2),
        (C6, 4),
        (G5, 2),
        (E5, 2),
        (D6, 3),
        (B5, 3),
        (G5, 2),
        (B5, 4),
        (D6, 2),
        (R, 2),
        (E6, 2),
        (R, 2),
        (E6, 2),
        (D6, 2),
        (C6, 4),
        (A5, 4),
        (C6, 2),
        (R, 2),
        (C6, 2),
        (A5, 2),
        (F5, 4),
        (A5, 4),
        (D6, 3),
        (A5, 3),
        (F5, 2),
        (A5, 2),
        (D6, 4),
        (R, 2),
        (E6, 2),
        (GS5, 2),
        (B5, 2),
        (GS5, 2),
        (E5, 4),
        (B5, 2),
        (R, 2),
    ],
    bass: "r..ro.r.r..ro.f.",
    drums: &[
        "k..hs..hk.h.s..h",
        "k..hs..hk.k.s.hh",
        "k..hs..hk.h.s..h",
        "k..hs.khk.h.s.ss",
    ],
};

/// Level loop 2: D major, march-like and cheerful.
pub const PLAY_2: Loop = Loop {
    name: "march-like, cheerful",
    swing: 0.0,
    bpm: 124.0,
    bars: 8,
    duty: 0.5,
    chords: &[
        (38, true),
        (47, false),
        (43, true),
        (45, true),
        (38, true),
        (43, true),
        (40, false),
        (45, true),
    ],
    lead: &[
        (D6, 4),
        (A5, 2),
        (FS5, 2),
        (A5, 4),
        (D6, 4),
        (D6, 4),
        (B5, 2),
        (FS5, 2),
        (B5, 4),
        (FS5, 4),
        (B5, 4),
        (G5, 2),
        (D5, 2),
        (G5, 4),
        (B5, 4),
        (CS6, 4),
        (A5, 2),
        (E5, 2),
        (A5, 2),
        (CS6, 2),
        (E6, 4),
        (FS6, 2),
        (E6, 2),
        (D6, 4),
        (A5, 4),
        (FS5, 4),
        (G5, 2),
        (B5, 2),
        (D6, 4),
        (B5, 4),
        (G5, 4),
        (E6, 4),
        (B5, 2),
        (G5, 2),
        (B5, 2),
        (E6, 2),
        (G6, 4),
        (E6, 2),
        (CS6, 2),
        (A5, 2),
        (CS6, 2),
        (E6, 4),
        (R, 4),
    ],
    bass: "r.o.r.o.r.o.rof.",
    drums: &[
        "k...s...k..ks...",
        "k...s...k...s.sh",
        "k...s...k..ks...",
        "k.h.s.h.k.h.s.ss",
    ],
};

// The tunes below are written one bar per line.

/// Level tune 3: B-flat major, a lazy swing.
#[rustfmt::skip]
pub const PLAY_3: Loop = Loop {
    name: "lazy swing",
    bpm: 104.0,
    swing: 0.3,
    bars: 8,
    duty: 0.25,
    chords: &[
        (46, true), (43, false), (36, false), (41, true),
        (46, true), (39, true), (41, true), (46, true),
    ],
    lead: &[
        (F5, 2), (G5, 2), (BB5, 4), (G5, 2), (F5, 2), (D5, 4),
        (G5, 2), (BB5, 2), (D6, 4), (C6, 2), (BB5, 2), (G5, 4),
        (G5, 2), (EB5, 2), (C5, 4), (EB5, 2), (G5, 2), (BB5, 4),
        (A5, 4), (C6, 2), (A5, 2), (F5, 6), (R, 2),
        (D6, 2), (C6, 2), (BB5, 2), (F5, 2), (G5, 2), (BB5, 2), (D6, 4),
        (EB6, 4), (D6, 2), (C6, 2), (BB5, 2), (G5, 2), (EB5, 4),
        (F5, 2), (A5, 2), (C6, 2), (EB6, 2), (D6, 2), (C6, 2), (A5, 4),
        (BB5, 6), (F5, 2), (BB5, 4), (R, 4),
    ],
    bass: "r...f...r...f.t.",
    drums: &[
        "k...h.h.s...h.h.",
        "k...h.h.s.k.h.h.",
    ],
};

/// Level tune 4: D minor, slow and mysterious.
#[rustfmt::skip]
pub const PLAY_4: Loop = Loop {
    name: "mysterious",
    bpm: 108.0,
    swing: 0.0,
    bars: 8,
    duty: 0.125,
    chords: &[
        (38, false), (46, true), (43, false), (45, true),
        (38, false), (43, false), (46, true), (45, true),
    ],
    lead: &[
        (D6, 6), (A5, 2), (F5, 4), (R, 4),
        (F5, 2), (BB5, 2), (D6, 6), (C6, 2), (R, 4),
        (BB5, 4), (A5, 2), (G5, 2), (D5, 6), (R, 2),
        (CS6, 4), (E5, 2), (A5, 2), (CS6, 2), (E6, 2), (R, 4),
        (F6, 6), (E6, 2), (D6, 4), (A5, 4),
        (BB5, 2), (R, 2), (BB5, 2), (A5, 2), (G5, 4), (D5, 4),
        (F5, 2), (BB5, 2), (D6, 2), (F6, 2), (E6, 4), (D6, 4),
        (CS6, 6), (E5, 2), (A5, 4), (R, 4),
    ],
    bass: "r.....r.r.....f.",
    drums: &[
        "k.......k..h....",
        "k.......k..h..h.",
        "k.......k..h....",
        "k.....h.k..hs.h.",
    ],
};

/// Level tune 5: G major, a marching band with dotted rhythms.
#[rustfmt::skip]
pub const PLAY_5: Loop = Loop {
    name: "marching",
    bpm: 112.0,
    swing: 0.0,
    bars: 12,
    duty: 0.5,
    chords: &[
        (43, true), (36, true), (38, true), (43, true),
        (43, true), (36, true), (38, true), (43, true),
        (40, false), (36, true), (38, true), (43, true),
    ],
    lead: &[
        (D5, 3), (D5, 1), (G5, 4), (B5, 4), (G5, 4),
        (C6, 3), (B5, 1), (A5, 4), (G5, 4), (E5, 4),
        (D5, 3), (FS5, 1), (A5, 4), (D6, 4), (C6, 4),
        (B5, 4), (A5, 2), (G5, 2), (G5, 4), (R, 4),
        (B5, 3), (B5, 1), (D6, 4), (B5, 4), (G5, 4),
        (E6, 3), (D6, 1), (C6, 4), (G5, 4), (E5, 4),
        (FS5, 3), (A5, 1), (D6, 4), (C6, 2), (B5, 2), (A5, 4),
        (G5, 4), (D5, 4), (G5, 4), (R, 4),
        (E5, 3), (G5, 1), (B5, 4), (E6, 4), (B5, 4),
        (C6, 3), (E6, 1), (G6, 4), (E6, 4), (C6, 4),
        (D6, 3), (D6, 1), (FS6, 4), (E6, 2), (D6, 2), (C6, 4),
        (B5, 4), (G5, 2), (D5, 2), (G5, 4), (R, 4),
    ],
    bass: "r...f...r...f...",
    drums: &[
        "k...s...k...s...",
        "k...s...k...s.s.",
        "k...s...k...s...",
        "k...s.s.k.s.ssss",
    ],
};

/// Level tune 6: A major, bouncy staccato over octave-jumping bass.
#[rustfmt::skip]
pub const PLAY_6: Loop = Loop {
    name: "bouncy",
    bpm: 136.0,
    swing: 0.0,
    bars: 8,
    duty: 0.25,
    chords: &[
        (45, true), (42, false), (38, true), (40, true),
        (45, true), (37, false), (38, true), (40, true),
    ],
    lead: &[
        (A5, 1), (R, 1), (CS6, 1), (R, 1), (E6, 2), (CS6, 2), (A5, 1), (R, 1), (E5, 1), (R, 1), (A5, 4),
        (A5, 1), (R, 1), (CS6, 1), (R, 1), (FS6, 2), (E6, 2), (CS6, 2), (A5, 2), (FS5, 4),
        (FS5, 1), (R, 1), (A5, 1), (R, 1), (D6, 2), (FS6, 2), (E6, 2), (D6, 2), (A5, 4),
        (GS5, 2), (B5, 2), (E6, 4), (D6, 2), (CS6, 2), (B5, 4),
        (E6, 1), (R, 1), (E6, 1), (R, 1), (CS6, 2), (A5, 2), (E6, 2), (FS6, 2), (E6, 4),
        (GS5, 1), (R, 1), (GS5, 1), (R, 1), (E5, 2), (GS5, 2), (CS6, 2), (E6, 2), (CS6, 4),
        (D6, 2), (FS6, 2), (E6, 2), (D6, 2), (CS6, 2), (B5, 2), (A5, 4),
        (B5, 2), (GS5, 2), (E5, 2), (GS5, 2), (B5, 4), (R, 4),
    ],
    bass: "r.o.r.o.r.o.r.o.",
    drums: &[
        "k.hks.h.k.hks.h.",
        "k.hks.h.k.hks.hh",
    ],
};

/// Level tune 7: E minor, sneaking on tiptoe with a light shuffle.
#[rustfmt::skip]
pub const PLAY_7: Loop = Loop {
    name: "sneaky",
    bpm: 116.0,
    swing: 0.15,
    bars: 12,
    duty: 0.125,
    chords: &[
        (40, false), (40, false), (36, true), (47, true),
        (40, false), (40, false), (45, false), (47, true),
        (36, true), (38, true), (47, true), (40, false),
    ],
    lead: &[
        (E5, 1), (R, 1), (G5, 1), (R, 1), (B5, 1), (R, 3), (A5, 1), (R, 1), (G5, 1), (R, 1), (FS5, 2), (R, 2),
        (E5, 1), (R, 1), (G5, 1), (R, 1), (B5, 1), (R, 1), (E6, 2), (DS6, 2), (B5, 2), (R, 4),
        (C6, 1), (R, 1), (B5, 1), (R, 1), (A5, 1), (R, 1), (G5, 2), (E5, 4), (R, 4),
        (DS5, 2), (FS5, 2), (A5, 2), (B5, 2), (R, 2), (B5, 1), (R, 1), (B5, 4),
        (E5, 1), (R, 1), (G5, 1), (R, 1), (B5, 1), (R, 3), (A5, 1), (R, 1), (G5, 1), (R, 1), (FS5, 2), (R, 2),
        (E5, 1), (R, 1), (G5, 1), (R, 1), (B5, 1), (R, 1), (E6, 2), (G6, 2), (FS6, 2), (E6, 4),
        (A5, 1), (R, 1), (C6, 1), (R, 1), (E6, 2), (C6, 2), (A5, 2), (E5, 2), (R, 4),
        (B5, 2), (A5, 2), (FS5, 2), (DS5, 2), (FS5, 4), (R, 4),
        (G5, 3), (E5, 1), (C6, 4), (B5, 2), (A5, 2), (G5, 4),
        (FS5, 3), (D5, 1), (A5, 4), (G5, 2), (FS5, 2), (D5, 4),
        (B5, 2), (DS6, 2), (FS6, 2), (DS6, 2), (B5, 2), (A5, 2), (FS5, 4),
        (E5, 1), (R, 1), (E5, 1), (R, 1), (G5, 2), (B5, 2), (E6, 4), (R, 4),
    ],
    bass: "r..r..r.r..r..f.",
    drums: &[
        "k..h..k.s..h....",
        "k..h..k.s..h..h.",
        "k..h..k.s..h....",
        "k..h..k.s.hhs.s.",
    ],
};

/// Level tune 8: G minor, a sixteen-bar adventure.
#[rustfmt::skip]
pub const PLAY_8: Loop = Loop {
    name: "adventure",
    bpm: 128.0,
    swing: 0.0,
    bars: 16,
    duty: 0.25,
    chords: &[
        (43, false), (39, true), (46, true), (41, true),
        (43, false), (39, true), (41, true), (38, true),
        (39, true), (41, true), (46, true), (43, false),
        (36, false), (38, true), (43, false), (38, true),
    ],
    lead: &[
        (G5, 4), (BB5, 2), (D6, 2), (G6, 6), (F6, 2),
        (EB6, 4), (D6, 2), (C6, 2), (BB5, 4), (G5, 4),
        (F5, 2), (BB5, 2), (D6, 4), (F6, 4), (D6, 4),
        (C6, 4), (A5, 2), (F5, 2), (A5, 4), (C6, 4),
        (D6, 4), (G5, 2), (BB5, 2), (D6, 4), (G6, 4),
        (G6, 2), (F6, 2), (EB6, 4), (BB5, 4), (G5, 4),
        (A5, 2), (C6, 2), (F6, 4), (EB6, 2), (D6, 2), (C6, 4),
        (D6, 4), (A5, 2), (FS5, 2), (A5, 4), (R, 4),
        (EB6, 3), (D6, 1), (EB6, 2), (G6, 2), (BB5, 4), (EB6, 4),
        (F6, 3), (EB6, 1), (F6, 2), (C6, 2), (A5, 4), (F5, 4),
        (D6, 2), (F6, 2), (D6, 2), (BB5, 2), (F5, 4), (BB5, 4),
        (G5, 2), (BB5, 2), (D6, 2), (G6, 2), (F6, 2), (D6, 2), (BB5, 4),
        (C6, 4), (EB6, 2), (G6, 2), (F6, 2), (EB6, 2), (D6, 2), (C6, 2),
        (D6, 4), (FS6, 4), (EB6, 2), (D6, 2), (C6, 2), (A5, 2),
        (BB5, 4), (G5, 2), (BB5, 2), (D6, 4), (G5, 4),
        (FS5, 2), (A5, 2), (D6, 2), (C6, 2), (A5, 4), (R, 4),
    ],
    bass: "r.r.r.r.o.r.f.r.",
    drums: &[
        "k.h.s.h.k.h.s.h.",
        "k.hks.h.k.h.s.hs",
    ],
};

/// The in-game tunes a level's director picks from.
pub const POOL: [&Loop; 9] = [
    &PLAY_0, &PLAY_1, &PLAY_2, &PLAY_3, &PLAY_4, &PLAY_5, &PLAY_6, &PLAY_7, &PLAY_8,
];

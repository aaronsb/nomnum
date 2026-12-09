//! The effects, written as step sequences.

use super::Sfx;
use super::synth::{Step, Track, Wave};

// Note frequencies (Hz).
const G2: f32 = 98.0;
const C3: f32 = 130.81;
const F3: f32 = 174.61;
const C5: f32 = 523.25;
const D5: f32 = 587.33;
const E5: f32 = 659.25;
const F5: f32 = 698.46;
const G5: f32 = 783.99;
const A5: f32 = 880.0;
const B5: f32 = 987.77;
const C6: f32 = 1046.5;
const E6: f32 = 1318.5;
const G6: f32 = 1568.0;
const C7: f32 = 2093.0;

use Wave::{Noise, Pulse, Saw, Square, Triangle};

const MOVE: &[Track] = &[
    Track {
        level: 0.4,
        steps: &[Step::sweep(Triangle, 800.0, 400.0, 22.0)],
    },
    Track {
        level: 0.12,
        steps: &[Step::sweep(Noise, 6000.0, 3000.0, 8.0)],
    },
];

const CORRECT: &[Track] = &[Track {
    level: 0.5,
    steps: &[Step::note(Square, B5, 55.0), Step::note(Square, E6, 85.0)],
}];

const WRONG: &[Track] = &[
    Track {
        level: 0.5,
        steps: &[Step::sweep(Saw, 170.0, 70.0, 300.0)],
    },
    Track {
        level: 0.25,
        steps: &[Step::sweep(Pulse, 85.0, 35.0, 300.0).duty(0.25)],
    },
];

const WARNING: &[Track] = &[Track {
    level: 0.45,
    steps: &[
        Step::sweep(Pulse, 1700.0, 2200.0, 55.0).duty(0.25),
        Step::rest(45.0),
        Step::sweep(Pulse, 1700.0, 2200.0, 55.0).duty(0.25),
    ],
}];

const CAUGHT: &[Track] = &[
    Track {
        level: 0.5,
        steps: &[
            Step::sweep(Square, 1000.0, 300.0, 350.0),
            Step::sweep(Square, 300.0, 40.0, 550.0),
        ],
    },
    Track {
        level: 0.2,
        steps: &[Step::sweep(Noise, 900.0, 80.0, 900.0)],
    },
];

const LEVEL_CLEAR: &[Track] = &[Track {
    level: 0.5,
    steps: &[
        Step::note(Square, C5, 80.0),
        Step::note(Square, E5, 80.0),
        Step::note(Square, G5, 80.0),
        Step::note(Square, C6, 80.0),
        Step::note(Pulse, E6, 240.0).duty(0.25),
    ],
}];

const EXTRA_LIFE: &[Track] = &[Track {
    level: 0.45,
    steps: &[
        Step::note(Square, E6, 45.0),
        Step::note(Square, G6, 45.0),
        Step::note(Square, E6, 45.0),
        Step::note(Square, G6, 45.0),
        Step::note(Square, E6, 45.0),
        Step::note(Square, G6, 45.0),
        Step::note(Square, E6, 45.0),
        Step::note(Square, G6, 45.0),
        Step::note(Square, C7, 150.0),
    ],
}];

// 14 melody notes over a triangle bass: C, G, F, C.
const INTERMISSION: &[Track] = &[
    Track {
        level: 0.3,
        steps: &[
            Step::note(Pulse, C5, 110.0).duty(0.25),
            Step::note(Pulse, E5, 110.0).duty(0.25),
            Step::note(Pulse, G5, 110.0).duty(0.25),
            Step::note(Pulse, C6, 110.0).duty(0.25),
            Step::note(Pulse, B5, 110.0).duty(0.25),
            Step::note(Pulse, G5, 110.0).duty(0.25),
            Step::note(Pulse, D5, 110.0).duty(0.25),
            Step::note(Pulse, A5, 110.0).duty(0.25),
            Step::note(Pulse, F5, 110.0).duty(0.25),
            Step::note(Pulse, A5, 110.0).duty(0.25),
            Step::note(Pulse, C6, 110.0).duty(0.25),
            Step::note(Pulse, G5, 110.0).duty(0.25),
            Step::note(Pulse, E5, 110.0).duty(0.25),
            Step::note(Pulse, C5, 330.0).duty(0.25),
        ],
    },
    Track {
        level: 0.4,
        steps: &[
            Step::note(Triangle, C3, 440.0),
            Step::note(Triangle, G2, 330.0),
            Step::note(Triangle, F3, 440.0),
            Step::note(Triangle, C3, 550.0),
        ],
    },
];

pub fn tracks(sfx: Sfx) -> &'static [Track] {
    match sfx {
        Sfx::Move => MOVE,
        Sfx::Correct => CORRECT,
        Sfx::Wrong => WRONG,
        Sfx::Warning => WARNING,
        Sfx::Caught => CAUGHT,
        Sfx::LevelClear => LEVEL_CLEAR,
        Sfx::ExtraLife => EXTRA_LIFE,
        Sfx::Intermission => INTERMISSION,
    }
}

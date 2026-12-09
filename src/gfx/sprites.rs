//! Sprites as text art. Every sprite is 12 × 8 pixels (6 × 2⅔ terminal
//! cells), drawn to sit in a grid cell's sprite space.
//!
//! Key: `.` transparent, `#` the sprite's body colour, `w` white,
//! `k` black, `r` red, and for the power-ups and the Helper's friend
//! `b` light blue, `g` light grey, `y` yellow and `p` pink.
//!
//! Smoothing marks: `/` and `\` are body pixels too, and mark a diagonal
//! edge of the outline that may be drawn with a smooth mosaic glyph while
//! the sprite rests (see [`super::mosaic`]). `/` is an edge rising to the
//! right, as at the top-left of a round outline; `\` falls to the right.
//! A mark acts on the terminal cell its pixel lands in, so put it in a
//! cell that holds only body and board. The rows are raw strings so a `\`
//! takes one column.
//!
//! The Nommer's eyes can look up, down, left or right (hint mode). Its art
//! shows the eyes looking ahead; [`NOMMER_EYES`] says where the eye whites
//! are, and the other looks are made from that at start-up by moving the
//! pupils inside the whites (see [`look`]).
//!
//! The art keeps at most two colours per terminal cell when the sprite
//! rests in a grid cell (see `rest_cells_hold_two_colours` below): the
//! sprite's rows 2–4 and 5–7 fill whole terminal rows, and rows 0–1 share
//! a terminal row with the grid line above, so those two rows are equal
//! and their runs start on even columns.

use std::sync::LazyLock;

use super::mosaic::hint;
use super::palette::idx;
use crate::game::{Dir, PowerUp, SnarkKind};

/// The framebuffer value a sprite uses for "draw nothing here".
pub const TRANSPARENT: u8 = 255;

pub const SPRITE_W: usize = 12;
pub const SPRITE_H: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
    /// Each pixel's smoothing mark: 0, [`hint::RISING`] or
    /// [`hint::FALLING`].
    pub marks: Vec<u8>,
}

impl Sprite {
    /// Build a sprite from text art rows; `#`, `/` and `\` become `body`.
    pub fn parse(rows: &[&str], body: u8) -> Sprite {
        let w = rows.first().map_or(0, |r| r.chars().count());
        let mut px = Vec::with_capacity(w * rows.len());
        let mut marks = Vec::with_capacity(w * rows.len());
        for row in rows {
            assert_eq!(row.chars().count(), w, "ragged sprite row {row:?}");
            for ch in row.chars() {
                let (c, mark) = match ch {
                    '.' => (TRANSPARENT, 0),
                    '#' => (body, 0),
                    '/' => (body, hint::RISING),
                    '\\' => (body, hint::FALLING),
                    'w' => (idx::WHITE, 0),
                    'k' => (idx::BLACK, 0),
                    'r' => (idx::RED, 0),
                    'b' => (idx::LIGHT_BLUE, 0),
                    'g' => (idx::GREY2, 0),
                    'y' => (idx::YELLOW, 0),
                    'p' => (idx::PINK, 0),
                    other => panic!("unknown sprite key {other:?}"),
                };
                px.push(c);
                marks.push(mark);
            }
        }
        Sprite {
            w,
            h: rows.len(),
            px,
            marks,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NommerFrame {
    Idle,
    Blink,
    /// Mouth half open.
    Chomp1,
    /// Mouth wide open, eyes up.
    Chomp2,
}

pub const NOMMER_COLOR: u8 = idx::GREEN;

#[rustfmt::skip]
const NOMMER_ART: [[&str; SPRITE_H]; 4] = [
    [ // idle: a closed smile, pupils looking down and in
        r"..########..",
        r"..########..",
        r"./ww####ww\.",
        r"##wk####kw##",
        r"##wk####kw##",
        r"##k######k##",
        r".\#kkkkkk#/.",
        r"..########..",
    ],
    [ // blink
        r"..########..",
        r"..########..",
        r"./########\.",
        r"##kk####kk##",
        r"############",
        r"##k######k##",
        r".\#kkkkkk#/.",
        r"..########..",
    ],
    [ // chomp 1: mouth half open
        r"..########..",
        r"..########..",
        r"./ww####ww\.",
        r"##wk####kw##",
        r"##wk####kw##",
        r"##kkkkkkkk##",
        r".\kkkkkkkk/.",
        r"..########..",
    ],
    [ // chomp 2: mouth wide open, eyes pushed up to the crown
        r"..ww####ww..",
        r"..ww####ww..",
        r"./########\.",
        r"##kkkkkkkk##",
        r"##kkkkkkkk##",
        r"##kkrrrrkk##",
        r"##kkrrrrkk##",
        r".\########/.",
    ],
];

/// Rows of the Nommer's walking legs, drawn under its face while it walks:
/// one terminal row when it rests in a cell, over the label.
pub const LEGS_H: usize = 3;

#[rustfmt::skip]
const LEGS_ART: [[&str; LEGS_H]; 2] = [
    [ // stride: feet apart
        r"...#....#...",
        r"..#......#..",
        r".##......##.",
    ],
    [ // passing: feet under the body
        r"....#..#....",
        r"....#..#....",
        r"...##..##...",
    ],
];

/// A rectangle of sprite pixels: x, y, width, height.
pub type Region = (usize, usize, usize, usize);

/// The eye whites of each Nommer frame. The blink has its eyes shut and
/// the wide chomp has them pushed up with no pupils, so those two look
/// the same whatever the gaze.
pub const NOMMER_EYES: [&[Region]; 4] = [
    &[(2, 2, 2, 3), (8, 2, 2, 3)], // idle
    &[],                           // blink
    &[(2, 2, 2, 3), (8, 2, 2, 3)], // chomp 1
    &[],                           // chomp 2
];

#[rustfmt::skip]
const SNARK_ART: [[[&str; SPRITE_H]; 2]; 4] = [
    [ // Drifter: a spiky one-eyed floater
        [
            r"....####....",
            r"....####....",
            r".###wwww###.",
            r"####wkkw####",
            r".###wkkw###.",
            r"############",
            r"..########..",
            r".#..####..#.",
        ],
        [
            r"..##....##..",
            r"..##....##..",
            r"####wwww####",
            r".###wkkw###.",
            r"####wkkw####",
            r".##########.",
            r"..########..",
            r"#....##....#",
        ],
    ],
    [ // Hopper: long ears, wall eyes, big feet
        [
            r"..##....##..",
            r"..##....##..",
            r".#ww####ww#.",
            r"./kw####wk\.",
            r"##ww####ww##",
            r"############",
            r".##.####.##.",
            r"###......###",
        ],
        [
            r"##........##",
            r"##........##",
            r".#ww####ww#.",
            r"./kw####wk\.",
            r"##ww####ww##",
            r".##########.",
            r"..#......#..",
            r".##......##.",
        ],
    ],
    [ // Stalker: a spider with close-set red eyes, legs splayed then tucked
        [
            r"##........##",
            r"##........##",
            r"..#.####.#..",
            r"...##rr##...",
            r"############",
            r"...######...",
            r"..#.####.#..",
            r"##........##",
        ],
        [
            r"............",
            r"............",
            r"#.#.####.#.#",
            r".#.##rr##.#.",
            r"############",
            r".#.######.#.",
            r"#.#.####.#.#",
            r"............",
        ],
    ],
    [ // Scrambler: a crab with eyes on stalks, pincers open then shut
        [
            r"..ww....ww..",
            r"..ww....ww..",
            r"#..#....#..#",
            r"##.######.##",
            r".##########.",
            r"..########..",
            r".#.#.##.#.#.",
            r"#.#......#.#",
        ],
        [
            r"..ww....ww..",
            r"..ww....ww..",
            r"...#....#...",
            r"#.########.#",
            r"############",
            r".##########.",
            r"#.#.####.#.#",
            r"..#......#..",
        ],
    ],
];

/// Each Snark crouching, the beat before a Jumper's leap: lower by two
/// rows, squat and wide, feet splayed. Drawn while it stands still.
#[rustfmt::skip]
const CROUCH_ART: [[&str; SPRITE_H]; 4] = [
    [ // Drifter: eye half shut, spikes flat
        r"............",
        r"............",
        r".###wwww###.",
        r"####wkkw####",
        r"####wwww####",
        r"############",
        r".##########.",
        r"#.#......#.#",
    ],
    [ // Hopper: ears folded back, feet wide
        r"............",
        r"............",
        r"##ww####ww##",
        r"#.kw####wk.#",
        r".#ww####ww#.",
        r"############",
        r"############",
        r"###......###",
    ],
    [ // Stalker: body down between its knees
        r"............",
        r"............",
        r"#...####...#",
        r"##.##rr##.##",
        r"############",
        r"############",
        r".#.######.#.",
        r"#.#......#.#",
    ],
    [ // Scrambler: eyes pulled in, pincers down
        r"............",
        r"............",
        r"..ww....ww..",
        r"#.ww....ww.#",
        r"############",
        r"############",
        r".##########.",
        r"#.#.#..#.#.#",
    ],
];

/// The Reviver: a little ghost with hollow eyes. Only its shape counts:
/// it is drawn by inverting what lies under it (see [`super::palette::INVERT`]),
/// so its eyes and the gaps in its hem show the board as it is. The eyes
/// are each a whole terminal column wide, so the packer keeps them.
#[rustfmt::skip]
const REVIVER_ART: [&str; SPRITE_H] = [
    r"...######...",
    r".##########.",
    r"##..####..##",
    r"##..####..##",
    r"##..####..##",
    r"############",
    r"############",
    r"#.##.##.##.#",
];

/// Each power-up as it waits in a cell: a small icon in the lower two
/// terminal rows of the sprite space (its top two rows are empty), each
/// a colour of its own so no two read alike. A Helper also wears its
/// badge, the number its friend eats, as text (see the scene).
#[rustfmt::skip]
const POWER_UP_ART: [[&str; SPRITE_H]; 5] = [
    [ // Freeze: a snowflake
        r"............",
        r"............",
        r"..b..bb..b..",
        r"...b.bb.b...",
        r".bbbbbbbbbb.",
        r".bbbbbbbbbb.",
        r"...b.bb.b...",
        r"..b..bb..b..",
    ],
    [ // Shield: grey, with a gold band
        r"............",
        r"............",
        r".gggyyyyggg.",
        r".ggyyyyyygg.",
        r".gggyyyyggg.",
        r"..gggggggg..",
        r"...gggggg...",
        r".....gg.....",
    ],
    [ // Peek: an open eye
        r"............",
        r"............",
        r"..wwwwwwww..",
        r".wwwkkkkwww.",
        r"wwwwkkkkwwww",
        r".wwwwwwwwww.",
        r"..wwwwwwww..",
        r"............",
    ],
    [ // Heart, with a glint
        r"............",
        r"............",
        r"..rrr..rrr..",
        r".rrwrrrrrrr.",
        r".rrrrrrrrrr.",
        r"..rrrrrrrr..",
        r"....rrrr....",
        r".....rr.....",
    ],
    [ // Helper: a pink smiling face
        r"............",
        r"............",
        r"..pppppppp..",
        r".ppkppppkpp.",
        r".pppppppppp.",
        r".pppppppppp.",
        r".ppkkkkkkpp.",
        r"..pppppppp..",
    ],
];

/// The friendly Snark a Helper brings: a pink blob with big white eyes
/// looking in, its feet stepping as it walks.
#[rustfmt::skip]
const FRIEND_ART: [[&str; SPRITE_H]; 2] = [
    [
        r"..pppppppp..",
        r"..pppppppp..",
        r"ppwwppppwwpp",
        r"ppwkppppkwpp",
        r"ppwwppppwwpp",
        r"pppppppppppp",
        r".pppppppppp.",
        r".pp..pp..pp.",
    ],
    [
        r"..pppppppp..",
        r"..pppppppp..",
        r"ppwwppppwwpp",
        r"ppwkppppkwpp",
        r"ppwwppppwwpp",
        r"pppppppppppp",
        r".pppppppppp.",
        r"pp..pppp..pp",
    ],
];

/// The friendly Snark's colour, and its badge's.
pub const FRIEND_COLOR: u8 = idx::PINK;

pub const SNARK_KINDS: [SnarkKind; 4] = [
    SnarkKind::Drifter,
    SnarkKind::Hopper,
    SnarkKind::Stalker,
    SnarkKind::Scrambler,
];

fn kind_index(kind: SnarkKind) -> usize {
    match kind {
        SnarkKind::Drifter => 0,
        SnarkKind::Hopper => 1,
        SnarkKind::Stalker => 2,
        SnarkKind::Scrambler => 3,
    }
}

/// Each Snark's design colour.
pub fn snark_color(kind: SnarkKind) -> u8 {
    match kind {
        SnarkKind::Drifter => idx::RED,
        SnarkKind::Hopper => idx::PURPLE,
        SnarkKind::Stalker => idx::YELLOW,
        SnarkKind::Scrambler => idx::AQUA,
    }
}

/// The gazes a Nommer frame is drawn with, in the order they are stored.
const GAZES: [Option<Dir>; 5] = [
    None,
    Some(Dir::Up),
    Some(Dir::Down),
    Some(Dir::Left),
    Some(Dir::Right),
];

/// Every Nommer frame, each with every gaze.
static NOMMER: LazyLock<[[Sprite; 5]; 4]> = LazyLock::new(|| {
    std::array::from_fn(|f| {
        let ahead = Sprite::parse(&NOMMER_ART[f], NOMMER_COLOR);
        GAZES.map(|gaze| match gaze {
            Some(dir) => look(&ahead, NOMMER_EYES[f], dir),
            None => ahead.clone(),
        })
    })
});

/// The sprite with the pupils inside each of `eyes` moved one pixel
/// toward `dir`; the whites stay put. Sideways, a pupil slides to the side
/// of its eye it looks toward and stays whole. Up, it rises one pixel.
/// Down, it sinks one pixel behind the lower lid, so only its top shows.
/// Every pixel outside the eyes, and every smoothing mark, is unchanged.
pub fn look(ahead: &Sprite, eyes: &[Region], dir: Dir) -> Sprite {
    let (dx, dy): (i32, i32) = match dir {
        Dir::Up => (0, -1),
        Dir::Down => (0, 1),
        Dir::Left => (-1, 0),
        Dir::Right => (1, 0),
    };
    let mut s = ahead.clone();
    for &(ex, ey, ew, eh) in eyes {
        let pupil: Vec<(usize, usize)> = (ey..ey + eh)
            .flat_map(|y| (ex..ex + ew).map(move |x| (x, y)))
            .filter(|&(x, y)| ahead.px[y * ahead.w + x] == idx::BLACK)
            .collect();
        let (Some(left), Some(right)) = (
            pupil.iter().map(|p| p.0).min(),
            pupil.iter().map(|p| p.0).max(),
        ) else {
            continue;
        };
        let dx = dx.clamp(ex as i32 - left as i32, (ex + ew - 1) as i32 - right as i32);
        for y in ey..ey + eh {
            s.px[y * s.w + ex..y * s.w + ex + ew].fill(idx::WHITE);
        }
        for (x, y) in pupil {
            let (x, y) = ((x as i32 + dx) as usize, y as i32 + dy);
            if (ey as i32..(ey + eh) as i32).contains(&y) {
                s.px[y as usize * s.w + x] = idx::BLACK;
            }
        }
    }
    s
}

static LEGS: LazyLock<[Sprite; 2]> =
    LazyLock::new(|| LEGS_ART.map(|art| Sprite::parse(&art, NOMMER_COLOR)));

static SNARKS: LazyLock<[[Sprite; 2]; 4]> = LazyLock::new(|| {
    std::array::from_fn(|k| {
        let color = snark_color(SNARK_KINDS[k]);
        SNARK_ART[k].map(|art| Sprite::parse(&art, color))
    })
});

/// A Nommer frame with its eyes looking toward `gaze`, or ahead.
pub fn nommer(frame: NommerFrame, gaze: Option<Dir>) -> &'static Sprite {
    let g = GAZES.iter().position(|g| *g == gaze).unwrap_or(0);
    &NOMMER[frame as usize][g]
}

/// The Nommer's legs for walk frame `frame`, 0 or 1 (odd values read as
/// 1), to draw just under its face.
pub fn nommer_legs(frame: u8) -> &'static Sprite {
    &LEGS[(frame & 1) as usize]
}

static CROUCHES: LazyLock<[Sprite; 4]> = LazyLock::new(|| {
    std::array::from_fn(|k| Sprite::parse(&CROUCH_ART[k], snark_color(SNARK_KINDS[k])))
});

static REVIVER: LazyLock<Sprite> = LazyLock::new(|| Sprite::parse(&REVIVER_ART, idx::WHITE));

/// A Snark's walk frame; `frame` is 0 or 1 (odd values read as 1).
pub fn snark(kind: SnarkKind, frame: u8) -> &'static Sprite {
    &SNARKS[kind_index(kind)][(frame & 1) as usize]
}

/// A Snark crouching before a leap.
pub fn snark_crouch(kind: SnarkKind) -> &'static Sprite {
    &CROUCHES[kind_index(kind)]
}

static POWER_UPS: LazyLock<[Sprite; 5]> =
    LazyLock::new(|| POWER_UP_ART.map(|art| Sprite::parse(&art, idx::WHITE)));

static FRIENDS: LazyLock<[Sprite; 2]> =
    LazyLock::new(|| FRIEND_ART.map(|art| Sprite::parse(&art, FRIEND_COLOR)));

/// A power-up waiting in its cell.
pub fn power_up(kind: PowerUp) -> &'static Sprite {
    let i = PowerUp::ALL.iter().position(|k| *k == kind).unwrap_or(0);
    &POWER_UPS[i]
}

/// The Helper's friend; `frame` is 0 or 1 (odd values read as 1).
pub fn friend(frame: u8) -> &'static Sprite {
    &FRIENDS[(frame & 1) as usize]
}

/// The Reviver's shape: every pixel that is not transparent inverts.
pub fn reviver() -> &'static Sprite {
    &REVIVER
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::framebuffer::Framebuffer;
    use crate::gfx::palette::idx::{DARK_BLUE, MEDIUM_BLUE};

    fn all_sprites() -> Vec<(String, &'static Sprite)> {
        let mut v = Vec::new();
        for f in [
            NommerFrame::Idle,
            NommerFrame::Blink,
            NommerFrame::Chomp1,
            NommerFrame::Chomp2,
        ] {
            for gaze in GAZES {
                v.push((format!("nommer {f:?} {gaze:?}"), nommer(f, gaze)));
            }
        }
        for kind in SNARK_KINDS {
            for frame in 0..2 {
                v.push((format!("{kind:?} {frame}"), snark(kind, frame)));
            }
            v.push((format!("{kind:?} crouching"), snark_crouch(kind)));
        }
        for kind in PowerUp::ALL {
            v.push((format!("{kind:?}"), power_up(kind)));
        }
        for frame in 0..2 {
            v.push((format!("friend {frame}"), friend(frame)));
        }
        v
    }

    /// A crouch is its own frame, lower than either walk frame: its top
    /// two rows are empty, and it carries no smoothing marks.
    #[test]
    fn crouches_sit_low() {
        for kind in SNARK_KINDS {
            let c = snark_crouch(kind);
            assert!(c.px[..2 * SPRITE_W].iter().all(|p| *p == TRANSPARENT));
            assert!(c.marks.iter().all(|m| *m == 0), "{kind:?}");
            for frame in 0..2 {
                assert_ne!(c, snark(kind, frame), "{kind:?}");
            }
        }
        assert_eq!((reviver().w, reviver().h), (SPRITE_W, SPRITE_H));
    }

    #[test]
    fn sprites_are_twelve_by_eight() {
        for (name, s) in all_sprites() {
            assert_eq!((s.w, s.h), (SPRITE_W, SPRITE_H), "{name}");
        }
    }

    #[test]
    fn walk_frames_differ() {
        for kind in SNARK_KINDS {
            assert_ne!(snark(kind, 0), snark(kind, 1), "{kind:?}");
        }
    }

    /// Placed as the board places a resting sprite (a grid line on the
    /// row above it and the column left of it), no terminal cell holds
    /// more than two colours, so the packer loses nothing.
    #[test]
    fn rest_cells_hold_two_colours() {
        for (name, s) in all_sprites() {
            // One grid cell's worth: 20 × 12 pixels, lines at row 0, col 0.
            let mut fb = Framebuffer::new(20, 12, DARK_BLUE);
            fb.fill_rect(0, 0, 20, 1, MEDIUM_BLUE);
            fb.fill_rect(0, 0, 1, 12, MEDIUM_BLUE);
            let (x, y) = crate::gfx::scene::SPRITE_REST;
            fb.blit(s, x, y, true);
            for cy in 0..4 {
                for cx in 0..10 {
                    let mut c = fb.cell(cx, cy, 0).to_vec();
                    c.sort();
                    c.dedup();
                    assert!(c.len() <= 2, "{name}: cell ({cx},{cy}) has colours {c:?}");
                }
            }
        }
    }
}

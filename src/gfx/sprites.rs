//! Sprites as text art. Every sprite is 12 × 8 pixels (6 × 2⅔ terminal
//! cells), drawn to sit in a grid cell's sprite space.
//!
//! Key: `.` transparent, `#` the sprite's body colour, `w` white,
//! `k` black, `r` red.
//!
//! The art keeps at most two colours per terminal cell when the sprite
//! rests in a grid cell (see `rest_cells_hold_two_colours` below): the
//! sprite's rows 2–4 and 5–7 fill whole terminal rows, and rows 0–1 share
//! a terminal row with the grid line above, so those two rows are equal
//! and their runs start on even columns.

use std::sync::LazyLock;

use super::palette::idx;
use crate::game::SnarkKind;

/// The framebuffer value a sprite uses for "draw nothing here".
pub const TRANSPARENT: u8 = 255;

pub const SPRITE_W: usize = 12;
pub const SPRITE_H: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Sprite {
    /// Build a sprite from text art rows; `#` becomes `body`.
    pub fn parse(rows: &[&str], body: u8) -> Sprite {
        let w = rows.first().map_or(0, |r| r.chars().count());
        let mut px = Vec::with_capacity(w * rows.len());
        for row in rows {
            assert_eq!(row.chars().count(), w, "ragged sprite row {row:?}");
            px.extend(row.chars().map(|ch| match ch {
                '.' => TRANSPARENT,
                '#' => body,
                'w' => idx::WHITE,
                'k' => idx::BLACK,
                'r' => idx::RED,
                other => panic!("unknown sprite key {other:?}"),
            }));
        }
        Sprite {
            w,
            h: rows.len(),
            px,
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
        "..########..",
        "..########..",
        ".#ww####ww#.",
        "##wk####kw##",
        "##wk####kw##",
        "##k######k##",
        ".##kkkkkk##.",
        "..########..",
    ],
    [ // blink
        "..########..",
        "..########..",
        ".##########.",
        "##kk####kk##",
        "############",
        "##k######k##",
        ".##kkkkkk##.",
        "..########..",
    ],
    [ // chomp 1: mouth half open
        "..########..",
        "..########..",
        ".#ww####ww#.",
        "##wk####kw##",
        "##wk####kw##",
        "##kkkkkkkk##",
        ".#kkkkkkkk#.",
        "..########..",
    ],
    [ // chomp 2: mouth wide open, eyes pushed up to the crown
        "..ww####ww..",
        "..ww####ww..",
        ".##########.",
        "##kkkkkkkk##",
        "##kkkkkkkk##",
        "##kkrrrrkk##",
        "##kkrrrrkk##",
        ".##########.",
    ],
];

#[rustfmt::skip]
const SNARK_ART: [[[&str; SPRITE_H]; 2]; 4] = [
    [ // Drifter: a spiky one-eyed floater
        [
            "....####....",
            "....####....",
            ".###wwww###.",
            "####wkkw####",
            ".###wkkw###.",
            "############",
            "..########..",
            ".#..####..#.",
        ],
        [
            "..##....##..",
            "..##....##..",
            "####wwww####",
            ".###wkkw###.",
            "####wkkw####",
            ".##########.",
            "..########..",
            "#....##....#",
        ],
    ],
    [ // Hopper: long ears, wall eyes, big feet
        [
            "..##....##..",
            "..##....##..",
            ".#ww####ww#.",
            ".#kw####wk#.",
            "##ww####ww##",
            "############",
            ".##.####.##.",
            "###......###",
        ],
        [
            "##........##",
            "##........##",
            ".#ww####ww#.",
            ".#kw####wk#.",
            "##ww####ww##",
            ".##########.",
            "..#......#..",
            ".##......##.",
        ],
    ],
    [ // Stalker: a spider with close-set red eyes, legs splayed then tucked
        [
            "##........##",
            "##........##",
            "..#.####.#..",
            "...##rr##...",
            "############",
            "...######...",
            "..#.####.#..",
            "##........##",
        ],
        [
            "............",
            "............",
            "#.#.####.#.#",
            ".#.##rr##.#.",
            "############",
            ".#.######.#.",
            "#.#.####.#.#",
            "............",
        ],
    ],
    [ // Scrambler: a crab with eyes on stalks, pincers open then shut
        [
            "..ww....ww..",
            "..ww....ww..",
            "#..#....#..#",
            "##.######.##",
            ".##########.",
            "..########..",
            ".#.#.##.#.#.",
            "#.#......#.#",
        ],
        [
            "..ww....ww..",
            "..ww....ww..",
            "...#....#...",
            "#.########.#",
            "############",
            ".##########.",
            "#.#.####.#.#",
            "..#......#..",
        ],
    ],
];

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

static NOMMER: LazyLock<[Sprite; 4]> =
    LazyLock::new(|| NOMMER_ART.map(|art| Sprite::parse(&art, NOMMER_COLOR)));

static SNARKS: LazyLock<[[Sprite; 2]; 4]> = LazyLock::new(|| {
    std::array::from_fn(|k| {
        let color = snark_color(SNARK_KINDS[k]);
        SNARK_ART[k].map(|art| Sprite::parse(&art, color))
    })
});

pub fn nommer(frame: NommerFrame) -> &'static Sprite {
    &NOMMER[frame as usize]
}

/// A Snark's walk frame; `frame` is 0 or 1 (odd values read as 1).
pub fn snark(kind: SnarkKind, frame: u8) -> &'static Sprite {
    &SNARKS[kind_index(kind)][(frame & 1) as usize]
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
            v.push((format!("nommer {f:?}"), nommer(f)));
        }
        for kind in SNARK_KINDS {
            for frame in 0..2 {
                v.push((format!("{kind:?} {frame}"), snark(kind, frame)));
            }
        }
        v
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
            fb.blit(s, x, y);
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

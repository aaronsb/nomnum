//! The title logo: "NOMNUM" in chunky pixel letters, 60 × 8 terminal
//! cells, while the Nommer chomps its way along underneath and each
//! letter hops as it passes.

use ratatui::{buffer::Buffer, layout::Rect};

use super::framebuffer::Framebuffer;
use super::mosaic::hint;
use super::packer;
use super::palette::{Palette, idx};
use super::sprites::{self, NommerFrame, SPRITE_W};

pub const COLS: u16 = 60;
pub const ROWS: u16 = 8;

/// Letter size in font units; each unit is 3 × 3 pixels.
const UNITS: usize = 5;
const UNIT_PX: i32 = 3;
const LETTER_PX: i32 = UNITS as i32 * UNIT_PX;
const GAP_PX: i32 = 4;
/// Top of a letter at rest, and how high it hops.
const LETTER_Y: i32 = 2;
const HOP_PX: i32 = 2;
/// The Nommer's walking row (aligned to whole cells), and its lap time.
const NOMMER_Y: i32 = 16;
const LAP_SECS: f32 = 6.0;

// The layout fits: hops stay on the image, six letters fit across, and a
// resting letter's last pixel row at most shares a row with the Nommer's
// crown (any hop lifts it clear).
const _: () = assert!(LETTER_Y - HOP_PX >= 0);
const _: () = assert!(6 * (LETTER_PX + GAP_PX) - GAP_PX <= COLS as i32 * 2);
const _: () = assert!(LETTER_Y + LETTER_PX <= NOMMER_Y + 1);
const _: () = assert!(NOMMER_Y + sprites::SPRITE_H as i32 <= ROWS as i32 * 3);

#[rustfmt::skip]
const N: [&str; UNITS] = ["#...#", "##..#", "#.#.#", "#..##", "#...#"];
#[rustfmt::skip]
const O: [&str; UNITS] = [".###.", "#...#", "#...#", "#...#", ".###."];
#[rustfmt::skip]
const M: [&str; UNITS] = ["#...#", "##.##", "#.#.#", "#...#", "#...#"];
#[rustfmt::skip]
const U: [&str; UNITS] = ["#...#", "#...#", "#...#", "#...#", ".###."];

const LETTERS: [([&str; UNITS], u8); 6] = [
    (N, idx::RED),
    (O, idx::ORANGE),
    (M, idx::YELLOW),
    (N, idx::GREEN),
    (U, idx::AQUA),
    (M, idx::PURPLE),
];

fn unit(rows: &[&str; UNITS], ux: i32, uy: i32) -> bool {
    if ux < 0 || uy < 0 || ux >= UNITS as i32 || uy >= UNITS as i32 {
        return false;
    }
    rows[uy as usize].as_bytes()[ux as usize] == b'#'
}

/// Draw one letter with its top-left at (x, y). Corners are smoothed at
/// pixel level: an outer corner with nothing beyond it is trimmed, an
/// inner corner filled, so diagonals come out as sextant slopes rather
/// than square steps. Every letter pixel is hinted for automatic
/// smoothing, so where a slope continues it can become a smooth mosaic.
fn draw_letter(fb: &mut Framebuffer, rows: &[&str; UNITS], x: i32, y: i32, c: u8) {
    for py in 0..LETTER_PX {
        for px in 0..LETTER_PX {
            let (ux, uy) = (px / UNIT_PX, py / UNIT_PX);
            let (sx, sy) = (px % UNIT_PX, py % UNIT_PX);
            let on = unit(rows, ux, uy);
            let corner = sx != 1 && sy != 1;
            let lit = if corner {
                let dx = if sx == 0 { -1 } else { 1 };
                let dy = if sy == 0 { -1 } else { 1 };
                let h = unit(rows, ux + dx, uy);
                let v = unit(rows, ux, uy + dy);
                let d = unit(rows, ux + dx, uy + dy);
                if on { h || v || d } else { h && v }
            } else {
                on
            };
            if lit {
                fb.set_hinted(x + px, y + py, c, hint::AUTO);
            }
        }
    }
}

pub fn draw(time: f32) -> Framebuffer {
    let mut fb = Framebuffer::for_cells(COLS, ROWS, idx::CLEAR);
    let width = fb.width() as i32;
    let t = time.rem_euclid(LAP_SECS) / LAP_SECS;
    let start = -(SPRITE_W as i32);
    let nx = start + ((width - start) as f32 * t) as i32;
    let nx = nx & !1;
    let n_mid = (nx + SPRITE_W as i32 / 2) as f32;

    let total = LETTERS.len() as i32 * (LETTER_PX + GAP_PX) - GAP_PX;
    let mut x = (width - total) / 2;
    for (rows, c) in &LETTERS {
        let mid = (x + LETTER_PX / 2) as f32;
        let near = 1.0 - (n_mid - mid).abs() / LETTER_PX as f32;
        let hop = (HOP_PX as f32 * near.max(0.0)).round() as i32;
        draw_letter(&mut fb, rows, x, LETTER_Y - hop, *c);
        x += LETTER_PX + GAP_PX;
    }

    const STEPS: [NommerFrame; 4] = [
        NommerFrame::Chomp1,
        NommerFrame::Chomp2,
        NommerFrame::Chomp1,
        NommerFrame::Idle,
    ];
    let frame = STEPS[(time * 8.0).floor().rem_euclid(4.0) as usize];
    // Always walking, so never smoothed.
    fb.blit(sprites::nommer(frame), nx, NOMMER_Y, false);
    fb
}

/// Render centred in `area`, clipped if it is smaller than 60 × 8, with
/// smooth diagonals when `smooth` is set.
pub fn render(palette: &Palette, time: f32, area: Rect, buf: &mut Buffer, smooth: bool) {
    let target = Rect {
        x: area.x + area.width.saturating_sub(COLS) / 2,
        y: area.y + area.height.saturating_sub(ROWS) / 2,
        width: area.width.min(COLS),
        height: area.height.min(ROWS),
    };
    packer::pack(&draw(time), palette, target, buf, Some(idx::CLEAR), smooth);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logo_animates() {
        assert_ne!(draw(0.5), draw(1.5));
    }

    #[test]
    fn renders_centred_and_clipped() {
        use crate::gfx::palette::{ColorDepth, Theme};
        let palette = Palette::new(ColorDepth::Ansi16, Theme::Color);
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 5));
        render(&palette, 1.0, buf.area, &mut buf, true);
        let mut big = Buffer::empty(Rect::new(0, 0, 80, 12));
        render(&palette, 1.0, big.area, &mut big, true);
        // Centred: the 60-column logo starts at column 10.
        assert_eq!(big[(9, 5)], ratatui::buffer::Cell::EMPTY);
    }
}

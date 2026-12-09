//! The two-colour cell packer: each terminal cell's six pixels become one
//! glyph with a foreground and a background colour.
//!
//! Pixel order within a cell is row-major (top-left, top-right,
//! middle-left, ..., bottom-right) and pixel `k` is bit `k` of the
//! pattern. That is the order of Unicode's sextant numbering (BLOCK
//! SEXTANT-1 is the top-left sixth), so the pattern indexes ratatui's
//! `SEXTANTS` table directly: U+1FB00–U+1FB3B count up through the
//! patterns, skipping the four that already have glyphs (space, ▌, ▐, █).

use ratatui::{buffer::Buffer, layout::Rect, style::Color, style::Modifier};

use super::framebuffer::Framebuffer;
use super::mosaic;
use super::palette::{DIST, ENTRIES, Palette, idx};

/// Glyph for each 6-bit pattern; bit k set = pixel k in the foreground.
pub use ratatui::symbols::pixel::SEXTANTS;

/// The glyph for a 6-bit pattern.
pub fn glyph(pattern: u8) -> char {
    SEXTANTS[(pattern & 63) as usize]
}

/// One packed terminal cell, in palette indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packed {
    pub glyph: char,
    pub fg: u8,
    pub bg: u8,
}

/// Pack six pixels into a glyph and two colours.
///
/// The two most common colours win (ties go to the lower index); any
/// other pixel snaps to whichever of the two is nearer in RGB. The more
/// common colour becomes the background, unless `bg_hint` is one of the
/// two, in which case it is: the board passes its own colour so it stays
/// the background under sprites in every cell, and the pattern is
/// inverted to suit. A one-colour cell is a space on that background.
pub fn pack_cell(px: [u8; 6], bg_hint: Option<u8>) -> Packed {
    let mut counts = [0u8; ENTRIES];
    for &c in &px {
        counts[clamp(c)] += 1;
    }
    let mut first = clamp(px[0]);
    for &c in &px[1..] {
        let c = clamp(c);
        if beats(&counts, c, first) {
            first = c;
        }
    }
    let mut second: Option<usize> = None;
    for &c in &px {
        let c = clamp(c);
        if c != first && second.is_none_or(|s| beats(&counts, c, s)) {
            second = Some(c);
        }
    }
    let Some(second) = second else {
        let c = first as u8;
        return Packed {
            glyph: ' ',
            fg: c,
            bg: c,
        };
    };
    let (fg, bg) = match bg_hint.map(clamp) {
        Some(h) if h == first => (second, first),
        Some(h) if h == second => (first, second),
        _ => (second, first),
    };
    let mut pattern = 0u8;
    for (k, &c) in px.iter().enumerate() {
        let c = clamp(c);
        let on = if c == fg {
            true
        } else if c == bg {
            false
        } else {
            let (df, db) = (DIST[c][fg], DIST[c][bg]);
            // Equal distances go to the more common colour.
            df < db || (df == db && fg == first)
        };
        if on {
            pattern |= 1 << k;
        }
    }
    Packed {
        glyph: glyph(pattern),
        fg: fg as u8,
        bg: bg as u8,
    }
}

/// Whether colour `a` ranks above `b`: more pixels, then lower index.
fn beats(counts: &[u8; ENTRIES], a: usize, b: usize) -> bool {
    counts[a] > counts[b] || (counts[a] == counts[b] && a < b)
}

/// A pixel's palette entry; anything past the palette counts as clear.
fn clamp(c: u8) -> usize {
    if (c as usize) < ENTRIES {
        c as usize
    } else {
        idx::CLEAR as usize
    }
}

/// Pack `fb` into `buf`, its top-left pixel at the top-left of `area`.
/// Writes only cells inside `area`, the image and the buffer.
///
/// With `smooth`, cells whose pixels carry smoothing hints may get a
/// smooth mosaic in place of their sextant ([`mosaic::smooth`]); without,
/// hints are ignored and every cell is a sextant.
pub fn pack(
    fb: &Framebuffer,
    palette: &Palette,
    area: Rect,
    buf: &mut Buffer,
    bg_hint: Option<u8>,
    smooth: bool,
) {
    let colors: [Color; ENTRIES] = std::array::from_fn(|i| palette.color(i as u8));
    let area = area.intersection(buf.area);
    let cols = (area.width as usize).min(fb.width().div_ceil(2));
    let rows = (area.height as usize).min(fb.height().div_ceil(3));
    for cy in 0..rows {
        for cx in 0..cols {
            let mut p = pack_cell(fb.cell(cx, cy, 0), bg_hint);
            if smooth {
                p = mosaic::smooth(fb, cx, cy, p);
            }
            let pos = (area.x + cx as u16, area.y + cy as u16);
            if let Some(cell) = buf.cell_mut(pos) {
                cell.set_char(p.glyph);
                cell.fg = colors[p.fg as usize];
                cell.bg = colors[p.bg as usize];
                cell.modifier = Modifier::empty();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::palette::idx::*;
    use std::collections::HashSet;

    #[test]
    fn sextant_table_covers_all_64_patterns_once() {
        let set: HashSet<char> = SEXTANTS.iter().copied().collect();
        assert_eq!(set.len(), 64);
        assert_eq!(glyph(0), ' ');
        assert_eq!(glyph(0b010101), '▌');
        assert_eq!(glyph(0b101010), '▐');
        assert_eq!(glyph(63), '█');
        // The other 60 are U+1FB00..=U+1FB3B in pattern order.
        let mut next = 0x1FB00;
        for p in 0..64u8 {
            if matches!(p, 0 | 21 | 42 | 63) {
                continue;
            }
            assert_eq!(glyph(p) as u32, next, "pattern {p:06b}");
            next += 1;
        }
        assert_eq!(next, 0x1FB3C);
    }

    #[test]
    fn sextant_bit_order_matches_unicode_names() {
        // BLOCK SEXTANT-n names the lit sixths: 1 2 / 3 4 / 5 6.
        assert_eq!(glyph(0b000001), '\u{1FB00}'); // SEXTANT-1
        assert_eq!(glyph(0b000010), '\u{1FB01}'); // SEXTANT-2
        assert_eq!(glyph(0b000011), '\u{1FB02}'); // SEXTANT-12
        assert_eq!(glyph(0b000100), '\u{1FB03}'); // SEXTANT-3
        assert_eq!(glyph(0b010100), '\u{1FB13}'); // SEXTANT-35
        assert_eq!(glyph(0b010110), '\u{1FB14}'); // SEXTANT-235
        assert_eq!(glyph(0b111110), '\u{1FB3B}'); // SEXTANT-23456
    }

    fn packed(glyph: char, fg: u8, bg: u8) -> Packed {
        Packed { glyph, fg, bg }
    }

    #[test]
    fn one_colour_is_a_space_on_that_colour() {
        assert_eq!(pack_cell([RED; 6], None), packed(' ', RED, RED));
        assert_eq!(pack_cell([RED; 6], Some(DARK_BLUE)), packed(' ', RED, RED));
    }

    #[test]
    fn half_blocks() {
        let left = [WHITE, BLACK, WHITE, BLACK, WHITE, BLACK];
        let right = [BLACK, WHITE, BLACK, WHITE, BLACK, WHITE];
        // 3–3 tie: the lower index (black) is the background.
        assert_eq!(pack_cell(left, None), packed('▌', WHITE, BLACK));
        assert_eq!(pack_cell(right, None), packed('▐', WHITE, BLACK));
        // With white as the hinted background the pattern inverts.
        assert_eq!(pack_cell(left, Some(WHITE)), packed('▐', BLACK, WHITE));
    }

    #[test]
    fn top_and_bottom_rows() {
        let top = [RED, RED, DARK_BLUE, DARK_BLUE, DARK_BLUE, DARK_BLUE];
        assert_eq!(pack_cell(top, None), packed('\u{1FB02}', RED, DARK_BLUE));
        let bottom = [DARK_BLUE, DARK_BLUE, DARK_BLUE, DARK_BLUE, RED, RED];
        assert_eq!(pack_cell(bottom, None), packed('\u{1FB2D}', RED, DARK_BLUE));
    }

    #[test]
    fn hint_inverts_when_the_board_is_the_minority() {
        // Five sprite pixels, one board pixel at the top-left.
        let px = [DARK_BLUE, GREEN, GREEN, GREEN, GREEN, GREEN];
        // No hint: green is the background, the lone board pixel the glyph.
        assert_eq!(pack_cell(px, None), packed('\u{1FB00}', DARK_BLUE, GREEN));
        // Board hinted: board stays the background, pattern is inverted.
        assert_eq!(
            pack_cell(px, Some(DARK_BLUE)),
            packed('\u{1FB3B}', GREEN, DARK_BLUE)
        );
        // A hint that is not in the cell changes nothing.
        assert_eq!(pack_cell(px, Some(RED)), pack_cell(px, None));
    }

    #[test]
    fn third_colour_snaps_to_the_nearer() {
        // 3 dark blue, 2 white, 1 medium blue: medium blue is nearer dark
        // blue than white, so it joins the background.
        let px = [WHITE, WHITE, DARK_BLUE, MEDIUM_BLUE, DARK_BLUE, DARK_BLUE];
        assert_eq!(pack_cell(px, None), packed('\u{1FB02}', WHITE, DARK_BLUE));
        // 3 black, 2 yellow, 1 orange: orange is nearer yellow.
        let px = [BLACK, YELLOW, BLACK, YELLOW, BLACK, ORANGE];
        assert_eq!(pack_cell(px, None), packed('▐', YELLOW, BLACK));
    }

    #[test]
    fn many_colours_keep_the_two_most_common() {
        let px = [RED, RED, GREEN, GREEN, GREEN, WHITE];
        let p = pack_cell(px, None);
        assert_eq!((p.fg, p.bg), (RED, GREEN));
        // White is nearer green than red under the weighted distance.
        assert_eq!(p.glyph, glyph(0b000011));
    }

    #[test]
    fn pack_writes_glyphs_and_colours_into_the_buffer() {
        use crate::gfx::palette::{ColorDepth, Theme};
        let palette = Palette::new(ColorDepth::Ansi16, Theme::Color);
        let mut fb = Framebuffer::for_cells(3, 2, DARK_BLUE);
        fb.fill_rect(0, 0, 1, 3, WHITE); // left column of cell (0,0)
        let mut buf = Buffer::empty(Rect::new(0, 0, 5, 3));
        pack(
            &fb,
            &palette,
            Rect::new(1, 1, 4, 2),
            &mut buf,
            Some(DARK_BLUE),
            false,
        );
        let c = &buf[(1, 1)];
        assert_eq!(c.symbol(), "▌");
        assert_eq!((c.fg, c.bg), (Color::White, Color::Blue));
        assert_eq!(buf[(2, 2)].bg, Color::Blue);
        // Outside the image (column 4) and outside the area stay untouched.
        assert_eq!(buf[(4, 1)], ratatui::buffer::Cell::EMPTY);
        assert_eq!(buf[(0, 0)], ratatui::buffer::Cell::EMPTY);
    }

    #[test]
    fn packs_a_200_by_60_frame_quickly() {
        use crate::gfx::palette::{ColorDepth, Theme};
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let mut fb = Framebuffer::for_cells(200, 60, DARK_BLUE);
        // Every pixel hinted, so the smoothing step looks at every cell.
        for i in 0..fb.width() as i32 {
            let hint = crate::gfx::mosaic::hint::AUTO;
            fb.fill_rect_hinted(i, (i * 7) % 180, 1, 5, (i % 16) as u8, hint);
            fb.fill_rect_hinted(i, (i * 7) % 180 + 5, 1, 9, DARK_BLUE, hint);
        }
        let area = Rect::new(0, 0, 200, 60);
        let mut buf = Buffer::empty(area);
        let start = std::time::Instant::now();
        for _ in 0..10 {
            pack(&fb, &palette, area, &mut buf, Some(DARK_BLUE), true);
        }
        let per_frame = start.elapsed() / 10;
        // Generous even for debug builds; a 30 fps frame is 33 ms.
        assert!(
            per_frame.as_millis() < 30,
            "pack took {per_frame:?} per frame"
        );
    }
}

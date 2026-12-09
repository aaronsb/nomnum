//! The startup sextant check: a smooth staircase, a ring and the Nommer,
//! 30 × 6 terminal cells. With a font that draws sextants these read at a
//! glance; without one they turn into rows of boxes.

use ratatui::{buffer::Buffer, layout::Rect};

use super::framebuffer::Framebuffer;
use super::packer;
use super::palette::{Palette, idx};
use super::sprites::{self, NommerFrame};

pub const COLS: u16 = 30;
pub const ROWS: u16 = 6;

/// Raw sextant glyphs forming a small hill, for screens that want to
/// show sextants as text: "🬞🬭🬵🬹🬻🬎🬆🬂🬀".
pub const SEXTANT_SAMPLE: &str = "🬞🬭🬵🬹🬻🬎🬆🬂🬀";

/// The patterns behind [`SEXTANT_SAMPLE`].
const SAMPLE_PATTERNS: [u8; 9] = [
    0b100000, 0b110000, 0b111000, 0b111100, 0b111110, 0b001111, 0b000111, 0b000011, 0b000001,
];

pub fn draw() -> Framebuffer {
    let mut fb = Framebuffer::for_cells(COLS, ROWS, idx::CLEAR);
    let h = fb.height() as i32; // 18

    // Staircase: a filled slope rising one pixel per column.
    for x in 0..18 {
        fb.fill_rect(x, h - 1 - x, 1, x + 1, idx::YELLOW);
    }

    // Ring, round on screen: pixels are about 3 wide to 4 tall.
    let (cx, cy) = (30.0f32, 9.0f32);
    for y in 0..h {
        for x in 20..40 {
            let dx = x as f32 + 0.5 - cx;
            let dy = (y as f32 + 0.5 - cy) * 4.0 / 3.0;
            let d = (dx * dx + dy * dy).sqrt();
            if (5.0..=8.5).contains(&d) {
                fb.set(x, y, idx::AQUA);
            }
        }
    }

    // The Nommer, aligned to whole cells.
    fb.blit(sprites::nommer(NommerFrame::Idle), 46, 4);
    fb
}

pub fn render(palette: &Palette, area: Rect, buf: &mut Buffer) {
    packer::pack(&draw(), palette, area, buf, Some(idx::CLEAR));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::packer::glyph;
    use crate::gfx::palette::{ColorDepth, Theme};

    #[test]
    fn sample_is_raw_sextants() {
        let expected: String = SAMPLE_PATTERNS.iter().map(|&p| glyph(p)).collect();
        assert_eq!(SEXTANT_SAMPLE, expected);
        for ch in SEXTANT_SAMPLE.chars() {
            assert!(('\u{1FB00}'..='\u{1FB3B}').contains(&ch), "{ch:?}");
        }
    }

    #[test]
    fn pattern_uses_many_distinct_sextants() {
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let area = Rect::new(0, 0, COLS, ROWS);
        let mut buf = Buffer::empty(area);
        render(&palette, area, &mut buf);
        let mut seen = std::collections::HashSet::new();
        for y in 0..ROWS {
            for x in 0..COLS {
                let ch = buf[(x, y)].symbol().chars().next().unwrap();
                if ('\u{1FB00}'..='\u{1FB3B}').contains(&ch) {
                    seen.insert(ch);
                }
            }
        }
        assert!(seen.len() >= 12, "only {} distinct sextants", seen.len());
    }
}

//! The startup sextant check: a smooth staircase, a ring and the Nommer,
//! 30 × 6 terminal cells. With a font that draws sextants these read at a
//! glance; without one they turn into rows of boxes.
//!
//! With smoothing on, the staircase and ring are hinted for automatic
//! smoothing, the resting Nommer uses its marks, and a small hill of
//! smooth mosaic glyphs stands under the Nommer, so a terminal that draws
//! sextants but not the mosaics shows it here too.

use ratatui::{buffer::Buffer, layout::Rect, style::Modifier};

use super::framebuffer::Framebuffer;
use super::mosaic::hint;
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

/// Smooth mosaics forming a hill with straight slopes, one pixel up for
/// every two across: "🭈🭆🭂█🭍🭑🬽".
pub const MOSAIC_SAMPLE: &str = "\u{1FB48}\u{1FB46}\u{1FB42}█\u{1FB4D}\u{1FB51}\u{1FB3D}";

/// Where [`MOSAIC_SAMPLE`] sits: under the Nommer, in its own colour.
const MOSAIC_AT: (u16, u16) = (22, 4);
const MOSAIC_COLOR: u8 = idx::ORANGE;

pub fn draw() -> Framebuffer {
    let mut fb = Framebuffer::for_cells(COLS, ROWS, idx::CLEAR);
    let h = fb.height() as i32; // 18

    // Staircase: a filled slope rising one pixel per column.
    for x in 0..18 {
        fb.fill_rect_hinted(x, h - 1 - x, 1, x + 1, idx::YELLOW, hint::AUTO);
    }

    // Ring, round on screen: pixels are about 3 wide to 4 tall.
    let (cx, cy) = (30.0f32, 9.0f32);
    for y in 0..h {
        for x in 20..40 {
            let dx = x as f32 + 0.5 - cx;
            let dy = (y as f32 + 0.5 - cy) * 4.0 / 3.0;
            let d = (dx * dx + dy * dy).sqrt();
            if (5.0..=8.5).contains(&d) {
                fb.set_hinted(x, y, idx::AQUA, hint::AUTO);
            }
        }
    }

    // The Nommer, aligned to whole cells, at rest.
    fb.blit(sprites::nommer(NommerFrame::Idle, None), 46, 4, true);
    fb
}

/// Draw the check into `area`; with `smooth`, smooth its diagonals and add
/// the row of smooth mosaics.
pub fn render(palette: &Palette, area: Rect, buf: &mut Buffer, smooth: bool) {
    packer::pack(&draw(), palette, area, buf, Some(idx::CLEAR), smooth);
    if !smooth {
        return;
    }
    let area = area.intersection(buf.area);
    let (x0, y) = MOSAIC_AT;
    for (i, ch) in MOSAIC_SAMPLE.chars().enumerate() {
        let x = x0 + i as u16;
        if x >= area.width || y >= area.height {
            continue;
        }
        if let Some(cell) = buf.cell_mut((area.x + x, area.y + y)) {
            cell.set_char(ch);
            cell.fg = palette.color(MOSAIC_COLOR);
            cell.bg = palette.color(idx::CLEAR);
            cell.modifier = Modifier::empty();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::mosaic::Mosaic;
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

    fn rendered(smooth: bool) -> Buffer {
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let area = Rect::new(0, 0, COLS, ROWS);
        let mut buf = Buffer::empty(area);
        render(&palette, area, &mut buf, smooth);
        buf
    }

    fn glyphs(buf: &Buffer) -> Vec<char> {
        let mut v = Vec::new();
        for y in 0..ROWS {
            for x in 0..COLS {
                v.push(buf[(x, y)].symbol().chars().next().unwrap());
            }
        }
        v
    }

    #[test]
    fn pattern_uses_many_distinct_sextants() {
        let seen: std::collections::HashSet<char> = glyphs(&rendered(false))
            .into_iter()
            .filter(|ch| ('\u{1FB00}'..='\u{1FB3B}').contains(ch))
            .collect();
        assert!(seen.len() >= 12, "only {} distinct sextants", seen.len());
    }

    #[test]
    fn the_mosaic_hill_is_a_continuous_outline() {
        // Each slope glyph's line ends on the cell's right side where the
        // next one's begins on its left (heights in thirds of the cell).
        let ends = |ch: char| {
            let m = Mosaic::of(ch).unwrap_or_else(|| panic!("{ch:?} is not a mosaic"));
            let (p, q) = m.line;
            let (l, r) = if p.x < q.x { (p, q) } else { (q, p) };
            assert!(l.x == 0 && r.x == 2, "{ch:?} spans the cell");
            (l.y, r.y)
        };
        let chars: Vec<char> = MOSAIC_SAMPLE.chars().collect();
        assert_eq!(chars.len(), 7);
        let heights: Vec<(i8, i8)> = chars
            .iter()
            .filter(|&&c| c != '█')
            .map(|&c| ends(c))
            .collect();
        assert_eq!(heights, [(3, 2), (2, 1), (1, 0), (0, 1), (1, 2), (2, 3)]);
        assert_eq!(chars[3], '█');
    }

    #[test]
    fn smooth_adds_mosaics_and_off_adds_none() {
        let is_mosaic = |ch: &char| ('\u{1FB3C}'..='\u{1FB67}').contains(ch);
        let off = glyphs(&rendered(false));
        assert!(!off.iter().any(is_mosaic));
        let on = rendered(true);
        let row: String = (MOSAIC_AT.0..MOSAIC_AT.0 + 7)
            .map(|x| on[(x, MOSAIC_AT.1)].symbol().to_string())
            .collect();
        assert_eq!(row, MOSAIC_SAMPLE);
        // The staircase and the ring smooth too, beyond the sample row.
        let smoothed = glyphs(&on).iter().filter(|c| is_mosaic(c)).count();
        assert!(smoothed > 6 + 4, "only {smoothed} smooth mosaics");
    }
}

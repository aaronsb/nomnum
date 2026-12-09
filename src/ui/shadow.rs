//! Classic TUI drop shadows.
//!
//! [`cast_shadow`] darkens what is already drawn under an L-shaped strip
//! beside a box (one row below, two columns right), keeping the glyphs
//! readable. Cast it before drawing the box, so the box covers its own
//! corner. It works on any rect and any buffer, clipping at the edge.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

use crate::gfx::palette::{rgb_dist, xterm_rgb};

/// Brightness kept under the shadow, in percent.
const KEEP: u32 = 40;

/// Shadow offset: columns right, rows down.
pub const DX: u16 = 2;
pub const DY: u16 = 1;

/// Darken the L-shaped shadow of `rect` in `buf`. Cells outside the
/// buffer are skipped.
pub fn cast_shadow(buf: &mut Buffer, rect: Rect) {
    cast_shadow_except(buf, rect, &[]);
}

/// Like [`cast_shadow`], but leaves every cell inside one of `clear`
/// untouched, for text the shadow must not darken.
pub fn cast_shadow_except(buf: &mut Buffer, rect: Rect, clear: &[Rect]) {
    if rect.is_empty() {
        return;
    }
    let area = buf.area;
    let (right, bottom) = (rect.right(), rect.bottom());
    // The strip below the box, shifted right, then the strip to its right,
    // shifted down; together one L with the corner counted once.
    let below = (rect.x + DX..right + DX).map(|x| (x, bottom));
    let beside = (rect.y + DY..bottom).flat_map(|y| (right..right + DX).map(move |x| (x, y)));
    for (x, y) in below.chain(beside) {
        if x >= area.x
            && y >= area.y
            && x < area.right()
            && y < area.bottom()
            && !clear.iter().any(|r| r.contains((x, y).into()))
        {
            let cell = &mut buf[(x, y)];
            cell.fg = darken(cell.fg, false);
            cell.bg = darken(cell.bg, true);
        }
    }
}

/// `c` at about 40% brightness for its colour depth.
fn darken(c: Color, background: bool) -> Color {
    match c {
        Color::Rgb(r, g, b) => {
            let s = |v: u8| (v as u32 * KEEP / 100) as u8;
            Color::Rgb(s(r), s(g), s(b))
        }
        Color::Indexed(n) if n >= 16 => Color::Indexed(darker_index(n)),
        Color::Black => Color::Black,
        _ if background => Color::Black,
        // The green screen keeps to shades of green.
        Color::LightGreen => Color::Green,
        Color::Green => Color::Black,
        _ => Color::DarkGray,
    }
}

/// The xterm colour (16–255) nearest to `n` at 40% brightness.
fn darker_index(n: u8) -> u8 {
    let t = xterm_rgb(n).map(|v| (v as u32 * KEEP / 100) as u8);
    (16..=255u8)
        .min_by_key(|&i| rgb_dist(t, xterm_rgb(i)))
        .unwrap_or(16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Style;

    const LIT: Color = Color::Rgb(200, 100, 50);

    fn buf(w: u16, h: u16, fg: Color, bg: Color) -> Buffer {
        let mut b = Buffer::empty(Rect::new(0, 0, w, h));
        for c in b.content.iter_mut() {
            c.set_symbol("x");
            c.set_style(Style::new().fg(fg).bg(bg));
        }
        b
    }

    fn sum(c: [u8; 3]) -> u32 {
        c.iter().map(|&v| v as u32).sum()
    }

    #[test]
    fn rgb_scales_to_forty_percent() {
        assert_eq!(darken(LIT, false), Color::Rgb(80, 40, 20));
        assert_eq!(
            darken(Color::Rgb(255, 255, 255), true),
            Color::Rgb(102, 102, 102)
        );
    }

    #[test]
    fn indexed_maps_to_a_darker_index() {
        for n in [21u8, 46, 196, 226, 231, 250] {
            let d = darker_index(n);
            assert!(d >= 16);
            assert!(sum(xterm_rgb(d)) < sum(xterm_rgb(n)), "{n} -> {d}");
        }
        // Pure red lands on a dark red, not grey or black.
        let [r, g, b] = xterm_rgb(darker_index(196));
        assert!(r > 0 && r < 150 && g == 0 && b == 0);
        assert_eq!(darker_index(16), 16);
    }

    #[test]
    fn indexed_cells_are_darkened_in_the_buffer() {
        let mut b = buf(10, 6, Color::Indexed(196), Color::Indexed(21));
        cast_shadow(&mut b, Rect::new(1, 1, 4, 3));
        let (Color::Indexed(f), Color::Indexed(g)) = (b[(6, 2)].fg, b[(6, 2)].bg) else {
            panic!("stays indexed");
        };
        assert!(sum(xterm_rgb(f)) < sum(xterm_rgb(196)));
        assert!(sum(xterm_rgb(g)) < sum(xterm_rgb(21)));
    }

    #[test]
    fn named_colours_go_black_or_dark_grey() {
        assert_eq!(darken(Color::Red, true), Color::Black);
        assert_eq!(darken(Color::White, true), Color::Black);
        assert_eq!(darken(Color::Reset, true), Color::Black);
        assert_eq!(darken(Color::Red, false), Color::DarkGray);
        assert_eq!(darken(Color::Reset, false), Color::DarkGray);
        assert_eq!(darken(Color::Black, false), Color::Black);
        assert_eq!(darken(Color::Black, true), Color::Black);
    }

    #[test]
    fn green_stays_green_on_the_green_screen() {
        assert_eq!(darken(Color::LightGreen, false), Color::Green);
        assert_eq!(darken(Color::Green, false), Color::Black);
        assert_eq!(darken(Color::LightGreen, true), Color::Black);
        assert_eq!(darken(Color::Green, true), Color::Black);
    }

    #[test]
    fn glyph_is_kept() {
        let mut b = buf(10, 6, Color::Red, Color::Blue);
        cast_shadow(&mut b, Rect::new(1, 1, 4, 3));
        assert_eq!(b[(6, 3)].symbol(), "x");
        assert_eq!(b[(6, 3)].bg, Color::Black);
        assert_eq!(b[(6, 3)].fg, Color::DarkGray);
    }

    #[test]
    fn shadow_is_an_l_shape() {
        let mut b = buf(12, 8, LIT, LIT);
        let r = Rect::new(2, 1, 4, 3); // x 2..6, y 1..4
        cast_shadow(&mut b, r);
        for y in 0..8 {
            for x in 0..12 {
                let below = y == 4 && (4..8).contains(&x);
                let right = (2..4).contains(&y) && (6..8).contains(&x);
                let shaded = b[(x, y)].bg != LIT;
                assert_eq!(shaded, below || right, "({x},{y})");
            }
        }
    }

    #[test]
    fn clips_at_the_buffer_edge() {
        let mut b = buf(6, 4, LIT, LIT);
        cast_shadow(&mut b, Rect::new(0, 0, 5, 4)); // shadow mostly outside
        cast_shadow(&mut b, Rect::new(10, 10, 4, 3)); // box off-buffer
        cast_shadow(&mut b, Rect::new(0, 0, 0, 0));
        // right strip rows 1..4, columns 5..7 clipped to column 5
        assert_ne!(b[(5, 1)].bg, LIT);
        assert_ne!(b[(5, 3)].bg, LIT);
        assert_eq!(b[(4, 3)].bg, LIT);
    }

    #[test]
    fn popup_casts_its_shadow_under_the_box() {
        use crate::gfx::Theme;
        let area = Rect::new(0, 0, 30, 12);
        let mut b = buf(30, 12, Color::Rgb(200, 100, 50), LIT);
        let st = crate::ui::UiStyle::new(Theme::Color);
        crate::ui::popup(area, &mut b, 10, 4, "", &st);
        // Box is x 10..20, y 4..8: shadow right of it and below it, text kept.
        assert_eq!(b[(20, 5)].bg, Color::Rgb(80, 40, 20));
        assert_eq!(b[(21, 8)].bg, Color::Rgb(80, 40, 20));
        assert_eq!(b[(21, 5)].symbol(), "x");
        // The box itself is cleared, not shaded.
        assert_eq!(b[(12, 5)].bg, Color::Black);
    }
}

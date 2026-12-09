//! Pixel rendering: an indexed-colour framebuffer at sextant resolution
//! (2×3 pixels per terminal cell), packed into two-colour sextant glyphs.
//!
//! The public items in this file are the contract `ui` and `app` code
//! against. Keep their names and signatures; add submodules freely.
//!
//! Pipeline: a scene is drawn into a [`Framebuffer`] of palette indices,
//! then [`packer::pack`] turns each 2×3 block of pixels into one sextant
//! glyph with a foreground and background colour. Where the art asks for
//! it and the "Smooth edges" setting is on, a cell crossed by a diagonal
//! edge gets a smooth mosaic glyph instead ([`mosaic`]). [`Scene`] holds the
//! board as plain data so it can be rendered (and tested) without a
//! `Game`.

// Some helpers here are for screens that do not exist yet.
#![allow(dead_code)]

pub mod framebuffer;
#[cfg(test)]
mod golden;
pub mod logo;
pub mod mosaic;
pub mod packer;
pub mod palette;
#[cfg(test)]
mod preview;
pub mod scene;
pub mod sprites;
pub mod test_pattern;

// Re-exports for `ui` and `app`; not all are used yet.
#[allow(unused_imports)]
pub use framebuffer::Framebuffer;
#[allow(unused_imports)]
pub use palette::{ColorDepth, Palette, Theme};
#[allow(unused_imports)]
pub use scene::{Scene, SceneWidget};
#[allow(unused_imports)]
pub use test_pattern::SEXTANT_SAMPLE;

use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use crate::game::Game;

/// Terminal columns and rows per grid cell.
pub const CELL_COLS: u16 = 10;
pub const CELL_ROWS: u16 = 4;
/// Rows the UI keeps above the board (status + rule) and below (message).
pub const ROWS_ABOVE: u16 = 2;
pub const ROWS_BELOW: u16 = 2;
pub const MIN_GRID_W: u16 = 6;
pub const MIN_GRID_H: u16 = 5;
/// Columns kept free on each side of the board. The design puts a 6×5
/// board (60 columns) on an 80-column terminal, so 10 columns a side.
pub const SIDE_COLS: u16 = 10;

/// How big the board is, fixed at launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoardLayout {
    pub grid_w: u16,
    pub grid_h: u16,
}

impl BoardLayout {
    /// Board size in terminal cells: (grid_w × CELL_COLS, grid_h × CELL_ROWS).
    pub fn size(self) -> (u16, u16) {
        (self.grid_w * CELL_COLS, self.grid_h * CELL_ROWS)
    }

    /// The largest grid that fits a terminal of `cols × rows`, leaving
    /// ROWS_ABOVE and ROWS_BELOW. `None` below 80×24 (6×5 cells).
    ///
    /// Also leaves SIDE_COLS on each side, which is what makes 80×24
    /// exactly 6×5 and 79 columns too narrow.
    pub fn fit(cols: u16, rows: u16) -> Option<BoardLayout> {
        let grid_w = cols.saturating_sub(2 * SIDE_COLS) / CELL_COLS;
        let grid_h = rows.saturating_sub(ROWS_ABOVE + ROWS_BELOW) / CELL_ROWS;
        (grid_w >= MIN_GRID_W && grid_h >= MIN_GRID_H).then_some(BoardLayout { grid_w, grid_h })
    }
}

/// Draws the board, its labels, the Nommer, Snarks and entry warnings.
/// Render it into an area of exactly `layout.size()`.
pub struct BoardWidget<'a> {
    pub game: &'a Game,
    pub layout: BoardLayout,
    pub palette: &'a Palette,
    /// Seconds since launch, for flashing warnings and idle animation.
    pub time: f32,
    /// Smooth diagonal edges of resting sprites (the "Smooth edges" setting).
    pub smooth: bool,
}

impl Widget for BoardWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let scene = Scene::from_game(self.game, self.time);
        let (w, h) = self.layout.size();
        let area = Rect {
            width: area.width.min(w),
            height: area.height.min(h),
            ..area
        };
        SceneWidget {
            scene: &scene,
            palette: self.palette,
            smooth: self.smooth,
        }
        .render(area, buf);
    }
}

/// A sextant test pattern for the startup check: a few recognisable
/// shapes (a diagonal staircase, a ring, the Nommer) that look broken
/// when the font lacks sextants. `TEST_W × TEST_H` terminal cells.
pub struct SextantTest<'a> {
    pub palette: &'a Palette,
    /// Smooth its diagonals and show a row of smooth mosaics.
    pub smooth: bool,
}

impl Widget for SextantTest<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        test_pattern::render(self.palette, area, buf, self.smooth);
    }
}

/// Size of [`SextantTest`] in terminal cells (30 × 6).
pub const TEST_W: u16 = test_pattern::COLS;
pub const TEST_H: u16 = test_pattern::ROWS;

/// The animated "NOMNUM" title logo in sextant pixels, `LOGO_W × LOGO_H`
/// terminal cells, with the Nommer chomping across it. Renders centred
/// in a larger area and clips in a smaller one.
pub struct Logo<'a> {
    pub palette: &'a Palette,
    pub time: f32,
    /// Smooth the letters' diagonals.
    pub smooth: bool,
}

impl Widget for Logo<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        logo::render(self.palette, self.time, area, buf, self.smooth);
    }
}

/// Size of [`Logo`] in terminal cells (60 × 8).
pub const LOGO_W: u16 = logo::COLS;
pub const LOGO_H: u16 = logo::ROWS;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_80x24_is_the_minimum_board() {
        assert_eq!(
            BoardLayout::fit(80, 24),
            Some(BoardLayout {
                grid_w: 6,
                grid_h: 5
            })
        );
        assert_eq!(
            BoardLayout {
                grid_w: 6,
                grid_h: 5
            }
            .size(),
            (60, 20)
        );
    }

    #[test]
    fn fit_rejects_smaller_terminals() {
        assert_eq!(BoardLayout::fit(79, 24), None);
        assert_eq!(BoardLayout::fit(80, 23), None);
        assert_eq!(BoardLayout::fit(0, 0), None);
    }

    #[test]
    fn fit_grows_with_the_terminal() {
        let l = BoardLayout::fit(120, 40).unwrap();
        assert_eq!(
            l,
            BoardLayout {
                grid_w: 10,
                grid_h: 9
            }
        );
        let (w, h) = l.size();
        assert!(w + 2 * SIDE_COLS <= 120 && h + ROWS_ABOVE + ROWS_BELOW <= 40);
        assert_eq!(
            BoardLayout::fit(89, 27),
            Some(BoardLayout {
                grid_w: 6,
                grid_h: 5
            })
        );
        assert_eq!(
            BoardLayout::fit(90, 28),
            Some(BoardLayout {
                grid_w: 7,
                grid_h: 6
            })
        );
    }
}

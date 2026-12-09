//! Pixel rendering: an indexed-colour framebuffer at sextant resolution
//! (2×3 pixels per terminal cell), packed into two-colour sextant glyphs.
//!
//! The public items in this file are the contract `ui` and `app` code
//! against. Keep their names and signatures; add submodules freely.

pub mod palette;

pub use palette::{ColorDepth, Palette, Theme};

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
    pub fn fit(cols: u16, rows: u16) -> Option<BoardLayout> {
        let _ = (cols, rows);
        todo!("gfx: BoardLayout::fit")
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
}

impl Widget for BoardWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let _ = (area, buf);
        todo!("gfx: BoardWidget::render")
    }
}

/// A sextant test pattern for the startup check: a few recognisable
/// shapes (a diagonal staircase, a ring, the Nommer) that look broken
/// when the font lacks sextants. About 30 × 6 terminal cells.
pub struct SextantTest<'a> {
    pub palette: &'a Palette,
}

impl Widget for SextantTest<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let _ = (area, buf);
        todo!("gfx: SextantTest::render")
    }
}

/// The animated "NOMNUM" title logo in sextant pixels, about 60 × 8
/// terminal cells, with the Nommer chomping across it.
pub struct Logo<'a> {
    pub palette: &'a Palette,
    pub time: f32,
}

impl Widget for Logo<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let _ = (area, buf);
        todo!("gfx: Logo::render")
    }
}

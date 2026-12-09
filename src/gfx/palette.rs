//! The 16-colour palette, theme, and colour depth.

use ratatui::style::Color;

/// How many colours the terminal can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ColorDepth {
    TrueColor,
    Ansi256,
    Ansi16,
}

impl ColorDepth {
    /// From `COLORTERM`: "truecolor"/"24bit" → TrueColor, else Ansi256.
    pub fn detect() -> ColorDepth {
        todo!("gfx: ColorDepth::detect")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Color,
    Green,
}

/// Palette indices. The framebuffer stores these; `Palette::color` maps
/// them to terminal colours.
pub mod idx {
    pub const BLACK: u8 = 0;
    pub const RED: u8 = 1;
    pub const DARK_BLUE: u8 = 2;
    pub const PURPLE: u8 = 3;
    pub const DARK_GREEN: u8 = 4;
    pub const GREY: u8 = 5;
    pub const MEDIUM_BLUE: u8 = 6;
    pub const LIGHT_BLUE: u8 = 7;
    pub const BROWN: u8 = 8;
    pub const ORANGE: u8 = 9;
    pub const GREY2: u8 = 10;
    pub const PINK: u8 = 11;
    pub const GREEN: u8 = 12;
    pub const YELLOW: u8 = 13;
    pub const AQUA: u8 = 14;
    pub const WHITE: u8 = 15;
}

pub struct Palette {
    pub depth: ColorDepth,
    pub theme: Theme,
}

impl Palette {
    pub fn new(depth: ColorDepth, theme: Theme) -> Palette {
        Palette { depth, theme }
    }

    /// The terminal colour for palette index `i` at this depth and theme.
    pub fn color(&self, i: u8) -> Color {
        let _ = i;
        todo!("gfx: Palette::color")
    }
}

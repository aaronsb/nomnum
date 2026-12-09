//! The 16-colour palette, theme, and colour depth.
//!
//! The framebuffer stores palette indices (see [`idx`]). [`Palette::color`]
//! maps an index to a terminal colour for the chosen depth and theme. All
//! mapping tables are computed at compile time, so the lookup is a match
//! and an array index.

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
        ColorDepth::from_colorterm(std::env::var("COLORTERM").ok().as_deref())
    }

    /// The rule behind [`ColorDepth::detect`], for a given `COLORTERM` value.
    pub fn from_colorterm(value: Option<&str>) -> ColorDepth {
        match value.map(|v| v.trim().to_ascii_lowercase()) {
            Some(v) if v == "truecolor" || v == "24bit" => ColorDepth::TrueColor,
            _ => ColorDepth::Ansi256,
        }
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
    /// Not a palette colour: "leave the terminal's own colour here".
    /// `Palette::color` maps it to `Color::Reset`; the packer treats it as
    /// black when it has to snap a third colour. Used by the logo and the
    /// sextant test so they sit on whatever background the screen has.
    pub const CLEAR: u8 = 16;
}

/// Number of palette entries, counting [`idx::CLEAR`].
pub const ENTRIES: usize = 17;

/// The base palette: sixteen colours in the spirit of 1980s low-res
/// home-computer palettes. Our own values, indexed by [`idx`]. The last
/// entry stands in for [`idx::CLEAR`] when measuring distances.
pub const RGB: [[u8; 3]; ENTRIES] = [
    [0x00, 0x00, 0x00], // black
    [0xD8, 0x2C, 0x3C], // red
    [0x1C, 0x1E, 0x6A], // dark blue (the board)
    [0xD0, 0x40, 0xE8], // purple, leaning magenta
    [0x14, 0x74, 0x40], // dark green
    [0x5C, 0x5C, 0x68], // grey
    [0x34, 0x5E, 0xD8], // medium blue (grid lines)
    [0x8C, 0xB8, 0xFF], // light blue
    [0x7A, 0x4E, 0x14], // brown
    [0xF2, 0x7E, 0x1A], // orange
    [0xA8, 0xA8, 0xB4], // grey 2
    [0xFF, 0x9A, 0xCC], // pink
    [0x40, 0xE0, 0x44], // green
    [0xF8, 0xE6, 0x3A], // yellow
    [0x4C, 0xEA, 0xDA], // aqua
    [0xFF, 0xFF, 0xFF], // white
    [0x00, 0x00, 0x00], // clear (treated as black)
];

/// Weighted squared RGB distance; green counts most, then blue, then red.
pub const fn rgb_dist(a: [u8; 3], b: [u8; 3]) -> u32 {
    let dr = a[0] as i32 - b[0] as i32;
    let dg = a[1] as i32 - b[1] as i32;
    let db = a[2] as i32 - b[2] as i32;
    (2 * dr * dr + 4 * dg * dg + 3 * db * db) as u32
}

/// Distance between palette entries, for the packer's snapping.
pub const DIST: [[u32; ENTRIES]; ENTRIES] = {
    let mut t = [[0u32; ENTRIES]; ENTRIES];
    let mut i = 0;
    while i < ENTRIES {
        let mut j = 0;
        while j < ENTRIES {
            t[i][j] = rgb_dist(RGB[i], RGB[j]);
            j += 1;
        }
        i += 1;
    }
    t
};

/// Perceived brightness 0–255 (Rec. 601 weights).
const fn luma(c: [u8; 3]) -> u32 {
    (299 * c[0] as u32 + 587 * c[1] as u32 + 114 * c[2] as u32) / 1000
}

/// The green-screen palette: every entry as a phosphor green of the same
/// brightness order. Mid tones are lifted (half linear, half square
/// root) so dim sprites still stand off the dark board.
pub const GREEN_RGB: [[u8; 3]; ENTRIES] = {
    let mut t = [[0u8; 3]; ENTRIES];
    let mut i = 0;
    while i < ENTRIES {
        let l = luma(RGB[i]);
        let lifted = (l + (l * 255).isqrt()) / 2;
        let g = 14 + lifted * (255 - 14) / 255;
        t[i] = [(g * 0x50 / 255) as u8, g as u8, (g * 0x68 / 255) as u8];
        i += 1;
    }
    t
};

/// The 24 grey levels and 6 cube levels of the xterm 256-colour palette.
const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];

const fn xterm_rgb(n: u8) -> [u8; 3] {
    if n >= 232 {
        let v = 8 + 10 * (n - 232);
        [v, v, v]
    } else {
        let k = n - 16;
        [
            CUBE[(k / 36) as usize],
            CUBE[(k / 6 % 6) as usize],
            CUBE[(k % 6) as usize],
        ]
    }
}

/// Nearest xterm colour among 16–255. Indices 0–15 are skipped: terminals
/// let users redefine them, so they are not a fixed colour.
const fn nearest_xterm(c: [u8; 3]) -> u8 {
    let mut best = 16u8;
    let mut best_d = u32::MAX;
    let mut n = 16u16;
    while n < 256 {
        let d = rgb_dist(c, xterm_rgb(n as u8));
        if d < best_d {
            best_d = d;
            best = n as u8;
        }
        n += 1;
    }
    best
}

const fn xterm_table(src: &[[u8; 3]; ENTRIES]) -> [u8; ENTRIES] {
    let mut t = [0u8; ENTRIES];
    let mut i = 0;
    while i < ENTRIES {
        t[i] = nearest_xterm(src[i]);
        i += 1;
    }
    t
}

const XTERM: [u8; ENTRIES] = xterm_table(&RGB);
const XTERM_GREEN: [u8; ENTRIES] = xterm_table(&GREEN_RGB);

/// Hand-matched ANSI colours. The ANSI 16 are user-defined, so a table
/// that keeps hues and keeps the board and its grid lines apart beats a
/// distance search against one terminal's defaults.
const ANSI16: [Color; 16] = [
    Color::Black,        // black
    Color::Red,          // red
    Color::Blue,         // dark blue
    Color::Magenta,      // purple
    Color::Green,        // dark green
    Color::DarkGray,     // grey
    Color::LightBlue,    // medium blue
    Color::Cyan,         // light blue
    Color::Yellow,       // brown (ANSI dark yellow)
    Color::LightRed,     // orange
    Color::Gray,         // grey 2
    Color::LightMagenta, // pink
    Color::LightGreen,   // green
    Color::LightYellow,  // yellow
    Color::LightCyan,    // aqua
    Color::White,        // white
];

fn ansi16_green(i: usize) -> Color {
    match luma(RGB[i]) {
        0..48 => Color::Black,
        48..150 => Color::Green,
        _ => Color::LightGreen,
    }
}

/// The menu wallpaper's two shades (see `gfx::wallpaper`), dimmer than
/// anything in the palette so the symbols stay in the background. They
/// sit outside the indexed palette: the wallpaper is never packed with
/// other art.
pub const WALLPAPER_RGB: [[u8; 3]; 2] = [[0x13, 0x13, 0x17], [0x1A, 0x1A, 0x1F]];
/// The same shades as very dark phosphor greens.
pub const WALLPAPER_GREEN_RGB: [[u8; 3]; 2] = [[0x04, 0x13, 0x08], [0x06, 0x1B, 0x0B]];

const fn xterm_pair(src: [[u8; 3]; 2]) -> [u8; 2] {
    [nearest_xterm(src[0]), nearest_xterm(src[1])]
}

/// In 256 colours the greys land on the xterm grey ramp. xterm has no
/// green that dark (its darkest, #005f00, would shout), so the green
/// theme gets the same near-black greys.
const WALLPAPER_XTERM: [u8; 2] = xterm_pair(WALLPAPER_RGB);
const WALLPAPER_XTERM_GREEN: [u8; 2] = xterm_pair(WALLPAPER_GREEN_RGB);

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
        let i = i as usize;
        if i >= 16 {
            return Color::Reset;
        }
        match (self.depth, self.theme) {
            (ColorDepth::TrueColor, Theme::Color) => rgb_color(RGB[i]),
            (ColorDepth::TrueColor, Theme::Green) => rgb_color(GREEN_RGB[i]),
            (ColorDepth::Ansi256, Theme::Color) => Color::Indexed(XTERM[i]),
            (ColorDepth::Ansi256, Theme::Green) => Color::Indexed(XTERM_GREEN[i]),
            (ColorDepth::Ansi16, Theme::Color) => ANSI16[i],
            (ColorDepth::Ansi16, Theme::Green) => ansi16_green(i),
        }
    }

    /// The wallpaper's two shades, or `None` in 16 colours: the only
    /// greys there are DarkGray and Gray, far too bright for a
    /// background, so the menus go without wallpaper.
    pub fn wallpaper(&self) -> Option<[Color; 2]> {
        let xterm = |t: [u8; 2]| t.map(Color::Indexed);
        match (self.depth, self.theme) {
            (ColorDepth::TrueColor, Theme::Color) => Some(WALLPAPER_RGB.map(rgb_color)),
            (ColorDepth::TrueColor, Theme::Green) => Some(WALLPAPER_GREEN_RGB.map(rgb_color)),
            (ColorDepth::Ansi256, Theme::Color) => Some(xterm(WALLPAPER_XTERM)),
            (ColorDepth::Ansi256, Theme::Green) => Some(xterm(WALLPAPER_XTERM_GREEN)),
            (ColorDepth::Ansi16, _) => None,
        }
    }
}

fn rgb_color(c: [u8; 3]) -> Color {
    Color::Rgb(c[0], c[1], c[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_reads_colorterm_values() {
        assert_eq!(
            ColorDepth::from_colorterm(Some("truecolor")),
            ColorDepth::TrueColor
        );
        assert_eq!(
            ColorDepth::from_colorterm(Some("24bit")),
            ColorDepth::TrueColor
        );
        assert_eq!(
            ColorDepth::from_colorterm(Some("TrueColor")),
            ColorDepth::TrueColor
        );
        assert_eq!(ColorDepth::from_colorterm(Some("")), ColorDepth::Ansi256);
        assert_eq!(ColorDepth::from_colorterm(Some("yes")), ColorDepth::Ansi256);
        assert_eq!(ColorDepth::from_colorterm(None), ColorDepth::Ansi256);
    }

    #[test]
    fn truecolor_gives_rgb() {
        let p = Palette::new(ColorDepth::TrueColor, Theme::Color);
        assert_eq!(p.color(idx::WHITE), Color::Rgb(255, 255, 255));
        assert_eq!(p.color(idx::BLACK), Color::Rgb(0, 0, 0));
        for i in 0..16 {
            assert!(matches!(p.color(i), Color::Rgb(..)));
        }
    }

    #[test]
    fn ansi256_gives_indexed_outside_the_user_sixteen() {
        for theme in [Theme::Color, Theme::Green] {
            let p = Palette::new(ColorDepth::Ansi256, theme);
            for i in 0..16 {
                match p.color(i) {
                    Color::Indexed(n) => assert!(n >= 16, "index {i} → {n}"),
                    other => panic!("index {i} → {other:?}"),
                }
            }
        }
        let p = Palette::new(ColorDepth::Ansi256, Theme::Color);
        assert_eq!(p.color(idx::WHITE), Color::Indexed(231));
        assert_eq!(p.color(idx::BLACK), Color::Indexed(16));
    }

    #[test]
    fn ansi16_gives_named_colours() {
        let p = Palette::new(ColorDepth::Ansi16, Theme::Color);
        for i in 0..16 {
            assert!(!matches!(
                p.color(i),
                Color::Rgb(..) | Color::Indexed(_) | Color::Reset
            ));
        }
        assert_eq!(p.color(idx::RED), Color::Red);
        // The board and its grid lines must stay apart.
        assert_ne!(p.color(idx::DARK_BLUE), p.color(idx::MEDIUM_BLUE));
    }

    #[test]
    fn snark_colours_stay_distinct_at_every_depth() {
        let snarks = [idx::RED, idx::PURPLE, idx::YELLOW, idx::AQUA, idx::GREEN];
        for depth in [
            ColorDepth::TrueColor,
            ColorDepth::Ansi256,
            ColorDepth::Ansi16,
        ] {
            let p = Palette::new(depth, Theme::Color);
            for (a, &i) in snarks.iter().enumerate() {
                for &j in &snarks[a + 1..] {
                    assert_ne!(p.color(i), p.color(j), "{depth:?}: {i} vs {j}");
                }
            }
        }
    }

    #[test]
    fn green_theme_is_all_green() {
        let p = Palette::new(ColorDepth::TrueColor, Theme::Green);
        let mut last = 0;
        let mut order: Vec<u8> = (0..16).collect();
        order.sort_by_key(|&i| luma(RGB[i as usize]));
        for i in order {
            let Color::Rgb(r, g, b) = p.color(i) else {
                panic!("not rgb")
            };
            assert!(g >= r && g >= b, "index {i} is not green: {r},{g},{b}");
            assert!(g >= last, "green shades follow brightness");
            last = g;
        }
        let p = Palette::new(ColorDepth::Ansi16, Theme::Green);
        for i in 0..16 {
            assert!(matches!(
                p.color(i),
                Color::Black | Color::Green | Color::LightGreen
            ));
        }
    }

    #[test]
    fn wallpaper_shades_are_darker_than_the_palette() {
        let darkest = (1..16).map(|i| luma(RGB[i])).min().unwrap();
        for rgb in WALLPAPER_RGB.iter().chain(&WALLPAPER_GREEN_RGB) {
            assert!(luma(*rgb) < darkest, "{rgb:?}");
        }
        for [r, g, b] in WALLPAPER_GREEN_RGB {
            assert!(g > r && g > b);
        }
        for theme in [Theme::Color, Theme::Green] {
            let p = Palette::new(ColorDepth::Ansi256, theme);
            let [a, b] = p.wallpaper().unwrap();
            assert_ne!(a, b, "{theme:?}: the two shades stay apart");
            for c in [a, b] {
                // Grey ramp, darker than palette black's neighbour 235.
                assert!(matches!(c, Color::Indexed(232..=234)), "{theme:?}: {c:?}");
            }
            assert_eq!(Palette::new(ColorDepth::Ansi16, theme).wallpaper(), None);
        }
    }

    #[test]
    fn clear_is_reset() {
        for depth in [
            ColorDepth::TrueColor,
            ColorDepth::Ansi256,
            ColorDepth::Ansi16,
        ] {
            assert_eq!(
                Palette::new(depth, Theme::Color).color(idx::CLEAR),
                Color::Reset
            );
        }
    }
}

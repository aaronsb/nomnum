//! Board colour schemes: each level recolours the playfield, the way old
//! Atari games did, so a new level feels new.
//!
//! A scheme sets the colours of the board's four roles: the board itself
//! ([`idx::DARK_BLUE`]), its grid lines ([`idx::MEDIUM_BLUE`]), its
//! ghost ([`idx::GHOST`]), a shade a little darker than the board, and
//! its maze walls ([`idx::WALL`]), the grid lines lightened. The
//! framebuffer always holds those four indices; a [`Palette`] given a
//! scheme ([`Palette::with_scheme`]) says what colour they are. So every
//! scheme draws exactly the same pixels and glyphs, and scheme 0, today's
//! deep blue, is byte for byte the board as it always was. Sprites,
//! warnings, marks and labels keep their colours in every scheme; the
//! schemes are chosen so all of them stay clear (see the tests).
//!
//! Level 1 is scheme 0 and the schemes then follow in a fixed rotation,
//! so consecutive levels always differ. Where a terminal cannot show a
//! scheme well the palette falls back (see [`Palette::board_scheme`]): the
//! green screen steps the board's brightness through [`GREEN_LEVELS`]
//! instead of changing its hue, and 16 colours, and the green screen in
//! 256 colours, keep scheme 0 for every level.
//!
//! [`Palette`]: super::palette::Palette
//! [`Palette::with_scheme`]: super::palette::Palette::with_scheme
//! [`Palette::board_scheme`]: super::palette::Palette::board_scheme

use super::palette::{GREEN_RGB, RGB, idx, nearest_xterm, phosphor, xterm_ghost, xterm_wall};

/// One board colour scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scheme {
    pub name: &'static str,
    /// In 24-bit colour.
    pub board: [u8; 3],
    pub grid: [u8; 3],
    /// In 256 colours: the board and its grid lines, chosen by hand. The
    /// xterm cube has few dark colours, so a scheme with none near it
    /// borrows a board that keeps everything readable and keeps its own
    /// grid lines.
    pub xterm: [u8; 2],
}

impl Scheme {
    /// Board, grid line, ghost and wall, in 24-bit colour, in [`role`]
    /// order.
    pub const fn rgb(&self) -> [[u8; 3]; 4] {
        [self.board, self.grid, ghost(self.board), wall(self.grid)]
    }

    /// Board, grid line, ghost and wall, as xterm colours, in [`role`]
    /// order. The ghost is the nearest xterm colour to the 24-bit ghost
    /// that is darker than the xterm board; the wall is the xterm grid
    /// line lightened.
    pub const fn xterm(&self) -> [u8; 4] {
        let [board, grid] = self.xterm;
        [
            board,
            grid,
            xterm_ghost(ghost(self.board), board),
            xterm_wall(grid),
        ]
    }
}

/// The ghost of a board colour: two thirds of it, a little darker.
pub const fn ghost(board: [u8; 3]) -> [u8; 3] {
    [
        (board[0] as u32 * 2 / 3) as u8,
        (board[1] as u32 * 2 / 3) as u8,
        (board[2] as u32 * 2 / 3) as u8,
    ]
}

/// The wall over grid lines of colour `grid`: the grid line taken half
/// way to white, so a wall reads as a thick, bright grid line.
pub const fn wall(grid: [u8; 3]) -> [u8; 3] {
    [
        grid[0] + (255 - grid[0]) / 2,
        grid[1] + (255 - grid[1]) / 2,
        grid[2] + (255 - grid[2]) / 2,
    ]
}

/// The green screen's wall over grid lines of green `g`: the same, kept
/// to the phosphor's hue.
pub const fn green_wall(g: u8) -> [u8; 3] {
    phosphor(g + (255 - g) / 2)
}

/// Which of a scheme's four colours a palette index takes: 0 the board,
/// 1 its grid lines, 2 its ghost, 3 its walls; `None` for every other
/// index.
pub const fn role(i: u8) -> Option<usize> {
    match i {
        idx::DARK_BLUE => Some(0),
        idx::MEDIUM_BLUE => Some(1),
        idx::GHOST => Some(2),
        idx::WALL => Some(3),
        _ => None,
    }
}

/// How many schemes there are.
pub const SCHEME_COUNT: usize = 6;

/// The schemes, in the order levels go through them. Neighbours differ in
/// hue as well as colour, and the last differs from the first. Each board
/// is dark and saturated: a dark grey board would sit too near the black
/// of pupils and mouths and the grey of a guess's X, and a light one would
/// lose the light sprites.
pub const SCHEMES: [Scheme; SCHEME_COUNT] = [
    Scheme {
        name: "deep blue",
        board: RGB[idx::DARK_BLUE as usize],
        grid: RGB[idx::MEDIUM_BLUE as usize],
        xterm: [17, 62],
    },
    Scheme {
        name: "rust",
        board: [0x4E, 0x22, 0x0C],
        grid: [0xA0, 0x54, 0x1E],
        xterm: [52, 130],
    },
    Scheme {
        name: "sea teal",
        board: [0x00, 0x40, 0x30],
        grid: [0x1A, 0x84, 0x66],
        // xterm's teal, 23, is too light for the grey X and dimmed labels.
        xterm: [17, 30],
    },
    Scheme {
        name: "plum",
        board: [0x46, 0x18, 0x5A],
        grid: [0x8A, 0x48, 0xB8],
        xterm: [53, 97],
    },
    Scheme {
        name: "moss",
        board: [0x26, 0x3A, 0x0A],
        grid: [0x5E, 0x8E, 0x22],
        // xterm has no dark green but 22, too light for the dimmed labels,
        // and its olive, 58, is too light for any label: borrow violet.
        xterm: [54, 98],
    },
    Scheme {
        name: "maroon",
        board: [0x50, 0x14, 0x28],
        grid: [0xA0, 0x38, 0x4E],
        xterm: [52, 131],
    },
];

/// Each scheme's two border inks ([`idx::BORDER_LIGHT`] and
/// [`idx::BORDER_ACCENT`]), in [`SCHEMES`] order. The board border
/// (`gfx::border`) draws in these and the scheme's board and grid-line
/// colours, on the screen's black, so a border always matches its board.
/// The light ink is a pale tint of the grid lines; the accent a warm or
/// contrasting colour for flowers, eyes and jewels.
pub const BORDER_INKS: [[[u8; 3]; 2]; SCHEME_COUNT] = [
    [[0xA4, 0xC0, 0xFF], [0xF4, 0xC4, 0x30]], // deep blue: ice, gold
    [[0xEC, 0xB0, 0x78], [0x4E, 0xC8, 0xB4]], // rust: peach, turquoise
    [[0x86, 0xDC, 0xBC], [0xFF, 0x8C, 0x6E]], // sea teal: mint, coral
    [[0xD4, 0xA8, 0xF4], [0xF6, 0xCC, 0x48]], // plum: lilac, gold
    [[0xBC, 0xDE, 0x74], [0xF4, 0x90, 0xB8]], // moss: lime, rose
    [[0xF2, 0xA2, 0xB0], [0xEC, 0xCC, 0x64]], // maroon: blush, honey
];

/// [`BORDER_INKS`] as the nearest xterm colours.
pub const BORDER_XTERM: [[u8; 2]; SCHEME_COUNT] = {
    let mut t = [[0u8; 2]; SCHEME_COUNT];
    let mut k = 0;
    while k < SCHEME_COUNT {
        t[k] = [
            nearest_xterm(BORDER_INKS[k][0]),
            nearest_xterm(BORDER_INKS[k][1]),
        ];
        k += 1;
    }
    t
};

/// Which border ink a palette index is: 0 light, 1 accent; `None` for
/// every other index.
pub const fn border_role(i: u8) -> Option<usize> {
    match i {
        idx::BORDER_LIGHT => Some(0),
        idx::BORDER_ACCENT => Some(1),
        _ => None,
    }
}

/// The scheme for `level` (1-based): level 1 takes scheme 0, the deep blue,
/// and each level after it the next scheme, round and round.
pub fn for_level(level: u32) -> u8 {
    ((level.max(1) - 1) % SCHEMES.len() as u32) as u8
}

/// A green-screen board level: board, grid line, ghost and wall.
const fn green_level(board: u8, grid: u8) -> [[u8; 3]; 4] {
    [
        phosphor(board),
        phosphor(grid),
        ghost(phosphor(board)),
        green_wall(grid),
    ]
}

/// On the green screen schemes change the board's brightness, not its
/// hue: scheme `k` shows level `k % 3`. Level 0 is the green board as it
/// always was; the others are darker, which only widens the gap to the
/// sprites, all brighter greens. [`SCHEMES`]'s length is a multiple of
/// three, so consecutive levels differ here too.
pub const GREEN_LEVELS: [[[u8; 3]; 4]; 3] = [
    [
        GREEN_RGB[idx::DARK_BLUE as usize],
        GREEN_RGB[idx::MEDIUM_BLUE as usize],
        GREEN_RGB[idx::GHOST as usize],
        GREEN_RGB[idx::WALL as usize],
    ],
    green_level(60, 108),
    green_level(44, 96),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Rule;
    use crate::game::SnarkKind;
    use crate::gfx::badge;
    use crate::gfx::palette::{ColorDepth, Palette, Theme, luma, xterm_rgb};
    use crate::gfx::scene::{
        BOARD, GATE_OPEN, GATE_SEALED, GATE_SHUT, GHOST, GRID_LINE, LABEL, LABEL_HATCHING,
        LABEL_MARKED, MARK_GUESS, MARK_PROVEN, WALL,
    };
    use crate::gfx::sprites::{FRIEND_COLOR, NOMMER_COLOR, snark_color};
    use ratatui::style::Color;

    /// The least CIE76 colour difference (ΔE*ab) between a scheme's board
    /// and anything drawn on it. 2.3 is about the smallest difference the
    /// eye can see; 30 is a plain difference at a glance. The deep blue
    /// keeps at least 50.
    const MIN_DELTA_E: f64 = 30.0;
    /// The least WCAG contrast ratio of the labels on the board (AAA for
    /// normal text), and of a crossed-out cell's dimmed label (AA).
    const MIN_LABEL_CONTRAST: f64 = 7.0;
    const MIN_MARKED_LABEL_CONTRAST: f64 = 4.5;
    /// The least contrast of a Mixed board's text badges, small bold text
    /// in a colour for each kind of rule (AA).
    const MIN_BADGE_CONTRAST: f64 = 4.5;
    /// The green screen draws everything in one hue, so differences there
    /// are brightness alone and smaller. Its board as it always was, level
    /// 0, keeps 26 to the grey X and 4.1 to the dimmed labels; these hold
    /// every level to that.
    const MIN_GREEN_DELTA_E: f64 = 20.0;
    const MIN_GREEN_MARKED_LABEL_CONTRAST: f64 = 4.0;
    /// The least difference between a board and its grid lines, and
    /// between the boards of consecutive levels.
    const MIN_GRID_DELTA_E: f64 = 20.0;
    const MIN_STEP_DELTA_E: f64 = 20.0;
    const MIN_GREEN_STEP_DELTA_E: f64 = 5.0;
    /// The least difference between a board and its walls, and between
    /// the walls and the grid lines they stand on, so a wall reads as a
    /// wall and not as one more grid line.
    const MIN_WALL_DELTA_E: f64 = 40.0;
    const MIN_WALL_GRID_DELTA_E: f64 = 20.0;
    /// On the green screen: brightness alone.
    const MIN_GREEN_WALL_DELTA_E: f64 = 30.0;
    const MIN_GREEN_WALL_GRID_DELTA_E: f64 = 15.0;

    fn linear(c: u8) -> f64 {
        let c = c as f64 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// WCAG relative luminance.
    fn luminance(c: [u8; 3]) -> f64 {
        0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2])
    }

    fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    /// sRGB to CIE L*a*b*, D65 white.
    fn lab(c: [u8; 3]) -> [f64; 3] {
        let [r, g, b] = c.map(linear);
        let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
        let f = |t: f64| {
            if t > 0.008856 {
                t.cbrt()
            } else {
                7.787 * t + 16.0 / 116.0
            }
        };
        let (fx, fy, fz) = (f(x), f(y), f(z));
        [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
    }

    /// CIE76 ΔE*ab.
    fn delta_e(a: [u8; 3], b: [u8; 3]) -> f64 {
        let (a, b) = (lab(a), lab(b));
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    /// The RGB a terminal shows for a palette colour.
    fn shown(c: Color) -> [u8; 3] {
        match c {
            Color::Rgb(r, g, b) => [r, g, b],
            Color::Indexed(n) => xterm_rgb(n),
            other => panic!("{other:?} has no fixed RGB"),
        }
    }

    /// Everything drawn on the board, by palette index: every sprite
    /// colour, which also colours the Snarks' entry warnings, the prime
    /// badge's P and both crosses.
    fn inks() -> Vec<(String, u8)> {
        let mut v = vec![("Nommer".to_string(), NOMMER_COLOR)];
        for kind in [
            SnarkKind::Drifter,
            SnarkKind::Hopper,
            SnarkKind::Stalker,
            SnarkKind::Scrambler,
        ] {
            v.push((format!("{kind:?}"), snark_color(kind)));
        }
        v.push(("eye whites".into(), idx::WHITE));
        v.push(("pupils and mouths".into(), idx::BLACK));
        v.push(("red eyes and tongue".into(), idx::RED));
        v.push(("prime P".into(), badge::color(&Rule::Primes)));
        v.push(("guess X".into(), MARK_GUESS));
        v.push(("proven X".into(), MARK_PROVEN));
        v.push(("shut gate".into(), GATE_SHUT));
        v.push(("open gate and Peek".into(), GATE_OPEN));
        v.push(("sealed gate".into(), GATE_SEALED));
        v.push(("Freeze snowflake".into(), idx::LIGHT_BLUE));
        v.push(("Shield".into(), idx::GREY2));
        v.push(("Helper and its friend".into(), FRIEND_COLOR));
        v
    }

    struct Limits {
        delta_e: f64,
        label: f64,
        marked_label: f64,
        badge: f64,
    }

    const COLOUR: Limits = Limits {
        delta_e: MIN_DELTA_E,
        label: MIN_LABEL_CONTRAST,
        marked_label: MIN_MARKED_LABEL_CONTRAST,
        badge: MIN_BADGE_CONTRAST,
    };

    const GREEN: Limits = Limits {
        delta_e: MIN_GREEN_DELTA_E,
        label: MIN_LABEL_CONTRAST,
        marked_label: MIN_GREEN_MARKED_LABEL_CONTRAST,
        badge: MIN_GREEN_MARKED_LABEL_CONTRAST,
    };

    /// Each text badge's colour: the prime P is pixels, held to the
    /// sprites' rule in [`inks`].
    fn badge_inks() -> Vec<(String, u8)> {
        [Rule::MultiplesOf(7), Rule::FactorsOf(36), Rule::Equals(12)]
            .iter()
            .map(|r| (format!("{} badge", r.badge()), badge::color(r)))
            .collect()
    }

    /// What would be hard to see on `board`, each ink's colour given by
    /// `ink`: one line per failure, empty when everything is clear.
    fn unreadable(board: [u8; 3], ink: impl Fn(u8) -> [u8; 3], limits: &Limits) -> Vec<String> {
        let mut bad = Vec::new();
        for (name, i) in inks() {
            let d = delta_e(board, ink(i));
            if d < limits.delta_e {
                bad.push(format!("{name}: ΔE {d:.1} < {}", limits.delta_e));
            }
        }
        let texts = [
            ("labels".to_string(), LABEL, limits.label),
            (
                "dimmed labels".to_string(),
                LABEL_MARKED,
                limits.marked_label,
            ),
            // Bold, and only for a flash: held to the badges' rule.
            ("hatching labels".to_string(), LABEL_HATCHING, limits.badge),
        ];
        let badges = badge_inks().into_iter().map(|(n, i)| (n, i, limits.badge));
        for (name, i, min) in texts.into_iter().chain(badges) {
            let c = contrast(board, ink(i));
            if c < min {
                bad.push(format!("{name}: contrast {c:.2} < {min}"));
            }
        }
        bad
    }

    /// Every colour depth and theme that shows schemes, with the limits it
    /// is held to and the number of distinct boards it shows.
    fn showing() -> [(ColorDepth, Theme, &'static Limits, usize); 3] {
        [
            (ColorDepth::TrueColor, Theme::Color, &COLOUR, SCHEMES.len()),
            (ColorDepth::Ansi256, Theme::Color, &COLOUR, SCHEMES.len()),
            (
                ColorDepth::TrueColor,
                Theme::Green,
                &GREEN,
                GREEN_LEVELS.len(),
            ),
        ]
    }

    /// The readability rule: in every scheme, at every depth and theme
    /// that shows it, every sprite, warning and cross keeps its distance
    /// from the board and the labels keep their contrast.
    #[test]
    fn every_scheme_keeps_the_board_readable() {
        let mut bad = Vec::new();
        for (depth, theme, limits, _) in showing() {
            for k in 0..SCHEMES.len() as u8 {
                let p = Palette::new(depth, theme).with_scheme(k);
                let board = shown(p.color(BOARD));
                for why in unreadable(board, |i| shown(p.color(i)), limits) {
                    bad.push(format!("{depth:?} {theme:?} scheme {k}: {why}"));
                }
            }
        }
        assert!(bad.is_empty(), "hard to see:\n{}", bad.join("\n"));
    }

    /// The test above can fail: a board near the Stalker's yellow does.
    #[test]
    fn a_board_near_the_stalker_is_unreadable() {
        let p = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let bad = unreadable([0xC8, 0xB4, 0x30], |i| shown(p.color(i)), &COLOUR);
        assert!(bad.iter().any(|b| b.starts_with("Stalker")), "{bad:?}");
    }

    #[test]
    fn level_one_is_scheme_zero_and_levels_go_round() {
        assert_eq!(for_level(1), 0);
        assert_eq!(for_level(0), 0, "level 0 is treated as 1");
        for level in 1..=30 {
            assert_eq!(
                for_level(level) as usize,
                (level as usize - 1) % SCHEMES.len()
            );
        }
    }

    /// Consecutive levels always look different wherever schemes show, and
    /// grid lines stand off their board.
    #[test]
    fn consecutive_levels_differ() {
        for (depth, theme, _, distinct) in showing() {
            let base = Palette::new(depth, theme);
            let board = |level| base.with_scheme(for_level(level)).color(BOARD);
            let min_step = match theme {
                Theme::Color => MIN_STEP_DELTA_E,
                Theme::Green => MIN_GREEN_STEP_DELTA_E,
            };
            for level in 1..=40 {
                let (a, b) = (shown(board(level)), shown(board(level + 1)));
                let d = delta_e(a, b);
                assert!(
                    d >= min_step,
                    "{depth:?} {theme:?}: levels {level} and {}: ΔE {d:.1}",
                    level + 1
                );
            }
            // Every scheme's board and grid lines together are its own,
            // though 256 colours share boards between schemes.
            let looks: std::collections::HashSet<_> = (1..=SCHEMES.len() as u32)
                .map(|l| {
                    let p = base.with_scheme(for_level(l));
                    (p.color(BOARD), p.color(GRID_LINE))
                })
                .collect();
            assert_eq!(looks.len(), distinct, "{depth:?} {theme:?}");
        }
        for (k, s) in SCHEMES.iter().enumerate() {
            let d = delta_e(s.board, s.grid);
            assert!(d >= MIN_GRID_DELTA_E, "scheme {k} grid: ΔE {d:.1}");
        }
        for (k, [board, grid, _, _]) in GREEN_LEVELS.iter().enumerate() {
            let d = delta_e(*board, *grid);
            assert!(d >= MIN_GRID_DELTA_E, "green level {k} grid: ΔE {d:.1}");
        }
    }

    /// What would make `wall` hard to tell from the `board` or from the
    /// `grid` lines under it; empty when it stands out.
    fn faint_walls(wall: [u8; 3], board: [u8; 3], grid: [u8; 3], mins: (f64, f64)) -> Vec<String> {
        let mut bad = Vec::new();
        for (name, c, min) in [("board", board, mins.0), ("grid", grid, mins.1)] {
            let d = delta_e(wall, c);
            if d < min {
                bad.push(format!("wall to {name}: ΔE {d:.1} < {min}"));
            }
        }
        if luma(wall) <= luma(grid) {
            bad.push("wall not brighter than the grid lines".into());
        }
        bad
    }

    /// In every scheme, at every depth and theme that shows it, the walls
    /// stand off the board and off the grid lines, brighter than both.
    #[test]
    fn walls_stand_out_in_every_scheme() {
        let mut bad = Vec::new();
        for (depth, theme, _, _) in showing() {
            let mins = match theme {
                Theme::Color => (MIN_WALL_DELTA_E, MIN_WALL_GRID_DELTA_E),
                Theme::Green => (MIN_GREEN_WALL_DELTA_E, MIN_GREEN_WALL_GRID_DELTA_E),
            };
            for k in 0..SCHEMES.len() as u8 {
                let p = Palette::new(depth, theme).with_scheme(k);
                let c = |i| shown(p.color(i));
                for why in faint_walls(c(WALL), c(BOARD), c(GRID_LINE), mins) {
                    bad.push(format!("{depth:?} {theme:?} scheme {k}: {why}"));
                }
            }
        }
        assert!(bad.is_empty(), "faint walls:\n{}", bad.join("\n"));
        // 16 colours: white walls on the blue board's light blue lines.
        let p = Palette::new(ColorDepth::Ansi16, Theme::Color);
        assert_eq!(
            (p.color(BOARD), p.color(GRID_LINE), p.color(WALL)),
            (Color::Blue, Color::LightBlue, Color::White)
        );
        let p = Palette::new(ColorDepth::Ansi16, Theme::Green);
        assert_eq!(p.color(WALL), Color::LightGreen);
        assert_ne!(p.color(WALL), p.color(GRID_LINE));
    }

    /// The wall test can fail: walls the colour of the grid lines, or
    /// dark ones, are faint.
    #[test]
    fn walls_like_the_grid_lines_are_faint() {
        let mins = (MIN_WALL_DELTA_E, MIN_WALL_GRID_DELTA_E);
        let [board, grid, _, lit] = SCHEMES[0].rgb();
        assert_eq!(faint_walls(lit, board, grid, mins), Vec::<String>::new());
        let bad = faint_walls(grid, board, grid, mins);
        assert!(bad.iter().any(|b| b.starts_with("wall to grid")), "{bad:?}");
        let bad = faint_walls(ghost(board), board, grid, mins);
        assert!(
            bad.iter().any(|b| b.starts_with("wall to board")),
            "{bad:?}"
        );
    }

    /// 16 colours have no dark colours to choose from, and the green screen
    /// in 256 colours no dark greens: every level there is scheme 0.
    #[test]
    fn sixteen_colours_and_green_256_keep_scheme_zero() {
        for (depth, theme) in [
            (ColorDepth::Ansi16, Theme::Color),
            (ColorDepth::Ansi16, Theme::Green),
            (ColorDepth::Ansi256, Theme::Green),
        ] {
            let base = Palette::new(depth, theme);
            for k in 0..SCHEMES.len() as u8 {
                let p = base.with_scheme(k);
                assert_eq!(p.board_scheme(), 0);
                for i in 0..crate::gfx::palette::ENTRIES as u8 {
                    assert_eq!(p.color(i), base.color(i), "{depth:?} {theme:?} {k} {i}");
                }
            }
        }
    }

    /// Scheme 0 is the palette as it always was, at every depth and theme.
    #[test]
    fn scheme_zero_is_the_deep_blue() {
        let s = SCHEMES[0];
        assert_eq!(s.board, [0x1C, 0x1E, 0x6A]);
        assert_eq!(s.grid, [0x34, 0x5E, 0xD8]);
        assert_eq!(RGB[idx::GHOST as usize], ghost(s.board));
        assert_eq!(RGB[idx::WALL as usize], wall(s.grid));
        let p = Palette::new(ColorDepth::Ansi256, Theme::Color);
        assert_eq!(
            s.xterm().map(Color::Indexed),
            [
                p.color(BOARD),
                p.color(GRID_LINE),
                p.color(GHOST),
                p.color(WALL)
            ]
        );
        let p = Palette::new(ColorDepth::TrueColor, Theme::Green);
        assert_eq!(
            GREEN_LEVELS[0].map(|c| Color::Rgb(c[0], c[1], c[2])),
            [
                p.color(BOARD),
                p.color(GRID_LINE),
                p.color(GHOST),
                p.color(WALL)
            ]
        );
        assert_eq!(GREEN_LEVELS[0][0], phosphor(78));
    }

    /// Each scheme's ghost is its own colour, a little darker than its
    /// board. In 16 colours it is black: on the blue board that is apart,
    /// but the green screen's board there is black already.
    #[test]
    fn the_ghost_is_a_little_darker_than_the_board() {
        for (depth, theme, _, _) in showing() {
            for k in 0..SCHEMES.len() as u8 {
                let p = Palette::new(depth, theme).with_scheme(k);
                let (board, ghost) = (shown(p.color(BOARD)), shown(p.color(GHOST)));
                assert!(
                    board != ghost && luma(ghost) < luma(board),
                    "{depth:?} {theme:?} {k}: {ghost:?} on {board:?}"
                );
            }
        }
        let p = Palette::new(ColorDepth::Ansi256, Theme::Green);
        assert!(luma(shown(p.color(GHOST))) < luma(shown(p.color(BOARD))));
        let p = Palette::new(ColorDepth::Ansi16, Theme::Color);
        assert_eq!(
            (p.color(BOARD), p.color(GHOST)),
            (Color::Blue, Color::Black)
        );
    }
}

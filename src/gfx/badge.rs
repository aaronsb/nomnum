//! Rule badges. On a Mixed board every cell wears the rule it must fit:
//! `×7` for multiples of 7, `÷36` for factors of 36, `=12` for an
//! expression worth 12, and for primes a P drawn in pixels, two rows
//! tall. Each kind has a colour of its own.
//!
//! A badge sits at the top of the cell's right margin, terminal columns
//! [`COL`] and the one after it, rows 1 and 2: the sign on the first row,
//! the number (two digits at most) under it, left-aligned. That is the
//! one place in a cell clear of everything else on the board. The top
//! terminal row holds the grid line and any wall above the cell, which a
//! text character would cut; column 0 holds the wall on the cell's left;
//! a resting sprite fills columns 2 to 7 of rows 0 to 2; the label owns
//! the bottom row. So a badge never covers a grid line, a wall, a label,
//! a ghost or a cross, and the Nommer standing on a cell, looking any way,
//! leaves its badge whole. A sprite passing over a badge hides it where
//! it covers, as it hides a label; so does a flashing entry warning on
//! the board's right edge.

use super::palette::idx;
use super::sprites::Sprite;
use crate::game::Rule;

/// The first terminal column of a badge in its grid cell.
pub const COL: u16 = 8;
/// The terminal rows of a badge's sign and number in its grid cell.
pub const SIGN_ROW: u16 = 1;
pub const NUMBER_ROW: u16 = 2;

/// A badge's colour: one per kind of rule. The operation modes and
/// Order, which ask for expressions worth a target as Equals does, share
/// its pink; a times table, whose products are multiples, shares the
/// yellow of Multiples.
pub fn color(rule: &Rule) -> u8 {
    match rule {
        Rule::MultiplesOf(_) | Rule::Table(_) => idx::YELLOW,
        Rule::FactorsOf(_) => idx::AQUA,
        Rule::Primes => idx::ORANGE,
        Rule::Equals(_) | Rule::Using(..) | Rule::Order(_) => idx::PINK,
    }
}

/// A badge's characters as text and where each goes in its grid cell:
/// (column, row, character). None for primes, whose badge is
/// [`prime`]'s pixels.
pub fn text_cells(rule: &Rule) -> Vec<(u16, u16, char)> {
    let (sign, number) = match rule {
        Rule::MultiplesOf(n) | Rule::Table(n) => ('×', n.to_string()),
        Rule::FactorsOf(t) => ('÷', t.to_string()),

        Rule::Equals(t) | Rule::Order(t) => ('=', t.to_string()),
        Rule::Using(op, t) => (op.symbol(), t.to_string()),
        Rule::Primes => return Vec::new(),
    };
    let digits = number
        .chars()
        .enumerate()
        .map(|(i, ch)| (COL + i as u16, NUMBER_ROW, ch));
    std::iter::once((COL, SIGN_ROW, sign))
        .chain(digits)
        .collect()
}

/// Where the prime badge's top-left pixel sits inside its grid cell: the
/// badge's two columns and two rows, in pixels.
pub const PRIME_AT: (i32, i32) = (COL as i32 * 2, SIGN_ROW as i32 * 3);

/// The prime badge: a P for prime, as tall as the text badges' two rows.
/// It has no smoothing marks, so it draws the same with "Smooth edges" on
/// or off. (A diamond gem read well smoothed but turned into a plus sign
/// without, which no badge in a math game may look like.) The rule line
/// and the explanations write it as `P`.
#[rustfmt::skip]
const PRIME_ART: [&str; 6] = [
    r"###.",
    r"#..#",
    r"#..#",
    r"###.",
    r"#...",
    r"#...",
];

/// The prime badge's pixels in `ink`: the primes colour, or a crossed-out
/// cell's dimmed grey.
pub fn prime(ink: u8) -> Sprite {
    Sprite::parse(&PRIME_ART, ink)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Dir, Mark, Motion, Pos, SnarkView};
    use crate::gfx::palette::{ColorDepth, Palette, Theme};
    use crate::gfx::scene::{BOARD, CELL_PX_H, CELL_PX_W, LABEL_MARKED, Scene, SceneWidget};
    use crate::gfx::sprites::SNARK_KINDS;
    use crate::gfx::{CELL_COLS, CELL_ROWS, Framebuffer};
    use ratatui::{buffer::Buffer, layout::Rect, style::Modifier, widgets::Widget};

    /// One rule of each kind, the numbers as wide as a badge allows.
    const RULES: [Rule; 4] = [
        Rule::MultiplesOf(12),
        Rule::FactorsOf(36),
        Rule::Primes,
        Rule::Equals(60),
    ];

    fn palette() -> Palette {
        Palette::new(ColorDepth::TrueColor, Theme::Color)
    }

    fn at(x: i32, y: i32) -> Motion {
        let p = Pos { x, y };
        Motion {
            from: p,
            to: p,
            progress: 1.0,
        }
    }

    fn render(scene: &Scene, smooth: bool) -> Buffer {
        let (w, h) = scene.size();
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
        let palette = palette();
        SceneWidget {
            scene,
            palette: &palette,
            smooth,
        }
        .render(buf.area, &mut buf);
        buf
    }

    /// The characters a badge of `rule` shows, written out by hand:
    /// (column, row, symbol) in its grid cell.
    fn shown(rule: Rule) -> &'static [(u16, u16, &'static str)] {
        match rule {
            Rule::MultiplesOf(12) => &[(8, 1, "×"), (8, 2, "1"), (9, 2, "2")],
            Rule::FactorsOf(36) => &[(8, 1, "÷"), (8, 2, "3"), (9, 2, "6")],
            Rule::Equals(60) => &[(8, 1, "="), (8, 2, "6"), (9, 2, "0")],
            _ => &[],
        }
    }

    /// The pixels of the prime badge's box in grid cell (gx, gy): columns
    /// 16 to 19 and rows 3 to 8 of the cell.
    fn prime_pixels(fb: &Framebuffer, gx: i32, gy: i32) -> Vec<Option<u8>> {
        let (x, y) = (gx * CELL_PX_W + 16, gy * CELL_PX_H + 3);
        (y..y + 6)
            .flat_map(|py| (x..x + 4).map(move |px| (px, py)))
            .map(|(px, py)| fb.get(px, py))
            .collect()
    }

    fn in_prime_box(x: i32, y: i32, gx: i32, gy: i32) -> bool {
        let (ox, oy) = (gx * CELL_PX_W + 16, gy * CELL_PX_H + 3);
        (ox..ox + 4).contains(&x) && (oy..oy + 6).contains(&y)
    }

    /// A 4×2 board with a badge of each kind along each row, a nine-column
    /// label in every cell, and a wall on every grid line: on top of each
    /// lower cell and left of each cell after the first.
    fn walled() -> Scene {
        let mut s = Scene::new(4, 2);
        s.nommer = at(-5, -5);
        for y in 0..2 {
            for x in 0..4 {
                s.set_label(x, y, Some("123456789"));
                s.set_badge(x, y, Some(RULES[x as usize]));
                if x > 0 {
                    s.walls.push((Pos { x: x - 1, y }, Dir::Right));
                }
                if y > 0 {
                    s.walls.push((Pos { x, y: y - 1 }, Dir::Down));
                }
            }
        }
        s
    }

    /// Each text badge shows its sign above its number in the cell's
    /// right margin, bold in its kind's colour on the board; the prime
    /// P draws in its colour; every label keeps all nine characters.
    /// Smooth edges on or off.
    #[test]
    fn badges_sit_in_the_right_margin_in_their_colours() {
        let s = walled();
        let p = palette();
        for smooth in [false, true] {
            let buf = render(&s, smooth);
            for gy in 0..2u16 {
                for (gx, rule) in RULES.iter().enumerate() {
                    let (ox, oy) = (gx as u16 * CELL_COLS, gy * CELL_ROWS);
                    for &(col, row, sym) in shown(*rule) {
                        let c = &buf[(ox + col, oy + row)];
                        assert_eq!(c.symbol(), sym, "{rule:?} ({col}, {row})");
                        assert_eq!(c.fg, p.color(color(rule)), "{rule:?}");
                        assert_eq!(c.bg, p.color(BOARD), "{rule:?}");
                        assert_eq!(c.modifier, Modifier::BOLD);
                    }
                    let label: String = (1..10).map(|x| buf[(ox + x, oy + 3)].symbol()).collect();
                    assert_eq!(label, "123456789", "smooth {smooth}");
                }
            }
        }
        let p = prime_pixels(&s.draw(), 2, 1);
        let lit = p.iter().filter(|&&c| c == Some(idx::ORANGE)).count();
        assert_eq!(lit, 12, "{p:?}");
    }

    /// Badges cover nothing else on the board: with them, the pixels
    /// differ only inside the prime badges' boxes, and every terminal cell a
    /// text badge takes holds nothing but board without it, so no grid
    /// line, wall, label or cross. Crossed-out cells too.
    #[test]
    fn badges_cover_no_grid_line_wall_or_cross() {
        let mut with = walled();
        with.set_mark(1, 0, Some(Mark::Guess));
        with.set_mark(2, 1, Some(Mark::Proven));
        let mut without = with.clone();
        without.badges.fill(None);
        let (a, b) = (with.draw(), without.draw());
        let in_a_prime = |x, y| {
            (0..4).any(|gx| {
                (0..2).any(|gy| {
                    with.badge(gx, gy) == Some(Rule::Primes) && in_prime_box(x, y, gx, gy)
                })
            })
        };
        let mut changed = 0;
        for y in 0..a.height() as i32 {
            for x in 0..a.width() as i32 {
                if a.get(x, y) != b.get(x, y) {
                    assert!(in_a_prime(x, y), "pixel ({x}, {y}) outside a prime badge");
                    changed += 1;
                }
            }
        }
        assert_eq!(changed, 2 * 12, "both P badges drew");
        for gy in 0..2u16 {
            for (gx, rule) in RULES.iter().enumerate() {
                // Wherever the badge's text is drawn.
                for (col, row, _) in text_cells(rule) {
                    let (cx, cy) = (gx as u16 * CELL_COLS + col, gy * CELL_ROWS + row);
                    let px = b.cell(cx as usize, cy as usize, BOARD);
                    assert_eq!(px, [BOARD; 6], "{rule:?} at ({cx}, {cy})");
                }
            }
        }
    }

    /// The Nommer resting on a badged cell, in every frame, looking every
    /// way, legs out or tucked, and each Snark resting there in either
    /// frame leave the badge whole: every character, and the P's pixels.
    #[test]
    fn a_resting_sprite_leaves_the_badge_whole() {
        let mut scenes = Vec::new();
        let gazes = [
            None,
            Some(Dir::Up),
            Some(Dir::Down),
            Some(Dir::Left),
            Some(Dir::Right),
        ];
        for (time, chomping) in [(0.5, false), (0.05, false), (0.1, true), (0.0, true)] {
            for gaze in gazes {
                for legs in [None, Some(0), Some(1)] {
                    let mut s = Scene::new(2, 2);
                    (s.time, s.chomping, s.gaze, s.legs) = (time, chomping, gaze, legs);
                    s.nommer = at(1, 1);
                    scenes.push(s);
                }
            }
        }
        for kind in SNARK_KINDS {
            for frame in 0..2 {
                let mut s = Scene::new(2, 2);
                s.nommer = at(-5, -5);
                s.snarks.push(SnarkView::plain(kind, at(1, 1), frame));
                scenes.push(s);
            }
        }
        for rule in [Rule::Equals(60), Rule::Primes] {
            let mut alone = Scene::new(2, 2);
            alone.nommer = at(-5, -5);
            alone.set_badge(1, 1, Some(rule));
            let prime_alone = prime_pixels(&alone.draw(), 1, 1);
            for s in &mut scenes {
                s.set_badge(1, 1, Some(rule));
                for smooth in [false, true] {
                    let buf = render(s, smooth);
                    for &(col, row, sym) in shown(rule) {
                        let c = &buf[(CELL_COLS + col, CELL_ROWS + row)];
                        assert_eq!(c.symbol(), sym, "{rule:?} under {:?}", s.snarks);
                    }
                }
                assert_eq!(prime_pixels(&s.draw(), 1, 1), prime_alone, "{:?}", s.snarks);
            }
        }
    }

    /// A sprite passing over a badge hides it where it covers, as it
    /// hides a label: pixels win.
    #[test]
    fn a_passing_sprite_hides_the_badge() {
        let mut s = Scene::new(2, 1);
        s.set_badge(0, 0, Some(Rule::Equals(60)));
        s.nommer = Motion {
            from: Pos { x: 0, y: 0 },
            to: Pos { x: 1, y: 0 },
            progress: 0.5,
        };
        let buf = render(&s, true);
        for &(col, row, sym) in shown(Rule::Equals(60)) {
            assert_ne!(buf[(col, row)].symbol(), sym, "({col}, {row})");
        }
    }

    /// A crossed-out cell's badge dims like its label: the text and the
    /// P both in the dimmed label grey.
    #[test]
    fn a_crossed_out_cell_dims_its_badge() {
        let mut s = Scene::new(2, 1);
        s.nommer = at(-5, -5);
        s.set_badge(0, 0, Some(Rule::Equals(60)));
        s.set_badge(1, 0, Some(Rule::Primes));
        s.set_mark(0, 0, Some(Mark::Guess));
        s.set_mark(1, 0, Some(Mark::Proven));
        let buf = render(&s, true);
        for &(col, row, _) in shown(Rule::Equals(60)) {
            assert_eq!(buf[(col, row)].fg, palette().color(LABEL_MARKED));
        }
        let p = prime_pixels(&s.draw(), 1, 0);
        let dim = p.iter().filter(|&&c| c == Some(LABEL_MARKED)).count();
        assert_eq!(dim, 12, "{p:?}");
    }

    /// A scene takes each cell's badge from a Mixed game and none from a
    /// game of one rule; a ghost, where a right answer was eaten, wears
    /// no badge.
    #[test]
    fn scenes_take_badges_from_mixed_games() {
        use crate::game::{Action, Game, GameConfig, Mode, Phase};
        let game = |mode, seed| {
            let mut g = Game::new(GameConfig {
                mode,
                start_level: 5,
                seed,
                grid_w: 6,
                grid_h: 5,
                tuning: nomnum_tuning::Tuning::default(),
                hints: false,
                difficulty: crate::game::Challenge::Normal,
            });
            g.handle(Action::Continue);
            g
        };
        // A seed whose Nommer starts on a right answer, to eat it.
        let centre = Pos { x: 3, y: 2 };
        let mut mixed = (0..)
            .map(|seed| game(Mode::Mixed, seed))
            .find(|g| g.cell(centre).is_some_and(|c| c.correct))
            .unwrap();
        mixed.handle(Action::Eat);
        assert_eq!(mixed.phase(), &Phase::Playing);
        for (g, badged) in [(mixed, true), (game(Mode::Factors, 7), false)] {
            let scene = Scene::from_game(&g, 0.0);
            for y in 0..5 {
                for x in 0..6 {
                    let cell = g.cell(Pos { x, y });
                    let want = cell.and_then(|c| c.badge);
                    assert_eq!(scene.badge(x, y), want, "({x}, {y})");
                    assert_eq!(want.is_some(), badged && cell.is_some());
                }
            }
            if badged {
                assert!(scene.ghost(3, 2).is_some());
                assert_eq!(scene.badge(3, 2), None, "a ghost has no badge");
            }
        }
    }
}

//! Snark badges, the crouch frame and the Reviver, as the board draws
//! them.

use super::*;
use crate::game::{Ability, Extras, SnarkKind};
use crate::gfx::palette::{ColorDepth, Theme};
use unicode_width::UnicodeWidthChar;

fn at(x: i32, y: i32) -> Motion {
    let p = Pos { x, y };
    Motion {
        from: p,
        to: p,
        progress: 1.0,
    }
}

fn palette() -> Palette {
    Palette::new(ColorDepth::TrueColor, Theme::Color)
}

fn render(scene: &Scene, smooth: bool) -> Buffer {
    let (w, h) = scene.size();
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    SceneWidget {
        scene,
        palette: &palette(),
        smooth,
    }
    .render(area, &mut buf);
    buf
}

/// A 3×2 board with the Nommer off it and one Snark of `kind` resting on
/// (1, 0) with `extras`.
fn one_snark(kind: SnarkKind, extras: &[Ability], crouching: bool) -> Scene {
    let mut s = Scene::new(3, 2);
    s.nommer = at(-5, -5);
    s.snarks.push(SnarkView {
        extras: extras.iter().copied().collect(),
        crouching,
        ..SnarkView::plain(kind, at(1, 0), 0)
    });
    s
}

/// The badge cell of a Snark resting on (1, 0): column 7, row 0 of its
/// grid cell.
const BADGE: (u16, u16) = (CELL_COLS + 7, 0);

/// A Snark with extras wears one glyph, its most dangerous, at the top
/// right of its sprite, black on its own colour, with smooth edges on and
/// off alike; a Snark with none wears nothing there.
#[test]
fn a_badge_shows_the_most_dangerous_extra() {
    use Ability::*;
    let cases: [(&[Ability], char); 5] = [
        (&[Wanderer], '?'),
        (&[Wanderer, Scrambling], '~'),
        (&[Scrambling, Chaser], '!'),
        (&[Chaser, Jumper], '^'),
        (&Ability::ALL, '^'),
    ];
    let p = palette();
    for kind in sprites::SNARK_KINDS {
        for (extras, glyph) in cases {
            for smooth in [true, false] {
                let buf = render(&one_snark(kind, extras, false), smooth);
                let c = &buf[BADGE];
                assert_eq!(c.symbol(), glyph.to_string(), "{kind:?} {extras:?}");
                assert_eq!(c.fg, p.color(SNARK_BADGE_INK));
                assert_eq!(c.bg, p.color(sprites::snark_color(kind)));
            }
        }
        // No extras: the cell is the sprite's own, as before badges.
        for smooth in [true, false] {
            let plain = render(&one_snark(kind, &[], false), smooth);
            let mut bare = one_snark(kind, &[], false);
            bare.snarks[0].extras = Extras::NONE;
            assert_eq!(plain, render(&bare, smooth));
            let c = &plain[BADGE];
            assert!(!"^!~?".contains(c.symbol()), "{kind:?}: {:?}", c.symbol());
        }
    }
}

/// The badge stays on the sprite: on a Snark sliding between cells it
/// moves with it, a crouch carries it one row lower onto its body, and a
/// Snark part way off the board keeps it on the cell nearest its corner
/// still on the board.
#[test]
fn the_badge_follows_the_sprite() {
    let size = (60, 20);
    assert_eq!(
        snark_badge_cell(sprite_pos(at(1, 0)), false, size),
        Some((17, 0))
    );
    assert_eq!(
        snark_badge_cell(sprite_pos(at(1, 0)), true, size),
        Some((17, 1))
    );
    assert_eq!(
        snark_badge_cell(sprite_pos(at(2, 3)), false, size),
        Some((27, 12))
    );
    let sliding = Motion {
        from: Pos { x: 1, y: 0 },
        to: Pos { x: 2, y: 0 },
        progress: 0.5,
    };
    assert_eq!(
        snark_badge_cell(sprite_pos(sliding), false, size),
        Some((22, 0))
    );
    // Coming in from above, and from the right.
    let entering = Motion {
        from: Pos { x: 1, y: -1 },
        to: Pos { x: 1, y: 0 },
        progress: 0.5,
    };
    assert_eq!(
        snark_badge_cell(sprite_pos(entering), false, size),
        Some((17, 0))
    );
    let leaving = Motion {
        from: Pos { x: 5, y: 1 },
        to: Pos { x: 6, y: 1 },
        progress: 0.5,
    };
    assert_eq!(
        snark_badge_cell(sprite_pos(leaving), false, size),
        Some((59, 4))
    );
    assert_eq!(snark_badge_cell(sprite_pos(at(6, 1)), false, size), None);

    let buf = render(
        &one_snark(SnarkKind::Hopper, &[Ability::Jumper], true),
        false,
    );
    assert_eq!(buf[(BADGE.0, BADGE.1 + 1)].symbol(), "^");
}

/// A crouching Snark draws its crouch frame, lower than its walk frames,
/// in the same place.
#[test]
fn a_crouch_draws_the_crouch_frame() {
    for kind in sprites::SNARK_KINDS {
        let up = one_snark(kind, &[Ability::Jumper], false).draw();
        let down = one_snark(kind, &[Ability::Jumper], true).draw();
        assert_ne!(up, down, "{kind:?}");
        let mut empty = Scene::new(3, 2);
        empty.nommer = at(-5, -5);
        let mut want = empty.draw();
        let (x, y) = sprite_pos(at(1, 0));
        want.blit(sprites::snark_crouch(kind), x, y, true);
        assert_eq!(down, want, "{kind:?}");
    }
}

/// A scene with labels, ghosts, a wall and the Nommer, and the Reviver
/// over the label of (1, 0).
fn reviver_scene() -> Scene {
    let mut s = Scene::new(3, 2);
    s.set_label(1, 0, Some("13"));
    s.set_label(0, 0, Some("7"));
    s.set_ghost(2, 0, Some("21"));
    s.walls = vec![(Pos { x: 1, y: 0 }, Dir::Down)];
    s.nommer = at(0, 1);
    s.reviver = Some(ReviverView { x: 1.0, y: 0.6 });
    s
}

/// The Reviver inverts every pixel under its shape through the fixed
/// table, and no other pixel: the board, grid lines, a wall and a
/// sprite alike.
#[test]
fn the_reviver_inverts_the_pixels_it_covers() {
    for (x, y) in [(1.0, 0.6), (0.7, 0.4), (1.5, 1.0), (-0.4, 0.2)] {
        let mut s = reviver_scene();
        s.reviver = Some(ReviverView { x, y });
        let under = {
            let mut plain = s.clone();
            plain.reviver = None;
            plain.draw()
        };
        let over = s.draw();
        let shape = sprites::reviver();
        let (rx, ry) = reviver_pos(s.reviver.unwrap());
        let mut inverted = 0;
        for py in 0..over.height() as i32 {
            for px in 0..over.width() as i32 {
                let (sx, sy) = (px - rx, py - ry);
                let covered = (0..shape.w as i32).contains(&sx)
                    && (0..shape.h as i32).contains(&sy)
                    && shape.px[sy as usize * shape.w + sx as usize] != sprites::TRANSPARENT;
                let was = under.get(px, py).unwrap();
                let want = if covered { INVERT[was as usize] } else { was };
                assert_eq!(over.get(px, py), Some(want), "({px}, {py}) at {x}, {y}");
                inverted += usize::from(covered);
            }
        }
        assert!(inverted > 20, "{x}, {y}");
    }
    // The table: the deep blue board goes light grey, its grid lines
    // orange, black and white swap, and nothing maps to itself.
    assert_eq!(INVERT[BOARD as usize], idx::GREY2);
    assert_eq!(INVERT[GRID_LINE as usize], idx::ORANGE);
    assert_eq!(
        (INVERT[idx::BLACK as usize], INVERT[idx::WHITE as usize]),
        (idx::WHITE, idx::BLACK)
    );
    for (i, j) in INVERT.iter().enumerate() {
        assert_ne!(i, *j as usize, "{i} maps to itself");
    }
}

/// A label under the Reviver swaps its colours, board on white, while a
/// label clear of it keeps them; and the Reviver always wears ↺, black on
/// white, at the top right of its shape, smooth edges on or off.
#[test]
fn the_reviver_swaps_label_colours_and_wears_its_badge() {
    let p = palette();
    let (board, white) = (p.color(BOARD), p.color(LABEL));
    for smooth in [true, false] {
        let buf = render(&reviver_scene(), smooth);
        // "13" sits in columns 4 and 5 of cell (1, 0), on row 3.
        for (col, ch) in [(14, "1"), (15, "3")] {
            let c = &buf[(col, 3)];
            assert_eq!((c.symbol(), c.fg, c.bg), (ch, board, white), "col {col}");
        }
        let c = &buf[(5, 3)];
        assert_eq!((c.symbol(), c.fg, c.bg), ("7", white, board), "clear of it");
        let (rx, ry) = reviver_pos(ReviverView { x: 1.0, y: 0.6 });
        let at = snark_badge_cell((rx, ry), false, (30, 8)).unwrap();
        let c = &buf[at];
        assert_eq!(c.symbol(), "↺");
        assert_eq!(c.fg, p.color(REVIVER_BADGE_INK));
        assert_eq!(c.bg, p.color(REVIVER_BADGE_BG));
        assert_eq!(c.bg, white);
    }
    // No Reviver, no ↺ and no swapped label.
    let mut s = reviver_scene();
    s.reviver = None;
    let buf = render(&s, true);
    assert!(!buf.content().iter().any(|c| c.symbol() == "↺"));
    assert_eq!((buf[(14, 3)].fg, buf[(14, 3)].bg), (white, board));
}

/// Every badge glyph is one column wide and never an emoji, even in a
/// terminal set to the CJK convention: ↺ (U+21BA) is East Asian Width
/// neutral, not ambiguous like the arrows U+2190–2199 before it.
#[test]
fn badge_glyphs_are_one_column_and_not_emoji() {
    use crate::gfx::border::tests::unsafe_glyph;
    let glyphs: Vec<char> = Ability::ALL
        .into_iter()
        .map(crate::game::badge_glyph)
        .chain([REVIVER_GLYPH])
        .collect();
    assert_eq!(glyphs, ['^', '!', '~', '?', '↺']);
    for c in glyphs {
        assert_eq!(unsafe_glyph(c), None);
    }
    for c in ['^', '!', '~', '?', '↺'] {
        assert_eq!(c.width_cjk(), Some(1), "{c:?}");
    }
    // The check would catch an ambiguous one: ↔ is two columns in CJK.
    assert_eq!('↔'.width_cjk(), Some(2));
}

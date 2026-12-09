//! Gates, power-ups, the Helper's friend and a Peek, as the board draws
//! them.

use super::*;
use crate::game::PowerUp;
use crate::gfx::palette::{ColorDepth, Theme};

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

fn render(scene: &Scene) -> Buffer {
    let (w, h) = scene.size();
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    SceneWidget {
        scene,
        palette: &palette(),
        smooth: true,
    }
    .render(area, &mut buf);
    buf
}

/// A 3×3 board with the Nommer off it.
fn empty() -> Scene {
    let mut s = Scene::new(3, 3);
    s.nommer = at(-5, -5);
    s
}

fn gate(x: i32, y: i32, side: Dir, state: GateState) -> GateView {
    GateView {
        cell: Pos { x, y },
        side,
        state,
    }
}

/// The colours of every pixel along a gate between (0, 0) and the cell
/// on its `side`, in the gate's own strip, first end to last.
fn strip(fb: &Framebuffer, side: Dir) -> Vec<u8> {
    match side {
        Dir::Right => (0..CELL_PX_H)
            .map(|y| fb.get(CELL_PX_W, y).unwrap())
            .collect(),
        _ => (0..CELL_PX_W)
            .map(|x| fb.get(x, CELL_PX_H).unwrap())
            .collect(),
    }
}

/// A shut gate is a dashed yellow bar with a black `?` on yellow; an
/// open one two green posts and the grid line between; a sealed one a
/// solid red bar with a white `x` on red. Each stands where its wall
/// would, and never in the cell beyond the bar.
#[test]
fn gates_draw_in_their_state() {
    let p = palette();
    for side in [Dir::Right, Dir::Down] {
        for state in [GateState::Closed, GateState::Open, GateState::Sealed] {
            let mut s = empty();
            s.gates.push(gate(0, 0, side, state));
            let fb = s.draw();
            let pixels = strip(&fb, side);
            let count = |c: u8| pixels.iter().filter(|p| **p == c).count();
            let what = format!("{side:?} {state:?}: {pixels:?}");
            match state {
                GateState::Closed => {
                    assert!(count(GATE_SHUT) >= pixels.len() / 2, "{what}");
                    assert!(count(GATE_SHUT) < pixels.len(), "dashed: {what}");
                }
                GateState::Open => {
                    assert_eq!(pixels[0], GATE_OPEN, "{what}");
                    assert_eq!(*pixels.last().unwrap(), GATE_OPEN, "{what}");
                    assert!(count(GATE_OPEN) <= pixels.len() / 2, "a gap: {what}");
                }
                GateState::Sealed => assert_eq!(count(GATE_SEALED), pixels.len(), "{what}"),
            }
            // The gate's colours stay on its bar: nothing past WALL_PX.
            let beyond = match side {
                Dir::Right => fb.get(CELL_PX_W + WALL_PX, 4),
                _ => fb.get(4, CELL_PX_H + WALL_PX),
            };
            assert_eq!(beyond, Some(BOARD), "{what}");
            let buf = render(&s);
            let (cx, cy) = gate_mark_cell(&s.gates[0]);
            let cell = &buf[(cx, cy)];
            match state {
                GateState::Closed => {
                    assert_eq!(cell.symbol(), "?", "{what}");
                    assert_eq!(
                        (cell.fg, cell.bg),
                        (p.color(GATE_MARK_INK), p.color(GATE_SHUT))
                    );
                }
                GateState::Sealed => {
                    assert_eq!(cell.symbol(), "x", "{what}");
                    assert_eq!(
                        (cell.fg, cell.bg),
                        (p.color(GATE_SEALED_INK), p.color(GATE_SEALED))
                    );
                }
                GateState::Open => assert!(!["?", "x"].contains(&cell.symbol()), "{what}"),
            }
        }
    }
}

/// A sprite passing over a gate's marker hides it, as it hides a label.
#[test]
fn a_sprite_hides_a_gate_marker() {
    let mut s = empty();
    s.gates.push(gate(0, 0, Dir::Right, GateState::Closed));
    s.nommer = Motion {
        from: Pos { x: 0, y: 0 },
        to: Pos { x: 1, y: 0 },
        progress: 0.5,
    };
    let buf = render(&s);
    let (cx, cy) = gate_mark_cell(&s.gates[0]);
    assert_ne!(buf[(cx, cy)].symbol(), "?");
}

/// Each power-up draws its own sprite in its cell's sprite space, no two
/// alike; a Helper wears its badge, its number black on pink, at the top
/// right of the sprite, and no other power-up wears one.
#[test]
fn power_ups_sit_in_their_cells() {
    let p = palette();
    let mut seen = Vec::new();
    for kind in PowerUp::ALL {
        let badge = (kind == PowerUp::Helper).then_some(13);
        let mut s = empty();
        s.set_label(1, 1, Some("27"));
        s.power_ups.push(PowerUpView {
            cell: Pos { x: 1, y: 1 },
            kind,
            badge,
        });
        let fb = s.draw();
        let mut want = s.draw_board();
        let (x, y) = sprite_pos(at(1, 1));
        want.blit(sprites::power_up(kind), x, y, false);
        assert_eq!(fb, want, "{kind:?}");
        assert_ne!(fb, s.draw_board(), "{kind:?} draws something");
        assert!(!seen.contains(&fb), "{kind:?} looks like another");
        seen.push(fb);
        let buf = render(&s);
        let row = CELL_ROWS;
        let text: String = (CELL_COLS + 6..CELL_COLS + 8)
            .map(|x| buf[(x, row)].symbol().to_string())
            .collect();
        if kind == PowerUp::Helper {
            assert_eq!(text, "13");
            let c = &buf[(CELL_COLS + 7, row)];
            assert_eq!(
                (c.fg, c.bg),
                (p.color(HELPER_BADGE_INK), p.color(sprites::FRIEND_COLOR))
            );
        } else {
            assert!(
                !text.chars().any(|c| c.is_ascii_digit()),
                "{kind:?}: {text:?}"
            );
        }
        // The label stays readable under the icon.
        let label: String = (CELL_COLS..2 * CELL_COLS)
            .map(|x| buf[(x, 2 * CELL_ROWS - 1)].symbol().to_string())
            .collect();
        assert!(label.contains("27"), "{kind:?}: {label:?}");
    }
}

/// The Helper's friend walks as a sprite of its own and wears the count
/// it has still to eat, black on pink, where a Snark wears its badge.
#[test]
fn the_friend_wears_its_count() {
    let mut s = empty();
    s.helpers.push(HelperView {
        motion: at(1, 1),
        frame: 0,
        left: 11,
    });
    let fb = s.draw();
    let mut want = s.draw_board();
    let (x, y) = sprite_pos(at(1, 1));
    want.blit(sprites::friend(0), x, y, false);
    assert_eq!(fb, want);
    let buf = render(&s);
    let (col, row) = snark_badge_cell((x, y), false, s.size()).unwrap();
    assert_eq!(buf[(col - 1, row)].symbol(), "1");
    assert_eq!(buf[(col, row)].symbol(), "1");
    assert_eq!(buf[(col, row)].bg, palette().color(sprites::FRIEND_COLOR));
}

/// A Peek draws each right answer it marks with a green label and a
/// green arrow over it; other labels keep their colour.
#[test]
fn peek_marks_labels_green() {
    let p = palette();
    let mut s = empty();
    s.set_label(0, 0, Some("12"));
    s.set_label(1, 0, Some("13"));
    s.peek = vec![Pos { x: 0, y: 0 }];
    let buf = render(&s);
    let label = |gx: u16| {
        (gx * CELL_COLS..(gx + 1) * CELL_COLS)
            .map(|x| &buf[(x, CELL_ROWS - 1)])
            .find(|c| c.symbol() == "1")
            .unwrap()
            .fg
    };
    assert_eq!(label(0), p.color(LABEL_PEEK));
    assert_eq!(label(1), p.color(LABEL));
    let fb = s.draw();
    let arrow = (0..CELL_PX_W)
        .flat_map(|x| (0..CELL_PX_H).map(move |y| (x, y)))
        .filter(|&(x, y)| fb.get(x, y) == Some(LABEL_PEEK))
        .count();
    assert_eq!(arrow, 4);
}

/// The scene takes the game's gates, power-ups, friends and Peek.
#[test]
fn from_game_takes_gates_and_power_ups() {
    use crate::game::{GameConfig, Mode};
    let game = Game::new(GameConfig {
        mode: Mode::Multiples,
        start_level: 4,
        seed: 7,
        grid_w: 6,
        grid_h: 5,
        tuning: nomnum_tuning::Tuning::default(),
        hints: false,
        difficulty: crate::game::Challenge::Normal,
    });
    let scene = Scene::from_game(&game, 0.0);
    assert!(!scene.gates.is_empty());
    assert_eq!(scene.gates, game.gates());
    assert!(!scene.power_ups.is_empty());
    assert_eq!(scene.power_ups, game.power_ups());
    assert_eq!(scene.helpers, game.helpers());
    assert_eq!(scene.peek, game.peeking());
}

//! Gates and Peek marks as the board draws them, and the tests for
//! gates, power-ups, the Helper's friend and a Peek.

use super::*;

/// The terminal cell of a gate's marker glyph: on a gate between cells
/// side by side, the right-hand cell's first column, one row down; on a
/// gate between cells one above the other, the lower cell's first row,
/// its fifth column, on a dash.
pub fn gate_mark_cell(gate: &GateView) -> (u16, u16) {
    let (cx, cy) = (gate.cell.x as u16, gate.cell.y as u16);
    match gate.side {
        Dir::Right => ((cx + 1) * CELL_COLS, cy * CELL_ROWS + 1),
        _ => (cx * CELL_COLS + 4, (cy + 1) * CELL_ROWS),
    }
}

/// A gate on the grid line on its side of its cell, [`WALL_PX`] thick
/// into the next cell, as a wall: shut, a bar dashed one terminal cell on
/// and one off (between cells side by side, three rows on and the label
/// row off); open, only a post at each end; sealed, solid. Unlike a wall
/// it stops at its own ends, so it never joins one.
pub(super) fn draw_gate(fb: &mut Framebuffer, gate: &GateView) {
    let (x, y) = (gate.cell.x * CELL_PX_W, gate.cell.y * CELL_PX_H);
    let colour = match gate.state {
        GateState::Closed => GATE_SHUT,
        GateState::Open => GATE_OPEN,
        GateState::Sealed => GATE_SEALED,
    };
    // Runs along the gate: (start, length) in pixels from its first end.
    let (len, rows) = match gate.side {
        Dir::Right => (CELL_PX_H, true),
        _ => (CELL_PX_W, false),
    };
    let runs: Vec<(i32, i32)> = match (gate.state, rows) {
        (GateState::Sealed, _) => vec![(0, len)],
        (GateState::Open, true) => vec![(0, 3), (len - 3, 3)],
        (GateState::Open, false) => vec![(0, 4), (len - 4, 4)],
        (GateState::Closed, true) => vec![(0, len - 3)],
        (GateState::Closed, false) => (0..len).step_by(4).map(|k| (k, 2)).collect(),
    };
    for (start, n) in runs {
        if rows {
            fb.fill_rect(x + CELL_PX_W, y + start, WALL_PX, n, colour);
        } else {
            fb.fill_rect(x + start, y + CELL_PX_H, n, WALL_PX, colour);
        }
    }
}

/// The arrow a Peek puts over a right answer's label: a small green
/// chevron at the foot of the cell's sprite space, pointing down.
pub(super) fn draw_peek(fb: &mut Framebuffer, p: Pos) {
    let (x, y) = (p.x * CELL_PX_W + 8, p.y * CELL_PX_H + 7);
    fb.set(x, y, LABEL_PEEK);
    fb.set(x + 3, y, LABEL_PEEK);
    fb.set(x + 1, y + 1, LABEL_PEEK);
    fb.set(x + 2, y + 1, LABEL_PEEK);
}

#[cfg(test)]
mod tests {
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
    /// alike; a Helper wears its badge, its number black on pink, at the right
    /// of the sprite's second row, and no other power-up wears one.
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
            let row = CELL_ROWS + 1;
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

    /// A Helper's badge sits inside the cell's sprite space, below the
    /// grid line: in a walled pocket the wall around the cell shows as it
    /// does without the Helper, and only the badge's own two terminal cells
    /// differ.
    #[test]
    fn a_helper_badge_leaves_the_pocket_walls_alone() {
        let walled = |badge: Option<u32>| {
            let mut s = empty();
            s.walls = vec![
                (Pos { x: 1, y: 0 }, Dir::Down),
                (Pos { x: 1, y: 1 }, Dir::Down),
                (Pos { x: 0, y: 1 }, Dir::Right),
                (Pos { x: 1, y: 1 }, Dir::Right),
            ];
            s.power_ups.push(PowerUpView {
                cell: Pos { x: 1, y: 1 },
                kind: PowerUp::Helper,
                badge,
            });
            render(&s)
        };
        let (with, without) = (walled(Some(13)), walled(None));
        let (w, h) = (with.area.width, with.area.height);
        let differ: Vec<(u16, u16)> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|p| with[*p] != without[*p])
            .collect();
        let row = CELL_ROWS + 1;
        assert_eq!(
            differ,
            [(CELL_COLS + 6, row), (CELL_COLS + 7, row)],
            "only the two digits change, none on the wall's rows"
        );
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
}

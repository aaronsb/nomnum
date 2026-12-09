//! The magnifying glass of the Meet the Snarks screen: a round lens with
//! a brass rim, a dark line inside it, and a wooden handle, bigger than a
//! grid cell, so its rim reaches over the cells round it. It focuses the
//! one cell under its centre: inside the rim that cell shows twice as big, a sprite resting
//! there filling the glass, with a glint on the glass. A badge of what is
//! under it hangs as a tag on the rim, since a badge's text cannot be
//! magnified; the badges of anything else the glass covers are hidden
//! with it.

use std::f32::consts::FRAC_1_SQRT_2;

use super::{CELL_PX_H, CELL_PX_W, Framebuffer, SPRITE_REST, sprite_pos};
use crate::game::Motion;
use crate::gfx::mosaic::hint;
use crate::gfx::palette::idx;
use crate::gfx::sprites::{SPRITE_H, SPRITE_W};

/// The glass's inner radii in pixels, across and down: about a circle on
/// screen, where a pixel is three quarters as wide as it is tall.
pub const RX: f32 = 13.5;
pub const RY: f32 = 10.0;
/// The rim's thickness in pixels.
pub const RIM: f32 = 2.0;
/// How much bigger the focused cell shows.
pub const ZOOM: f32 = 2.0;
/// The handle's length and thickness in pixels.
const HANDLE_LEN: f32 = 14.0;
const HANDLE_W: f32 = 3.5;

pub const RIM_INK: u8 = idx::ORANGE;
pub const HANDLE_INK: u8 = idx::BROWN;
pub const GLINT_INK: u8 = idx::WHITE;
/// A dark line round the inside of the rim, so the rim stands apart from
/// what the glass shows, on the green screen too; and how far out it
/// starts, 1.0 being the rim.
pub const BEZEL_INK: u8 = idx::BLACK;
const BEZEL: f32 = 0.92;

/// The glass over the board, and the badge of what it focuses on.
#[derive(Clone, Debug, PartialEq)]
pub struct Lens {
    /// The cell it focuses, sliding between cells as the Nommer does.
    pub motion: Motion,
    /// The badge of the creature or power-up under it, hung on the rim.
    pub tag: Option<LensTag>,
}

/// A badge on the glass's rim: `text` in `ink` on `paper`.
#[derive(Clone, Debug, PartialEq)]
pub struct LensTag {
    pub text: String,
    pub ink: u8,
    pub paper: u8,
}

impl Lens {
    /// The glass's centre in pixels: the focused cell's centre.
    pub fn centre(&self) -> (f32, f32) {
        let (x, y) = sprite_pos(self.motion);
        (
            (x - SPRITE_REST.0) as f32 + CELL_PX_W as f32 / 2.0,
            (y - SPRITE_REST.1) as f32 + CELL_PX_H as f32 / 2.0,
        )
    }

    /// Where the view is magnified from: the middle of a sprite resting
    /// in the focused cell, so one fills the glass.
    fn focus(&self) -> (f32, f32) {
        let (x, y) = sprite_pos(self.motion);
        (
            x as f32 + SPRITE_W as f32 / 2.0,
            y as f32 + SPRITE_H as f32 / 2.0,
        )
    }

    /// How far pixel (px, py) lies from the centre, 1.0 on the inside of
    /// the rim: below 1 is glass, from 1 to the rim's outside is rim.
    fn reach(&self, px: i32, py: i32, grow: f32) -> f32 {
        let (cx, cy) = self.centre();
        let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
        ((dx / (RX + grow)).powi(2) + (dy / (RY + grow)).powi(2)).sqrt()
    }

    /// Whether pixel (px, py) is glass.
    fn glass(&self, px: i32, py: i32) -> bool {
        self.reach(px, py, 0.0) < 1.0
    }

    /// Whether pixel (px, py) is the rim.
    fn rim(&self, px: i32, py: i32) -> bool {
        !self.glass(px, py) && self.reach(px, py, RIM) < 1.0
    }

    /// Whether pixel (px, py) is the handle: a thick bar from the rim
    /// down and to the right, at 45° on screen.
    fn handle(&self, px: i32, py: i32) -> bool {
        let (cx, cy) = self.centre();
        // From the rim's outside at 45° on screen...
        let (sx, sy) = (
            cx + (RX + RIM) * FRAC_1_SQRT_2,
            cy + (RY + RIM) * FRAC_1_SQRT_2,
        );
        // ...along a line that is 45° on screen: 4 pixels across for 3
        // down.
        let (ux, uy) = (0.8, 0.6);
        let (dx, dy) = (px as f32 + 0.5 - sx, py as f32 + 0.5 - sy);
        let along = dx * ux + dy * uy;
        let across = (dx * uy - dy * ux).abs();
        (-1.0..HANDLE_LEN).contains(&along) && across <= HANDLE_W / 2.0
    }

    /// Whether terminal cell (cx, cy) of the board lies under the glass,
    /// its rim or its handle, judged by its middle pixels: a badge or
    /// marker there would sit on the glass.
    pub fn covers(&self, (cx, cy): (u16, u16)) -> bool {
        let (px, py) = (i32::from(cx) * 2, i32::from(cy) * 3 + 1);
        [px, px + 1]
            .into_iter()
            .any(|x| self.glass(x, py) || self.rim(x, py) || self.handle(x, py))
    }

    /// The terminal cell the tag of `len` characters starts on, in a
    /// board `board` terminal cells across and down: on the rim, up and to
    /// the right at 45° on screen, opposite the handle. Where that would
    /// fall off the board (the top row, the right column) it hangs on
    /// the next corner of the rim that fits: lower left, upper left,
    /// lower right; and failing all four, is pushed inside.
    pub fn tag_cell(&self, board: (u16, u16), len: usize) -> (u16, u16) {
        let (cx, cy) = self.centre();
        let at = |sx: f32, sy: f32| {
            let x = cx + sx * (RX + RIM / 2.0) * FRAC_1_SQRT_2;
            let y = cy + sy * (RY + RIM / 2.0) * FRAC_1_SQRT_2;
            ((x / 2.0).floor() as i32, (y / 3.0).floor() as i32)
        };
        let (w, h) = (i32::from(board.0), i32::from(board.1));
        let len = len.max(1) as i32;
        let fits = |&(x, y): &(i32, i32)| x >= 0 && y >= 0 && x + len <= w && y < h;
        let corners = [at(1.0, -1.0), at(-1.0, 1.0), at(-1.0, -1.0), at(1.0, 1.0)];
        let (x, y) = corners.iter().find(|c| fits(c)).unwrap_or(&corners[0]);
        (
            (*x).clamp(0, (w - len).max(0)) as u16,
            (*y).clamp(0, (h - 1).max(0)) as u16,
        )
    }

    /// Draws the glass over `fb`: the focused cell magnified inside the
    /// rim, the rim, the handle and a glint. `marks`: hint the rim's
    /// diagonals for smoothing, as a resting sprite's are.
    pub fn draw(&self, fb: &mut Framebuffer, marks: bool) {
        let view = fb.clone();
        let (cx, cy) = self.centre();
        let (fx, fy) = self.focus();
        let (x0, x1) = ((cx - 40.0) as i32, (cx + 40.0) as i32);
        let (y0, y1) = ((cy - 30.0) as i32, (cy + 30.0) as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                if self.glint(px, py) {
                    fb.set(px, py, GLINT_INK);
                } else if self.glass(px, py) && self.reach(px, py, 0.0) >= BEZEL {
                    fb.set(px, py, BEZEL_INK);
                } else if self.glass(px, py) {
                    let sx = fx + (px as f32 + 0.5 - fx) / ZOOM;
                    let sy = fy + (py as f32 + 0.5 - fy) / ZOOM;
                    let c = view.get(sx.floor() as i32, sy.floor() as i32);
                    fb.set(px, py, c.unwrap_or(super::BOARD));
                } else if self.rim(px, py) {
                    let hint = if marks { rim_hint(px, py, cx, cy) } else { 0 };
                    fb.set_hinted(px, py, RIM_INK, hint);
                } else if self.handle(px, py) {
                    fb.set(px, py, HANDLE_INK);
                }
            }
        }
    }

    /// Whether pixel (px, py) is the glint: a short arc of light just
    /// inside the rim, up and to the left.
    fn glint(&self, px: i32, py: i32) -> bool {
        let (cx, cy) = self.centre();
        let (u, v) = ((px as f32 + 0.5 - cx) / RX, (py as f32 + 0.5 - cy) / RY);
        let r = u.hypot(v);
        // Round from about 10 to 11 o'clock.
        let up_left = u < 0.0 && v < 0.0 && (v / r) < -0.45 && (u / r) < -0.55;
        up_left && (0.72..0.88).contains(&r)
    }
}

/// The smoothing mark for a rim pixel: an edge rising to the right at
/// the top left and bottom right of the circle, falling at the other two
/// corners, and none where the rim runs nearly flat or upright.
fn rim_hint(px: i32, py: i32, cx: f32, cy: f32) -> u8 {
    let u = (px as f32 + 0.5 - cx) / RX;
    let v = (py as f32 + 0.5 - cy) / RY;
    let len = u.hypot(v);
    if len == 0.0 || (u / len).abs() < 0.4 || (v / len).abs() < 0.4 {
        return 0;
    }
    if (u < 0.0) == (v < 0.0) {
        hint::RISING
    } else {
        hint::FALLING
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Scene, SceneWidget};
    use super::*;
    use crate::game::{Pos, SnarkKind, SnarkView};
    use crate::gfx::palette::{ColorDepth, Palette, Theme};
    use crate::gfx::sprites;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::widgets::Widget;

    fn at(x: i32, y: i32) -> Motion {
        let p = Pos { x, y };
        Motion {
            from: p,
            to: p,
            progress: 1.0,
        }
    }

    fn lens(x: i32, y: i32) -> Lens {
        Lens {
            motion: at(x, y),
            tag: None,
        }
    }

    /// A 6×5 board, empty but for a Hopper resting in (2, 1), no Nommer.
    fn board() -> Scene {
        let mut s = Scene::new(6, 5);
        s.nommer = at(-5, -5);
        s.snarks = vec![SnarkView::plain(SnarkKind::Hopper, at(2, 1), 0)];
        s
    }

    /// The glass is bigger than a cell: its rim reaches into the cells on
    /// every side, and its glass covers the focused cell's sprite space.
    #[test]
    fn the_glass_is_bigger_than_a_cell() {
        let l = lens(2, 1);
        let (x0, y0) = (2 * CELL_PX_W, CELL_PX_H);
        let mut fb = Framebuffer::new(6 * CELL_PX_W as usize, 5 * CELL_PX_H as usize, 0);
        l.draw(&mut fb, false);
        let rim = |x: i32, y: i32| fb.get(x, y) == Some(RIM_INK);
        let mid = (x0 + CELL_PX_W / 2, y0 + CELL_PX_H / 2);
        assert!((x0 - 4..x0).any(|x| rim(x, mid.1)), "left");
        assert!(
            (x0 + CELL_PX_W..x0 + CELL_PX_W + 4).any(|x| rim(x, mid.1)),
            "right"
        );
        assert!((y0 - 5..y0).any(|y| rim(mid.0, y)), "above");
        assert!(
            (y0 + CELL_PX_H..y0 + CELL_PX_H + 5).any(|y| rim(mid.0, y)),
            "below"
        );
        assert!(l.glass(mid.0, y0 + 1) && l.glass(x0 + 3, mid.1));
        // The handle runs off down and to the right.
        assert!(fb.pixels().contains(&HANDLE_INK));
        assert!(l.covers((
            (x0 + CELL_PX_W) as u16 / 2 + 2,
            (y0 + CELL_PX_H) as u16 / 3 + 1
        )));
        assert!(!l.covers((0, 0)));
    }

    /// The focused cell shows twice as big: every pixel of the Hopper's
    /// middle appears magnified at the matching place in the glass.
    #[test]
    fn the_focused_cell_is_magnified() {
        let mut scene = board();
        let plain = scene.draw();
        scene.lens = Some(lens(2, 1));
        let zoomed = scene.draw();
        let (sx, sy) = sprite_pos(at(2, 1));
        let hopper = sprites::snark(SnarkKind::Hopper, 0);
        let (fx, fy) = (sx + 6, sy + 4);
        let mut checked = 0;
        for y in 2..6 {
            for x in 3..9 {
                let want = hopper.px[y * hopper.w + x];
                let (px, py) = (sx + x as i32, sy + y as i32);
                assert_eq!(plain.get(px, py), Some(want));
                // Its magnified copy: twice as far from the focus.
                let (zx, zy) = (fx + 2 * (px - fx), fy + 2 * (py - fy));
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    assert_eq!(zoomed.get(zx + dx, zy + dy), Some(want), "{x},{y}");
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 96);
    }

    /// The tag shows the badge of what is under the glass, on the rim,
    /// and the glass hides any badge it covers; with smooth edges on, the
    /// resting glass's rim takes smooth mosaics on its diagonals.
    #[test]
    fn the_tag_hangs_on_the_rim() {
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let mut scene = board();
        scene.snarks[0].extras = crate::game::Extras::NONE.with(crate::game::Ability::Jumper);
        let render = |scene: &Scene, smooth: bool| {
            let (w, h) = scene.size();
            let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
            SceneWidget {
                scene,
                palette: &palette,
                smooth,
            }
            .render(buf.area, &mut buf);
            buf
        };
        // Without the glass the Hopper wears its ^ at column 7, row 0 of
        // its cell.
        let buf = render(&scene, false);
        assert_eq!(buf[(27, 4)].symbol(), "^");
        scene.lens = Some(Lens {
            motion: at(2, 1),
            tag: Some(LensTag {
                text: "^".into(),
                ink: idx::BLACK,
                paper: idx::PURPLE,
            }),
        });
        let buf = render(&scene, false);
        assert_ne!(buf[(27, 4)].symbol(), "^", "the badge under the glass");
        let (tx, ty) = scene.lens.as_ref().unwrap().tag_cell(scene.size(), 1);
        let tag = &buf[(tx, ty)];
        assert_eq!(tag.symbol(), "^");
        assert_eq!(tag.bg, palette.color(idx::PURPLE));
        let smooth = render(&scene, true);
        let mosaics = |b: &Buffer| {
            b.content()
                .iter()
                .filter(|c| {
                    c.symbol()
                        .chars()
                        .any(|ch| ('\u{1FB3C}'..='\u{1FB67}').contains(&ch))
                })
                .count()
        };
        assert_eq!(mosaics(&buf), 0);
        assert!(mosaics(&smooth) >= 4, "{}", mosaics(&smooth));
    }

    /// The tag is never lost off the board: with the glass in the top row
    /// or the right column, or both, it still shows, whole, on the
    /// board.
    #[test]
    fn the_tag_stays_on_the_board_at_its_edges() {
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        for (gx, gy) in [(5, 0), (0, 0), (5, 4), (0, 4), (3, 0), (5, 2)] {
            let mut scene = Scene::new(6, 5);
            scene.nommer = at(-5, -5);
            scene.lens = Some(Lens {
                motion: at(gx, gy),
                tag: Some(LensTag {
                    text: "?".into(),
                    ink: idx::BLACK,
                    paper: idx::PURPLE,
                }),
            });
            let (w, h) = scene.size();
            let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
            SceneWidget {
                scene: &scene,
                palette: &palette,
                smooth: false,
            }
            .render(buf.area, &mut buf);
            let drawn = buf
                .content()
                .iter()
                .filter(|c| c.symbol() == "?" && c.bg == palette.color(idx::PURPLE))
                .count();
            assert_eq!(drawn, 1, "the tag at ({gx}, {gy})");
        }
    }
}

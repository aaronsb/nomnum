//! The field notes' portrait: the specimen twice its size on the
//! board's colour, cycling its poses.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use super::badge;
use crate::game::{Ability, Menagerie, Specimen};
use crate::gfx::framebuffer::Framebuffer;
use crate::gfx::packer;
use crate::gfx::palette::{INVERT, Palette};
use crate::gfx::scene;
use crate::gfx::sprites::{self, Sprite, TRANSPARENT};

/// Portrait poses a second.
pub const PORTRAIT_FPS: f32 = 3.0;

/// A pose of a portrait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pose {
    Walk(u8),
    Crouch,
    /// In the air, two cells' worth of leap drawn as a hop up.
    Leap,
    /// Still, or a pixel lower: a power-up's or the Reviver's bob.
    Bob(u8),
}

/// The poses a specimen's portrait cycles through, `PORTRAIT_FPS` a
/// second: its walk frames, a Jumper's crouch and leap, a gentle bob for
/// what has only one look.
fn poses(spec: Specimen) -> &'static [Pose] {
    use Pose::*;
    match spec {
        Specimen::Ability(Ability::Jumper) => &[
            Walk(0),
            Walk(1),
            Walk(0),
            Walk(1),
            Crouch,
            Crouch,
            Leap,
            Walk(1),
        ],
        Specimen::Snark(_) | Specimen::Ability(_) | Specimen::Friend => &[Walk(0), Walk(1)],
        Specimen::Reviver | Specimen::PowerUp(_) => &[Bob(0), Bob(0), Bob(1), Bob(1)],
    }
}

/// The pose at `open` seconds.
fn pose_at(spec: Specimen, open: f32) -> Pose {
    let all = poses(spec);
    all[(open.max(0.0) * PORTRAIT_FPS) as usize % all.len()]
}

/// The portrait: the specimen twice its size on the board's colour,
/// in its pose for `open` seconds, wearing its badge.
pub fn render_portrait(area: Rect, buf: &mut Buffer, spec: Specimen, palette: &Palette, open: f32) {
    let mut fb = Framebuffer::for_cells(area.width, area.height, scene::BOARD);
    let pose = pose_at(spec, open);
    let (x, y) = (2, 1);
    let sprite = |frame: u8| -> &'static Sprite {
        match spec {
            Specimen::Snark(kind) => sprites::snark(kind, frame),
            Specimen::Ability(a) => sprites::snark(Menagerie::wearer(a), frame),
            Specimen::Friend => sprites::friend(frame),
            Specimen::PowerUp(p) => sprites::power_up(p),
            Specimen::Reviver => sprites::reviver(),
        }
    };
    let (art, dy) = match pose {
        Pose::Walk(f) => (sprite(f), 0),
        Pose::Crouch => match spec {
            Specimen::Ability(a) => (sprites::snark_crouch(Menagerie::wearer(a)), 0),
            _ => (sprite(0), 0),
        },
        Pose::Leap => (sprite(0), -3),
        Pose::Bob(b) => (sprite(0), i32::from(b)),
    };
    if spec == Specimen::Reviver {
        invert_double(&mut fb, art, x, y + dy);
    } else {
        blit_double(&mut fb, art, x, y + dy);
    }
    packer::pack(&fb, palette, area, buf, Some(scene::BOARD), false);
    if let Some(tag) = badge(spec) {
        // At the top right of the sprite, a row lower in a crouch.
        let w = tag.text.chars().count() as u16;
        let row = if pose == Pose::Crouch { 1 } else { 0 };
        let row = match spec {
            Specimen::PowerUp(_) => 1,
            _ => row,
        };
        let (fg, bg) = (palette.color(tag.ink), palette.color(tag.paper));
        for (i, ch) in tag.text.chars().enumerate() {
            let pos = (area.x + area.width - w - 1 + i as u16, area.y + row);
            if let Some(cell) = buf.cell_mut(pos) {
                cell.set_char(ch);
                cell.fg = fg;
                cell.bg = bg;
                cell.modifier = Modifier::BOLD;
            }
        }
    }
}

/// `sprite` at twice its size, its top-left at pixel (x, y).
fn blit_double(fb: &mut Framebuffer, sprite: &Sprite, x: i32, y: i32) {
    for sy in 0..sprite.h {
        for sx in 0..sprite.w {
            let c = sprite.px[sy * sprite.w + sx];
            if c != TRANSPARENT {
                fb.fill_rect(x + 2 * sx as i32, y + 2 * sy as i32, 2, 2, c);
            }
        }
    }
}

/// The Reviver's shape at twice its size: each pixel under it inverted.
fn invert_double(fb: &mut Framebuffer, shape: &Sprite, x: i32, y: i32) {
    for sy in 0..shape.h {
        for sx in 0..shape.w {
            if shape.px[sy * shape.w + sx] == TRANSPARENT {
                continue;
            }
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (px, py) = (x + 2 * sx as i32 + dx, y + 2 * sy as i32 + dy);
                if let Some(c) = fb.get(px, py) {
                    fb.set(px, py, INVERT[c as usize]);
                }
            }
        }
    }
}

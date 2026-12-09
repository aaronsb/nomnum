//! Test-only previews of rendered buffers, for looking at the art.
//!
//! `cargo test gfx::preview -- --ignored --nocapture` prints the board,
//! the sprites, the sextant test and the logo with ANSI truecolor escapes,
//! each with smooth edges off and on. Set `NOMNUM_PREVIEW_DIR` to also
//! write PPM images, `plain/<name>.ppm` and `smooth/<name>.ppm`, that
//! decode each glyph into its shape: a sextant into its 2×3 pixels, a
//! smooth mosaic into its filled polygon. They show the art on machines
//! whose fonts lack these glyphs.

use std::fmt::Write as _;

use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

use super::mosaic::Mosaic;
use super::packer::SEXTANTS;
use super::palette::{ColorDepth, Palette, Theme};
use super::scene::{Scene, SceneWidget};
use super::sprites::SNARK_KINDS;
use crate::game::{Dir, Mark, Motion, Pos, SnarkKind, SnarkView};

fn rgb(c: Color) -> (u8, u8, u8) {
    match c {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (0, 0, 0),
    }
}

/// The buffer as lines of text with 24-bit colour escapes.
pub fn to_ansi(buf: &Buffer) -> String {
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            let c = &buf[(x, y)];
            let (fr, fg, fb) = rgb(c.fg);
            let (br, bg, bb) = rgb(c.bg);
            let _ = write!(
                out,
                "\x1b[38;2;{fr};{fg};{fb}m\x1b[48;2;{br};{bg};{bb}m{}",
                c.symbol()
            );
        }
        out.push_str("\x1b[0m\n");
    }
    out
}

/// Image pixels per sextant pixel.
const PW: usize = 5;
const PH: usize = 7;

/// Whether the image pixel at (ix, iy) inside a cell (0 ≤ ix < 2·PW,
/// 0 ≤ iy < 3·PH) shows the foreground of `ch`. Sextants light whole
/// sixths; a smooth mosaic lights the inside of its polygon; text is drawn
/// as a bar across the middle.
fn lit(ch: char, ix: usize, iy: usize) -> bool {
    if let Some(m) = Mosaic::of(ch) {
        // Sample at the pixel's centre, in sextant pixels.
        let p = ((ix as f32 + 0.5) / PW as f32, (iy as f32 + 0.5) / PH as f32);
        return inside(&m.polygon(), p);
    }
    let k = iy / PH * 2 + ix / PW;
    match SEXTANTS.iter().position(|&s| s == ch) {
        Some(pattern) => pattern >> k & 1 == 1,
        None => k == 2 || k == 3,
    }
}

/// Whether `p` lies inside the convex polygon `poly`, either winding.
fn inside(poly: &[(f32, f32)], p: (f32, f32)) -> bool {
    let n = poly.len();
    let (mut pos, mut neg) = (false, false);
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let cross = (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        pos |= cross > 0.0;
        neg |= cross < 0.0;
    }
    !(pos && neg)
}

/// The buffer as a binary PPM, each terminal cell 2·PW × 3·PH pixels.
pub fn to_ppm(buf: &Buffer) -> Vec<u8> {
    let (cw, ch) = (2 * PW, 3 * PH);
    let (w, h) = (buf.area.width as usize * cw, buf.area.height as usize * ch);
    let mut img = vec![0u8; w * h * 3];
    for cy in 0..buf.area.height as usize {
        for cx in 0..buf.area.width as usize {
            let cell = &buf[(cx as u16, cy as u16)];
            let glyph = cell.symbol().chars().next().unwrap_or(' ');
            for iy in 0..ch {
                for ix in 0..cw {
                    let c = if lit(glyph, ix, iy) { cell.fg } else { cell.bg };
                    let i = ((cy * ch + iy) * w + cx * cw + ix) * 3;
                    let (r, g, b) = rgb(c);
                    img[i..i + 3].copy_from_slice(&[r, g, b]);
                }
            }
        }
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    out.extend(img);
    out
}

/// Print and save one picture, drawn by `draw(area, buf, smooth)` with
/// smooth edges off and then on.
fn show(name: &str, w: u16, h: u16, draw: impl Fn(Rect, &mut Buffer, bool)) {
    for (dir, smooth) in [("plain", false), ("smooth", true)] {
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        draw(area, &mut buf, smooth);
        println!("{name} ({dir}):\n{}", to_ansi(&buf));
        if let Ok(root) = std::env::var("NOMNUM_PREVIEW_DIR") {
            let dir = std::path::Path::new(&root).join(dir);
            std::fs::create_dir_all(&dir).expect("make preview dir");
            std::fs::write(dir.join(format!("{name}.ppm")), to_ppm(&buf)).expect("write preview");
        }
    }
}

fn show_scene(name: &str, scene: &Scene, palette: &Palette) {
    let (w, h) = scene.size();
    show(name, w, h, |a, b, smooth| {
        SceneWidget {
            scene,
            palette,
            smooth,
        }
        .render(a, b)
    });
}

fn still(x: i32, y: i32) -> Motion {
    let p = Pos { x, y };
    Motion {
        from: p,
        to: p,
        progress: 1.0,
    }
}

#[test]
#[ignore = "prints previews; run with --ignored --nocapture"]
fn preview() {
    let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
    let scene = super::scene::tests::sample_scene();
    show_scene("board", &scene, &palette);
    show_scene(
        "board_green",
        &scene,
        &Palette::new(ColorDepth::TrueColor, Theme::Green),
    );

    // Crossed-out numbers: a guess beside a proven one.
    let mut marked = scene.clone();
    marked.set_mark(0, 0, Some(Mark::Guess));
    marked.set_mark(1, 0, Some(Mark::Proven));
    show_scene("board_marks", &marked, &palette);

    // Every sprite frame in a row: Nommer idle, blink, chomps, then the
    // Snarks' two frames each, and one Drifter on the move.
    let mut strip = Scene::new(6, 2);
    strip.time = 0.5;
    for (i, kind) in SNARK_KINDS.into_iter().enumerate() {
        for frame in 0..2 {
            strip.snarks.push(SnarkView {
                kind,
                motion: still(1 + i as i32, frame as i32),
                frame,
            });
        }
    }
    strip.snarks.push(SnarkView {
        kind: SnarkKind::Drifter,
        motion: Motion {
            from: Pos { x: 4, y: 1 },
            to: Pos { x: 5, y: 1 },
            progress: 0.4,
        },
        frame: 0,
    });
    show_scene("sprites", &strip, &palette);

    // Each sprite alone at rest in one grid cell: the Nommer's frames,
    // then each Snark's two frames side by side.
    for (name, t, chomp) in [
        ("nommer", 0.5, false),
        ("nommer_blink", 0.05, false),
        ("nommer_chomp1", 0.1, true),
        ("nommer_chomp2", 0.0, true),
    ] {
        let mut s = Scene::new(1, 1);
        s.time = t;
        s.chomping = chomp;
        show_scene(name, &s, &palette);
    }
    // Walking legs on two labelled cells: mid-walk in each leg frame, just
    // stopped with the legs still out, and at rest with them tucked.
    let walking = Motion {
        from: Pos { x: 0, y: 0 },
        to: Pos { x: 1, y: 0 },
        progress: 0.5,
    };
    for (name, motion, legs) in [
        ("legs_walk0", walking, Some(0)),
        ("legs_walk1", walking, Some(1)),
        ("legs_stopped", still(1, 0), Some(1)),
        ("legs_rest", still(1, 0), None),
    ] {
        let mut s = Scene::new(2, 1);
        s.set_label(0, 0, Some("21"));
        s.set_label(1, 0, Some("13"));
        (s.time, s.nommer, s.legs) = (0.5, motion, legs);
        show_scene(name, &s, &palette);
    }

    // Hint mode: the Nommer at rest on a labelled cell, looking ahead and
    // each way, then blinking while it looks up.
    for (name, gaze, t) in [
        ("ahead", None, 0.5),
        ("up", Some(Dir::Up), 0.5),
        ("down", Some(Dir::Down), 0.5),
        ("left", Some(Dir::Left), 0.5),
        ("right", Some(Dir::Right), 0.5),
        ("blink", Some(Dir::Up), 0.05),
    ] {
        let mut s = Scene::new(1, 1);
        s.set_label(0, 0, Some("13"));
        (s.time, s.gaze) = (t, gaze);
        show_scene(&format!("gaze_{name}"), &s, &palette);
    }
    for kind in SNARK_KINDS {
        let mut s = Scene::new(2, 1);
        s.nommer = still(-5, -5);
        for frame in 0..2 {
            s.snarks.push(SnarkView {
                kind,
                motion: still(frame as i32, 0),
                frame,
            });
        }
        show_scene(&format!("{kind:?}").to_lowercase(), &s, &palette);
    }

    show(
        "sextant_test",
        super::TEST_W,
        super::TEST_H,
        |a, b, smooth| super::test_pattern::render(&palette, a, b, smooth),
    );
    for t in [0.9, 2.4] {
        show(
            &format!("logo_{t}"),
            super::LOGO_W,
            super::LOGO_H,
            // The logo never smooths; both previews show it plain.
            |a, b, _| super::logo::render(&palette, t, a, b),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mosaics_draw_as_their_polygons() {
        // U+1FB3C fills the triangle below the line from the lower-middle
        // left (0, 2) to the lower centre (1, 3) of the cell.
        let ch = '\u{1FB3C}';
        assert!(lit(ch, 0, 3 * PH - 1)); // bottom-left corner
        assert!(!lit(ch, 2 * PW - 1, 3 * PH - 1)); // bottom-right corner
        assert!(!lit(ch, 0, 2 * PH - 2)); // just above the line's left end
        assert!(lit(ch, 0, 2 * PH + 1));
        // A sextant still lights whole sixths: U+1FB00 is the top-left.
        assert!(lit('\u{1FB00}', 0, 0) && lit('\u{1FB00}', PW - 1, PH - 1));
        assert!(!lit('\u{1FB00}', PW, 0));
    }
}

//! Test-only previews of rendered buffers, for looking at the art.
//!
//! `cargo test gfx::preview -- --ignored --nocapture` prints the board,
//! the sextant test and the logo with ANSI truecolor escapes. Set
//! `NOMNUM_PREVIEW_DIR` to also write PPM images that decode each glyph
//! back into its 2×3 pixels, for terminals that cannot show sextants.

use std::fmt::Write as _;

use ratatui::{buffer::Buffer, layout::Rect, style::Color, widgets::Widget};

use super::packer::SEXTANTS;
use super::palette::{ColorDepth, Palette, Theme};
use super::scene::{Scene, SceneWidget};
use crate::game::{Motion, Pos, SnarkKind, SnarkView};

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

/// The buffer as a binary PPM: sextants decoded to blocks of 5 × 7
/// pixels, text drawn as a small foreground bar on its background.
pub fn to_ppm(buf: &Buffer) -> Vec<u8> {
    const PW: usize = 5;
    const PH: usize = 7;
    let (w, h) = (
        buf.area.width as usize * 2 * PW,
        buf.area.height as usize * 3 * PH,
    );
    let mut img = vec![0u8; w * h * 3];
    for cy in 0..buf.area.height as usize {
        for cx in 0..buf.area.width as usize {
            let cell = &buf[(cx as u16, cy as u16)];
            let ch = cell.symbol().chars().next().unwrap_or(' ');
            let pattern = SEXTANTS.iter().position(|&s| s == ch);
            for k in 0..6 {
                let on = match pattern {
                    Some(p) => p >> k & 1 == 1,
                    None => k == 2 || k == 3, // text: a bar across the middle
                };
                let (r, g, b) = rgb(if on { cell.fg } else { cell.bg });
                let (x0, y0) = ((cx * 2 + k % 2) * PW, (cy * 3 + k / 2) * PH);
                for y in y0..y0 + PH {
                    for x in x0..x0 + PW {
                        let i = (y * w + x) * 3;
                        img[i..i + 3].copy_from_slice(&[r, g, b]);
                    }
                }
            }
        }
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    out.extend(img);
    out
}

fn show(name: &str, buf: &Buffer) {
    println!("{name}:\n{}", to_ansi(buf));
    if let Ok(dir) = std::env::var("NOMNUM_PREVIEW_DIR") {
        let path = std::path::Path::new(&dir).join(format!("{name}.ppm"));
        std::fs::write(&path, to_ppm(buf)).expect("write preview");
    }
}

fn render(w: u16, h: u16, f: impl FnOnce(Rect, &mut Buffer)) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    f(area, &mut buf);
    buf
}

#[test]
#[ignore = "prints previews; run with --ignored --nocapture"]
fn preview() {
    let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
    let scene = super::scene::tests::sample_scene();
    let (w, h) = scene.size();
    show(
        "board",
        &render(w, h, |a, b| {
            SceneWidget {
                scene: &scene,
                palette: &palette,
            }
            .render(a, b)
        }),
    );

    let green = Palette::new(ColorDepth::TrueColor, Theme::Green);
    show(
        "board_green",
        &render(w, h, |a, b| {
            SceneWidget {
                scene: &scene,
                palette: &green,
            }
            .render(a, b)
        }),
    );

    // Every sprite frame in a row: Nommer idle, blink, chomps, then the
    // Snarks' two frames each.
    let mut strip = Scene::new(6, 2);
    strip.time = 0.5;
    strip.nommer = Motion {
        from: Pos { x: 0, y: 0 },
        to: Pos { x: 0, y: 0 },
        progress: 1.0,
    };
    for (i, kind) in super::sprites::SNARK_KINDS.into_iter().enumerate() {
        for frame in 0..2 {
            let p = Pos {
                x: 1 + i as i32,
                y: frame as i32,
            };
            strip.snarks.push(SnarkView {
                kind,
                motion: Motion {
                    from: p,
                    to: p,
                    progress: 1.0,
                },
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
    let (w, h) = strip.size();
    show(
        "sprites",
        &render(w, h, |a, b| {
            SceneWidget {
                scene: &strip,
                palette: &palette,
            }
            .render(a, b)
        }),
    );
    for (name, t, chomp) in [
        ("nommer_blink", 0.05, false),
        ("nommer_chomp1", 0.1, true),
        ("nommer_chomp2", 0.0, true),
    ] {
        let mut s = Scene::new(2, 1);
        s.time = t;
        s.chomping = chomp;
        show(
            name,
            &render(20, 4, |a, b| {
                SceneWidget {
                    scene: &s,
                    palette: &palette,
                }
                .render(a, b)
            }),
        );
    }

    show(
        "sextant_test",
        &render(super::TEST_W, super::TEST_H, |a, b| {
            super::test_pattern::render(&palette, a, b)
        }),
    );
    for t in [0.9, 2.4] {
        show(
            &format!("logo_{t}"),
            &render(super::LOGO_W, super::LOGO_H, |a, b| {
                super::logo::render(&palette, t, a, b)
            }),
        );
    }
}

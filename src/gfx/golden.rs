//! Goldens of the renderer's output: the sample board, the logo at two
//! moments and the startup test pattern, every cell's glyph, colours and
//! modifier. They were captured from the plain sextant renderer before
//! smooth edges existed, and pin that with the "Smooth edges" setting off
//! the output is still byte for byte the same, though the art now carries
//! smoothing hints (the resting Nommer's marks, the test pattern's
//! automatic hints). The logo carries none and never smooths.
//!
//! `NOMNUM_WRITE_GOLDENS=1 cargo test gfx::golden` rewrites them. Only do
//! that for a change meant to alter the plain output, and review the diff.

use std::fmt::Write as _;
use std::path::PathBuf;

use ratatui::{buffer::Buffer, layout::Rect, widgets::Widget};

use super::palette::{ColorDepth, Palette, Theme};
use super::scene::SceneWidget;

/// One line per cell: column, row, code point, foreground, background,
/// modifier.
fn dump(buf: &Buffer) -> String {
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            let c = &buf[(x, y)];
            let cps: Vec<String> = c
                .symbol()
                .chars()
                .map(|ch| format!("U+{:04X}", ch as u32))
                .collect();
            let _ = writeln!(
                out,
                "{x} {y} {} {:?} {:?} {:?}",
                cps.join("+"),
                c.fg,
                c.bg,
                c.modifier
            );
        }
    }
    out
}

fn render(w: u16, h: u16, f: impl FnOnce(Rect, &mut Buffer)) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    f(area, &mut buf);
    buf
}

fn check(name: &str, buf: &Buffer) {
    let actual = dump(buf);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src/gfx/goldens")
        .join(format!("{name}.txt"));
    if std::env::var_os("NOMNUM_WRITE_GOLDENS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("no golden at {}", path.display()));
    let diffs: Vec<String> = expected
        .lines()
        .zip(actual.lines())
        .filter(|(e, a)| e != a)
        .take(5)
        .map(|(e, a)| format!("  want {e}\n  got  {a}"))
        .collect();
    assert!(
        diffs.is_empty() && expected.lines().count() == actual.lines().count(),
        "{name} differs from its golden (first differences):\n{}",
        diffs.join("\n")
    );
}

fn palette() -> Palette {
    Palette::new(ColorDepth::TrueColor, Theme::Color)
}

fn board(smooth: bool) -> Buffer {
    let palette = palette();
    let scene = super::scene::tests::sample_scene();
    let (w, h) = scene.size();
    render(w, h, |a, b| {
        SceneWidget {
            scene: &scene,
            palette: &palette,
            smooth,
        }
        .render(a, b)
    })
}

const LOGO_TIMES: [f32; 2] = [0.9, 2.4];

fn logo(t: f32) -> Buffer {
    render(super::LOGO_W, super::LOGO_H, |a, b| {
        super::logo::render(&palette(), t, a, b)
    })
}

fn test_pattern(smooth: bool) -> Buffer {
    render(super::TEST_W, super::TEST_H, |a, b| {
        super::test_pattern::render(&palette(), a, b, smooth)
    })
}

#[test]
fn board_with_smoothing_off_matches_golden() {
    check("board", &board(false));
}

/// The same board with smoothing on, its Nommer at rest with its legs
/// tucked away. Captured before the Nommer had legs, so it pins that a
/// resting Nommer still draws exactly as it did.
#[test]
fn board_with_smoothing_on_matches_golden() {
    check("board_smooth", &board(true));
}

#[test]
fn logo_matches_golden() {
    // The logo never smooths, whatever the setting.
    for t in LOGO_TIMES {
        check(&format!("logo_{t}"), &logo(t));
    }
}

#[test]
fn test_pattern_with_smoothing_off_matches_golden() {
    check("test_pattern", &test_pattern(false));
}

/// The cells where `on` differs from `off`, checking that each one only
/// swapped its glyph for a smooth mosaic and kept its colours.
fn smoothed_cells(name: &str, off: &Buffer, on: &Buffer) -> Vec<(u16, u16)> {
    let mut cells = Vec::new();
    for y in 0..off.area.height {
        for x in 0..off.area.width {
            let (a, b) = (&off[(x, y)], &on[(x, y)]);
            if a == b {
                continue;
            }
            let ch = b.symbol().chars().next().unwrap_or(' ');
            assert!(
                super::mosaic::Mosaic::of(ch).is_some()
                    && (a.fg, a.bg, a.modifier) == (b.fg, b.bg, b.modifier),
                "{name} ({x}, {y}): {a:?} became {b:?}"
            );
            cells.push((x, y));
        }
    }
    cells
}

/// The positive control for the goldens above: with smoothing on, the
/// same art does change, and only by glyphs.
#[test]
fn smoothing_on_changes_glyphs_only() {
    assert!(!smoothed_cells("board", &board(false), &board(true)).is_empty());
    // The test pattern also gains its row of sample mosaics, one of them
    // a full block; leave that row out.
    let (off, mut on) = (test_pattern(false), test_pattern(true));
    for x in 0..super::TEST_W {
        on[(x, 4)] = off[(x, 4)].clone();
    }
    assert!(!smoothed_cells("test pattern", &off, &on).is_empty());
}

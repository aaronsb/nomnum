//! Goldens of the renderer's output: the sample board, the logo at two
//! moments and the startup test pattern, every cell's glyph, colours and
//! modifier. They pin what the plain sextant renderer draws, so any
//! change to that output shows up here, cell by cell.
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

#[test]
fn board_matches_golden() {
    let palette = palette();
    let scene = super::scene::tests::sample_scene();
    let (w, h) = scene.size();
    let buf = render(w, h, |a, b| {
        SceneWidget {
            scene: &scene,
            palette: &palette,
        }
        .render(a, b)
    });
    check("board", &buf);
}

#[test]
fn logo_matches_golden() {
    let palette = palette();
    for t in [0.9, 2.4] {
        let buf = render(super::LOGO_W, super::LOGO_H, |a, b| {
            super::logo::render(&palette, t, a, b)
        });
        check(&format!("logo_{t}"), &buf);
    }
}

#[test]
fn test_pattern_matches_golden() {
    let palette = palette();
    let buf = render(super::TEST_W, super::TEST_H, |a, b| {
        super::test_pattern::render(&palette, a, b)
    });
    check("test_pattern", &buf);
}

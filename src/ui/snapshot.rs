//! Text snapshots of rendered screens, for tests.
//!
//! A snapshot is the buffer's text, one line per row with trailing spaces
//! trimmed, stored in `src/ui/snapshots/<name>.txt`. Run the tests with
//! `UPDATE_SNAPSHOTS=1` to write new ones, then review the diff.

use std::path::PathBuf;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// Render with `draw` into a `w × h` `TestBackend` and return the text.
pub fn render(w: u16, h: u16, draw: impl FnOnce(Rect, &mut Buffer)) -> String {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| {
        let area = f.area();
        draw(area, f.buffer_mut());
    })
    .unwrap();
    text(term.backend().buffer())
}

/// The buffer's text, one line per row, trailing spaces trimmed. Every
/// glyph the game prints is one cell wide.
pub fn text(buf: &Buffer) -> String {
    let area = buf.area;
    let mut out = String::new();
    for y in area.top()..area.bottom() {
        let line: String = (area.left()..area.right())
            .map(|x| buf[(x, y)].symbol())
            .collect();
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

/// Compare against the stored snapshot, or write it when
/// `UPDATE_SNAPSHOTS` is set.
pub fn assert_snapshot(name: &str, actual: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src/ui/snapshots")
        .join(format!("{name}.txt"));
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "no snapshot at {}; run with UPDATE_SNAPSHOTS=1 to create it.\n{actual}",
            path.display()
        )
    });
    assert_eq!(
        expected, actual,
        "snapshot {name} changed; rerun with UPDATE_SNAPSHOTS=1 if intended"
    );
}

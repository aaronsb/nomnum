//! The banner over the play screen's key line while the computer plays:
//! the play screen keeps its 80×24 layout, and the line that would list
//! the keys says how to stop the demo instead.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};

use super::play::play_rects;
use super::{UiStyle, centered_lines};
use crate::gfx::BoardLayout;

/// Draw `label` ("DEMO", "AUTOPLAY") and "press any key" on the key-hint
/// line of a play screen laid out as `layout`, with a border if
/// `bordered` allows one, replacing the hints across the whole width.
pub fn render_banner(
    area: Rect,
    buf: &mut Buffer,
    layout: BoardLayout,
    bordered: bool,
    label: &str,
    st: &UiStyle,
) {
    let row = Rect {
        x: area.x,
        width: area.width,
        ..play_rects(area, layout, bordered).hints
    };
    // Blank the hints but keep each cell's background, the screen's own.
    for x in row.left()..row.right() {
        buf[(x, row.y)].set_symbol(" ");
    }
    let line = Line::from(vec![
        Span::styled(format!(" {label} "), st.selected),
        Span::styled("  ·  ", st.dim),
        Span::styled("press any key", st.accent),
    ])
    .centered();
    centered_lines(row, buf, vec![line]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Theme;
    use crate::ui::snapshot::render;

    const LAYOUT: BoardLayout = BoardLayout {
        grid_w: 6,
        grid_h: 5,
    };

    /// The banner takes the key line, the last row at 80×24, and nothing
    /// else.
    #[test]
    fn the_banner_replaces_the_key_line_only() {
        let st = UiStyle::new(Theme::Color);
        let text = render(80, 24, |area, buf| {
            for y in 0..area.height {
                for x in 0..area.width {
                    buf[(x, y)].set_symbol("#");
                }
            }
            render_banner(area, buf, LAYOUT, true, "DEMO", &st);
        });
        let rows: Vec<&str> = text.lines().collect();
        assert_eq!(rows.len(), 24);
        let banner = rows[23];
        assert_eq!(banner.trim(), "DEMO   ·  press any key");
        // Centred: 28 columns, then the label's own leading space.
        assert_eq!(banner.find('D'), Some(29), "{banner:?}");
        for row in &rows[..23] {
            assert_eq!(*row, "#".repeat(80));
        }
    }
}

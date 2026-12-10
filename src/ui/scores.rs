//! High scores, one table per mode, each line with the difficulty it was
//! played on.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use super::{UiStyle, centered, centered_lines, clear, hint_line, row};
use crate::game::Mode;
use crate::store::ScoreEntry;

/// `highlight` marks a just-added entry.
pub fn render(
    area: Rect,
    buf: &mut Buffer,
    mode: Mode,
    entries: &[ScoreEntry],
    highlight: Option<usize>,
    st: &UiStyle,
) {
    clear(area, buf, st);
    centered_lines(
        row(area, 1),
        buf,
        vec![Line::styled("High scores", st.title)],
    );
    // A row of tabs for the rule modes and Tables, and one for the
    // operation modes and Order, since all eleven side by side pass 80
    // columns; in menu order, which ←→ steps through.
    for (dy, sums) in [(3, false), (4, true)] {
        let tabs: Vec<Span> = Mode::MENU
            .into_iter()
            .filter(|m| (m.is_operation() || *m == Mode::Order) == sums)
            .flat_map(|m| {
                let style = if m == mode { st.selected } else { st.dim };
                [
                    Span::styled(format!(" {} ", m.name()), style),
                    Span::raw(" "),
                ]
            })
            .collect();
        centered_lines(row(area, dy), buf, vec![Line::from(tabs)]);
    }

    let mut lines = vec![
        Line::styled(
            format!(
                "{:>3}  {:<12}  {:>8}  {:>5}  {:<10}  {:<10}",
                "", "Name", "Score", "Level", "Difficulty", "Date"
            ),
            st.dim,
        ),
        Line::raw(""),
    ];
    if entries.is_empty() {
        lines.push(Line::styled("     No scores yet. Go and set one!", st.text));
    }
    for (i, e) in entries.iter().enumerate() {
        let style = if Some(i) == highlight {
            st.selected
        } else {
            st.text
        };
        let name: String = e.name.chars().take(12).collect();
        lines.push(Line::styled(
            format!(
                "{:>2}.  {:<12}  {:>8}  {:>5}  {:<10}  {:<10}",
                i + 1,
                name,
                e.score,
                e.level,
                e.difficulty.name(),
                e.date
            ),
            style,
        ));
    }
    let body = centered(area, 60, lines.len() as u16);
    let body = Rect {
        y: area.y + 6,
        ..body
    }
    .intersection(area);
    Paragraph::new(lines).render(body, buf);

    let hints = hint_line(&[("←→", "other games"), ("Enter", "back to menu")], st);
    centered_lines(row(area, area.height.saturating_sub(1)), buf, vec![hints]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Challenge;
    use crate::gfx::Theme;
    use crate::ui::snapshot::{assert_snapshot, render as draw};

    #[test]
    fn score_table() {
        let st = UiStyle::new(Theme::Color);
        let entries = vec![
            ScoreEntry {
                name: "Robin".into(),
                score: 1250,
                level: 6,
                date: "2026-12-01".into(),
                difficulty: Challenge::ExtraHard,
            },
            ScoreEntry {
                name: "Sam".into(),
                score: 340,
                level: 2,
                date: "2026-12-08".into(),
                difficulty: Challenge::Normal,
            },
        ];
        let text = draw(80, 24, |area, buf| {
            render(area, buf, Mode::Primes, &entries, Some(1), &st)
        });
        assert!(text.contains("1.  Robin"), "{text}");
        assert!(text.contains("2.  Sam"), "{text}");
        // Each line says the difficulty it was played on.
        assert!(text.contains("Difficulty"), "{text}");
        let line = |name: &str| text.lines().find(|l| l.contains(name)).unwrap().to_string();
        assert!(line("Robin").contains("Extra hard"), "{text}");
        assert!(line("Sam").contains("Normal"), "{text}");
        assert_snapshot("scores", &text);
    }

    #[test]
    fn empty_table() {
        let st = UiStyle::new(Theme::Color);
        let text = draw(80, 24, |area, buf| {
            render(area, buf, Mode::Equals, &[], None, &st)
        });
        assert!(text.contains("No scores yet"), "{text}");
    }
}

//! Mode select: each mode with a one-line description.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use super::{UiStyle, centered, centered_lines, clear, hint_line, row};
use crate::game::{Challenge, Mode};

pub fn description(mode: Mode) -> &'static str {
    match mode {
        Mode::Multiples => "Eat the numbers in the times table",
        Mode::Factors => "Eat the numbers that divide the target exactly",
        Mode::Primes => "Eat the numbers with exactly two factors",
        Mode::Equals => "Find the sums that make the target",
        Mode::Mixed => "Every number wears its own rule as a badge",
    }
}

/// An example rule line, so the player knows what to expect.
pub fn example(mode: Mode) -> &'static str {
    match mode {
        Mode::Multiples => "MULTIPLES OF 7: 14, 21, 70",
        Mode::Factors => "FACTORS OF 36: 4, 9, 18",
        Mode::Primes => "PRIMES: 2, 13, 29",
        Mode::Equals => "EQUALS 12: 7+5, 3×4, 36÷3",
        Mode::Mixed => "×7 14 is right, ÷36 14 is wrong, P 13 is right",
    }
}

/// What the mode screen shows besides the modes.
pub struct ModesView {
    pub selected: usize,
    /// Shown when it is above 1 (from `--level`).
    pub start_level: u32,
    /// The difficulty the game will be played on, from Settings.
    pub difficulty: Challenge,
}

pub fn render(area: Rect, buf: &mut Buffer, view: &ModesView, st: &UiStyle) {
    clear(area, buf, st);
    centered_lines(
        row(area, 1),
        buf,
        vec![Line::styled("Pick a game", st.title)],
    );
    let mut about = vec![
        Span::styled("Difficulty: ", st.dim),
        Span::styled(view.difficulty.name(), st.accent),
    ];
    if view.start_level > 1 {
        let start = format!("  ·  starting at level {}", view.start_level);
        about.push(Span::styled(start, st.dim));
    }
    centered_lines(row(area, 2), buf, vec![Line::from(about)]);

    let mut lines = Vec::new();
    for (i, mode) in Mode::ALL.into_iter().enumerate() {
        let (marker, name_style) = if i == view.selected {
            ("▶ ", st.selected)
        } else {
            ("  ", st.text)
        };
        lines.push(Line::from(vec![
            Span::styled(marker, st.title),
            Span::styled(format!(" {:<9} ", mode.name()), name_style),
            Span::styled(format!("  {}", description(mode)), st.text),
        ]));
        lines.push(Line::from(vec![
            Span::raw(format!("{:15}", "")),
            Span::styled(example(mode), st.dim),
        ]));
        lines.push(Line::raw(""));
    }
    let list = centered(area, 66, lines.len() as u16);
    let list = Rect {
        y: area.y + 4,
        ..list
    }
    .intersection(area);
    Paragraph::new(lines).render(list, buf);

    let hints = hint_line(&[("↑↓", "choose"), ("Enter", "play"), ("Esc", "back")], st);
    centered_lines(row(area, area.height.saturating_sub(1)), buf, vec![hints]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Theme;
    use crate::ui::snapshot::{assert_snapshot, render as draw};

    fn view(selected: usize, start_level: u32, difficulty: Challenge) -> ModesView {
        ModesView {
            selected,
            start_level,
            difficulty,
        }
    }

    #[test]
    fn lists_every_mode() {
        let st = UiStyle::new(Theme::Color);
        let v = view(3, 1, Challenge::Normal);
        let text = draw(80, 24, |area, buf| render(area, buf, &v, &st));
        for mode in Mode::ALL {
            assert!(text.contains(mode.name()), "{}", mode.name());
            assert!(text.contains(description(mode)), "{}", mode.name());
        }
        assert!(text.contains("▶  Equals"), "{text}");
        assert!(text.contains("Difficulty: Normal"), "{text}");
        assert!(!text.contains("starting at level"));
        assert_snapshot("modes", &text);
    }

    #[test]
    fn shows_start_level() {
        let st = UiStyle::new(Theme::Color);
        let v = view(0, 4, Challenge::Normal);
        let text = draw(80, 24, |area, buf| render(area, buf, &v, &st));
        assert!(text.contains("starting at level 4"), "{text}");
    }

    /// The difficulty from Settings shows before a game starts.
    #[test]
    fn shows_the_difficulty() {
        let st = UiStyle::new(Theme::Color);
        for d in Challenge::ALL {
            let v = view(0, 3, d);
            let text = draw(80, 24, |area, buf| render(area, buf, &v, &st));
            let want = format!("Difficulty: {}  ·  starting at level 3", d.name());
            assert!(text.contains(&want), "{text}");
        }
    }
}

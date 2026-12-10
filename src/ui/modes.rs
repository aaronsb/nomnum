//! Mode select: each mode with a one-line description, in three groups,
//! the rule modes (Tables beside Multiples), the operation modes and
//! Order, in [`Mode::MENU`] order, and an example of the chosen one's
//! rule under them.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use super::{UiStyle, centered, centered_lines, clear, hint_line, row};
use crate::game::{Challenge, Mode};

pub fn description(mode: Mode) -> &'static str {
    match mode {
        Mode::Multiples => "Eat every multiple of the number, past ×12 too",
        Mode::Tables => "Learn one times table a level, from 1 to 12",
        Mode::Factors => "Eat the numbers that divide the target exactly",
        Mode::Primes => "Eat the numbers with exactly two factors",
        Mode::Equals => "Find the sums that make the target",
        Mode::Mixed => "Every number wears its own rule as a badge",
        Mode::Addition => "Only +: add to make the target",
        Mode::Subtraction => "Only −: take away to make the target",
        Mode::Multiplication => "Multiply to make the target, some then + or −",
        Mode::Division => "Divide to make the target, some then + or −",
        Mode::Order => "Brackets first, then × and ÷, then + and −",
    }
}

/// An example rule line, so the player knows what to expect.
pub fn example(mode: Mode) -> &'static str {
    match mode {
        Mode::Multiples => "MULTIPLES OF 7: 14, 21, 70",
        Mode::Tables => "THE 6 TIMES TABLE: 6, 42, 72",
        Mode::Factors => "FACTORS OF 36: 4, 9, 18",
        Mode::Primes => "PRIMES: 2, 13, 29",
        Mode::Equals => "EQUALS 12: 7+5, 3×4, 36÷3",
        Mode::Mixed => "×7 14 is right, ÷36 14 is wrong, P 13 is right",
        Mode::Addition => "ADD TO MAKE 12: 7+5, 9+3, 4+8",
        Mode::Subtraction => "TAKE AWAY TO MAKE 7: 15−8, 12−5, 10−3",
        Mode::Multiplication => "MULTIPLY TO MAKE 24: 3×8, 4×6, (5×5)−1",
        Mode::Division => "DIVIDE TO MAKE 6: 30÷5, 42÷7, (8÷2)+2",
        Mode::Order => "MAKE 14: 2+3×4, (5+2)×2, 2×(4+3)",
    }
}

/// The heading over the group of modes `mode` is in.
fn heading(mode: Mode) -> &'static str {
    if mode.is_operation() {
        "One operation"
    } else if mode == Mode::Order {
        "Order of operations"
    } else {
        "Number rules"
    }
}

/// Columns before a description: the marker, the widest name
/// ("Multiplication") and the gap after it.
const NAME_COLS: usize = 20;

/// What the mode screen shows besides the modes.
pub struct ModesView {
    /// The chosen mode's place in [`Mode::MENU`].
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
    let mut group = None;
    for (i, mode) in Mode::MENU.into_iter().enumerate() {
        if group != Some(heading(mode)) {
            if group.is_some() {
                lines.push(Line::raw(""));
            }
            group = Some(heading(mode));
            // In line with the names, past the marker.
            lines.push(Line::from(vec![
                Span::raw("   "),
                Span::styled(heading(mode), st.accent),
            ]));
        }
        let (marker, name_style) = if i == view.selected {
            ("▶ ", st.selected)
        } else {
            ("  ", st.text)
        };
        lines.push(Line::from(vec![
            Span::styled(marker, st.title),
            Span::styled(format!(" {:<14} ", mode.name()), name_style),
            Span::styled(format!("  {}", description(mode)), st.text),
        ]));
    }
    if let Some(&mode) = Mode::MENU.get(view.selected) {
        lines.push(Line::raw(""));
        lines.push(Line::from(vec![
            Span::raw(format!("{:NAME_COLS$}", "")),
            Span::styled(example(mode), st.dim),
        ]));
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
        let v = view(4, 1, Challenge::Normal);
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

    /// The eleven modes fit an 80×24 screen in three groups, Tables
    /// right after Multiples, with the chosen mode's example under them
    /// and the key hints on the last row; each choice shows its own
    /// example and no other.
    #[test]
    fn every_choice_fits_and_shows_its_example() {
        use unicode_width::UnicodeWidthStr;
        let st = UiStyle::new(Theme::Color);
        for (i, mode) in Mode::MENU.into_iter().enumerate() {
            let v = view(i, 1, Challenge::Normal);
            let text = draw(80, 24, |area, buf| render(area, buf, &v, &st));
            let rows: Vec<&str> = text.lines().collect();
            assert_eq!(rows.len(), 24, "{text}");
            assert!(rows.iter().all(|r| r.width() <= 80), "{text}");
            assert!(rows[23].contains("Enter play"), "{text}");
            assert!(text.contains(&format!("▶  {}", mode.name())), "{text}");
            for other in Mode::ALL {
                let shown = text.contains(example(other));
                assert_eq!(shown, other == mode, "{mode:?} selected, {other:?}\n{text}");
            }
            // The headings come before their groups.
            let at = |s: &str| rows.iter().position(|r| r.contains(s)).unwrap();
            assert!(at("Number rules") < at("Multiples"), "{text}");
            assert_eq!(at("Multiples") + 1, at("Tables  "), "{text}");
            assert!(at("Tables  ") < at("Mixed"), "{text}");
            assert!(at("Mixed") < at("One operation"), "{text}");
            assert!(at("One operation") < at("Addition"), "{text}");
            assert!(at("Division") < at("Order of operations"), "{text}");
            assert!(at("Order of operations") < at("Order  "), "{text}");
            assert!(at("Brackets first") < at(example(mode)), "{text}");
        }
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

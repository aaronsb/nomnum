//! How to play, in plain words.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget, Wrap};

use super::{UiStyle, centered, centered_lines, clear, hint_line, row};

pub fn render(area: Rect, buf: &mut Buffer, st: &UiStyle) {
    clear(area, buf, st);
    centered_lines(
        row(area, 1),
        buf,
        vec![Line::styled("How to play", st.title)],
    );

    let key = |k: &'static str| Span::styled(k, st.accent);
    let t = |s: &'static str| Span::styled(s, st.text);
    let lines = vec![
        Line::from(vec![
            t("You are the "),
            Span::styled("Nommer", st.good),
            t(". The "),
            Span::styled("rule", st.title),
            t(" at the top says which numbers to eat."),
        ]),
        Line::from(vec![
            t("  "),
            Span::styled("×7 MULTIPLES OF 7", st.title),
            t(" → eat 14, 21 and 70, but not 15."),
        ]),
        Line::raw(""),
        Line::from(vec![
            t("Walk onto a number and press "),
            key("Space"),
            t(" to eat it."),
        ]),
        Line::from(vec![
            Span::styled("  Right: ", st.good),
            t("you score points."),
        ]),
        Line::from(vec![
            Span::styled("  Wrong: ", st.bad),
            t("you lose a life, and a box shows you why."),
        ]),
        Line::from(vec![
            key("X"),
            t(": cross out wrong answers for a score multiplier; a right one costs."),
        ]),
        Line::from(t("Eat every number that fits the rule to clear the level.")),
        Line::from(t(
            "Mixed: each number wears a badge like ×7 or ÷36, and must fit its own.",
        )),
        Line::raw(""),
        Line::from(vec![
            Span::styled("Snarks", st.bad),
            t(" sneak in from the edges. A flashing mark shows where one is"),
        ]),
        Line::from(t(
            "coming. If a Snark touches you, you lose a life. Keep away!",
        )),
        Line::from(vec![
            t("Badges: "),
            key("^"),
            t(" leaps  "),
            key("!"),
            t(" chases  "),
            key("~"),
            t(" changes numbers  "),
            key("?"),
            t(" wanders  "),
            key("↺"),
            t(" un-eats one"),
        ]),
        Line::from(t(
            "Walls block you and the Snarks (from level 2). Go round them.",
        )),
        Line::from(vec![
            Span::styled("Gates", st.title),
            t(" hold a problem: answer it to open the gate; some hide a power-up."),
        ]),
        Line::from(t("Every 1,000 points earns you an extra life.")),
        Line::from(t(
            "Stand still and the Nommer may peek at a right answer nearby.",
        )),
        Line::raw(""),
        Line::from(vec![
            key("Arrows"),
            t(", "),
            key("WASD"),
            t(" or "),
            key("hjkl"),
            t(" move   "),
            key("Space"),
            t("/"),
            key("Enter"),
            t(" eat"),
        ]),
        Line::from(vec![
            key("P"),
            t(" pause   "),
            key("M"),
            t(" sound on/off   "),
            key("Q"),
            t(" back to the menu"),
        ]),
    ];
    let body = centered(area, 72, lines.len() as u16);
    let body = Rect {
        y: area.y + 3,
        ..body
    }
    .intersection(area);
    Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .render(body, buf);

    let hints = hint_line(&[("Enter", "got it!")], st);
    centered_lines(row(area, area.height.saturating_sub(1)), buf, vec![hints]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Theme;
    use crate::ui::snapshot::{assert_snapshot, render as draw};

    #[test]
    fn how_to_play() {
        let st = UiStyle::new(Theme::Color);
        let text = draw(80, 24, |area, buf| render(area, buf, &st));
        for needle in [
            "Nommer",
            "rule",
            "Snarks",
            "Space",
            "WASD",
            "pause",
            "peek",
            "^ leaps",
            "↺ un-eats",
            "Gates",
            "power-up",
            "cross out wrong answers for a score multiplier; a right one costs",
        ] {
            assert!(text.contains(needle), "{needle}\n{text}");
        }
        assert_snapshot("howto", &text);
    }
}

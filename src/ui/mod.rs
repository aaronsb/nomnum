//! Screens, status line and key mapping.
//!
//! Every screen renders into a `(Rect, &mut Buffer)` from plain data, so
//! the screens that don't need a live `Game` can be snapshot-tested with
//! no terminal. Text styles use the 16 named ANSI colours, which look the
//! same at every colour depth; the board and sprites use `gfx::Palette`.

pub mod attract;
pub mod bestiary;
pub mod bigtext;
pub mod howto;
pub mod keys;
pub mod legend;
pub mod modes;
pub mod play;
pub mod scores;
pub mod settings;
pub mod shadow;
pub mod startup;
pub mod title;

#[cfg(test)]
pub mod snapshot;

use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Widget, Wrap};

use crate::gfx::Theme;

/// Text styles for one theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiStyle {
    pub base: Style,
    pub text: Style,
    pub dim: Style,
    pub title: Style,
    pub accent: Style,
    pub selected: Style,
    pub good: Style,
    pub bad: Style,
    pub heart: Style,
    pub border: Style,
}

impl UiStyle {
    pub fn new(theme: Theme) -> UiStyle {
        let base = Style::new().bg(Color::Black).fg(Color::White);
        match theme {
            Theme::Color => UiStyle {
                base,
                text: Style::new().fg(Color::White),
                dim: Style::new().fg(Color::Gray),
                title: Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                accent: Style::new().fg(Color::LightCyan),
                selected: Style::new()
                    .fg(Color::Black)
                    .bg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
                good: Style::new().fg(Color::LightGreen),
                bad: Style::new().fg(Color::LightRed),
                heart: Style::new().fg(Color::LightRed),
                border: Style::new().fg(Color::LightBlue),
            },
            Theme::Green => {
                let hi = Style::new().fg(Color::LightGreen);
                let lo = Style::new().fg(Color::Green);
                UiStyle {
                    base: base.fg(Color::LightGreen),
                    text: hi,
                    dim: lo,
                    title: hi.add_modifier(Modifier::BOLD),
                    accent: hi,
                    selected: Style::new()
                        .fg(Color::Black)
                        .bg(Color::LightGreen)
                        .add_modifier(Modifier::BOLD),
                    good: hi,
                    bad: hi.add_modifier(Modifier::BOLD),
                    heart: hi,
                    border: lo,
                }
            }
        }
    }
}

/// Fill `area` with the base style and blank it.
pub fn clear(area: Rect, buf: &mut Buffer, st: &UiStyle) {
    Clear.render(area, buf);
    buf.set_style(area, st.base);
}

/// A `w × h` rect centred in `area`, clipped to it.
pub fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect::new(
        area.x + (area.width - w) / 2,
        area.y + (area.height - h) / 2,
        w,
        h,
    )
}

/// One row of `area`, starting at offset `dy` (clipped).
pub fn row(area: Rect, dy: u16) -> Rect {
    if dy >= area.height {
        return Rect::new(area.x, area.bottom(), area.width, 0);
    }
    Rect::new(area.x, area.y + dy, area.width, 1)
}

/// Draw a bordered box centred in `area` and return its inside.
pub fn popup(area: Rect, buf: &mut Buffer, w: u16, h: u16, title: &str, st: &UiStyle) -> Rect {
    let rect = centered(area, w, h);
    shadow::cast_shadow(buf, rect);
    clear(rect, buf, st);
    let mut block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(st.border);
    if !title.is_empty() {
        block = block.title(Line::styled(format!(" {title} "), st.title).centered());
    }
    let inner = block.inner(rect);
    block.render(rect, buf);
    inner
}

/// Centred lines of text.
pub fn centered_lines(area: Rect, buf: &mut Buffer, lines: Vec<Line<'_>>) {
    Paragraph::new(lines)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: false })
        .render(area, buf);
}

/// A vertical menu, centred, with a marker on the selected item.
pub fn menu_lines<'a>(items: &[&'a str], selected: usize, st: &UiStyle) -> Vec<Line<'a>> {
    let width = items.iter().map(|s| s.chars().count()).max().unwrap_or(0);
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let padded = format!(" {item:<width$} ");
            if i == selected {
                Line::from(vec![
                    Span::styled("▶ ", st.title),
                    Span::styled(padded, st.selected),
                    Span::raw("  "),
                ])
            } else {
                Line::from(vec![
                    Span::raw("  "),
                    Span::styled(padded, st.text),
                    Span::raw("  "),
                ])
            }
        })
        .collect()
}

/// A key-hint footer such as "↑↓ choose · Enter select".
pub fn hint_line<'a>(hints: &[(&'a str, &'a str)], st: &UiStyle) -> Line<'a> {
    let mut spans = Vec::new();
    for (i, (key, what)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ·  ", st.dim));
        }
        spans.push(Span::styled(*key, st.accent));
        spans.push(Span::styled(format!(" {what}"), st.dim));
    }
    Line::from(spans).centered()
}

/// The quit-confirm box, drawn over whatever is on screen.
pub fn render_confirm(area: Rect, buf: &mut Buffer, question: &str, st: &UiStyle) {
    let w = (question.chars().count() as u16 + 8).max(30);
    let inner = popup(area, buf, w, 6, "Are you sure?", st);
    centered_lines(
        inner,
        buf,
        vec![
            Line::styled(question, st.text),
            Line::raw(""),
            Line::from(vec![
                Span::styled("Y", st.accent),
                Span::styled(" = yes    ", st.text),
                Span::styled("N", st.accent),
                Span::styled(" = no", st.text),
            ]),
        ],
    );
}

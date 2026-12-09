//! Startup check: is the window big enough, does the font draw sextants,
//! and where should sound play?

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use super::settings::{NO_SOUND, sound_options};
use super::{UiStyle, centered, centered_lines, clear, hint_line, row};

pub const MIN_COLS: u16 = 80;
pub const MIN_ROWS: u16 = 24;

/// Size of the `gfx::SextantTest` pattern.
pub const TEST_W: u16 = 30;
pub const TEST_H: u16 = 6;

/// Printed after the TUI closes when the player says the shapes look wrong.
pub const FONT_NOTE: &str = "\
nomnum draws its pictures with \"sextant\" characters (from Unicode's
Symbols for Legacy Computing), and your terminal or font can't show them yet.

To fix it, either:
  * play in a terminal that draws them itself: kitty, vtium, WezTerm or foot
  * or install a font that has them, such as Iosevka or Cascadia Code,
    and pick it in your terminal's settings.

Then run nomnum again. See you soon!";

pub fn big_enough(cols: u16, rows: u16) -> bool {
    cols >= MIN_COLS && rows >= MIN_ROWS
}

pub struct StartupView<'a> {
    /// Output devices, default first.
    pub devices: &'a [String],
    /// Index into the sound options (devices, then "No sound").
    pub sound_sel: usize,
}

/// The "window too small" message, used here and during play.
pub fn render_too_small(area: Rect, buf: &mut Buffer, need: (u16, u16), extra: &str, st: &UiStyle) {
    clear(area, buf, st);
    let lines = vec![
        Line::styled("This window is too small!", st.title),
        Line::raw(""),
        Line::styled(format!("It is {} × {}.", area.width, area.height), st.text),
        Line::styled(
            format!("nomnum needs at least {} × {}.", need.0, need.1),
            st.text,
        ),
        Line::raw(""),
        Line::styled("Make the window bigger to carry on.", st.accent),
        Line::styled(extra.to_string(), st.dim),
    ];
    let h = lines.len() as u16;
    centered_lines(centered(area, area.width, h), buf, lines);
}

/// Draw the check. `test` is `gfx::SextantTest` in the game.
pub fn render(area: Rect, buf: &mut Buffer, view: &StartupView, test: impl Widget, st: &UiStyle) {
    if !big_enough(area.width, area.height) {
        render_too_small(area, buf, (MIN_COLS, MIN_ROWS), "(Q quits)", st);
        return;
    }
    clear(area, buf, st);
    centered_lines(
        row(area, 1),
        buf,
        vec![Line::styled("Welcome to nomnum!", st.title)],
    );
    centered_lines(
        row(area, 2),
        buf,
        vec![Line::styled(
            "First, a quick check of your screen.",
            st.text,
        )],
    );
    let test_area = Rect {
        y: area.y + 4,
        ..centered(area, TEST_W, TEST_H)
    };
    test.render(test_area, buf);

    centered_lines(
        row(area, 4 + TEST_H + 1),
        buf,
        vec![Line::from(vec![
            Span::styled("Do you see smooth shapes?  ", st.text),
            Span::styled("Enter", st.accent),
            Span::styled(" = yes   ", st.text),
            Span::styled("Q", st.accent),
            Span::styled(" = no", st.text),
        ])],
    );

    // Sound choice.
    let top = 4 + TEST_H + 3;
    centered_lines(
        row(area, top),
        buf,
        vec![Line::from(vec![
            Span::styled("Where should sound play? ", st.text),
            Span::styled("↑↓", st.accent),
            Span::styled(" to choose", st.text),
        ])],
    );
    let options = sound_options(view.devices);
    let room = area.height.saturating_sub(top + 3).max(1) as usize;
    let first = view
        .sound_sel
        .saturating_sub(room - 1)
        .min(options.len().saturating_sub(room));
    let lines: Vec<Line> = options
        .iter()
        .enumerate()
        .skip(first)
        .take(room)
        .map(|(i, opt)| {
            let name = opt.unwrap_or(NO_SOUND);
            if i == view.sound_sel {
                Line::from(vec![
                    Span::styled("▶ ", st.title),
                    Span::styled(format!(" {name} "), st.selected),
                ])
            } else {
                Line::from(vec![
                    Span::raw("  "),
                    Span::styled(format!(" {name} "), st.text),
                ])
            }
        })
        .collect();
    let list = Rect {
        y: area.y + top + 1,
        ..centered(area, 50, lines.len() as u16)
    };
    Paragraph::new(lines).render(list, buf);
    if view.devices.is_empty() {
        centered_lines(
            row(area, top + 2),
            buf,
            vec![Line::styled("(No sound devices were found.)", st.dim)],
        );
    }

    let hints = hint_line(&[("Enter", "yes, let's play"), ("Q", "no, quit")], st);
    centered_lines(row(area, area.height.saturating_sub(1)), buf, vec![hints]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Theme;
    use crate::ui::snapshot::{assert_snapshot, render as draw};
    use ratatui::widgets::{Block, Borders};

    #[test]
    fn startup_check() {
        let st = UiStyle::new(Theme::Color);
        let devices = vec!["Built-in Audio".to_string(), "USB Headset".to_string()];
        let view = StartupView {
            devices: &devices,
            sound_sel: 1,
        };
        let test = Block::new().borders(Borders::ALL).title("sextants");
        let text = draw(80, 24, |area, buf| render(area, buf, &view, test, &st));
        assert!(text.contains("Do you see smooth shapes?"), "{text}");
        assert!(text.contains("▶  USB Headset"), "{text}");
        assert!(text.contains(NO_SOUND));
        assert_snapshot("startup", &text);
    }

    #[test]
    fn long_device_list_keeps_selection_visible() {
        let st = UiStyle::new(Theme::Color);
        let devices: Vec<String> = (0..20).map(|i| format!("Device {i}")).collect();
        let view = StartupView {
            devices: &devices,
            sound_sel: 20,
        };
        let text = draw(80, 24, |area, buf| {
            render(area, buf, &view, ratatui::widgets::Clear, &st)
        });
        assert!(text.contains(&format!("▶  {NO_SOUND}")), "{text}");
    }

    #[test]
    fn too_small() {
        let st = UiStyle::new(Theme::Color);
        let view = StartupView {
            devices: &[],
            sound_sel: 0,
        };
        let text = draw(70, 20, |area, buf| {
            render(area, buf, &view, ratatui::widgets::Clear, &st)
        });
        assert!(text.contains("It is 70 × 20."), "{text}");
        assert!(text.contains("at least 80 × 24"), "{text}");
    }
}

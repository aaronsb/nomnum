//! Title screen: the logo and the main menu.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::{UiStyle, centered, centered_lines, clear, hint_line, menu_lines, row};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleItem {
    Play,
    HowTo,
    Bestiary,
    HighScores,
    Settings,
    Quit,
}

pub const MENU: [(TitleItem, &str); 6] = [
    (TitleItem::Play, "Play"),
    (TitleItem::HowTo, "How to play"),
    (TitleItem::Bestiary, "Meet the Snarks"),
    (TitleItem::HighScores, "High scores"),
    (TitleItem::Settings, "Settings"),
    (TitleItem::Quit, "Quit"),
];

/// Logo size in terminal cells (see `gfx::Logo`).
pub const LOGO_W: u16 = 60;
pub const LOGO_H: u16 = 8;

/// Where the title draws the logo: centred, one row down. The menu
/// wallpaper keeps it clear, since the logo animates.
pub fn logo_area(area: Rect) -> Rect {
    Rect {
        y: area.y + 1,
        height: LOGO_H.min(area.height.saturating_sub(1)),
        ..centered(area, LOGO_W, LOGO_H)
    }
}

/// Draw the title. `logo` is `gfx::Logo` in the game; tests pass a stand-in.
pub fn render(area: Rect, buf: &mut Buffer, selected: usize, logo: impl Widget, st: &UiStyle) {
    clear(area, buf, st);
    logo.render(logo_area(area), buf);
    // The logo draws its empty pixels in the terminal's own background,
    // which is not the base's black on every terminal: it would show as a
    // box on the screen.
    if let Some(bg) = st.base.bg {
        let logo_cells = logo_area(area).intersection(buf.area);
        for pos in logo_cells.positions() {
            if buf[pos].bg == Color::Reset {
                buf[pos].bg = bg;
            }
        }
    }

    let mut y = 1 + LOGO_H + 1;
    centered_lines(
        row(area, y),
        buf,
        vec![Line::styled(
            "Eat the numbers that fit the rule. Dodge the Snarks!",
            st.accent,
        )],
    );
    y += 2;
    let items: Vec<&str> = MENU.iter().map(|(_, s)| *s).collect();
    let menu = Rect {
        y: area.y + y,
        height: items.len() as u16,
        ..area
    }
    .intersection(area);
    centered_lines(menu, buf, menu_lines(&items, selected, st));

    let hints = hint_line(&[("↑↓", "choose"), ("Enter", "pick"), ("Q", "quit")], st);
    centered_lines(row(area, area.height.saturating_sub(1)), buf, vec![hints]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Theme;
    use crate::ui::snapshot::{assert_snapshot, render as draw};
    use ratatui::widgets::{Block, Borders};

    #[test]
    fn title_menu() {
        let st = UiStyle::new(Theme::Color);
        let logo = Block::new().borders(Borders::ALL).title("logo");
        let text = draw(80, 24, |area, buf| render(area, buf, 0, logo, &st));
        assert!(text.contains("▶  Play"), "{text}");
        for (_, item) in MENU {
            assert!(text.contains(item), "{item}");
        }
        assert_snapshot("title", &text);
    }

    /// The title is one background from edge to edge, the logo's box
    /// included: a cell left to the terminal's own background shows as a
    /// rectangle wherever that is not the base's black.
    #[test]
    fn title_has_no_terminal_default_background() {
        use crate::gfx::Logo;
        use crate::gfx::palette::{ColorDepth, Palette};
        for depth in [
            ColorDepth::TrueColor,
            ColorDepth::Ansi256,
            ColorDepth::Ansi16,
        ] {
            for theme in [Theme::Color, Theme::Green] {
                let palette = Palette::new(depth, theme);
                let st = UiStyle::new(theme);
                for (w, h) in [(100, 32), (80, 24)] {
                    let area = Rect::new(0, 0, w, h);
                    let mut buf = Buffer::empty(area);
                    render(
                        area,
                        &mut buf,
                        0,
                        Logo {
                            palette: &palette,
                            time: 0.0,
                        },
                        &st,
                    );
                    for pos in area.positions() {
                        assert_ne!(
                            buf[pos].bg,
                            Color::Reset,
                            "{depth:?} {theme:?} {w}x{h} at {pos:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn selection_moves() {
        let st = UiStyle::new(Theme::Green);
        let text = draw(80, 24, |area, buf| {
            render(area, buf, 4, ratatui::widgets::Clear, &st)
        });
        assert!(text.contains("▶  Settings"), "{text}");
        assert!(!text.contains("▶  Play"));
    }
}

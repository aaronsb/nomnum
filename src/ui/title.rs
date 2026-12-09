//! Title screen: the logo and the main menu.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::{UiStyle, centered, centered_lines, clear, hint_line, menu_lines, row};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleItem {
    Play,
    HowTo,
    HighScores,
    Settings,
    Quit,
}

pub const MENU: [(TitleItem, &str); 5] = [
    (TitleItem::Play, "Play"),
    (TitleItem::HowTo, "How to play"),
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

    #[test]
    fn selection_moves() {
        let st = UiStyle::new(Theme::Green);
        let text = draw(80, 24, |area, buf| {
            render(area, buf, 3, ratatui::widgets::Clear, &st)
        });
        assert!(text.contains("▶  Settings"), "{text}");
        assert!(!text.contains("▶  Play"));
    }
}

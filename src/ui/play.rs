//! The play screen: status line, rule line, board, message line, and the
//! overlay for the game's phase.
//!
//! `render_play` takes a live `Game`. Everything it draws apart from the
//! board comes from `PlayInfo` and `Overlay`, plain data that tests build
//! by hand, and `render_parts` takes the board as any widget.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget, Wrap};

use super::bigtext::big_lines;
use super::{UiStyle, centered, centered_lines, clear, hint_line, popup};
use crate::game::{Game, Mode, Phase};
use crate::gfx::{BoardLayout, BoardWidget, Logo, Palette, ROWS_ABOVE, ROWS_BELOW};
use crate::ui::title::{LOGO_H, LOGO_W};

/// The numbers the play screen shows.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayInfo {
    pub mode: Mode,
    pub level: u32,
    pub score: u64,
    pub lives: u8,
    pub rule: String,
    pub remaining: usize,
    /// False when muted or no sound device is open.
    pub sound_on: bool,
}

impl PlayInfo {
    pub fn from_game(game: &Game, sound_on: bool) -> PlayInfo {
        PlayInfo {
            mode: game.mode(),
            level: game.level(),
            score: game.score(),
            lives: game.lives(),
            rule: game.rule().title(),
            remaining: game.remaining(),
            sound_on,
        }
    }
}

/// What to draw over the board.
#[derive(Clone, Debug, PartialEq)]
pub enum Overlay {
    None,
    LevelIntro,
    Paused,
    Explaining(String),
    LevelClear,
    Intermission,
    /// `name` is `Some` while the player types a name for the top ten.
    GameOver {
        name: Option<String>,
    },
}

impl Overlay {
    pub fn from_phase(phase: &Phase, name: Option<&str>) -> Overlay {
        match phase {
            Phase::Playing => Overlay::None,
            Phase::LevelIntro => Overlay::LevelIntro,
            Phase::Paused => Overlay::Paused,
            Phase::Explaining(text) => Overlay::Explaining(text.clone()),
            Phase::LevelClear => Overlay::LevelClear,
            Phase::Intermission => Overlay::Intermission,
            Phase::GameOver => Overlay::GameOver {
                name: name.map(str::to_string),
            },
        }
    }
}

/// Where each part of the play screen goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayRects {
    pub status: Rect,
    pub rule: Rect,
    pub board: Rect,
    pub message: Rect,
    pub hints: Rect,
}

/// Lay out the screen: the board is exactly `layout.size()`, centred,
/// with ROWS_ABOVE rows over it and ROWS_BELOW under it.
pub fn play_rects(area: Rect, layout: BoardLayout) -> PlayRects {
    let (w, h) = layout.size();
    let total = ROWS_ABOVE + h + ROWS_BELOW;
    let block = centered(area, w, total);
    let x = block.x;
    let y = block.y;
    let line = |dy: u16| Rect::new(x, y + dy, w, 1).intersection(area);
    PlayRects {
        status: line(0),
        rule: line(1),
        board: Rect::new(x, y + ROWS_ABOVE, w, h).intersection(area),
        message: line(ROWS_ABOVE + h),
        hints: line(ROWS_ABOVE + h + 1),
    }
}

/// Everything the app passes in besides the game.
pub struct PlayCtx<'a> {
    pub layout: BoardLayout,
    pub palette: &'a Palette,
    /// Seconds since launch.
    pub time: f32,
    pub sound_on: bool,
    /// A short note for the message line, e.g. after a resize.
    pub notice: Option<&'a str>,
    /// The name being typed at game over, if the score made the top ten.
    pub name_entry: Option<&'a str>,
    pub style: &'a UiStyle,
}

/// Draw the whole play screen for a live game.
pub fn render_play(area: Rect, buf: &mut Buffer, game: &Game, ctx: &PlayCtx) {
    let info = PlayInfo::from_game(game, ctx.sound_on);
    let overlay = Overlay::from_phase(game.phase(), ctx.name_entry);
    let board = BoardWidget {
        game,
        layout: ctx.layout,
        palette: ctx.palette,
        time: ctx.time,
    };
    let logo = Logo {
        palette: ctx.palette,
        time: ctx.time,
    };
    render_parts(
        area, buf, ctx.layout, &info, &overlay, ctx.notice, board, logo, ctx.style,
    );
}

/// Draw the play screen from its parts. `board` fills the board rect;
/// `logo` is drawn only for the intermission.
#[allow(clippy::too_many_arguments)]
pub fn render_parts(
    area: Rect,
    buf: &mut Buffer,
    layout: BoardLayout,
    info: &PlayInfo,
    overlay: &Overlay,
    notice: Option<&str>,
    board: impl Widget,
    logo: impl Widget,
    st: &UiStyle,
) {
    clear(area, buf, st);
    let rects = play_rects(area, layout);
    render_status(rects.status, buf, info, st);
    centered_lines(
        rects.rule,
        buf,
        vec![Line::styled(info.rule.clone(), st.title)],
    );
    board.render(rects.board, buf);
    render_message(rects.message, buf, info, notice, st);
    let hints = hint_line(
        &[
            ("Arrows", "move"),
            ("Space", "eat"),
            ("P", "pause"),
            ("M", "sound"),
            ("Q", "menu"),
        ],
        st,
    );
    centered_lines(rects.hints, buf, vec![hints]);
    render_overlay(rects.board, buf, info, overlay, logo, st);
}

fn render_status(area: Rect, buf: &mut Buffer, info: &PlayInfo, st: &UiStyle) {
    let left = Line::from(vec![
        Span::styled("Level ", st.dim),
        Span::styled(info.level.to_string(), st.title),
        Span::styled("   Score ", st.dim),
        Span::styled(info.score.to_string(), st.title),
        Span::styled(format!("   {}", info.mode.name()), st.dim),
    ]);
    Paragraph::new(left).render(area, buf);

    let mut right = Vec::new();
    if !info.sound_on {
        right.push(Span::styled("sound off   ", st.dim));
    }
    let hearts = "♥ ".repeat(info.lives as usize);
    right.push(Span::styled(hearts.trim_end().to_string(), st.heart));
    Paragraph::new(Line::from(right).right_aligned()).render(area, buf);
}

fn render_message(
    area: Rect,
    buf: &mut Buffer,
    info: &PlayInfo,
    notice: Option<&str>,
    st: &UiStyle,
) {
    let line = match notice {
        Some(text) => Line::styled(text.to_string(), st.accent),
        None => match info.remaining {
            0 => Line::styled("All done!", st.good),
            1 => Line::styled("1 more to eat!", st.good),
            n => Line::styled(format!("{n} left to eat"), st.text),
        },
    };
    centered_lines(area, buf, vec![line.centered()]);
}

/// Cheerful lines for the intermission, picked by level.
const CHEERS: [&str; 4] = [
    "You're a number-nomming star!",
    "The Snarks can't keep up with you.",
    "Your brain is getting faster and faster!",
    "Nom nom nom. Math is delicious!",
];

fn render_overlay(
    board: Rect,
    buf: &mut Buffer,
    info: &PlayInfo,
    overlay: &Overlay,
    logo: impl Widget,
    st: &UiStyle,
) {
    let press = |what: &'static str| {
        Line::from(vec![
            Span::styled("Press ", st.text),
            Span::styled("Enter", st.accent),
            Span::styled(format!(" {what}"), st.text),
        ])
    };
    match overlay {
        Overlay::None => {}
        Overlay::LevelIntro => {
            let inner = popup(board, buf, 46, 10, info.mode.name(), st);
            let mut lines = big_lines(&format!("LEVEL {}", info.level), st.title);
            lines.push(Line::raw(""));
            lines.push(Line::styled(info.rule.clone(), st.accent));
            lines.push(Line::raw(""));
            lines.push(press("to start"));
            centered_lines(inner, buf, lines);
        }
        Overlay::Paused => {
            let inner = popup(board, buf, 40, 9, "", st);
            let mut lines = big_lines("PAUSED", st.title);
            lines.push(Line::raw(""));
            lines.push(Line::from(vec![
                Span::styled("Press ", st.text),
                Span::styled("P", st.accent),
                Span::styled(" to carry on", st.text),
            ]));
            lines.push(Line::styled("Q = back to the menu", st.dim));
            centered_lines(inner, buf, lines);
        }
        Overlay::Explaining(text) => {
            let w = board.width.min(56);
            let text_w = w.saturating_sub(4).max(1) as usize;
            let text_rows = text.chars().count().div_ceil(text_w).max(1) as u16 + 1;
            let inner = popup(board, buf, w, text_rows + 5, "Oops!", st);
            let lines = vec![
                Line::raw(""),
                Line::styled(text.clone(), st.text),
                Line::raw(""),
                press("to carry on"),
            ];
            Paragraph::new(lines)
                .alignment(ratatui::layout::Alignment::Center)
                .wrap(Wrap { trim: true })
                .render(inner, buf);
        }
        Overlay::LevelClear => {
            let inner = popup(board, buf, 40, 8, "", st);
            let mut lines = big_lines("CLEAR!", st.good);
            lines.push(Line::raw(""));
            lines.push(Line::styled(
                format!("Level {} done. Great nomming!", info.level),
                st.text,
            ));
            centered_lines(inner, buf, lines);
        }
        Overlay::Intermission => {
            clear(board, buf, st);
            let logo_area = Rect {
                y: board.y + 1,
                height: LOGO_H.min(board.height.saturating_sub(1)),
                ..centered(board, LOGO_W, LOGO_H)
            };
            logo.render(logo_area, buf);
            let cheer = CHEERS[(info.level as usize / 3) % CHEERS.len()];
            let lines = vec![
                Line::styled("Snack break!", st.title),
                Line::raw(""),
                Line::styled(cheer, st.good),
                Line::styled(format!("Score so far: {}", info.score), st.text),
                Line::raw(""),
                press("for the next level"),
            ];
            let text_area = Rect {
                y: logo_area.bottom() + 1,
                height: lines.len() as u16,
                ..board
            }
            .intersection(board);
            centered_lines(text_area, buf, lines);
        }
        Overlay::GameOver { name } => {
            let inner = popup(board, buf, 50, 14, "", st);
            let mut lines = big_lines("GAME OVER", st.bad);
            lines.push(Line::raw(""));
            lines.push(Line::styled(
                format!("Score {}  ·  Level {}", info.score, info.level),
                st.title,
            ));
            lines.push(Line::raw(""));
            match name {
                Some(name) => {
                    lines.push(Line::styled(
                        "You made the top 10! Type your name:",
                        st.good,
                    ));
                    lines.push(Line::raw(""));
                    lines.push(Line::styled(
                        format!(" {:<13} ", format!("{name}▏")),
                        st.selected,
                    ));
                    lines.push(Line::raw(""));
                    lines.push(press("to save"));
                }
                None => {
                    lines.push(Line::styled("Good try! Have another go.", st.text));
                    lines.push(Line::raw(""));
                    lines.push(press("to go on"));
                }
            }
            centered_lines(inner, buf, lines);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Theme;
    use crate::ui::bigtext;
    use crate::ui::snapshot::{assert_snapshot, render as draw};
    use ratatui::widgets::{Block, Borders};

    const LAYOUT: BoardLayout = BoardLayout {
        grid_w: 6,
        grid_h: 5,
    };

    fn info() -> PlayInfo {
        PlayInfo {
            mode: Mode::Multiples,
            level: 3,
            score: 1250,
            lives: 3,
            rule: "MULTIPLES OF 7".into(),
            remaining: 6,
            sound_on: true,
        }
    }

    fn frame(w: u16, h: u16, info: &PlayInfo, overlay: &Overlay, notice: Option<&str>) -> String {
        let st = UiStyle::new(Theme::Color);
        draw(w, h, |area, buf| {
            let board = Block::new().borders(Borders::ALL).title("board");
            let logo = Block::new().borders(Borders::ALL).title("logo");
            render_parts(area, buf, LAYOUT, info, overlay, notice, board, logo, &st)
        })
    }

    #[test]
    fn rects_at_minimum_size() {
        let r = play_rects(Rect::new(0, 0, 80, 24), LAYOUT);
        assert_eq!(r.board, Rect::new(10, 2, 60, 20));
        assert_eq!(r.status, Rect::new(10, 0, 60, 1));
        assert_eq!(r.rule, Rect::new(10, 1, 60, 1));
        assert_eq!(r.message, Rect::new(10, 22, 60, 1));
        assert_eq!(r.hints, Rect::new(10, 23, 60, 1));
        // A bigger window keeps the board size and centres it.
        let r = play_rects(Rect::new(0, 0, 100, 30), LAYOUT);
        assert_eq!(r.board, Rect::new(20, 5, 60, 20));
    }

    #[test]
    fn playing_screen() {
        let text = frame(80, 24, &info(), &Overlay::None, None);
        assert!(text.contains("Level 3"), "{text}");
        assert!(text.contains("Score 1250"), "{text}");
        assert!(text.contains("♥ ♥ ♥"), "{text}");
        assert!(text.contains("MULTIPLES OF 7"), "{text}");
        assert!(text.contains("6 left to eat"), "{text}");
        assert!(!text.contains("sound off"));
        assert_snapshot("play", &text);
    }

    #[test]
    fn sound_off_and_notice() {
        let i = PlayInfo {
            sound_on: false,
            ..info()
        };
        let text = frame(80, 24, &i, &Overlay::None, Some("The window got bigger."));
        assert!(text.contains("sound off"), "{text}");
        assert!(text.contains("The window got bigger."), "{text}");
        assert!(!text.contains("left to eat"));
    }

    #[test]
    fn overlays() {
        let i = info();
        let t = frame(80, 24, &i, &Overlay::LevelIntro, None);
        assert!(t.contains("Press Enter to start"), "{t}");
        assert!(t.contains(&bigtext::big("LEVEL 3")[0]), "{t}");
        assert_snapshot("play_intro", &t);

        let t = frame(80, 24, &i, &Overlay::Paused, None);
        assert!(t.contains("Press P to carry on"), "{t}");

        let why = "15 is not a multiple of 4: 4×3 = 12 and 4×4 = 16.";
        let t = frame(80, 24, &i, &Overlay::Explaining(why.into()), None);
        assert!(t.contains("Oops!"), "{t}");
        assert!(t.contains("15 is not a multiple of 4"), "{t}");
        assert_snapshot("play_explaining", &t);

        let t = frame(80, 24, &i, &Overlay::LevelClear, None);
        assert!(t.contains("Level 3 done"), "{t}");

        let t = frame(80, 24, &i, &Overlay::Intermission, None);
        assert!(t.contains("Snack break!"), "{t}");
        assert!(t.contains("logo"), "{t}");

        let t = frame(
            80,
            24,
            &i,
            &Overlay::GameOver {
                name: Some("Robin".into()),
            },
            None,
        );
        assert!(t.contains("You made the top 10!"), "{t}");
        assert!(t.contains("Robin"), "{t}");
        assert_snapshot("play_game_over", &t);

        let t = frame(80, 24, &i, &Overlay::GameOver { name: None }, None);
        assert!(t.contains("Good try!"), "{t}");
    }

    #[test]
    fn overlay_from_phase() {
        assert_eq!(Overlay::from_phase(&Phase::Playing, None), Overlay::None);
        assert_eq!(
            Overlay::from_phase(&Phase::Explaining("x".into()), None),
            Overlay::Explaining("x".into())
        );
        assert_eq!(
            Overlay::from_phase(&Phase::GameOver, Some("Al")),
            Overlay::GameOver {
                name: Some("Al".into())
            }
        );
    }
}

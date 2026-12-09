//! The play screen: status line, rule line, board, message line, and the
//! overlay for the game's phase.
//!
//! `render_play` takes a live `Game`. Everything it draws apart from the
//! board comes from `PlayInfo` and `Overlay`, plain data that tests build
//! by hand, and `render_parts` takes the board as any widget.
//!
//! A Normal board gets a decorative border when the window has room for
//! one ([`border::fits`]): a ring between the board and the lines above
//! and below it, which move apart to make space. At 80×24, and with the
//! Large board, there is none and the layout is as it always was.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget, Wrap};

use super::bigtext::big_lines;
use super::{UiStyle, centered, centered_lines, clear, hint_line, legend, popup, shadow};
use crate::game::{Game, Mode, Phase, Rule};
use crate::gfx::border::{self, BorderWidget, RING_COLS, RING_ROWS};
use crate::gfx::scheme;
use crate::gfx::{BoardLayout, BoardWidget, Logo, Palette, ROWS_ABOVE, ROWS_BELOW};
use crate::ui::title::{LOGO_H, LOGO_W};

/// The numbers the play screen shows.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayInfo {
    pub mode: Mode,
    pub level: u32,
    pub score: u64,
    pub lives: u8,
    /// The rules on the board, which the rule line lists with their
    /// badges: one, or on a Mixed board each kind its cells wear.
    pub rules: Vec<Rule>,
    pub remaining: usize,
    /// What the status line says about sound, e.g. "music off". `None`
    /// when everything is on.
    pub sound_note: Option<&'static str>,
}

impl PlayInfo {
    pub fn from_game(game: &Game, sound_note: Option<&'static str>) -> PlayInfo {
        PlayInfo {
            mode: game.mode(),
            level: game.level(),
            score: game.score(),
            lives: game.lives(),
            rules: game.rules().to_vec(),
            remaining: game.remaining(),
            sound_note,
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
    /// The border's outer rect, a ring round the board, when it has one.
    pub frame: Option<Rect>,
}

/// Lay out the screen: the board is exactly `layout.size()`, centred,
/// with ROWS_ABOVE rows over it and ROWS_BELOW under it. With `border`
/// (a Normal board) and room for one, a border's ring goes round the
/// board, between it and those rows, which then span the border's width.
pub fn play_rects(area: Rect, layout: BoardLayout, border: bool) -> PlayRects {
    let (w, h) = layout.size();
    let framed = border && border::fits(area, w, h);
    let (ring_w, ring_h) = if framed {
        (RING_COLS, RING_ROWS)
    } else {
        (0, 0)
    };
    let (outer_w, outer_h) = (w + 2 * ring_w, h + 2 * ring_h);
    let block = centered(area, outer_w, ROWS_ABOVE + outer_h + ROWS_BELOW);
    let (x, y) = (block.x, block.y);
    let line = |dy: u16| Rect::new(x, y + dy, outer_w, 1).intersection(area);
    let frame = Rect::new(x, y + ROWS_ABOVE, outer_w, outer_h);
    PlayRects {
        status: line(0),
        rule: line(1),
        board: Rect::new(x + ring_w, y + ROWS_ABOVE + ring_h, w, h).intersection(area),
        message: line(ROWS_ABOVE + outer_h),
        hints: line(ROWS_ABOVE + outer_h + 1),
        frame: framed.then_some(frame),
    }
}

/// Everything the app passes in besides the game.
pub struct PlayCtx<'a> {
    pub layout: BoardLayout,
    pub palette: &'a Palette,
    /// Seconds since launch.
    pub time: f32,
    /// The "Smooth edges" setting.
    pub smooth: bool,
    /// The game's seed, which picks each level's border motif, when the
    /// board may have a border (the Normal board size); `None` for none.
    pub border_seed: Option<u64>,
    pub sound_note: Option<&'static str>,
    /// A short note for the message line, e.g. after a resize.
    pub notice: Option<&'a str>,
    /// The name being typed at game over, if the score made the top ten.
    pub name_entry: Option<&'a str>,
    pub style: &'a UiStyle,
}

/// Draw the whole play screen for a live game.
pub fn render_play(area: Rect, buf: &mut Buffer, game: &Game, ctx: &PlayCtx) {
    let info = PlayInfo::from_game(game, ctx.sound_note);
    let overlay = Overlay::from_phase(game.phase(), ctx.name_entry);
    let board = BoardWidget {
        game,
        layout: ctx.layout,
        palette: ctx.palette,
        time: ctx.time,
        smooth: ctx.smooth,
    };
    let logo = Logo {
        palette: ctx.palette,
        time: ctx.time,
    };
    let frame = ctx.border_seed.map(|seed| BorderWidget {
        motif: border::motif_for(seed, info.level),
        palette: ctx.palette.with_scheme(scheme::for_level(info.level)),
        smooth: ctx.smooth,
    });
    let parts = Parts {
        layout: ctx.layout,
        palette: ctx.palette,
        info: &info,
        overlay: &overlay,
        notice: ctx.notice,
        style: ctx.style,
    };
    render_parts(area, buf, &parts, board, frame, logo);
}

/// The plain data of the play screen.
pub struct Parts<'a> {
    pub layout: BoardLayout,
    /// The board's palette, which colours the badges in the rule line.
    pub palette: &'a Palette,
    pub info: &'a PlayInfo,
    pub overlay: &'a Overlay,
    pub notice: Option<&'a str>,
    pub style: &'a UiStyle,
}

/// Draw the play screen from its parts. `board` fills the board rect;
/// `frame` is the border, drawn round it when there is room (`None`: no
/// border); `logo` is drawn only for the intermission.
pub fn render_parts(
    area: Rect,
    buf: &mut Buffer,
    parts: &Parts,
    board: impl Widget,
    frame: Option<BorderWidget>,
    logo: impl Widget,
) {
    let Parts {
        layout,
        palette,
        info,
        overlay,
        notice,
        style: st,
    } = *parts;
    clear(area, buf, st);
    // One dark surface under everything, so the shadows have something
    // to darken; the border's clear pixels and the text rows inherit it.
    buf.set_style(area, Style::new().bg(palette.backdrop()));
    let rects = play_rects(area, layout, frame.is_some());
    if let (Some(outer), Some(frame)) = (rects.frame, frame) {
        frame.render(outer, buf);
    }
    render_status(rects.status, buf, info, st);
    let rule_line = legend::line(&info.rules, rects.rule.width.into(), palette, st);
    centered_lines(rects.rule, buf, vec![rule_line]);
    // The board's shadow falls on the border's gap, or on plain screen,
    // but never on a line of text: those rows are kept clear, so at 80x24
    // (no border) the strip under the board, which is the message line,
    // is dropped and only the one beside it remains.
    let text_rows = [rects.status, rects.rule, rects.message, rects.hints]
        .map(|r| Rect::new(area.x, r.y, area.width, r.height));
    shadow::cast_shadow_except(buf, rects.board, &text_rows);
    board.render(rects.board, buf);
    render_message(rects.message, buf, info, notice, st);
    let hints = hint_line(
        &[
            ("Arrows", "move"),
            ("Space", "eat"),
            ("X", "cross out"),
            ("P", "pause"),
            ("M/N", "sound"),
            ("Q", "menu"),
        ],
        st,
    );
    // The hints are wider than the board, so they use the full width.
    let hints_area = Rect {
        x: area.x,
        width: area.width,
        ..rects.hints
    };
    centered_lines(hints_area, buf, vec![hints]);
    render_overlay(rects.board, buf, info, overlay, logo, palette, st);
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
    if let Some(note) = info.sound_note {
        right.push(Span::styled(format!("{note}   "), st.dim));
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
    palette: &Palette,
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
            // One line for each rule on the board, under its badge.
            let rules = legend::lines(&info.rules, palette, st);
            let h = 9 + rules.len() as u16;
            let inner = popup(board, buf, 46, h, info.mode.name(), st);
            let mut lines = big_lines(&format!("LEVEL {}", info.level), st.title);
            lines.push(Line::raw(""));
            lines.extend(rules);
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
            rules: vec![Rule::MultiplesOf(7)],
            remaining: 6,
            sound_note: None,
        }
    }

    fn frame(w: u16, h: u16, info: &PlayInfo, overlay: &Overlay, notice: Option<&str>) -> String {
        let st = UiStyle::new(Theme::Color);
        draw(w, h, |area, buf| {
            let board = Block::new().borders(Borders::ALL).title("board");
            let logo = Block::new().borders(Borders::ALL).title("logo");
            let palette = Palette::new(crate::gfx::ColorDepth::TrueColor, Theme::Color);
            let parts = Parts {
                layout: LAYOUT,
                palette: &palette,
                info,
                overlay,
                notice,
                style: &st,
            };
            render_parts(area, buf, &parts, board, None, logo)
        })
    }

    #[test]
    fn rects_at_minimum_size() {
        let r = play_rects(Rect::new(0, 0, 80, 24), LAYOUT, true);
        assert_eq!(r.board, Rect::new(10, 2, 60, 20));
        assert_eq!(r.frame, None);
        assert_eq!(r.status, Rect::new(10, 0, 60, 1));
        assert_eq!(r.rule, Rect::new(10, 1, 60, 1));
        assert_eq!(r.message, Rect::new(10, 22, 60, 1));
        assert_eq!(r.hints, Rect::new(10, 23, 60, 1));
        // A bigger window keeps the board size and centres it.
        let r = play_rects(Rect::new(0, 0, 100, 30), LAYOUT, false);
        assert_eq!(r.board, Rect::new(20, 5, 60, 20));
    }

    /// The real board, from a seeded game: the rule line and every cell's
    /// label land on screen, each in its own grid cell's label row.
    #[test]
    fn live_game_board() {
        use crate::game::{Action, GameConfig, Pos};
        use crate::gfx::{ColorDepth, Palette};
        let mut game = Game::new(GameConfig {
            mode: Mode::Equals,
            start_level: 4,
            seed: 7,
            grid_w: LAYOUT.grid_w,
            grid_h: LAYOUT.grid_h,
            tuning: nomnum_tuning::Tuning::default(),
            hints: true,
            difficulty: crate::game::Challenge::Normal,
        });
        game.handle(Action::Continue); // past the level intro
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let st = UiStyle::new(Theme::Color);
        let ctx = PlayCtx {
            layout: LAYOUT,
            palette: &palette,
            time: 0.0,
            smooth: true,
            border_seed: None,
            sound_note: None,
            notice: None,
            name_entry: None,
            style: &st,
        };
        let text = draw(80, 24, |area, buf| render_play(area, buf, &game, &ctx));
        let rows: Vec<&str> = text.lines().collect();
        assert!(rows[1].contains(&game.rules()[0].title()), "{text}");
        let board = play_rects(Rect::new(0, 0, 80, 24), LAYOUT, true).board;
        for y in 0..LAYOUT.grid_h {
            // The snapshot text drops trailing spaces; pad back to 80.
            let mut row: Vec<char> = rows[(board.y + y * 4 + 3) as usize].chars().collect();
            row.resize(80, ' ');
            for x in 0..LAYOUT.grid_w {
                let label = &game
                    .cell(Pos {
                        x: x as i32,
                        y: y as i32,
                    })
                    .unwrap()
                    .label;
                let left = (board.x + x * 10) as usize;
                let cell: String = row[left..left + 10].iter().collect();
                assert!(
                    cell.contains(label.as_str()),
                    "cell {x},{y} {label:?} not in {cell:?}\n{text}"
                );
            }
        }
    }

    /// A new level's board colours land with its intro: behind "Level N"
    /// the board is already in level N's scheme, and level 1 is scheme 0.
    #[test]
    fn level_intro_shows_the_new_board_colours() {
        use crate::game::GameConfig;
        use crate::gfx::scene::BOARD;
        use crate::gfx::{ColorDepth, scheme};
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let st = UiStyle::new(Theme::Color);
        let ctx = PlayCtx {
            layout: LAYOUT,
            palette: &palette,
            time: 0.0,
            smooth: true,
            border_seed: None,
            sound_note: None,
            notice: None,
            name_entry: None,
            style: &st,
        };
        let area = Rect::new(0, 0, 80, 24);
        let board = play_rects(area, LAYOUT, true).board;
        let mut seen = Vec::new();
        for level in [1, 2, 3] {
            let game = Game::new(GameConfig {
                mode: Mode::Equals,
                start_level: level,
                seed: 7,
                grid_w: LAYOUT.grid_w,
                grid_h: LAYOUT.grid_h,
                tuning: nomnum_tuning::Tuning::default(),
                hints: false,
                difficulty: crate::game::Challenge::Normal,
            });
            assert_eq!(game.phase(), &Phase::LevelIntro);
            let mut buf = Buffer::empty(area);
            render_play(area, &mut buf, &game, &ctx);
            let want = palette.with_scheme(scheme::for_level(level)).color(BOARD);
            // The board's top-left corner, outside the intro's box.
            assert_eq!(buf[(board.x, board.y)].bg, want, "level {level}");
            seen.push(want);
        }
        assert_eq!(seen[0], palette.color(BOARD), "level 1 is the deep blue");
        assert!(seen[0] != seen[1] && seen[1] != seen[2], "{seen:?}");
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
            sound_note: Some("sound off"),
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

    const NORMAL: nomnum_tuning::Grid = nomnum_tuning::Grid { w: 6, h: 5 };

    /// A Normal board gets a border from 88×30 up, and never below, nor
    /// a board that may not have one, nor a Large board at any size.
    #[test]
    fn no_border_below_the_room_threshold() {
        let frame = |w, h, border| play_rects(Rect::new(0, 0, w, h), LAYOUT, border).frame;
        for (w, h) in [(80, 24), (87, 30), (88, 29), (87, 60), (200, 29)] {
            assert_eq!(frame(w, h, true), None, "{w}×{h}");
        }
        for (w, h) in [(88, 30), (100, 32), (200, 60)] {
            assert!(frame(w, h, true).is_some(), "{w}×{h}");
            assert_eq!(frame(w, h, false), None, "{w}×{h}");
        }
        for w in 80..=250 {
            for h in 24..=80 {
                let large = BoardLayout::for_setting(crate::gfx::BoardSize::Large, NORMAL, w, h);
                let large = large.unwrap();
                let r = play_rects(Rect::new(0, 0, w, h), large, true);
                assert_eq!(r.frame, None, "Large at {w}×{h}");
            }
        }
    }

    /// Wherever a border fits, it rings the board a gap away, inside the
    /// screen, and clear of the status, rule, message and key lines.
    #[test]
    fn border_never_overlaps_the_board_or_the_hud() {
        for w in 88..=200 {
            for h in (30..=70).step_by(3) {
                let area = Rect::new(0, 0, w, h);
                let r = play_rects(area, LAYOUT, true);
                let frame = r.frame.unwrap();
                let what = format!("{w}×{h}: {r:?}");
                assert_eq!(area.intersection(frame), frame, "{what}");
                assert_eq!(frame, border::frame_around(r.board), "{what}");
                assert_eq!((r.board.width, r.board.height), LAYOUT.size(), "{what}");
                for line in [r.status, r.rule, r.message, r.hints] {
                    assert!(!line.intersects(frame), "{what}");
                    assert_eq!(line.height, 1, "{what}");
                }
                assert!(r.rule.bottom() <= frame.top() && r.message.top() >= frame.bottom());
            }
        }
    }

    /// The border drawn on the play screen changes only its strips: the
    /// board, the gap and every line of text are as they are without it.
    #[test]
    fn the_border_leaves_the_board_and_the_hud_alone() {
        use crate::gfx::{ColorDepth, Palette};
        let st = UiStyle::new(Theme::Color);
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let area = Rect::new(0, 0, 100, 32);
        let r = play_rects(area, LAYOUT, true);
        let outer = r.frame.unwrap();
        let inner = Rect::new(
            outer.x + border::STRIP_COLS,
            outer.y + border::STRIP_ROWS,
            outer.width - 2 * border::STRIP_COLS,
            outer.height - 2 * border::STRIP_ROWS,
        );
        for motif in 0..border::MOTIFS.len() {
            let draw = |frame: Option<BorderWidget>| {
                let mut buf = Buffer::empty(area);
                let parts = Parts {
                    layout: LAYOUT,
                    palette: &palette,
                    info: &info(),
                    overlay: &Overlay::None,
                    notice: None,
                    style: &st,
                };
                let board = Block::new().borders(Borders::ALL).title("board");
                let logo = Block::new();
                render_parts(area, &mut buf, &parts, board, frame, logo);
                buf
            };
            // The same layout with no art: a motif that does not exist.
            let plain = draw(Some(BorderWidget {
                motif: usize::MAX,
                palette,
                smooth: true,
            }));
            let framed = draw(Some(BorderWidget {
                motif,
                palette,
                smooth: true,
            }));
            for y in 0..area.height {
                for x in 0..area.width {
                    let p = (x, y).into();
                    if outer.contains(p) && !inner.contains(p) {
                        continue;
                    }
                    assert_eq!(framed[(x, y)], plain[(x, y)], "motif {motif} at ({x}, {y})");
                    if inner.contains(p) && !r.board.contains(p) {
                        assert_eq!(framed[(x, y)].symbol(), " ", "gap at ({x}, {y})");
                    }
                }
            }
        }
    }

    /// At 80×24 a game that may have a border draws exactly what it drew
    /// before borders existed.
    #[test]
    fn eighty_by_twenty_four_has_no_border() {
        use crate::game::GameConfig;
        use crate::gfx::{ColorDepth, Palette};
        let game = Game::new(GameConfig {
            mode: Mode::Equals,
            start_level: 2,
            seed: 7,
            grid_w: LAYOUT.grid_w,
            grid_h: LAYOUT.grid_h,
            tuning: nomnum_tuning::Tuning::default(),
            hints: true,
            difficulty: crate::game::Challenge::Normal,
        });
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let st = UiStyle::new(Theme::Color);
        let draw = |w, h, border_seed| {
            let ctx = PlayCtx {
                layout: LAYOUT,
                palette: &palette,
                time: 0.0,
                smooth: true,
                border_seed,
                sound_note: None,
                notice: None,
                name_entry: None,
                style: &st,
            };
            let area = Rect::new(0, 0, w, h);
            let mut buf = Buffer::empty(area);
            render_play(area, &mut buf, &game, &ctx);
            buf
        };
        assert_eq!(draw(80, 24, Some(7)), draw(80, 24, None));
        assert_eq!(draw(87, 40, Some(7)), draw(87, 40, None));
        assert_ne!(draw(88, 30, Some(7)), draw(88, 30, None));
    }

    #[test]
    fn bordered_playing_screen() {
        use crate::gfx::{ColorDepth, Palette};
        let st = UiStyle::new(Theme::Color);
        let pipes = border::MOTIFS
            .iter()
            .position(|m| m.name == "pipes")
            .unwrap();
        let text = draw(100, 32, |area, buf| {
            let board = Block::new().borders(Borders::ALL).title("board");
            let frame = BorderWidget {
                motif: pipes,
                palette: Palette::new(ColorDepth::TrueColor, Theme::Color),
                smooth: true,
            };
            let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
            let parts = Parts {
                layout: LAYOUT,
                palette: &palette,
                info: &info(),
                overlay: &Overlay::None,
                notice: None,
                style: &st,
            };
            render_parts(area, buf, &parts, board, Some(frame), Block::new())
        });
        assert!(text.contains("Level 3"), "{text}");
        assert!(text.contains("6 left to eat"), "{text}");
        assert_snapshot("play_bordered", &text);
    }

    /// Draw the play screen into a buffer, the board a solid blue block,
    /// with a border when `framed`. Returns the buffer and the rects.
    fn shadow_screen(w: u16, h: u16, framed: bool) -> (Buffer, PlayRects) {
        depth_screen(w, h, framed, crate::gfx::ColorDepth::TrueColor)
    }

    fn depth_screen(
        w: u16,
        h: u16,
        framed: bool,
        depth: crate::gfx::ColorDepth,
    ) -> (Buffer, PlayRects) {
        use crate::gfx::Palette;
        use ratatui::style::Color;
        struct Solid;
        impl Widget for Solid {
            fn render(self, area: Rect, buf: &mut Buffer) {
                buf.set_style(area, Style::new().fg(Color::Blue).bg(Color::Blue));
            }
        }
        let st = UiStyle::new(Theme::Color);
        let palette = Palette::new(depth, Theme::Color);
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        let frame = framed.then(|| BorderWidget {
            motif: 0,
            palette: Palette::new(depth, Theme::Color),
            smooth: true,
        });
        let parts = Parts {
            layout: LAYOUT,
            palette: &palette,
            info: &info(),
            overlay: &Overlay::None,
            notice: None,
            style: &st,
        };
        let rects = play_rects(area, LAYOUT, framed);
        render_parts(area, &mut buf, &parts, Solid, frame, Block::new());
        (buf, rects)
    }

    fn shadowed(buf: &Buffer, x: u16, y: u16) -> bool {
        buf[(x, y)].fg == ratatui::style::Color::DarkGray
    }

    /// Without a border the board's shadow is the strip to its right, on
    /// plain screen; the strip under it is the message line, left alone.
    #[test]
    fn board_shadow_without_border_spares_the_text() {
        let (buf, r) = shadow_screen(80, 24, false);
        let b = r.board;
        assert!(r.frame.is_none());
        for y in b.y + 1..b.bottom() {
            for x in b.right()..b.right() + 2 {
                assert!(shadowed(&buf, x, y), "({x},{y})");
            }
        }
        // Not above the first row, nor past the two columns.
        assert!(!shadowed(&buf, b.right(), b.y));
        assert!(!shadowed(&buf, b.right() + 2, b.y + 1));
        // No text line is touched anywhere.
        for line in [r.status, r.rule, r.message, r.hints] {
            for x in 0..80 {
                assert!(!shadowed(&buf, x, line.y), "({x},{})", line.y);
            }
        }
    }

    /// With a border the shadow is cast onto its gap, below and beside the
    /// board, and stops there.
    #[test]
    fn board_shadow_falls_on_the_border_gap() {
        let (buf, r) = shadow_screen(100, 32, true);
        let b = r.board;
        assert!(r.frame.is_some());
        for x in b.x + 2..b.right() + 2 {
            assert!(shadowed(&buf, x, b.bottom()), "below ({x})");
        }
        for y in b.y + 1..b.bottom() {
            for x in b.right()..b.right() + 2 {
                assert!(shadowed(&buf, x, y), "beside ({x},{y})");
            }
        }
        // The two columns left of the shadow's start stay lit.
        assert!(!shadowed(&buf, b.x, b.bottom()));
        for line in [r.status, r.rule, r.message, r.hints] {
            for x in 0..100 {
                assert!(!shadowed(&buf, x, line.y), "({x},{})", line.y);
            }
        }
    }

    /// The shadow is cast before the board, so the board's own cells keep
    /// their colours.
    #[test]
    fn board_is_drawn_over_its_shadow() {
        use ratatui::style::Color;
        for (w, h, framed) in [(80, 24, false), (100, 32, true)] {
            let (buf, r) = shadow_screen(w, h, framed);
            for y in r.board.y..r.board.bottom() {
                for x in r.board.x..r.board.right() {
                    let c = &buf[(x, y)];
                    assert_eq!((c.fg, c.bg), (Color::Blue, Color::Blue), "({x},{y})");
                }
            }
        }
    }

    fn rgb_sum(c: ratatui::style::Color) -> u32 {
        use crate::gfx::palette::xterm_rgb;
        use ratatui::style::Color;
        let [r, g, b] = match c {
            Color::Rgb(r, g, b) => [r, g, b],
            Color::Indexed(n) => xterm_rgb(n),
            other => panic!("not a rgb or indexed colour: {other:?}"),
        };
        r as u32 + g as u32 + b as u32
    }

    /// The whole play screen sits on the backdrop: every text row cell, and
    /// every blank cell off the board, which is not border art or a sprite.
    #[test]
    fn play_screen_sits_on_the_backdrop() {
        use crate::gfx::{ColorDepth, Palette};
        use ratatui::style::Color;
        let backdrop = Palette::new(ColorDepth::TrueColor, Theme::Color).backdrop();
        assert_ne!(backdrop, Color::Black);
        for (w, h, framed) in [(80, 24, false), (100, 32, true)] {
            let (buf, r) = shadow_screen(w, h, framed);
            for line in [r.status, r.rule, r.message, r.hints] {
                for x in 0..w {
                    assert_eq!(buf[(x, line.y)].bg, backdrop, "({x},{})", line.y);
                }
            }
            for y in 0..h {
                for x in 0..w {
                    let c = &buf[(x, y)];
                    if r.board.contains((x, y).into()) || c.symbol() != " " {
                        continue;
                    }
                    let old = matches!(c.bg, Color::Reset | Color::Black | Color::Rgb(0, 0, 0));
                    assert!(!old, "({x},{y}) {:?}", c.bg);
                }
            }
        }
    }

    /// The board's shadow reads: darker than the backdrop it falls on.
    #[test]
    fn board_shadow_is_darker_than_the_backdrop() {
        use crate::gfx::{ColorDepth, Palette};
        for depth in [ColorDepth::TrueColor, ColorDepth::Ansi256] {
            let backdrop = rgb_sum(Palette::new(depth, Theme::Color).backdrop());
            let (buf, r) = depth_screen(100, 32, true, depth);
            let b = r.board;
            let lit = rgb_sum(buf[(b.x, b.bottom())].bg);
            let shade = rgb_sum(buf[(b.right(), b.y + 1)].bg);
            assert_eq!(lit, backdrop, "{depth:?}");
            assert!(shade < backdrop, "{depth:?}: {shade} vs {backdrop}");
        }
    }
}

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
use crate::game::{Effects, Game, GateBoxView, MarkBonus, Mode, Phase, Rule};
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
    /// Freeze, Peek and Shield, which the message line shows while they
    /// last.
    pub effects: Effects,
    /// Seconds left in the bonus dash, which the rule line counts down.
    pub dash_left: Option<f32>,
    /// The marks bonus: the status line shows the multiplier and the
    /// honest count while the player has a cross of their own on the
    /// board, and the level-clear box what it found and earned.
    pub marks: MarkBonus,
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
            effects: game.effects(),
            dash_left: game.dash_left(),
            marks: game.mark_bonus(),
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
    /// The gate box: its problem and the answer showing.
    Gate(GateBoxView),
    LevelClear,
    Intermission,
    /// `name` is `Some` while the player types a name for the top ten.
    GameOver {
        name: Option<String>,
    },
}

impl Overlay {
    /// The overlay for `game`'s phase: [`Overlay::from_phase`], and the
    /// gate box with what it shows.
    pub fn from_game(game: &Game, name: Option<&str>) -> Overlay {
        match game.gate_box() {
            Some(gate) if *game.phase() == Phase::Gate => Overlay::Gate(gate),
            _ => Overlay::from_phase(game.phase(), name),
        }
    }

    /// The overlay for a phase that needs nothing more than its own data;
    /// the gate box needs the game ([`Overlay::from_game`]), so here it is
    /// none.
    pub fn from_phase(phase: &Phase, name: Option<&str>) -> Overlay {
        match phase {
            Phase::Playing | Phase::BonusDash | Phase::Gate => Overlay::None,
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
    let overlay = Overlay::from_game(game, ctx.name_entry);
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
    // In the bonus dash the board is cleared, so the rule line counts the
    // dash down instead.
    let rule_line = match info.dash_left {
        Some(secs) => Line::styled(
            format!(
                "BONUS DASH! {} s to grab the power-ups!",
                secs.ceil() as u32
            ),
            st.title,
        ),
        None => legend::line(&info.rules, rects.rule.width.into(), palette, st),
    };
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
    let hints = footer(info, overlay, st);
    // The hints are wider than the board, so they use the full width.
    let hints_area = Rect {
        x: area.x,
        width: area.width,
        ..rects.hints
    };
    centered_lines(hints_area, buf, vec![hints]);
    render_overlay(rects.board, buf, info, overlay, logo, palette, st);
}

/// The key hints under the board for what the game is doing: while
/// playing, every key; in the gate box, the two that work there; in the
/// bonus dash, moving and the point of it, since eating, crossing out and
/// pausing do nothing then.
fn footer<'a>(info: &PlayInfo, overlay: &Overlay, st: &UiStyle) -> Line<'a> {
    if matches!(overlay, Overlay::Gate(_)) {
        return hint_line(&[("Enter", "take it"), ("Esc", "back off")], st);
    }
    if info.dash_left.is_some() {
        let mut spans = hint_line(&[("Arrows", "move")], st).spans;
        spans.push(Span::styled("  ·  ", st.dim));
        spans.push(Span::styled("grab the power-ups!", st.dim));
        return Line::from(spans).centered();
    }
    hint_line(
        &[
            ("Arrows", "move"),
            ("Space", "eat"),
            ("X", "cross out"),
            ("P", "pause"),
            ("M/N", "sound"),
            ("Q", "menu"),
        ],
        st,
    )
}

/// The cross the status line counts the player's marks with. U+2717
/// BALLOT X is one column wide, East Asian Width neutral and not in
/// Unicode's `Emoji` set, so no terminal draws it as a colour emoji.
pub const MARK_GLYPH: char = '✗';

/// A multiplier in hundredths as the player reads it: `×1.3`, `×2.0`,
/// and two decimals only when a tuning's step needs them (`×1.25`).
pub fn multiplier_text(percent: u64) -> String {
    let (whole, frac) = (percent / 100, percent % 100);
    if frac % 10 == 0 {
        format!("×{whole}.{}", frac / 10)
    } else {
        format!("×{whole}.{frac:02}")
    }
}

/// The marks bonus beside the score, `×1.3 (3 ✗)`: the multiplier and
/// how many of the player's crosses are on wrong numbers. It shows while
/// the player has a cross of their own on the board, so five crosses
/// over `(3 ✗)` tell them two are on right answers; with none it is
/// not there at all.
fn bonus_spans(marks: &MarkBonus, st: &UiStyle) -> Vec<Span<'static>> {
    if marks.marks == 0 {
        return Vec::new();
    }
    vec![
        Span::styled(format!("  {}", multiplier_text(marks.percent)), st.good),
        Span::styled(format!(" ({} {MARK_GLYPH})", marks.wrong), st.dim),
    ]
}

fn render_status(area: Rect, buf: &mut Buffer, info: &PlayInfo, st: &UiStyle) {
    let mut left = vec![
        Span::styled("Level ", st.dim),
        Span::styled(info.level.to_string(), st.title),
        Span::styled("   Score ", st.dim),
        Span::styled(info.score.to_string(), st.title),
    ];
    let bonus = bonus_spans(&info.marks, st);
    let mut mode = Some(Span::styled(format!("   {}", info.mode.name()), st.dim));
    let mut note = info
        .sound_note
        .map(|note| Span::styled(format!("{note}   "), st.dim));
    let hearts = Span::styled(
        "♥ ".repeat(info.lives as usize).trim_end().to_string(),
        st.heart,
    );

    // The marks bonus takes room the line may not have: the mode's name
    // gives way first, since the rule line under it names the rule, and
    // then the sound note. Level, score, bonus and hearts always stay.
    if !bonus.is_empty() {
        let spans = |opt: &Option<Span>| opt.as_ref().map_or(0, Span::width);
        let fixed: usize =
            left.iter().chain(&bonus).map(Span::width).sum::<usize>() + hearts.width() + 2;
        let room = usize::from(area.width);
        if fixed + spans(&mode) + spans(&note) > room {
            mode = None;
        }
        if fixed + spans(&note) > room {
            note = None;
        }
    }
    left.extend(bonus);
    left.extend(mode);
    Paragraph::new(Line::from(left)).render(area, buf);
    let right: Vec<Span> = note.into_iter().chain([hearts]).collect();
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
        None => {
            let mut spans = vec![match (info.dash_left, info.remaining) {
                (Some(_), _) => Span::styled("The walls are down!", st.good),
                (None, 0) => Span::styled("All done!", st.good),
                (None, 1) => Span::styled("1 more to eat!", st.good),
                (None, n) => Span::styled(format!("{n} left to eat"), st.text),
            }];
            spans.extend(gate::effect_spans(&info.effects, st));
            Line::from(spans)
        }
    };
    centered_lines(area, buf, vec![line.centered()]);
}

/// The level-clear box's lines on the marks bonus: how many wrong
/// numbers the player had crossed out when the level cleared, and the
/// points the multiplier added over the level. None for a level played
/// without it.
fn marks_lines(marks: &MarkBonus, st: &UiStyle) -> Vec<Line<'static>> {
    if marks.found == 0 && marks.points == 0 {
        return Vec::new();
    }
    let answers = if marks.found == 1 {
        "answer"
    } else {
        "answers"
    };
    vec![
        Line::from(vec![
            Span::styled("Marks bonus: ", st.title),
            Span::styled(format!("{} wrong {answers} found", marks.found), st.text),
        ]),
        Line::styled(
            format!("+{} points from the multiplier", marks.points),
            st.good,
        ),
    ]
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
        Overlay::Gate(gate) => gate::render_gate_box(board, buf, gate, st),
        Overlay::LevelClear => {
            let mut lines = big_lines("CLEAR!", st.good);
            lines.push(Line::raw(""));
            lines.push(Line::styled(
                format!("Level {} done. Great nomming!", info.level),
                st.text,
            ));
            lines.extend(marks_lines(&info.marks, st));
            let inner = popup(board, buf, 40, 3 + lines.len() as u16, "", st);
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

    pub(super) fn info() -> PlayInfo {
        PlayInfo {
            mode: Mode::Multiples,
            level: 3,
            score: 1250,
            lives: 3,
            rules: vec![Rule::MultiplesOf(7)],
            remaining: 6,
            sound_note: None,
            effects: Effects::default(),
            dash_left: None,
            marks: MarkBonus::default(),
        }
    }

    pub(super) fn frame(
        w: u16,
        h: u16,
        info: &PlayInfo,
        overlay: &Overlay,
        notice: Option<&str>,
    ) -> String {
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

    /// An operation mode's rule line, and its level intro, show its badge
    /// and the rule naming its operation; the board's labels use that
    /// operation. The Addition game's play screen is a snapshot.
    #[test]
    fn live_operation_games() {
        use crate::game::{Action, GameConfig};
        use crate::gfx::{ColorDepth, Palette};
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
        for (mode, verb) in [
            (Mode::Addition, "ADD TO MAKE"),
            (Mode::Subtraction, "TAKE AWAY TO MAKE"),
            (Mode::Multiplication, "MULTIPLY TO MAKE"),
            (Mode::Division, "DIVIDE TO MAKE"),
        ] {
            let mut game = Game::new(GameConfig {
                mode,
                start_level: 3,
                seed: 7,
                grid_w: LAYOUT.grid_w,
                grid_h: LAYOUT.grid_h,
                tuning: nomnum_tuning::Tuning::default(),
                hints: true,
                difficulty: crate::game::Challenge::Normal,
            });
            let rule = game.rules()[0];
            let line = format!("{} {}", rule.badge(), rule.title());
            assert!(rule.title().starts_with(verb), "{line}");
            let intro = draw(80, 24, |area, buf| render_play(area, buf, &game, &ctx));
            // In the intro's box, below the rule line, which shows it too.
            let boxed = intro.lines().skip(2).any(|r| r.contains(&line));
            assert!(boxed, "{mode:?} intro\n{intro}");
            game.handle(Action::Continue);
            let text = draw(80, 24, |area, buf| render_play(area, buf, &game, &ctx));
            let rows: Vec<&str> = text.lines().collect();
            assert!(rows[1].contains(&line), "{mode:?}\n{text}");
            if mode == Mode::Addition {
                assert_snapshot("play_addition", &text);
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

    /// The status line of `info` drawn at `w`×`h`, with a border when the
    /// window has room for one.
    fn status_row(w: u16, h: u16, info: &PlayInfo) -> String {
        use crate::gfx::{ColorDepth, Palette};
        let st = UiStyle::new(Theme::Color);
        let text = draw(w, h, |area, buf| {
            let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
            let frame = BorderWidget {
                motif: 0,
                palette,
                smooth: true,
            };
            let parts = Parts {
                layout: LAYOUT,
                palette: &palette,
                info,
                overlay: &Overlay::None,
                notice: None,
                style: &st,
            };
            render_parts(area, buf, &parts, Block::new(), Some(frame), Block::new())
        });
        text.lines()
            .find(|l| l.contains("Level "))
            .expect("a status line")
            .to_string()
    }

    /// The multiplier and the honest count sit beside the score while the
    /// player has a cross of their own on the board, and not otherwise:
    /// five crosses over `(3 ✗)` say two are on right answers, and
    /// crosses all on right answers show `(0 ✗)`.
    #[test]
    fn the_marks_bonus_sits_beside_the_score() {
        let marks = |marks, wrong, percent| PlayInfo {
            marks: MarkBonus {
                marks,
                wrong,
                percent,
                ..MarkBonus::default()
            },
            ..info()
        };
        let row = status_row(80, 24, &info());
        assert!(!row.contains(MARK_GLYPH), "{row}");
        assert!(row.contains("Score 1250   Multiples"), "{row}");

        let row = status_row(80, 24, &marks(5, 3, 130));
        assert!(row.contains("Score 1250  ×1.3 (3 ✗)   Multiples"), "{row}");
        assert!(row.trim_end().ends_with("♥ ♥ ♥"), "{row}");
        let row = status_row(80, 24, &marks(2, 0, 100));
        assert!(row.contains("Score 1250  ×1.0 (0 ✗)"), "{row}");

        let t = frame(80, 24, &marks(5, 3, 130), &Overlay::None, None);
        assert_snapshot("play_marks", &t);
    }

    /// On the most crowded line, at 80×24 and at bordered sizes, level,
    /// score, the bonus and every heart show whole: the mode's name gives
    /// way first, then the sound note.
    #[test]
    fn the_marks_bonus_fits_a_crowded_status_line() {
        let crowded = PlayInfo {
            mode: Mode::Multiplication,
            level: 12,
            score: 123_456,
            lives: 6,
            sound_note: Some("music and effects off"),
            marks: MarkBonus {
                marks: 14,
                wrong: 12,
                percent: 200,
                ..MarkBonus::default()
            },
            ..info()
        };
        for (w, h) in [(80, 24), (88, 30), (100, 33), (140, 44)] {
            let row = status_row(w, h, &crowded);
            for part in ["Level 12", "Score 123456  ×2.0 (12 ✗)", "♥ ♥ ♥ ♥ ♥ ♥"] {
                assert!(row.contains(part), "{w}×{h} {part:?}: {row}");
            }
        }
        // 60 columns, and a border's 72, hold neither the mode nor the
        // note on this line; with a shorter score the border's hold the
        // note.
        for (w, h) in [(80, 24), (100, 33)] {
            let row = status_row(w, h, &crowded);
            assert!(
                !row.contains("Multiplication") && !row.contains("off"),
                "{row}"
            );
        }
        let shorter = PlayInfo {
            score: 1250,
            ..crowded.clone()
        };
        let row = status_row(100, 33, &shorter);
        assert!(row.contains("music and effects off   ♥"), "{row}");
        assert!(!row.contains("Multiplication"), "{row}");
        // A quieter line keeps everything.
        let row = status_row(
            100,
            33,
            &PlayInfo {
                sound_note: None,
                ..crowded.clone()
            },
        );
        assert!(row.contains("(12 ✗)   Multiplication"), "{row}");
    }

    #[test]
    fn multipliers_read_as_the_player_says_them() {
        let read: Vec<String> = [100, 110, 130, 200, 125, 105].map(multiplier_text).into();
        assert_eq!(read, ["×1.0", "×1.1", "×1.3", "×2.0", "×1.25", "×1.05"]);
    }

    /// The count's cross is one column wide and never an emoji, even in a
    /// terminal set to the CJK convention.
    #[test]
    fn the_mark_glyph_is_one_column_and_not_emoji() {
        use unicode_width::UnicodeWidthChar;
        assert_eq!(crate::gfx::border::tests::unsafe_glyph(MARK_GLYPH), None);
        assert_eq!(MARK_GLYPH.width_cjk(), Some(1));
        // The check would catch the heavy ✖, which is an emoji.
        assert!(crate::gfx::border::tests::unsafe_glyph('✖').is_some());
    }

    /// The level-clear box says how many wrong numbers were crossed out
    /// and what the multiplier earned; a level played without it keeps
    /// the box as it was.
    #[test]
    fn the_level_clear_box_counts_the_marks() {
        let cleared = |found, points| PlayInfo {
            marks: MarkBonus {
                found,
                points,
                ..MarkBonus::default()
            },
            ..info()
        };
        let t = frame(80, 24, &cleared(6, 42), &Overlay::LevelClear, None);
        assert!(t.contains("Marks bonus: 6 wrong answers found"), "{t}");
        assert!(t.contains("+42 points from the multiplier"), "{t}");
        assert!(t.contains("Level 3 done"), "{t}");
        assert_snapshot("play_clear_marks", &t);

        let t = frame(80, 24, &cleared(1, 3), &Overlay::LevelClear, None);
        assert!(t.contains("Marks bonus: 1 wrong answer found"), "{t}");

        let t = frame(80, 24, &info(), &Overlay::LevelClear, None);
        assert!(!t.contains("Marks bonus"), "{t}");
        assert!(!t.contains("multiplier"), "{t}");
        let rows = t.lines().filter(|l| l.contains('╭') || l.contains('╰'));
        assert_eq!(rows.count(), 2, "{t}");
        let top = t.lines().position(|l| l.contains('╭')).unwrap();
        let bottom = t.lines().position(|l| l.contains('╰')).unwrap();
        assert_eq!(bottom - top, 7, "the box is 8 rows, as before\n{t}");
    }
}

#[path = "play_gate.rs"]
mod gate;

#[cfg(test)]
#[path = "play_shadow_tests.rs"]
mod shadow_tests;

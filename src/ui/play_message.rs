//! The message line under the board: a notice, the bonus dash, and
//! why the last right answer was right.

use super::*;

/// What starts a right-answer explanation. U+2713 CHECK MARK is one
/// column wide, East Asian Width neutral and not in Unicode's `Emoji` set
/// (the heavy ✔ U+2714 is), so no terminal draws it as a colour emoji.
const RIGHT_GLYPH: char = '✓';

/// The message line under the board. A notice comes first, then in the
/// bonus dash that the walls are down, and once the board is cleared
/// that it is done; otherwise why the last right answer was right, while
/// it lasts, in the longest form that fits beside the power-ups in play.
/// The explanation dims in its last second.
pub(super) fn render_message(
    area: Rect,
    buf: &mut Buffer,
    info: &PlayInfo,
    notice: Option<&str>,
    st: &UiStyle,
) {
    let line = match notice {
        Some(text) => Line::styled(text.to_string(), st.accent),
        None => {
            let mut spans = match (info.dash_left, info.remaining) {
                (Some(_), _) => vec![Span::styled("The walls are down!", st.good)],
                (None, 0) => vec![Span::styled("All done!", st.good)],
                _ => Vec::new(),
            };
            let mut effects = gate::effect_spans(&info.effects, st);
            if let (true, Some(why)) = (spans.is_empty(), &info.explainer) {
                let room = usize::from(area.width);
                let taken: usize = effects.iter().map(Span::width).sum();
                let style = if why.secs_left < 1.0 { st.dim } else { st.text };
                let form = why
                    .forms
                    .iter()
                    .find(|f| 2 + Span::raw(f.as_str()).width() + taken <= room);
                if let Some(form) = form {
                    spans.push(Span::styled(format!("{RIGHT_GLYPH} "), st.good));
                    spans.push(Span::styled(form.clone(), style));
                }
            }
            // With nothing before them, the effects need no separator.
            if spans.is_empty() && !effects.is_empty() {
                effects.remove(0);
            }
            spans.extend(effects);
            Line::from(spans)
        }
    };
    centered_lines(area, buf, vec![line.centered()]);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{frame, info};
    use super::*;
    use crate::gfx::Theme;
    use crate::ui::snapshot::{assert_snapshot, render as draw};

    /// An explainer with `forms` and `secs_left`.
    fn why(forms: &[&str], secs_left: f32) -> Option<Explainer> {
        Some(Explainer {
            forms: forms.iter().map(|f| f.to_string()).collect(),
            secs_left,
        })
    }

    /// The message line alone, `width` columns wide: its text, and the
    /// buffer.
    fn message_at(width: u16, info: &PlayInfo, notice: Option<&str>) -> (String, Buffer) {
        let st = UiStyle::new(Theme::Color);
        let area = Rect::new(0, 0, width, 1);
        let mut buf = Buffer::empty(area);
        render_message(area, &mut buf, info, notice, &st);
        let text = crate::ui::snapshot::text(&buf).trim().to_string();
        (text, buf)
    }

    /// After a right eat the line under the board says why, after a ✓;
    /// nothing says "left to eat" any more: the status line counts what
    /// is left. With no reason the line is empty.
    #[test]
    fn the_message_line_says_why_it_was_right() {
        let i = PlayInfo {
            explainer: why(&["24 = 3×8, a multiple of 3", "24 = 3×8"], 6.0),
            ..info()
        };
        let t = frame(80, 24, &i, &Overlay::None, None);
        let rows: Vec<&str> = t.lines().collect();
        assert_eq!(rows[22].trim(), "✓ 24 = 3×8, a multiple of 3", "{t}");
        assert!(rows[0].contains("6 left"), "{t}");
        assert!(!t.contains("to eat"), "{t}");
        assert_snapshot("play_explainer", &t);
        let t = frame(80, 24, &info(), &Overlay::None, None);
        assert_eq!(t.lines().nth(22).unwrap().trim(), "", "{t}");
    }

    /// Under a box the reason is hidden, and in play and under a pause it
    /// shows.
    #[test]
    fn the_reason_hides_under_a_box() {
        let i = PlayInfo {
            explainer: why(&["24 = 3×8, a multiple of 3"], 6.0),
            ..info()
        };
        let row = |o: &Overlay| {
            let t = frame(80, 24, &i, o, None);
            t.lines().nth(22).unwrap().trim().to_string()
        };
        let said = "✓ 24 = 3×8, a multiple of 3";
        assert_eq!(row(&Overlay::None), said);
        assert_eq!(row(&Overlay::Paused), said);
        for o in [
            Overlay::Explaining("Oops".into()),
            Overlay::Gate(GateBoxView {
                problem: "7×8".into(),
                showing: 54,
                index: 1,
                count: 3,
                progress: 0.25,
                tries_left: 3,
            }),
            Overlay::LevelIntro,
            Overlay::LevelClear,
            Overlay::Intermission,
            Overlay::GameOver { name: None },
        ] {
            assert_eq!(row(&o), "", "{o:?}");
        }
    }

    /// The ✓ is green and the reason in the text colour, dimmed in its
    /// last second.
    #[test]
    fn the_reason_dims_in_its_last_second() {
        let st = UiStyle::new(Theme::Color);
        for (secs, style) in [(5.0, st.text), (1.0, st.text), (0.9, st.dim)] {
            let i = PlayInfo {
                explainer: why(&["13 is prime"], secs),
                ..info()
            };
            let (text, buf) = message_at(60, &i, None);
            assert_eq!(text, "✓ 13 is prime");
            let x = (0..60).find(|&x| buf[(x, 0)].symbol() == "✓").unwrap();
            assert_eq!(buf[(x, 0)].fg, st.good.fg.unwrap(), "{secs}");
            assert_eq!(buf[(x + 2, 0)].fg, style.fg.unwrap(), "{secs}");
        }
    }

    /// The longest form that fits beside the power-ups in play is the
    /// one shown; the power-ups alone need no separator before them.
    #[test]
    fn the_reason_shortens_to_fit_beside_the_power_ups() {
        let forms = [
            "=39 badge: 3×(17−4) = 3×13 = 39",
            "=39 badge: 3×(17−4) = 39",
            "3×(17−4) = 39",
        ];
        let all = Effects {
            freeze_secs: 4.5,
            peek_secs: 4.5,
            shield: true,
        };
        let shield = Effects {
            shield: true,
            ..Effects::default()
        };
        let none = Effects::default();
        let cases = [
            (60, none, "✓ =39 badge: 3×(17−4) = 3×13 = 39"),
            (
                60,
                shield,
                "✓ =39 badge: 3×(17−4) = 3×13 = 39  ·  Shield up",
            ),
            (
                60,
                all,
                "✓ 3×(17−4) = 39  ·  Freeze 5 s  ·  Peek 5 s  ·  Shield up",
            ),
            (40, shield, "✓ =39 badge: 3×(17−4) = 39  ·  Shield up"),
            (30, none, "✓ =39 badge: 3×(17−4) = 39"),
            (20, none, "✓ 3×(17−4) = 39"),
            // Too narrow for any: the power-ups keep their place.
            (20, shield, "Shield up"),
        ];
        for (w, effects, want) in cases {
            let i = PlayInfo {
                explainer: why(&forms, 8.0),
                effects,
                ..info()
            };
            assert_eq!(message_at(w, &i, None).0, want, "{w} {effects:?}");
        }
        let i = PlayInfo {
            effects: all,
            ..info()
        };
        let line = message_at(60, &i, None).0;
        assert_eq!(line, "Freeze 5 s  ·  Peek 5 s  ·  Shield up");
    }

    /// A notice, the bonus dash and a cleared board each take the line
    /// before the explainer; once the notice is gone the explainer, with
    /// time left, is back.
    #[test]
    fn notices_and_the_dash_come_first() {
        let i = PlayInfo {
            explainer: why(&["24 = 3×8, a multiple of 3"], 5.0),
            ..info()
        };
        let notice = "The window got bigger. The board stays the same size.";
        assert_eq!(message_at(60, &i, Some(notice)).0, notice);
        let back = message_at(60, &i, None).0;
        assert_eq!(back, "✓ 24 = 3×8, a multiple of 3");
        let dash = PlayInfo {
            dash_left: Some(6.0),
            remaining: 0,
            ..i.clone()
        };
        assert_eq!(message_at(60, &dash, None).0, "The walls are down!");
        let done = PlayInfo {
            remaining: 0,
            ..i.clone()
        };
        assert_eq!(message_at(60, &done, None).0, "All done!");
    }

    /// The ✓ is one column wide and never an emoji, even in a terminal
    /// set to the CJK convention.
    #[test]
    fn the_right_glyph_is_one_column_and_not_emoji() {
        use unicode_width::UnicodeWidthChar;
        assert_eq!(crate::gfx::border::tests::unsafe_glyph(RIGHT_GLYPH), None);
        assert_eq!(RIGHT_GLYPH.width_cjk(), Some(1));
        // The check would catch the heavy ✔, which is an emoji.
        assert!(crate::gfx::border::tests::unsafe_glyph('✔').is_some());
    }

    /// A live game's right eat shows its reason under the board, at 80×24
    /// and at a bordered size, and the count of what is left drops.
    #[test]
    fn a_live_right_eat_shows_under_the_board() {
        use crate::game::{Action, Dir, GameConfig, Pos};
        use crate::gfx::{ColorDepth, Palette};
        let layout = BoardLayout {
            grid_w: 6,
            grid_h: 5,
        };
        // Level 1 has no walls, so the Nommer walks straight there.
        let mut game = Game::new(GameConfig {
            mode: Mode::Equals,
            start_level: 1,
            seed: 7,
            grid_w: 6,
            grid_h: 5,
            tuning: nomnum_tuning::Tuning::default(),
            hints: false,
            difficulty: crate::game::Challenge::Normal,
        });
        game.handle(Action::Continue);
        let target = (0..30)
            .map(|i| Pos { x: i % 6, y: i / 6 })
            .find(|&p| game.cell(p).is_some_and(|c| c.correct))
            .unwrap();
        let label = game.cell(target).unwrap().label.clone();
        let left = game.remaining();
        let mut at = game.nommer().to;
        while at != target {
            let d = match (target.x - at.x, target.y - at.y) {
                (dx, _) if dx < 0 => Dir::Left,
                (dx, _) if dx > 0 => Dir::Right,
                (_, dy) if dy < 0 => Dir::Up,
                _ => Dir::Down,
            };
            game.handle(Action::Move(d));
            at = game.nommer().to;
        }
        game.handle(Action::Eat);
        let st = UiStyle::new(Theme::Color);
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let ctx = PlayCtx {
            layout,
            palette: &palette,
            time: 0.0,
            smooth: true,
            border_seed: Some(7),
            sound_note: None,
            notice: None,
            name_entry: None,
            style: &st,
        };
        for (w, h) in [(80, 24), (100, 33)] {
            let t = draw(w, h, |area, buf| render_play(area, buf, &game, &ctx));
            let rects = play_rects(Rect::new(0, 0, w, h), layout, true);
            let row = t.lines().nth(rects.message.y.into()).unwrap().trim();
            assert!(row.starts_with(&format!("✓ {label} = ")), "{w}×{h}\n{t}");
            let status = t.lines().nth(rects.status.y.into()).unwrap();
            assert!(status.contains(&format!("{} left", left - 1)), "{t}");
        }
    }
}

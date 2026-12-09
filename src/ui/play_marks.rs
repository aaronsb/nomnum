//! The marks bonus on the play screen: the multiplier and the honest
//! count beside the score, and what the level found and earned.

use super::*;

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

/// `1 miss`, `2 misses`.
fn misses_text(n: u32) -> String {
    format!("{n} {}", if n == 1 { "miss" } else { "misses" })
}

/// The marks bonus beside the score, `×1.1 (3 ✗, 1 miss)`: the
/// multiplier, how many of the player's crosses are on wrong numbers,
/// and how many crosses on right answers have cost it this level. It
/// shows while the player has a cross of their own on the board or a
/// miss to show, so five crosses over `(3 ✗)` tell them two are on
/// right answers; with neither it is not there at all.
pub(super) fn bonus_spans(marks: &MarkBonus, st: &UiStyle) -> Vec<Span<'static>> {
    if marks.marks == 0 && marks.misses == 0 {
        return Vec::new();
    }
    let misses = if marks.misses > 0 {
        format!(", {}", misses_text(marks.misses))
    } else {
        String::new()
    };
    vec![
        Span::styled(format!("  {}", multiplier_text(marks.percent)), st.good),
        Span::styled(format!(" ({} {MARK_GLYPH}{misses})", marks.wrong), st.dim),
    ]
}

/// The level-clear box's lines on the marks bonus: how many wrong
/// numbers the player had found when the level cleared and how many
/// crosses on right answers it cost, and the points the multiplier added
/// over the level. A part is left out when it is zero, and all of it for
/// a level played without the bonus.
pub(super) fn marks_lines(marks: &MarkBonus, st: &UiStyle) -> Vec<Line<'static>> {
    let mut found = Vec::new();
    if marks.found > 0 {
        let answers = if marks.found == 1 {
            "answer"
        } else {
            "answers"
        };
        found.push(format!("{} wrong {answers} found", marks.found));
    }
    if marks.misses > 0 {
        found.push(misses_text(marks.misses));
    }
    let mut lines = Vec::new();
    if !found.is_empty() {
        lines.push(Line::from(vec![
            Span::styled("Marks bonus: ", st.title),
            Span::styled(found.join(", "), st.text),
        ]));
    }
    if marks.points > 0 {
        lines.push(Line::styled(
            format!("+{} points from the multiplier", marks.points),
            st.good,
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::{ColorDepth, Palette, Theme};
    use crate::ui::play::tests::{frame, info};
    use crate::ui::snapshot::{assert_snapshot, render as draw};
    use ratatui::widgets::Block;

    const LAYOUT: BoardLayout = BoardLayout {
        grid_w: 6,
        grid_h: 5,
    };

    /// The status line of `info` drawn at `w`×`h`, with a border when the
    /// window has room for one.
    fn status_row(w: u16, h: u16, info: &PlayInfo) -> String {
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
    /// player has a cross of their own on the board or a miss this level,
    /// and not otherwise: five crosses over `(3 ✗)` say two are on right
    /// answers, crosses all on right answers show `(0 ✗)`, and a miss is
    /// said plainly, `(3 ✗, 1 miss)`.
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
        let missed = |marks, wrong, misses, percent| PlayInfo {
            marks: MarkBonus {
                marks,
                wrong,
                misses,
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

        let row = status_row(80, 24, &missed(5, 3, 1, 110));
        assert!(
            row.contains("Score 1250  ×1.1 (3 ✗, 1 miss)   Multiples"),
            "{row}"
        );
        let row = status_row(80, 24, &missed(5, 3, 2, 100));
        assert!(row.contains("×1.0 (3 ✗, 2 misses)"), "{row}");
        // A miss stays on the line after its cross is cleared.
        let row = status_row(80, 24, &missed(0, 0, 1, 100));
        assert!(row.contains("Score 1250  ×1.0 (0 ✗, 1 miss)"), "{row}");

        let t = frame(80, 24, &marks(5, 3, 130), &Overlay::None, None);
        assert_snapshot("play_marks", &t);
        let t = frame(80, 24, &missed(5, 3, 1, 110), &Overlay::None, None);
        assert_snapshot("play_marks_miss", &t);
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
        let sizes = [(80, 24), (88, 30), (100, 33), (140, 44)];
        for (w, h) in sizes {
            let row = status_row(w, h, &crowded);
            for part in ["Level 12", "Score 123456  ×2.0 (12 ✗)", "♥ ♥ ♥ ♥ ♥ ♥"] {
                assert!(row.contains(part), "{w}×{h} {part:?}: {row}");
            }
        }
        // With misses on the line too.
        let missing = PlayInfo {
            marks: MarkBonus {
                marks: 14,
                wrong: 12,
                misses: 3,
                percent: 180,
                ..MarkBonus::default()
            },
            ..crowded.clone()
        };
        for (w, h) in sizes {
            let row = status_row(w, h, &missing);
            for part in ["Level 12", "×1.8 (12 ✗, 3 misses)", "♥ ♥ ♥ ♥ ♥ ♥"] {
                assert!(row.contains(part), "{w}×{h} {part:?}: {row}");
            }
        }
        // Without a bonus the same rule holds: the mode, the note and the
        // hearts never run into one another.
        let plain = PlayInfo {
            marks: MarkBonus::default(),
            ..crowded.clone()
        };
        for (w, h) in sizes {
            let row = status_row(w, h, &plain);
            for part in ["Level 12", "Score 123456", "♥ ♥ ♥ ♥ ♥ ♥"] {
                assert!(row.contains(part), "{w}×{h} {part:?}: {row}");
            }
            for whole in ["Multiplication", "music and effects off"] {
                let start = &whole[..6];
                assert!(
                    row.contains(whole) || !row.contains(start),
                    "{w}×{h} {whole:?} cut off: {row}"
                );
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
        let cleared = |found, misses, points| PlayInfo {
            marks: MarkBonus {
                found,
                misses,
                points,
                ..MarkBonus::default()
            },
            ..info()
        };
        let t = frame(80, 24, &cleared(6, 0, 42), &Overlay::LevelClear, None);
        assert!(t.contains("Marks bonus: 6 wrong answers found"), "{t}");
        assert!(t.contains("+42 points from the multiplier"), "{t}");
        assert!(t.contains("Level 3 done"), "{t}");
        assert!(!t.contains("miss"), "{t}");
        assert_snapshot("play_clear_marks", &t);

        let t = frame(80, 24, &cleared(1, 0, 3), &Overlay::LevelClear, None);
        assert!(t.contains("Marks bonus: 1 wrong answer found"), "{t}");

        // The misses join the line, and the box widens to hold it.
        let t = frame(80, 24, &cleared(6, 1, 42), &Overlay::LevelClear, None);
        assert!(
            t.contains("Marks bonus: 6 wrong answers found, 1 miss"),
            "{t}"
        );
        assert_snapshot("play_clear_marks_miss", &t);
        let t = frame(80, 24, &cleared(2, 3, 9), &Overlay::LevelClear, None);
        assert!(t.contains("2 wrong answers found, 3 misses"), "{t}");

        // Nothing found leaves the "found" part out, and the points line
        // stays while there are points.
        let t = frame(80, 24, &cleared(0, 0, 7), &Overlay::LevelClear, None);
        assert!(!t.contains("Marks bonus"), "{t}");
        assert!(!t.contains("found"), "{t}");
        assert!(t.contains("+7 points from the multiplier"), "{t}");
        let t = frame(80, 24, &cleared(0, 2, 0), &Overlay::LevelClear, None);
        assert!(t.contains("Marks bonus: 2 misses"), "{t}");
        assert!(!t.contains("found"), "{t}");
        assert!(!t.contains("points from"), "{t}");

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

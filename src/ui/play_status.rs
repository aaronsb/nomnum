//! The status line over the board: level, score, the marks bonus, the
//! right answers left, the mode, the sound note and the hearts, with as
//! much as fits.

use super::*;

/// How much of the status line to show and how tightly: each step down
/// [`STATUS_FITS`] gives up a little more, until the line fits.
#[derive(Clone, Copy)]
struct StatusFit {
    mode: bool,
    note: bool,
    /// Spaces between the parts, and at least between the left side and
    /// the hearts.
    gap: usize,
    /// Hearts side by side, `♥♥♥`, rather than `♥ ♥ ♥`.
    packed: bool,
}

/// The status line's steps, roomiest first. The mode's name gives way
/// first, since the rule line under it names the rule, then the sound
/// note; then the hearts pack side by side with the parts a 2-space gap
/// apart, and last, as the fallback, the parts close up to a 1-space
/// gap. Level, score, the marks bonus, the cells left and the hearts
/// always stay.
const STATUS_FITS: [StatusFit; 5] = [
    StatusFit {
        mode: true,
        note: true,
        gap: 3,
        packed: false,
    },
    StatusFit {
        mode: false,
        note: true,
        gap: 3,
        packed: false,
    },
    StatusFit {
        mode: false,
        note: false,
        gap: 3,
        packed: false,
    },
    StatusFit {
        mode: false,
        note: false,
        gap: 2,
        packed: true,
    },
    StatusFit {
        mode: false,
        note: false,
        gap: 1,
        packed: true,
    },
];

/// The status line: `Level 4   Score 1250  ×1.2 (4 ✗)   12 left
/// Multiples` on the left, the sound note and the hearts on the right,
/// with as much as fits.
pub(super) fn render_status(area: Rect, buf: &mut Buffer, info: &PlayInfo, st: &UiStyle) {
    let room = usize::from(area.width);
    let line = |fit: StatusFit| {
        let gap = " ".repeat(fit.gap);
        let mut left = vec![
            Span::styled("Level ", st.dim),
            Span::styled(info.level.to_string(), st.title),
            Span::styled(format!("{gap}Score "), st.dim),
            Span::styled(info.score.to_string(), st.title),
        ];
        left.extend(marks::bonus_spans(&info.marks, fit.gap.min(2), st));
        left.push(Span::styled(gap.clone(), st.dim));
        left.push(Span::styled(info.remaining.to_string(), st.title));
        left.push(Span::styled(" left", st.dim));
        if fit.mode {
            left.push(Span::styled(format!("{gap}{}", info.mode.name()), st.dim));
        }
        let mut right = Vec::new();
        if let (true, Some(note)) = (fit.note, info.sound_note) {
            right.push(Span::styled(format!("{note}{gap}"), st.dim));
        }
        let heart = if fit.packed { "♥" } else { "♥ " };
        let hearts = heart.repeat(info.lives as usize).trim_end().to_string();
        right.push(Span::styled(hearts, st.heart));
        let width = |spans: &[Span]| spans.iter().map(Span::width).sum::<usize>();
        let fits = width(&left) + fit.gap.min(2) + width(&right) <= room;
        (left, right, fits)
    };
    let (left, right, _) = STATUS_FITS
        .into_iter()
        .map(line)
        .find(|(_, _, fits)| *fits)
        .unwrap_or_else(|| line(STATUS_FITS[STATUS_FITS.len() - 1]));
    Paragraph::new(Line::from(left)).render(area, buf);
    Paragraph::new(Line::from(right).right_aligned()).render(area, buf);
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::info;
    use super::*;
    use crate::gfx::{ColorDepth, Theme};
    use crate::ui::snapshot::render as draw;
    use ratatui::widgets::Block;

    /// The status line alone, `width` columns wide.
    fn status_at(width: u16, info: &PlayInfo) -> String {
        let st = UiStyle::new(Theme::Color);
        let text = draw(width, 1, |area, buf| render_status(area, buf, info, &st));
        text.trim_end().to_string()
    }

    /// The status line of the whole play screen at `w`×`h`, with a border
    /// when the window has room for one.
    pub(in crate::ui::play) fn status_row(w: u16, h: u16, info: &PlayInfo) -> String {
        let st = UiStyle::new(Theme::Color);
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let layout = BoardLayout {
            grid_w: 6,
            grid_h: 5,
        };
        let text = draw(w, h, |area, buf| {
            let frame = BorderWidget {
                motif: 0,
                palette,
                smooth: true,
            };
            let parts = Parts {
                layout,
                palette: &palette,
                info,
                overlay: &Overlay::None,
                notice: None,
                style: &st,
            };
            render_parts(area, buf, &parts, Block::new(), Some(frame), Block::new())
        });
        let row = play_rects(Rect::new(0, 0, w, h), layout, true).status.y;
        text.lines().nth(row.into()).unwrap().to_string()
    }

    /// The right answers left sit after the score, and after the marks
    /// bonus when it shows, before the mode's name.
    #[test]
    fn the_cells_left_follow_the_score() {
        let row = status_row(80, 24, &info());
        assert!(
            row.contains("Level 3   Score 1250   6 left   Multiples"),
            "{row}"
        );
        let marked = PlayInfo {
            remaining: 12,
            marks: MarkBonus {
                marks: 4,
                wrong: 4,
                percent: 140,
                ..MarkBonus::default()
            },
            ..info()
        };
        // A border's line has room for the mode beside the bonus; 80×24's
        // has not.
        let row = status_row(100, 33, &marked);
        assert!(
            row.contains("Score 1250  ×1.4 (4 ✗)   12 left   Multiples"),
            "{row}"
        );
        let row = status_row(80, 24, &marked);
        assert!(row.contains("Score 1250  ×1.4 (4 ✗)   12 left  "), "{row}");
        assert!(!row.contains("Multiples"), "{row}");
        let one = PlayInfo {
            remaining: 1,
            ..info()
        };
        assert!(status_row(80, 24, &one).contains("   1 left   "));
    }

    /// As the line narrows, the mode's name goes first, then the sound
    /// note; then the parts close up and the hearts pack together. The
    /// longest line that fits is the one drawn.
    #[test]
    fn the_status_line_gives_way_in_order() {
        let i = PlayInfo {
            level: 4,
            remaining: 12,
            sound_note: Some("sound off"),
            marks: MarkBonus {
                marks: 4,
                wrong: 4,
                percent: 120,
                ..MarkBonus::default()
            },
            ..info()
        };
        // Each part is spelled out once; the spaces between left and
        // right are what the width leaves.
        let all = "Level 4   Score 1250  ×1.2 (4 ✗)   12 left   Multiples";
        let roomy = "Level 4   Score 1250  ×1.2 (4 ✗)   12 left";
        let tight = "Level 4  Score 1250  ×1.2 (4 ✗)  12 left";
        let tightest = "Level 4 Score 1250 ×1.2 (4 ✗) 12 left";
        let (note, hearts, packed) = ("sound off   ", "♥ ♥ ♥", "♥♥♥");
        let gap = |n| " ".repeat(n);
        let cases = [
            (73, format!("{all}{}{note}{hearts}", gap(2))),
            (72, format!("{roomy}{}{note}{hearts}", gap(13))),
            (61, format!("{roomy}{}{note}{hearts}", gap(2))),
            (60, format!("{roomy}{}{hearts}", gap(13))),
            (49, format!("{roomy}{}{hearts}", gap(2))),
            (48, format!("{tight}{}{packed}", gap(5))),
            (45, format!("{tight}{}{packed}", gap(2))),
            (44, format!("{tightest}{}{packed}", gap(4))),
            (41, format!("{tightest}{}{packed}", gap(1))),
        ];
        for (w, want) in cases {
            assert_eq!(status_at(w, &i), want, "at {w} columns");
        }
    }

    /// The fullest line there is (a two-digit level, a six-digit score,
    /// the bonus with misses, two digits left, the most hearts the game holds (`lives.max`), the longest
    /// mode and sound note) shows level, score, bonus, cells left and
    /// every heart whole at 80×24 and at bordered sizes, and the mode and
    /// the note either whole or not at all.
    #[test]
    fn the_fullest_status_line_fits() {
        let hearts = u32::from(nomnum_tuning::Tuning::default().lives.max);
        let fullest = PlayInfo {
            mode: Mode::Multiplication,
            level: 12,
            score: 123_456,
            lives: hearts as _,
            remaining: 30,
            sound_note: Some("music and effects off"),
            marks: MarkBonus {
                marks: 14,
                wrong: 12,
                misses: 3,
                percent: 180,
                ..MarkBonus::default()
            },
            ..info()
        };
        for (w, h) in [(80, 24), (88, 30), (100, 33), (140, 44)] {
            let row = status_row(w, h, &fullest);
            for part in [
                "Level 12",
                "Score 123456",
                "×1.8 (12 ✗, 3 misses)",
                "30 left",
            ] {
                assert!(row.contains(part), "{w}×{h} {part:?}: {row}");
            }
            assert_eq!(row.matches('♥').count(), hearts as usize, "{w}×{h}: {row}");
            assert!(row.trim_end().ends_with('♥'), "{w}×{h}: {row}");
            for whole in ["Multiplication", "music and effects off"] {
                let start = &whole[..6];
                assert!(
                    row.contains(whole) || !row.contains(start),
                    "{w}×{h} {whole:?} cut off: {row}"
                );
            }
        }
        // At 80×24 it takes the tightest step.
        let row = status_row(80, 24, &fullest);
        assert!(
            row.contains("Level 12 Score 123456 ×1.8 (12 ✗, 3 misses) 30 left "),
            "{row}"
        );
        assert!(
            row.trim_end()
                .ends_with(&format!(" {}", "♥".repeat(hearts as usize))),
            "{row}"
        );
    }
}

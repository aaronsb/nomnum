//! Tests for the board's drop shadow and the play screen's backdrop.

use super::*;
use crate::gfx::Theme;
use ratatui::widgets::Block;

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
        effects: Default::default(),
        explainer: None,
        dash_left: None,
        marks: Default::default(),
    }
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

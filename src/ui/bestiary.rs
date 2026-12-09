//! Meet the Snarks: every creature in the game walking an empty board,
//! the power-ups on a shelf along its bottom row, and a magnifying glass
//! the player moves over them. Enter on a creature or power-up opens its
//! field notes: its name in big letters, a portrait cycling its poses,
//! and a few lines on it whose numbers come from the tuning the game
//! runs on, so they always tell the truth.
//!
//! The board looks as it does in play (the first level's colours, grid,
//! backdrop and shadow, and a border when there is room) with no numbers
//! and no walls.

use nomnum_tuning::Tuning;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Widget};

use super::bigtext::big_lines;
use super::play::play_rects;
use super::{UiStyle, centered_lines, clear, hint_line, popup, shadow};
use crate::game::{
    HELPER_BADGE, Menagerie, Motion, Pos, PowerUp, REVIVER_GLYPH, Specimen, badge_glyph,
};
use crate::gfx::BoardLayout;
use crate::gfx::border::{self, BorderWidget};
use crate::gfx::palette::{Palette, idx};
use crate::gfx::scene::{self, Lens, LensTag, Scene, SceneWidget};
use crate::gfx::sprites;

mod notes;
mod portrait;
pub use notes::{FACT_ROWS, FACTS_W, TIP_ROWS, TIP_W, laid_out, notes, title};
pub use portrait::render_portrait;

/// The field notes box, outside its border: at most 56 × 18, so it sits
/// inside the 60 × 20 board of an 80 × 24 screen.
pub const NOTES_W: u16 = 56;
pub const NOTES_H: u16 = 18;
/// The portrait's box inside it.
const PORTRAIT_W: u16 = 16;
const PORTRAIT_H: u16 = 8;

/// The border motif round the board: trees, for a naturalist.
const MOTIF: &str = "trees";

/// Everything the screen draws from.
pub struct BestiaryView<'a> {
    pub field: &'a Menagerie,
    pub layout: BoardLayout,
    pub palette: &'a Palette,
    pub tuning: &'a Tuning,
    /// Seconds since launch, for the glass's tag and the board.
    pub time: f32,
    pub smooth: bool,
    /// The field notes open, and how long they have been open, which
    /// times the portrait.
    pub notes: Option<(Specimen, f32)>,
    pub style: &'a UiStyle,
}

/// The palette colour a specimen is drawn in: its body's.
fn ink(spec: Specimen) -> u8 {
    match spec {
        Specimen::Snark(kind) => sprites::snark_color(kind),
        Specimen::Ability(a) => sprites::snark_color(Menagerie::wearer(a)),
        Specimen::Reviver => idx::WHITE,
        Specimen::PowerUp(p) => match p {
            PowerUp::Freeze => idx::LIGHT_BLUE,
            PowerUp::Shield => idx::GREY2,
            PowerUp::Peek => idx::WHITE,
            PowerUp::Heart => idx::RED,
            PowerUp::Helper => sprites::FRIEND_COLOR,
        },
        Specimen::Friend => sprites::FRIEND_COLOR,
    }
}

/// The badge a specimen wears, as the board shows it: text, ink, paper.
fn badge(spec: Specimen) -> Option<LensTag> {
    let tag = |text: String, ink, paper| Some(LensTag { text, ink, paper });
    match spec {
        Specimen::Ability(a) => tag(
            badge_glyph(a).to_string(),
            scene::SNARK_BADGE_INK,
            sprites::snark_color(Menagerie::wearer(a)),
        ),
        Specimen::Reviver => tag(
            REVIVER_GLYPH.to_string(),
            scene::REVIVER_BADGE_INK,
            scene::REVIVER_BADGE_BG,
        ),
        Specimen::PowerUp(PowerUp::Helper) | Specimen::Friend => tag(
            HELPER_BADGE.to_string(),
            scene::HELPER_BADGE_INK,
            sprites::FRIEND_COLOR,
        ),
        Specimen::Snark(_) | Specimen::PowerUp(_) => None,
    }
}

/// The board as plain data: the creatures, the shelf, the glass.
pub fn scene(field: &Menagerie, layout: BoardLayout, time: f32) -> Scene {
    let mut scene = Scene::new(layout.grid_w, layout.grid_h);
    scene.nommer = Motion {
        from: OFF,
        to: OFF,
        progress: 1.0,
    };
    scene.snarks = field.snarks();
    scene.helpers = field.helpers();
    scene.power_ups = field.power_ups();
    scene.reviver = field.reviver();
    scene.time = time;
    scene.lens = Some(Lens {
        motion: field.glass_motion(),
        tag: field.under_glass().and_then(badge),
    });
    scene
}

/// Where the absent Nommer stands: well off the board.
const OFF: Pos = Pos { x: -9, y: -9 };

/// Draw the screen, with the field notes open over it if they are.
pub fn render(area: Rect, buf: &mut Buffer, v: &BestiaryView) {
    let st = v.style;
    clear(area, buf, st);
    buf.set_style(area, Style::new().bg(v.palette.backdrop()));
    let rects = play_rects(area, v.layout, true);
    if let Some(outer) = rects.frame {
        let motif = border::motifs::MOTIFS
            .iter()
            .position(|m| m.name == MOTIF)
            .unwrap_or(0);
        BorderWidget {
            motif,
            palette: v.palette.with_scheme(0),
            smooth: v.smooth,
        }
        .render(outer, buf);
    }
    Paragraph::new(Line::styled("Meet the Snarks", st.title)).render(rects.status, buf);
    Paragraph::new(Line::styled("field notes", st.dim).right_aligned()).render(rects.status, buf);
    centered_lines(
        rects.rule,
        buf,
        vec![Line::styled(
            "Move the glass onto a creature, then press Enter.",
            st.dim,
        )],
    );
    let text_rows = [rects.status, rects.rule, rects.message, rects.hints]
        .map(|r| Rect::new(area.x, r.y, area.width, r.height));
    shadow::cast_shadow_except(buf, rects.board, &text_rows);
    let scene = scene(v.field, v.layout, v.time);
    SceneWidget {
        scene: &scene,
        palette: v.palette,
        smooth: v.smooth,
    }
    .render(rects.board, buf);

    let under = match v.field.under_glass() {
        Some(spec) => Line::from(vec![
            Span::styled("Under the glass: ", st.dim),
            Span::styled(title(spec), st.good),
        ]),
        None => Line::styled("Nothing here. Try a cell with a creature on it.", st.dim),
    };
    centered_lines(rects.message, buf, vec![under]);
    let hints = match v.notes {
        Some(_) => hint_line(&[("Esc", "close the notes")], st),
        None => hint_line(
            &[
                ("Arrows", "move the glass"),
                ("Enter", "read about it"),
                ("Esc", "back"),
            ],
            st,
        ),
    };
    let hints_area = Rect {
        x: area.x,
        width: area.width,
        ..rects.hints
    };
    centered_lines(hints_area, buf, vec![hints]);
    if let Some((spec, open)) = v.notes {
        render_notes(rects.board, buf, spec, v.tuning, v.palette, open, st);
    }
}

/// The field notes for `spec` in a box over `board`; `open`: seconds
/// since they opened, which time the portrait.
pub fn render_notes(
    board: Rect,
    buf: &mut Buffer,
    spec: Specimen,
    tuning: &Tuning,
    palette: &Palette,
    open: f32,
    st: &UiStyle,
) {
    let n = notes(spec, tuning);
    let inner = popup(board, buf, NOTES_W, NOTES_H, "Field notes", st);
    let at = |dx: u16, dy: u16, w: u16, h: u16| {
        Rect::new(inner.x + dx, inner.y + dy, w, h).intersection(inner)
    };
    let name_style = Style::new()
        .fg(palette.color(ink(spec)))
        .add_modifier(Modifier::BOLD);
    Paragraph::new(big_lines(n.name, name_style)).render(at(1, 0, inner.width - 1, 3), buf);
    Paragraph::new(Line::styled(
        n.aka.clone(),
        st.dim.add_modifier(Modifier::ITALIC),
    ))
    .render(at(1, 3, inner.width - 1, 1), buf);
    let frame = at(1, 5, PORTRAIT_W, PORTRAIT_H);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(st.border);
    let portrait = block.inner(frame);
    block.render(frame, buf);
    render_portrait(portrait, buf, spec, palette, open);
    let (facts, tip) = laid_out(&n, st);
    let facts_x = 1 + PORTRAIT_W + 2;
    Paragraph::new(facts).render(at(facts_x, 5, FACTS_W, FACT_ROWS as u16), buf);
    Paragraph::new(tip).render(at(1, 14, TIP_W, TIP_ROWS as u16), buf);
}

#[cfg(test)]
mod tests;

//! The Meet the Snarks screen: its state, its keys and its clock.
//!
//! The arrows move the magnifying glass; Enter or Space on a creature or
//! power-up opens its field notes, and on an empty cell does nothing (the
//! line under the board already says so). Esc or Q closes the notes, and
//! from the board goes back to the main menu. Its creatures walk on game
//! steps, as play does, and hold still while a question is up or the
//! window is too small to show them.

use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::Rect;

use crate::audio::{Intensity, Track};
use crate::game::{Dir, Footstep, Menagerie, Specimen};
use crate::gfx::{BoardLayout, BoardSize};
use crate::ui::bestiary::{BestiaryView, render};
use crate::ui::keys::{self, MenuKey};
use crate::ui::startup;

use super::{App, MusicState, Screen, board_layout, time_seed};

/// The screen's state.
pub(super) struct Bestiary {
    pub(super) field: Menagerie,
    /// Always a Normal board, whatever the board-size setting says.
    pub(super) layout: BoardLayout,
    /// The field notes open: what for, and the animation time they opened
    /// at, which starts the portrait.
    pub(super) notes: Option<(Specimen, f32)>,
}

impl Bestiary {
    /// One game step of the creatures.
    pub(super) fn tick(&mut self, dt: Duration) {
        self.field.tick(dt);
    }

    /// The step sounds the creatures made since the last call: none while
    /// the field notes are open, where the notes' own cue plays, and the
    /// ones made meanwhile are dropped, not saved up.
    pub(super) fn take_footsteps(&mut self) -> Vec<Footstep> {
        let steps = self.field.take_footsteps();
        if self.notes.is_some() { vec![] } else { steps }
    }
}

/// The menus' tune, held under the explanation box's quiet cue while the
/// field notes are open.
pub(super) fn music(b: &Bestiary) -> MusicState {
    MusicState {
        track: Some(Track::Title),
        paused: false,
        intensity: Intensity::Calm,
        reflect: b.notes.is_some(),
    }
}

/// Where the main menu's selection goes back to: the screen's own item.
pub(super) const MENU_SEL: usize = 2;

impl App {
    /// The screen as it opens, every creature in its place.
    pub(super) fn bestiary_screen(&self) -> Screen {
        let min = (startup::MIN_COLS, startup::MIN_ROWS);
        let layout = board_layout(BoardSize::Normal, &self.tuning, min);
        let field = Menagerie::new(layout.grid_w, layout.grid_h, &self.tuning, time_seed());
        Screen::Bestiary(Box::new(Bestiary {
            field,
            layout,
            notes: None,
        }))
    }

    pub(super) fn bestiary_key(&mut self, mut b: Box<Bestiary>, key: KeyEvent) -> Screen {
        let menu = keys::menu_key(&key);
        if b.notes.is_some() {
            if matches!(menu, Some(MenuKey::Back | MenuKey::Select)) {
                b.notes = None;
            }
            return Screen::Bestiary(b);
        }
        let dir = match menu {
            Some(MenuKey::Up) => Dir::Up,
            Some(MenuKey::Down) => Dir::Down,
            Some(MenuKey::Left) => Dir::Left,
            Some(MenuKey::Right) => Dir::Right,
            Some(MenuKey::Select) => {
                b.notes = b.field.under_glass().map(|spec| (spec, self.anim_time()));
                return Screen::Bestiary(b);
            }
            Some(MenuKey::Back) => return Screen::Title { sel: MENU_SEL },
            None => return Screen::Bestiary(b),
        };
        b.field.move_glass(dir);
        Screen::Bestiary(b)
    }

    /// Draws the screen into `buf`, the notes open over it if they are.
    pub(super) fn draw_bestiary(
        &self,
        b: &Bestiary,
        area: Rect,
        buf: &mut Buffer,
        time: f32,
        smooth: bool,
    ) {
        let view = BestiaryView {
            field: &b.field,
            layout: b.layout,
            palette: &self.palette,
            tuning: &self.tuning,
            time,
            smooth,
            notes: b.notes.map(|(spec, opened)| (spec, time - opened)),
            style: &self.style,
        };
        render(area, buf, &view);
    }

    /// Whether the creatures walk now: no question up, and the window big
    /// enough to show them.
    pub(super) fn bestiary_ticking(&self) -> bool {
        let (w, h) = self.term_size;
        self.confirm.is_none() && w >= startup::MIN_COLS && h >= startup::MIN_ROWS
    }
}

#[cfg(test)]
mod tests;

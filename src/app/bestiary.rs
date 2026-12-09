//! The Meet the Snarks screen: its state, its keys and its clock.
//!
//! The arrows move the magnifying glass; Enter or Space on a creature or
//! power-up opens its field notes, and on an empty cell does nothing (the
//! line under the board already says so). Esc or Q closes the notes, and
//! from the board goes back to the main menu. Its creatures walk on game
//! steps, as play does, and hold still while a question is up or the
//! window is too small to show them.

use ratatui::crossterm::event::KeyEvent;

use crate::game::{Dir, Menagerie, Specimen};
use crate::gfx::{BoardLayout, BoardSize};
use crate::ui::keys::{self, MenuKey};
use crate::ui::startup;

use super::{App, Screen, board_layout, time_seed};

/// The screen's state.
pub(super) struct Bestiary {
    pub(super) field: Menagerie,
    /// Always a Normal board, whatever the board-size setting says.
    pub(super) layout: BoardLayout,
    /// The field notes open: what for, and the animation time they opened
    /// at, which starts the portrait.
    pub(super) notes: Option<(Specimen, f32)>,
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

    /// Whether the creatures walk now: no question up, and the window big
    /// enough to show them.
    pub(super) fn bestiary_ticking(&self) -> bool {
        let (w, h) = self.term_size;
        self.confirm.is_none() && w >= startup::MIN_COLS && h >= startup::MIN_ROWS
    }
}

#[cfg(test)]
mod tests;

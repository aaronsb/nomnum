//! The right-answer explainer: after each right eat of the player's, the
//! message line says why it was right, the way the box after a wrong eat
//! says why that was wrong, for `timings.explainer_secs` of play or until
//! the next right eat replaces it. The Helper's friend's eats and bonus
//! dash grabs leave it alone.

use super::{Game, Pos, rules};

/// Why the player's last right answer was right, while it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Explainer {
    /// The reason, longest form first: the line shows the longest that
    /// fits, `24 = 3×8, a multiple of 3` or `24 = 3×8`.
    pub forms: Vec<String>,
    /// Seconds of play it has left.
    pub secs_left: f32,
}

impl Game {
    /// Why the player's last right answer was right, while it lasts.
    pub fn explainer(&self) -> Option<&Explainer> {
        self.explainer.as_ref()
    }

    /// The player is eating the right answer at `pos`: its reason replaces
    /// whatever showed, for the tuning's time.
    pub(super) fn explain_right(&mut self, pos: Pos) {
        let Some(slot) = self.board.get(pos) else {
            return;
        };
        let forms = rules::right_text(&slot.rule, &slot.value, slot.cell.badge.is_some());
        self.explainer = (!forms.is_empty()).then_some(Explainer {
            forms,
            secs_left: self.cfg.tuning.timings.explainer_secs,
        });
    }

    /// `dt` seconds of play: the reason runs down and goes when its time
    /// is up. Only play runs it, so a pause or a box holds it.
    pub(super) fn tick_explainer(&mut self, dt: f32) {
        if let Some(e) = &mut self.explainer {
            e.secs_left -= dt;
            if e.secs_left <= 0.0 {
                self.explainer = None;
            }
        }
    }
}

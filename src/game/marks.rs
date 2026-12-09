//! The marks bonus: the player's own crosses on wrong numbers raise a
//! multiplier on each right eat's points; a cross on a right answer
//! costs part of it for the rest of the level.

use super::*;

/// The marks bonus as it stands: the player's own crosses, how many sit
/// on wrong numbers, the misses, the multiplier they make, and what it
/// has earned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkBonus {
    /// The player's own crosses on the board (guesses, not proven ones).
    pub marks: u32,
    /// How many of them sit on wrong numbers the player did not eat: the
    /// honest count, which alone raises the multiplier.
    pub wrong: u32,
    /// Crosses put on right answers this level, each placement counted
    /// even if the cross was cleared. Each takes from the multiplier.
    pub misses: u32,
    /// The multiplier on a right eat's points now, in hundredths (130 is
    /// ×1.3).
    pub percent: u64,
    /// Points the multiplier has added this level, over what the eats
    /// alone would have scored.
    pub points: u64,
    /// Wrong numbers the player had crossed out when the level's last
    /// right answer went: what the level-clear box shows. 0 before then.
    pub found: u32,
}

impl Default for MarkBonus {
    /// No crosses: ×1, nothing earned.
    fn default() -> Self {
        MarkBonus {
            marks: 0,
            wrong: 0,
            misses: 0,
            percent: 100,
            points: 0,
            found: 0,
        }
    }
}

impl Game {
    /// The marks bonus: the player's crosses, the honest count of those
    /// on wrong numbers, the misses, the multiplier it makes and what it
    /// has earned this level.
    pub fn mark_bonus(&self) -> MarkBonus {
        let (marks, wrong) = self.board.guesses(&self.eaten_wrong);
        MarkBonus {
            marks,
            wrong,
            misses: self.mark_misses,
            percent: self.cfg.tuning.mark_multiplier(wrong, self.mark_misses),
            points: self.mark_points,
            found: self.marks_found,
        }
    }

    /// A cross the player just placed (`Some`) or cleared (`None`) on
    /// `pos`: placing one on a right answer is a miss, every time.
    pub(super) fn note_cross(&mut self, pos: Pos, mark: Option<Mark>) {
        if mark == Some(Mark::Guess) && self.board.get(pos).is_some_and(|s| s.cell.correct) {
            self.mark_misses += 1;
        }
    }

    /// The player ate the wrong number at `pos`: the game proved it
    /// wrong, so a cross of the player's on it later finds nothing. This
    /// holds at every level, the ones where no red cross is placed too.
    pub(super) fn note_wrong_eat(&mut self, pos: Pos) {
        if !self.eaten_wrong.contains(&pos) {
            self.eaten_wrong.push(pos);
        }
    }

    /// A new level: no misses, no eaten cells, nothing earned.
    pub(super) fn reset_marks(&mut self) {
        self.mark_points = 0;
        self.marks_found = 0;
        self.mark_misses = 0;
        self.eaten_wrong.clear();
    }
}

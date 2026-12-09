//! Power-ups and the bonus dash: taking a power-up, the Helpers' friends,
//! the board cleared into the dash, and what the views show of gates,
//! power-ups and effects.

use nomnum_tuning::PowerUp;

use super::gates::{Effects, Helper};
use super::{
    Footstep, Game, GameEvent, GateBoxView, GateView, HelperView, Motion, Phase, Pos, PowerUpView,
    still,
};

impl Game {
    /// The level's gates, in the order they were dealt; none while every
    /// wall is down in the bonus dash.
    pub fn gates(&self) -> Vec<GateView> {
        if self.board.walls.down() {
            return Vec::new();
        }
        self.gates
            .iter()
            .map(|g| GateView {
                cell: g.edge.cell,
                side: g.edge.side,
                state: g.state,
            })
            .collect()
    }

    /// The gate box, while it is up.
    pub fn gate_box(&self) -> Option<GateBoxView> {
        let b = self.gate_box.as_ref()?;
        let gate = self.gates.get(b.gate)?;
        let cycle = self.cfg.tuning.gates.cycle_secs;
        let index = b.showing(cycle);
        Some(GateBoxView {
            problem: gate.problem.label(),
            showing: b.order[index],
            index,
            count: b.order.len(),
            progress: (b.secs / cycle).fract(),
            tries_left: self.cfg.tuning.gates.tries.saturating_sub(gate.wrong),
        })
    }

    /// The power-ups still waiting in their cells.
    pub fn power_ups(&self) -> Vec<PowerUpView> {
        self.items
            .iter()
            .map(|i| PowerUpView {
                cell: i.cell,
                kind: i.kind,
                badge: i.badge,
            })
            .collect()
    }

    /// The friendly Snarks Helpers brought.
    pub fn helpers(&self) -> Vec<HelperView> {
        self.helpers
            .iter()
            .map(|h| HelperView {
                motion: h.motion,
                frame: h.frame,
                left: h.left,
            })
            .collect()
    }

    /// While a Peek lasts, the right answers within `power_ups.peek_radius`
    /// moves of the Nommer, round walls and shut gates; else none.
    pub fn peeking(&self) -> Vec<Pos> {
        if self.effects.peek_secs <= 0.0 {
            return Vec::new();
        }
        let radius = self.cfg.tuning.power_ups.peek_radius;
        let moves = self.board.walls.distances(self.nommer_pos());
        let w = self.board.w;
        self.board
            .slots()
            .filter(|(p, s)| {
                s.cell.correct && moves[(p.y * w + p.x) as usize].is_some_and(|d| d <= radius)
            })
            .map(|(p, _)| p)
            .collect()
    }

    /// Seconds left in the bonus dash, while it runs.
    pub fn dash_left(&self) -> Option<f32> {
        (self.phase == Phase::BonusDash)
            .then(|| (self.cfg.tuning.power_ups.dash_secs - self.phase_secs).max(0.0))
    }

    /// The Nommer stepped onto `cell`: it takes the power-up there, if
    /// any. In the bonus dash each one also scores, and a Helper brings
    /// no friend, since no right answer is left.
    pub(super) fn take_power_up(&mut self, cell: Pos) {
        let Some(i) = self.items.iter().position(|it| it.cell == cell) else {
            return;
        };
        let item = self.items.remove(i);
        let p = &self.cfg.tuning.power_ups;
        match item.kind {
            PowerUp::Freeze => self.effects.freeze_secs = p.freeze_secs,
            PowerUp::Peek => self.effects.peek_secs = p.peek_secs,
            PowerUp::Shield => self.effects.shield = true,
            PowerUp::Heart => self.lives = (self.lives + 1).min(self.cfg.tuning.lives.max),
            PowerUp::Helper => {
                if self.phase == Phase::Playing {
                    self.helpers.push(Helper {
                        pos: cell,
                        motion: still(cell),
                        elapsed: 0.0,
                        frame: 0,
                        left: item.badge.unwrap_or(0),
                        leaving: false,
                    });
                }
            }
        }
        self.events.push(GameEvent::PowerUp(item.kind));
        if self.phase == Phase::BonusDash {
            let points = p.dash_points_per_level * u64::from(self.level);
            self.add_score(points);
        }
    }

    /// Moves the Helpers' friends along. True if the board was cleared.
    pub(super) fn tick_helpers(&mut self, dt: f32) -> bool {
        let step = self.cfg.tuning.power_ups.helper_step_secs;
        let mut i = 0;
        while i < self.helpers.len() {
            let h = &mut self.helpers[i];
            h.elapsed += dt;
            if h.elapsed >= step {
                h.elapsed -= step;
                if h.leaving {
                    self.helpers.remove(i);
                    continue;
                }
                if self.step_helper(i) {
                    return true;
                }
            }
            let h = &mut self.helpers[i];
            h.motion.progress = (h.elapsed / step).min(1.0);
            i += 1;
        }
        false
    }

    /// One step of Helper friend `i`: on a right answer with some still
    /// to eat, it stops and eats it, for no points; else it steps toward
    /// the nearest right answer round the walls, or, with none left to
    /// eat or none in reach, the nearest way off the board. True if the
    /// board was cleared.
    fn step_helper(&mut self, i: usize) -> bool {
        let h = self.helpers[i];
        let walls = &self.board.walls;
        if h.left > 0 && self.board.get(h.pos).is_some_and(|s| s.cell.correct) {
            self.board.eat_correct(h.pos);
            let h = &mut self.helpers[i];
            h.left -= 1;
            h.motion = still(h.pos);
            self.events.push(GameEvent::HelperAte);
            if self.board.remaining() == 0 {
                self.board_cleared();
                return true;
            }
            return false;
        }
        let moves = walls.distances(h.pos);
        let w = self.board.w;
        let target = (h.left > 0)
            .then(|| {
                self.board
                    .slots()
                    .filter(|(_, s)| s.cell.correct)
                    .filter_map(|(p, _)| Some((p, moves[(p.y * w + p.x) as usize]?)))
                    .min_by_key(|(_, d)| *d)
                    .map(|(p, _)| p)
            })
            .flatten();
        let dir = match target {
            Some(t) => walls.first_steps(h.pos, t).first().copied(),
            None => walls.exit_steps(h.pos).first().copied(),
        };
        let h = &mut self.helpers[i];
        if target.is_none() {
            h.left = 0;
        }
        if let Some(d) = dir {
            let to = h.pos.step(d);
            h.motion = Motion {
                from: h.pos,
                to,
                progress: 0.0,
            };
            h.pos = to;
            h.frame ^= 1;
            h.leaving = !walls.in_bounds(to);
            self.footsteps.push(Footstep::Friend);
        }
        false
    }

    /// The last right answer is gone: the bonus dash if a power-up is
    /// left to grab, else the level is clear. The dash starts with the
    /// level's Helpers, warnings, Freeze and Peek over.
    pub(super) fn board_cleared(&mut self) {
        // The level's play is over, and the last reason with it.
        self.explainer = None;
        if self.items.is_empty() {
            self.level_clear();
            return;
        }
        // The level's play is over: Helpers leave with it, nothing is
        // still to come in, Freeze and Peek end (a Shield waits for its
        // catch), and the Reviver and armed cells go.
        self.helpers.clear();
        self.warnings.clear();
        self.reviver = None;
        self.hatches.clear();
        self.effects = Effects {
            shield: self.effects.shield,
            ..Effects::default()
        };
        self.board.walls.drop_all();
        self.gate_box = None;
        self.phase = Phase::BonusDash;
        self.phase_secs = 0.0;
        self.events.push(GameEvent::BonusDash);
    }

    /// The bonus dash runs: the Nommer walks, nothing else moves, and it
    /// ends when its time is up or no power-up is left.
    pub(super) fn tick_dash(&mut self, dt: f32) {
        self.tick_nommer(dt);
        let dash = self.cfg.tuning.power_ups.dash_secs;
        if self.timed_phase_done(dt, dash) || self.items.is_empty() {
            self.level_clear();
        }
    }
}

//! The computer plays: the attract mode's demo games, and `--autoplay`.
//!
//! After `demo.idle_secs` without a key press on the title or a menu
//! screen, a demo game starts: each one the next mode, at the next of
//! `demo.levels`, on Normal, with the sound effects off. A key press ends
//! it and goes back to exactly the screen it came from; that key does
//! nothing else. So does the end of the demo's time or its game.
//!
//! `--autoplay` starts the computer playing at launch instead, with the
//! sound as set, and starts a new game after each game over; a key press
//! goes to the title screen. Neither ever records a score or asks for a
//! name, and neither changes the config, apart from the startup check,
//! which saves the sound choice as always: every key that could is
//! swallowed.

use std::time::{Duration, Instant};

use nomnum_tuning::Tuning;

use crate::game::{Bot, Challenge, Game, Mode};
use crate::gfx::BoardLayout;
use crate::ui::startup;

use super::{App, Screen, time_seed};

/// Who set the computer playing.
pub(super) enum Origin {
    /// The attract mode, from this menu screen, which a key goes back to.
    Attract(Screen),
    /// `--autoplay`: a key goes to the title screen.
    Autoplay,
}

/// A game the computer is playing.
pub(super) struct Demo {
    pub(super) origin: Origin,
    pub(super) bot: Bot,
    /// Game time since it started.
    elapsed: Duration,
    /// Game time since its game ended.
    over: Duration,
}

impl Demo {
    fn new(origin: Origin, seed: u64, tuning: &Tuning) -> Demo {
        Demo {
            origin,
            bot: Bot::new(seed, &tuning.demo),
            elapsed: Duration::ZERO,
            over: Duration::ZERO,
        }
    }

    /// One game step: the bot's action, then the game's tick. `over`: the
    /// game has ended and its box is showing.
    pub(super) fn step(&mut self, game: &mut Game, over: bool, dt: Duration) {
        if let Some(action) = self.bot.act(game, dt) {
            game.handle(action);
        }
        game.tick(dt);
        self.elapsed += dt;
        if over {
            self.over += dt;
        }
    }

    /// The attract mode's demo, as against `--autoplay`.
    fn is_attract(&self) -> bool {
        matches!(self.origin, Origin::Attract(_))
    }
}

/// The idle timer and the computer's games.
pub(super) struct Attract {
    /// The last key press, or the end of the last demo.
    since: Instant,
    /// Demo games started so far: the next one's mode and level.
    shown: usize,
    /// Games `--autoplay` has started: the next one's mode and seed.
    autoplayed: u64,
    pub(super) demo: Option<Demo>,
    /// Key presses are ignored until then: the end of the last demo, so a
    /// key held down does not go on to move the menu.
    quiet_until: Option<Instant>,
}

impl Attract {
    pub(super) fn new(now: Instant) -> Attract {
        Attract {
            since: now,
            shown: 0,
            autoplayed: 0,
            demo: None,
            quiet_until: None,
        }
    }
}

impl App {
    /// Whether key presses are still ignored at `now`, after a demo.
    pub(super) fn key_quiet(&self, now: Instant) -> bool {
        self.attract.demo.is_none() && self.attract.quiet_until.is_some_and(|until| now < until)
    }

    /// A key was pressed at `now`: restart the idle timer, and end a demo
    /// if one is playing. True when the key ended one, which swallows it.
    pub(super) fn key_ends_demo(&mut self, now: Instant) -> bool {
        self.attract.since = now;
        if self.attract.demo.is_none() {
            return false;
        }
        self.end_demo(now);
        true
    }

    /// Start a demo once the menus have sat idle long enough, and end one
    /// whose time or game is over (`--autoplay` starts its next game).
    pub(super) fn update_attract(&mut self, now: Instant) {
        let d = &self.tuning.demo;
        let Some(demo) = &self.attract.demo else {
            let idle = now.saturating_duration_since(self.attract.since);
            if self.idle_menu() && self.window_fits() && idle.as_secs_f32() >= d.idle_secs {
                self.start_demo();
            }
            return;
        };
        let game_done = demo.over.as_secs_f32() >= d.game_over_secs;
        match demo.origin {
            Origin::Attract(_) if game_done || demo.elapsed.as_secs_f32() >= d.time_limit_secs => {
                self.end_demo(now);
            }
            Origin::Autoplay if game_done => self.screen = self.autoplay_game(),
            _ => {}
        }
    }

    /// Whether the screen is one the attract mode starts from: the title
    /// or a menu, with no question open.
    fn idle_menu(&self) -> bool {
        self.confirm.is_none()
            && matches!(
                self.screen,
                Screen::Title { .. }
                    | Screen::Modes { .. }
                    | Screen::Settings { .. }
                    | Screen::HighScores { .. }
                    | Screen::HowTo
                    | Screen::Bestiary(_)
            )
    }

    /// Whether the window is as big as the game's board was laid out for,
    /// and as the menus need.
    fn window_fits(&self) -> bool {
        let (w, h) = self.term_size;
        let (lw, lh) = self.launch_size;
        w >= lw.max(startup::MIN_COLS) && h >= lh.max(startup::MIN_ROWS)
    }

    /// Put a demo game on screen, keeping the menu it covers.
    fn start_demo(&mut self) {
        let d = &self.tuning.demo;
        let n = self.attract.shown;
        let mode = Mode::ALL[n % Mode::ALL.len()];
        let level = d.levels[n % d.levels.len()];
        self.attract.shown += 1;
        let seed = time_seed();
        let game = self.game_screen(mode, level, seed, Challenge::Normal);
        let back = std::mem::replace(&mut self.screen, game);
        self.attract.demo = Some(Demo::new(Origin::Attract(back), seed, &self.tuning));
    }

    /// Stop the computer's game: back to the menu a demo came from, or to
    /// the title from `--autoplay`. The idle timer starts again.
    fn end_demo(&mut self, now: Instant) {
        if let Some(demo) = self.attract.demo.take() {
            self.screen = match demo.origin {
                Origin::Attract(back) => back,
                Origin::Autoplay => Screen::Title { sel: 0 },
            };
        }
        self.attract.since = now;
        let quiet = Duration::from_secs_f32(self.tuning.demo.key_quiet_secs);
        self.attract.quiet_until = Some(now + quiet);
    }

    /// `--autoplay` at launch: skip the startup check when the window is
    /// big enough for a board, and play with the saved sound choice.
    /// Otherwise the startup check shows, and play starts after it.
    pub(super) fn begin_autoplay(&mut self, (w, h): (u16, u16)) {
        if !startup::big_enough(w, h) || BoardLayout::fit(w, h).is_none() {
            return;
        }
        self.launch_size = (w, h);
        self.start_audio();
        self.screen = self.autoplay_game();
    }

    /// The next `--autoplay` game: `--mode` or each mode in turn, from
    /// `--level` or level 1, on the difficulty set. With `--seed` the
    /// first game takes that seed and each next game the one after.
    pub(super) fn autoplay_game(&mut self) -> Screen {
        let n = self.attract.autoplayed;
        self.attract.autoplayed += 1;
        let mode = self
            .cli
            .mode
            .unwrap_or(Mode::ALL[n as usize % Mode::ALL.len()]);
        let seed = self.cli.seed.map_or_else(time_seed, |s| s.wrapping_add(n));
        let level = self.cli.level.unwrap_or(1);
        let screen = self.game_screen(mode, level, seed, self.config.difficulty);
        self.attract.demo = Some(Demo::new(Origin::Autoplay, seed, &self.tuning));
        screen
    }

    /// Whether a game's sound effects play: not in a demo, which keeps
    /// the menus' quiet; `--autoplay` plays them as set.
    pub(super) fn plays_effects(&self) -> bool {
        !self.attract.demo.as_ref().is_some_and(Demo::is_attract)
    }

    /// The banner the play screen shows while the computer plays.
    pub(super) fn demo_banner(&self) -> Option<&'static str> {
        self.attract.demo.as_ref().map(|demo| match demo.origin {
            Origin::Attract(_) => "DEMO",
            Origin::Autoplay => "AUTOPLAY",
        })
    }
}

#[cfg(test)]
mod tests;

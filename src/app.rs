//! Main loop and screen state machine.
//!
//! The loop polls input until the next tick, advances the game in fixed
//! 1/60 s steps (catching up at most `MAX_CATCH_UP` steps after a stall),
//! sends the game's events to the audio queue, and redraws at 30 fps.

use std::io::stdout;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use color_eyre::Result;
use nomnum_tuning::Tuning;
use ratatui::DefaultTerminal;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    self, Event, KeyEvent, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::{execute, terminal};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::audio::{self, Audio, Intensity, Sfx, Track};
use crate::cli::Cli;
use crate::game::{Action, Challenge, Game, GameConfig, GameEvent, Mode, Phase};
use crate::gfx::wallpaper::Wallpaper;
use crate::gfx::{BoardLayout, BoardSize, Logo, Palette, SextantTest};
use crate::store::{self, Config, ScoreEntry, Scores, Store};
use crate::ui::keys::{self, MenuKey, PlayInput, TextKey};
use crate::ui::play::{PlayCtx, render_play};
use crate::ui::settings::{self, Row, SettingsView};
use crate::ui::startup::{self, StartupView};
use crate::ui::title::{MENU, TitleItem};
use crate::ui::{UiStyle, centered_lines, howto, modes, render_confirm, row, scores};

mod attract;
use attract::Attract;
mod bestiary;
use bestiary::Bestiary;

const TICK: Duration = Duration::from_nanos(1_000_000_000 / 60);
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 30);
/// Most game steps run in one go after a stall (100 ms); the rest is dropped.
const MAX_CATCH_UP: u32 = 6;
const RESIZE_CHECK: Duration = Duration::from_secs(1);
const NOTICE_TIME: Duration = Duration::from_secs(4);
const MAX_NAME: usize = 12;

/// How the program should finish once the terminal is restored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Quit,
    /// The player said the sextant test looked wrong: print the font note.
    NoSextants,
}

/// Spreads the level number over the bits of a level's music seed.
const LEVEL_MIX: u64 = 0x9e37_79b9_7f4a_7c15;

/// What the background music is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MusicState {
    /// `None` = no music.
    track: Option<Track>,
    paused: bool,
    intensity: Intensity,
    /// The quiet cue under the explanation box.
    reflect: bool,
}

impl MusicState {
    const OFF: MusicState = MusicState {
        track: None,
        paused: false,
        intensity: Intensity::Calm,
        reflect: false,
    };
}

/// The sound for a game event. Game over has none of its own: the wrong
/// eat or catch that caused it already made a sound.
pub fn sfx_for(event: GameEvent) -> Option<Sfx> {
    Some(match event {
        GameEvent::Moved | GameEvent::Marked | GameEvent::Unmarked => Sfx::Move,
        GameEvent::CorrectEat => Sfx::Correct,
        GameEvent::WrongEat => Sfx::Wrong,
        GameEvent::SnarkWarning | GameEvent::Hatched => Sfx::Warning,
        GameEvent::Caught => Sfx::Caught,
        GameEvent::LevelClear => Sfx::LevelClear,
        GameEvent::ExtraLife => Sfx::ExtraLife,
        GameEvent::Intermission => Sfx::Intermission,
        GameEvent::GameOver => return None,
        GameEvent::GateKnock => Sfx::Move,
        GameEvent::GateOpened | GameEvent::HelperAte => Sfx::Correct,
        GameEvent::GateMissed | GameEvent::GateSealed => Sfx::Wrong,
        GameEvent::PowerUp(_) | GameEvent::BonusDash => Sfx::ExtraLife,
        GameEvent::Shielded => Sfx::Warning,
    })
}

/// The sound of a step on the board.
pub fn step_sound_for(step: crate::game::Footstep) -> audio::StepSound {
    use crate::game::{Footstep, SnarkKind};
    use audio::StepSound;
    match step {
        Footstep::Snark(SnarkKind::Drifter) => StepSound::Drifter,
        Footstep::Snark(SnarkKind::Hopper) => StepSound::Hopper,
        Footstep::Snark(SnarkKind::Stalker) => StepSound::Stalker,
        Footstep::Snark(SnarkKind::Scrambler) => StepSound::Scrambler,
        Footstep::Crouch => StepSound::Crouch,
        Footstep::Leap => StepSound::Leap,
        Footstep::Reviver => StepSound::Shimmer,
        Footstep::Friend => StepSound::Chirp,
    }
}

/// The board for a new game: the setting's size on the terminal the
/// startup check passed at. That check found a board that fits there, so
/// if a tuned normal grid would not, the game falls back to that one.
fn board_layout(size: BoardSize, tuning: &Tuning, launch: (u16, u16)) -> BoardLayout {
    let (cols, rows) = launch;
    BoardLayout::for_setting(size, tuning.board.normal_grid, cols, rows)
        .or_else(|| BoardLayout::fit(cols, rows))
        .expect("the startup check passed at the launch size")
}

/// Set up the terminal, run the game, and put the terminal back.
pub fn run(cli: Cli) -> Result<Outcome> {
    let store = Store::open();
    let config = store.load_config();
    let scores = store.load_scores();
    // Enumerate before the TUI starts: audio back ends may print to stderr.
    let devices = audio::list_devices();

    let mut terminal = ratatui::init();
    let kitty_keys = push_keyboard_flags();
    let app = App::new(cli, store, config, scores, devices);
    let result = app.run(&mut terminal);
    if kitty_keys {
        pop_keyboard_flags();
    }
    ratatui::restore();
    result
}

static KEYBOARD_PUSHED: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK: Once = Once::new();

/// Turn on the kitty keyboard protocol's "disambiguate" flag, so Esc and
/// other keys arrive unambiguously. Kitty keeps flags per screen, so this
/// runs after entering the alternate screen and is popped before leaving.
fn push_keyboard_flags() -> bool {
    if !matches!(terminal::supports_keyboard_enhancement(), Ok(true)) {
        return false;
    }
    let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES;
    if execute!(stdout(), PushKeyboardEnhancementFlags(flags)).is_err() {
        return false;
    }
    KEYBOARD_PUSHED.store(true, Ordering::SeqCst);
    // Pop the flags before ratatui's hook leaves the alternate screen.
    PANIC_HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            pop_keyboard_flags();
            previous(info);
        }));
    });
    true
}

fn pop_keyboard_flags() {
    if KEYBOARD_PUSHED.swap(false, Ordering::SeqCst) {
        let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
    }
}

fn time_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5eed)
}

/// A game in progress, through to the game-over screen.
struct Play {
    game: Game,
    /// The game's seed; each level's music and border motif are picked
    /// from it and the level number.
    seed: u64,
    /// The board's size, fixed when the game started.
    layout: BoardLayout,
    /// The board may have a border: it is the Normal size.
    bordered: bool,
    /// The game reached `GameOver`; input now goes to the name entry.
    over: bool,
    /// The name being typed, when the score made the top ten.
    name: Option<String>,
    /// The window is smaller than at launch; the game is frozen.
    too_small: bool,
    /// The window is bigger than at launch (the notice was shown).
    grown: bool,
}

enum Screen {
    Startup {
        sound_sel: usize,
    },
    Title {
        sel: usize,
    },
    Modes {
        sel: usize,
    },
    Play(Box<Play>),
    HighScores {
        mode: usize,
        highlight: Option<usize>,
    },
    HowTo,
    /// Meet the Snarks.
    Bestiary(Box<Bestiary>),
    Settings {
        sel: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Confirm {
    ToMenu,
    QuitApp,
}

impl Confirm {
    fn question(self) -> &'static str {
        match self {
            Confirm::ToMenu => "Stop this game and go back to the menu?",
            Confirm::QuitApp => "Quit nomnum?",
        }
    }
}

struct App {
    cli: Cli,
    store: Store,
    config: Config,
    scores: Scores,
    devices: Vec<String>,
    /// `None` until the startup check, and when "No sound" is chosen.
    audio: Option<Audio>,
    /// Master mute from `--mute`.
    muted: bool,
    /// The music state last sent to `audio`, so commands go out only on
    /// a change. `None` forces a resend.
    music_sent: Option<MusicState>,
    palette: Palette,
    style: UiStyle,
    screen: Screen,
    confirm: Option<Confirm>,
    /// Terminal size when the startup check passed. Every game's board
    /// is laid out for it, and play pauses while the window is smaller.
    launch_size: (u16, u16),
    /// Terminal size at the last frame.
    term_size: (u16, u16),
    notice: Option<(String, Instant)>,
    /// Shown on the settings screen when saving fails.
    settings_error: Option<String>,
    last_name: String,
    start: Instant,
    /// Game steps taken, which time the animation while the computer
    /// plays, so a recording repeats (see `anim_time`).
    steps: u64,
    outcome: Option<Outcome>,
    /// The numbers every game is started with, the demo's included.
    tuning: Tuning,
    /// The idle timer and the computer's games (see `attract`).
    attract: Attract,
}

impl App {
    fn new(cli: Cli, store: Store, config: Config, scores: Scores, devices: Vec<String>) -> App {
        let palette = Palette::new(config.color.depth(), config.theme);
        let style = UiStyle::new(config.theme);
        let sound_sel = settings::sound_index(&config, &devices);
        App {
            muted: cli.mute,
            cli,
            store,
            config,
            scores,
            devices,
            audio: None,
            music_sent: None,
            palette,
            style,
            screen: Screen::Startup { sound_sel },
            confirm: None,
            launch_size: (startup::MIN_COLS, startup::MIN_ROWS),
            term_size: terminal::size().unwrap_or((0, 0)),
            notice: None,
            settings_error: None,
            last_name: String::new(),
            start: Instant::now(),
            steps: 0,
            outcome: None,
            tuning: Tuning::default(),
            attract: Attract::new(Instant::now()),
        }
    }

    fn run(mut self, terminal: &mut DefaultTerminal) -> Result<Outcome> {
        if self.cli.autoplay {
            self.begin_autoplay(self.term_size);
        }
        let mut last = Instant::now();
        let mut acc = Duration::ZERO;
        let mut next_frame = Instant::now();
        let mut next_size_check = Instant::now() + RESIZE_CHECK;
        loop {
            if let Some(outcome) = self.outcome.take() {
                return Ok(outcome);
            }
            let now = Instant::now();
            // `--autoplay` draws by game steps while it plays (below).
            let stepped = self.cli.autoplay && self.ticking();
            if now >= next_frame && !stepped {
                self.draw(terminal)?;
                next_frame += FRAME;
                if next_frame <= now {
                    next_frame = now + FRAME;
                }
            }

            let next_tick = last + TICK.saturating_sub(acc);
            let wait = next_frame
                .min(next_tick)
                .saturating_duration_since(Instant::now());
            if event::poll(wait)? {
                self.handle_event(event::read()?);
                while event::poll(Duration::ZERO)? {
                    self.handle_event(event::read()?);
                }
            }

            let now = Instant::now();
            if self.ticking() {
                acc += now - last;
                let mut steps = 0;
                while acc >= TICK {
                    if steps == MAX_CATCH_UP {
                        acc = Duration::ZERO;
                        break;
                    }
                    self.step(TICK);
                    if self.cli.autoplay && self.steps.is_multiple_of(2) {
                        self.draw(terminal)?;
                    }
                    acc -= TICK;
                    steps += 1;
                }
            } else {
                acc = Duration::ZERO;
            }
            last = now;

            self.after_update();
            self.update_attract(now);
            if now >= next_size_check {
                self.check_size();
                next_size_check = now + RESIZE_CHECK;
            }
        }
    }

    fn draw(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        terminal.draw(|f| {
            let area = f.area();
            self.term_size = (area.width, area.height);
            self.render(area, f.buffer_mut());
        })?;
        Ok(())
    }

    /// Whether game time runs now. The size test against the last frame
    /// keeps the game from running unseen before the next size check
    /// pauses it. A game the computer plays runs on past its end, while
    /// its game-over box shows.
    fn ticking(&self) -> bool {
        let (w, h) = self.term_size;
        let (lw, lh) = self.launch_size;
        match &self.screen {
            Screen::Play(play) => {
                self.confirm.is_none()
                    && (!play.over || self.attract.demo.is_some())
                    && !play.too_small
                    && w >= lw
                    && h >= lh
            }
            Screen::Bestiary(_) => self.bestiary_ticking(),
            _ => false,
        }
    }

    /// The effects to play for these game events: none in a demo.
    fn effects_to_play(&self, events: Vec<GameEvent>) -> Vec<Sfx> {
        if !self.plays_effects() {
            return vec![];
        }
        events.into_iter().filter_map(sfx_for).collect()
    }

    /// The step sounds to play for these steps: none in a demo, like the
    /// effects.
    fn steps_to_play(&self, steps: Vec<crate::game::Footstep>) -> Vec<audio::StepSound> {
        if !self.plays_effects() {
            return vec![];
        }
        steps.into_iter().map(step_sound_for).collect()
    }

    /// One game step, with the computer's move first when it plays.
    fn step(&mut self, dt: Duration) {
        self.steps += 1;
        let play = match &mut self.screen {
            Screen::Play(play) => play,
            Screen::Bestiary(b) => return b.field.tick(dt),
            _ => return,
        };
        match self.attract.demo.as_mut() {
            Some(demo) => demo.step(&mut play.game, play.over, dt),
            None => play.game.tick(dt),
        }
    }

    /// Play the game's sounds, spot game over, and expire the notice. A
    /// demo plays no effects, and a game the computer plays never asks
    /// for a name for the high scores.
    fn after_update(&mut self) {
        self.sync_music();
        let scoring = self.attract.demo.is_none();
        let (events, steps) = match &mut self.screen {
            Screen::Play(play) => (play.game.take_events(), play.game.take_footsteps()),
            _ => (vec![], vec![]),
        };
        let sounds = self.effects_to_play(events);
        let steps = self.steps_to_play(steps);
        if let Some(audio) = self.audio.as_mut() {
            for sfx in sounds {
                audio.play(sfx);
            }
            for step in steps {
                audio.play_step(step);
            }
        }
        if let Screen::Play(play) = &mut self.screen
            && !play.over
            && *play.game.phase() == Phase::GameOver
        {
            play.over = true;
            if scoring && self.scores.qualifies(play.game.mode(), play.game.score()) {
                play.name = Some(self.last_name.clone());
            }
        }
        if self
            .notice
            .as_ref()
            .is_some_and(|(_, until)| Instant::now() >= *until)
        {
            self.notice = None;
        }
    }

    fn show_notice(&mut self, text: &str) {
        self.notice = Some((text.to_string(), Instant::now() + NOTICE_TIME));
    }

    /// The once-a-second size check during play. Smaller than at launch:
    /// pause and freeze until restored. Bigger: say the board stays put.
    fn check_size(&mut self) {
        if let Ok(size) = terminal::size() {
            self.apply_size(size);
        }
    }

    /// `check_size` for a window of this size. A game the computer plays
    /// takes the growth without the notice: nobody started that game.
    fn apply_size(&mut self, (w, h): (u16, u16)) {
        let Screen::Play(play) = &mut self.screen else {
            return;
        };
        let (lw, lh) = self.launch_size;
        let small = w < lw || h < lh;
        if small && !play.too_small && !play.over && *play.game.phase() == Phase::Playing {
            play.game.handle(Action::TogglePause);
        }
        play.too_small = small;
        let bigger = !small && (w > lw || h > lh);
        let newly_bigger = bigger && !play.grown;
        play.grown = bigger;
        if newly_bigger && self.attract.demo.is_none() {
            self.show_notice("The window got bigger. The board stays the same size.");
        }
    }

    /// The status line's note about sound, or `None` when all is on.
    fn sound_note(&self) -> Option<&'static str> {
        let available = self.audio.as_ref().is_some_and(Audio::available);
        let c = &self.config;
        sound_note_for(self.muted || !available, c.music, c.ambience, c.sfx)
    }

    /// What the music should be doing on the current screen.
    fn wanted_music(&self) -> MusicState {
        match &self.screen {
            Screen::Startup { .. } => MusicState::OFF,
            Screen::Play(play) => {
                let phase = play.game.phase();
                if play.over || *phase == Phase::GameOver {
                    return MusicState::OFF;
                }
                // Hold the music while play is frozen: paused, reading an
                // explanation or a gate's problem, the level-clear and
                // intermission jingles, the quit confirm, or a too-small
                // window. Only the explanation plays a cue of its own over
                // the held music. The bonus dash hurries.
                let held = self.confirm.is_some()
                    || play.too_small
                    || matches!(
                        phase,
                        Phase::Paused
                            | Phase::Explaining(_)
                            | Phase::Gate
                            | Phase::LevelClear
                            | Phase::Intermission
                    );
                let hurry = *phase == Phase::BonusDash
                    || (*phase == Phase::Playing
                        && play.game.tuning().hurry(play.game.remaining()));
                MusicState {
                    // A new level is a new track, so its music starts
                    // afresh with a tune.
                    track: Some(Track::Play(
                        play.seed ^ u64::from(play.game.level()).wrapping_mul(LEVEL_MIX),
                    )),
                    paused: held,
                    intensity: if hurry {
                        Intensity::Hurry
                    } else {
                        Intensity::Calm
                    },
                    reflect: matches!(phase, Phase::Explaining(_)),
                }
            }
            // The menus' tune, held under the explanation box's quiet cue
            // while the field notes are open.
            Screen::Bestiary(b) => MusicState {
                track: Some(Track::Title),
                paused: false,
                intensity: Intensity::Calm,
                reflect: b.notes.is_some(),
            },
            _ => MusicState {
                track: Some(Track::Title),
                paused: false,
                intensity: Intensity::Calm,
                reflect: false,
            },
        }
    }

    /// Send the music commands for any change since the last call.
    fn sync_music(&mut self) {
        let want = self.wanted_music();
        let Some(audio) = self.audio.as_mut() else {
            return;
        };
        let sent = self.music_sent;
        if sent.map(|s| s.track) != Some(want.track) {
            match want.track {
                Some(track) => audio.play_music(track),
                None => audio.stop_music(),
            }
        }
        if sent.map(|s| s.intensity) != Some(want.intensity) {
            audio.set_intensity(want.intensity);
        }
        if sent.map(|s| s.paused) != Some(want.paused) {
            audio.set_music_paused(want.paused);
        }
        if sent.map(|s| s.reflect) != Some(want.reflect) {
            audio.set_reflect(want.reflect);
        }
        self.music_sent = Some(want);
    }

    /// (Re)open the audio output for the configured device.
    fn start_audio(&mut self) {
        self.audio = None; // close the old device first
        if self.config.sound && !self.devices.is_empty() {
            self.audio = Some(Audio::start(
                self.config.audio_device.as_deref(),
                self.config.volume,
                self.muted,
            ));
            self.apply_sound_toggles();
        }
        self.music_sent = None;
    }

    /// Pass the music, ambience and effects settings to the output.
    fn apply_sound_toggles(&mut self) {
        if let Some(audio) = self.audio.as_mut() {
            audio.set_music_muted(!self.config.music);
            audio.set_ambience_muted(!self.config.ambience);
            audio.set_sfx_muted(!self.config.sfx);
        }
    }

    fn save_config(&mut self) {
        self.settings_error = match self.store.save_config(&self.config) {
            Ok(()) => None,
            Err(_) => Some("Could not save settings.".into()),
        };
    }

    /// A game for the player, as the flags and settings say.
    fn new_game(&self, mode: Mode) -> Screen {
        let seed = self.cli.seed.unwrap_or_else(time_seed);
        let level = self.cli.level.unwrap_or(1);
        self.game_screen(mode, level, seed, self.config.difficulty)
    }

    fn game_screen(
        &self,
        mode: Mode,
        start_level: u32,
        seed: u64,
        difficulty: Challenge,
    ) -> Screen {
        let tuning = self.tuning.clone();
        let layout = board_layout(self.config.board, &tuning, self.launch_size);
        let game = Game::new(GameConfig {
            mode,
            start_level,
            seed,
            grid_w: layout.grid_w,
            grid_h: layout.grid_h,
            tuning,
            hints: self.config.hints,
            difficulty,
        });
        Screen::Play(Box::new(Play {
            game,
            seed,
            layout,
            bordered: self.config.board == BoardSize::Normal,
            over: false,
            name: None,
            too_small: false,
            grown: false,
        }))
    }

    fn handle_event(&mut self, event: Event) {
        let Event::Key(key) = event else {
            return;
        };
        if !keys::is_press(&key) {
            return;
        }
        if keys::is_ctrl_c(&key) {
            self.outcome = Some(Outcome::Quit);
            return;
        }
        let now = Instant::now();
        if self.key_quiet(now) || self.key_ends_demo(now) {
            return;
        }
        if let Some(confirm) = self.confirm {
            if let Some(yes) = keys::confirm_key(&key) {
                self.confirm = None;
                if yes {
                    match confirm {
                        Confirm::ToMenu => self.screen = Screen::Title { sel: 0 },
                        Confirm::QuitApp => self.outcome = Some(Outcome::Quit),
                    }
                }
            }
            return;
        }
        let screen = std::mem::replace(&mut self.screen, Screen::HowTo);
        self.screen = self.handle_key(screen, key);
    }

    /// Handle a key on `screen` and return the screen to show next.
    fn handle_key(&mut self, screen: Screen, key: KeyEvent) -> Screen {
        match screen {
            Screen::Startup { sound_sel } => self.startup_key(sound_sel, key),
            Screen::Title { sel } => match keys::menu_key(&key) {
                Some(MenuKey::Up) => Screen::Title {
                    sel: (sel + MENU.len() - 1) % MENU.len(),
                },
                Some(MenuKey::Down) => Screen::Title {
                    sel: (sel + 1) % MENU.len(),
                },
                Some(MenuKey::Select) => match MENU[sel].0 {
                    TitleItem::Play => Screen::Modes { sel: 0 },
                    TitleItem::HowTo => Screen::HowTo,
                    TitleItem::Bestiary => self.bestiary_screen(),
                    TitleItem::HighScores => Screen::HighScores {
                        mode: 0,
                        highlight: None,
                    },
                    TitleItem::Settings => Screen::Settings { sel: 0 },
                    TitleItem::Quit => {
                        self.confirm = Some(Confirm::QuitApp);
                        Screen::Title { sel }
                    }
                },
                Some(MenuKey::Back) => {
                    self.confirm = Some(Confirm::QuitApp);
                    Screen::Title { sel }
                }
                _ => Screen::Title { sel },
            },
            Screen::Modes { sel } => {
                let n = Mode::ALL.len();
                match keys::menu_key(&key) {
                    Some(MenuKey::Up) => Screen::Modes {
                        sel: (sel + n - 1) % n,
                    },
                    Some(MenuKey::Down) => Screen::Modes { sel: (sel + 1) % n },
                    Some(MenuKey::Select) => self.new_game(Mode::ALL[sel]),
                    Some(MenuKey::Back) => Screen::Title { sel: 0 },
                    _ => Screen::Modes { sel },
                }
            }
            Screen::Play(play) => self.play_key(play, key),
            Screen::HighScores { mode, highlight } => {
                let n = Mode::ALL.len();
                match keys::menu_key(&key) {
                    Some(MenuKey::Left | MenuKey::Up) => Screen::HighScores {
                        mode: (mode + n - 1) % n,
                        highlight: None,
                    },
                    Some(MenuKey::Right | MenuKey::Down) => Screen::HighScores {
                        mode: (mode + 1) % n,
                        highlight: None,
                    },
                    Some(MenuKey::Select | MenuKey::Back) => Screen::Title { sel: 3 },
                    None => Screen::HighScores { mode, highlight },
                }
            }
            Screen::HowTo => match keys::menu_key(&key) {
                Some(MenuKey::Select | MenuKey::Back) => Screen::Title { sel: 1 },
                _ => Screen::HowTo,
            },
            Screen::Bestiary(b) => self.bestiary_key(b, key),
            Screen::Settings { sel } => self.settings_key(sel, key),
        }
    }

    fn startup_key(&mut self, sound_sel: usize, key: KeyEvent) -> Screen {
        let options = self.devices.len() + 1;
        let (w, h) = self.term_size;
        match keys::menu_key(&key) {
            Some(MenuKey::Up) => Screen::Startup {
                sound_sel: sound_sel.saturating_sub(1),
            },
            Some(MenuKey::Down) => Screen::Startup {
                sound_sel: (sound_sel + 1).min(options - 1),
            },
            Some(MenuKey::Back) => {
                // Too small means they never saw the test: just quit.
                self.outcome = Some(if startup::big_enough(w, h) {
                    Outcome::NoSextants
                } else {
                    Outcome::Quit
                });
                Screen::Startup { sound_sel }
            }
            Some(MenuKey::Select) => {
                if !startup::big_enough(w, h) || BoardLayout::fit(w, h).is_none() {
                    return Screen::Startup { sound_sel };
                }
                self.launch_size = (w, h);
                let choice = settings::sound_options(&self.devices)[sound_sel];
                settings::set_sound(&mut self.config, choice);
                self.save_config();
                self.start_audio();
                match (self.cli.mode, self.cli.level) {
                    _ if self.cli.autoplay => self.autoplay_game(),
                    (Some(mode), _) => self.new_game(mode),
                    (None, Some(_)) => Screen::Modes { sel: 0 },
                    (None, None) => Screen::Title { sel: 0 },
                }
            }
            _ => Screen::Startup { sound_sel },
        }
    }

    fn play_key(&mut self, mut play: Box<Play>, key: KeyEvent) -> Screen {
        let mode_index = Mode::ALL
            .iter()
            .position(|m| *m == play.game.mode())
            .unwrap_or(0);
        if play.over {
            match play.name.as_mut() {
                Some(name) => match keys::text_key(&key) {
                    Some(TextKey::Char(c)) if name.chars().count() < MAX_NAME => name.push(c),
                    Some(TextKey::Backspace) => {
                        name.pop();
                    }
                    Some(TextKey::Done) => {
                        let rank = self.save_score(&play.game, name.trim());
                        return Screen::HighScores {
                            mode: mode_index,
                            highlight: rank,
                        };
                    }
                    _ => {}
                },
                None => match keys::menu_key(&key) {
                    Some(MenuKey::Select) => {
                        return Screen::HighScores {
                            mode: mode_index,
                            highlight: None,
                        };
                    }
                    Some(MenuKey::Back) => return Screen::Title { sel: 0 },
                    _ => {}
                },
            }
            return Screen::Play(play);
        }

        let playing = *play.game.phase() == Phase::Playing;
        match keys::gate_keys(play.game.phase(), &key, keys::play_input(&key, playing)) {
            Some(PlayInput::Quit) => self.confirm = Some(Confirm::ToMenu),
            Some(PlayInput::ToggleMusic) => {
                self.config.music = !self.config.music;
                self.apply_sound_toggles();
                self.save_config();
            }
            Some(PlayInput::ToggleSfx) => {
                self.config.sfx = !self.config.sfx;
                self.apply_sound_toggles();
                self.save_config();
            }
            Some(PlayInput::Game(action)) if !play.too_small => {
                if let Some(action) = keys::route_action(play.game.phase(), action) {
                    play.game.handle(action);
                }
            }
            _ => {}
        }
        Screen::Play(play)
    }

    /// Add the score to the table and save it. Returns its place.
    fn save_score(&mut self, game: &Game, name: &str) -> Option<usize> {
        let name = if name.is_empty() { "Player" } else { name };
        self.last_name = name.to_string();
        let entry = ScoreEntry {
            name: name.to_string(),
            score: game.score(),
            level: game.level(),
            date: store::today(),
            difficulty: game.difficulty(),
        };
        let rank = self.scores.insert(game.mode(), entry);
        if self.store.save_scores(&self.scores).is_err() {
            self.show_notice("Could not save the high scores.");
        }
        rank
    }

    fn settings_key(&mut self, sel: usize, key: KeyEvent) -> Screen {
        let n = settings::ROWS.len();
        let row = settings::ROWS[sel];
        let delta = match keys::menu_key(&key) {
            Some(MenuKey::Up) => {
                return Screen::Settings {
                    sel: (sel + n - 1) % n,
                };
            }
            Some(MenuKey::Down) => return Screen::Settings { sel: (sel + 1) % n },
            Some(MenuKey::Back) => return Screen::Title { sel: 4 },
            Some(MenuKey::Select) if row == Row::Back => return Screen::Title { sel: 4 },
            Some(MenuKey::Left) => -1,
            Some(MenuKey::Right | MenuKey::Select) => 1,
            None => return Screen::Settings { sel },
        };
        if settings::adjust(&mut self.config, row, delta, &self.devices) {
            match row {
                Row::Color | Row::Theme => {
                    self.palette = Palette::new(self.config.color.depth(), self.config.theme);
                    self.style = UiStyle::new(self.config.theme);
                }
                Row::Volume => {
                    if let Some(audio) = self.audio.as_mut() {
                        audio.set_volume(self.config.volume);
                    }
                }
                Row::Sound => self.start_audio(),
                Row::Music | Row::Ambience | Row::Effects => self.apply_sound_toggles(),
                // The board size and difficulty are read when the next
                // game starts.
                Row::Difficulty | Row::Smooth | Row::Hints | Row::Board | Row::Back => {}
            }
            self.save_config();
        }
        Screen::Settings { sel }
    }

    fn render(&self, area: Rect, buf: &mut Buffer) {
        let st = &self.style;
        let need = match self.screen {
            Screen::Startup { .. } => (startup::MIN_COLS, startup::MIN_ROWS),
            Screen::Play(_) => self.launch_size,
            _ => (startup::MIN_COLS, startup::MIN_ROWS),
        };
        if area.width < need.0 || area.height < need.1 {
            let extra = match self.screen {
                Screen::Play(_) => "The game is paused until then.",
                Screen::Startup { .. } => "(Q quits)",
                _ => "",
            };
            startup::render_too_small(area, buf, need, extra, st);
            // The same wallpaper as the menus, round the message.
            Wallpaper {
                palette: &self.palette,
                keep_clear: &[],
                ink: &[],
            }
            .render(area, buf);
            return;
        }

        self.draw_screen(&self.screen, area, buf);
        if let (Screen::Play(play), Some(label)) = (&self.screen, self.demo_banner()) {
            crate::ui::attract::render_banner(area, buf, play.layout, play.bordered, label, st);
        }

        if !matches!(self.screen, Screen::Play(_))
            && let Some((text, _)) = &self.notice
        {
            let line = Line::styled(text.clone(), st.bad);
            centered_lines(row(area, area.height.saturating_sub(2)), buf, vec![line]);
        }
        if let Some(confirm) = self.confirm {
            render_confirm(area, buf, confirm.question(), st);
        }

        if let Some(choices) = self.wallpaper_choices() {
            let ink: Vec<Buffer> = choices
                .iter()
                .map(|screen| {
                    let mut b = Buffer::empty(area);
                    self.draw_screen(screen, area, &mut b);
                    b
                })
                .collect();
            let keep_clear = match self.screen {
                Screen::Title { .. } => vec![crate::ui::title::logo_area(area)],
                _ => vec![],
            };
            Wallpaper {
                palette: &self.palette,
                keep_clear: &keep_clear,
                ink: &ink,
            }
            .render(area, buf);
        }
    }

    /// The menu screens get a faint wallpaper in the space they leave
    /// empty; not play, where it would compete with the board, nor
    /// startup, where it would muddle the sextant test. For a menu this
    /// is the screen with each choice selected in turn, whose ink the
    /// wallpaper also keeps clear of, so it stays put while the selection
    /// moves. `None`: no wallpaper.
    fn wallpaper_choices(&self) -> Option<Vec<Screen>> {
        match self.screen {
            Screen::Title { .. } => {
                Some((0..MENU.len()).map(|sel| Screen::Title { sel }).collect())
            }
            Screen::Modes { .. } => Some(
                (0..Mode::ALL.len())
                    .map(|sel| Screen::Modes { sel })
                    .collect(),
            ),
            Screen::Settings { .. } => Some(
                (0..settings::ROWS.len())
                    .map(|sel| Screen::Settings { sel })
                    .collect(),
            ),
            Screen::HowTo | Screen::HighScores { .. } => Some(vec![]),
            // Meet the Snarks looks like play, on play's backdrop.
            Screen::Startup { .. } | Screen::Play(_) | Screen::Bestiary(_) => None,
        }
    }

    /// Draw `screen` alone, without the notice line, a confirm box or the
    /// wallpaper.
    /// The time that drives blinks, flashes and wobbles, in seconds: the
    /// wall clock, except while the computer plays, when it is game time
    /// (the steps taken), so the same game draws the same frames.
    fn anim_time(&self) -> f32 {
        if self.attract.demo.is_some() {
            self.steps as f32 * TICK.as_secs_f32()
        } else {
            self.start.elapsed().as_secs_f32()
        }
    }

    fn draw_screen(&self, screen: &Screen, area: Rect, buf: &mut Buffer) {
        let st = &self.style;
        let time = self.anim_time();
        let smooth = self.config.smooth;
        let logo = || Logo {
            palette: &self.palette,
            time,
        };
        match screen {
            Screen::Startup { sound_sel } => {
                let view = StartupView {
                    devices: &self.devices,
                    sound_sel: *sound_sel,
                };
                let test = SextantTest {
                    palette: &self.palette,
                    smooth,
                };
                startup::render(area, buf, &view, test, st);
            }
            Screen::Title { sel } => crate::ui::title::render(area, buf, *sel, logo(), st),
            Screen::Modes { sel } => {
                let view = modes::ModesView {
                    selected: *sel,
                    start_level: self.cli.level.unwrap_or(1),
                    difficulty: self.config.difficulty,
                };
                modes::render(area, buf, &view, st);
            }
            Screen::Play(play) => {
                let ctx = PlayCtx {
                    layout: play.layout,
                    palette: &self.palette,
                    time,
                    smooth,
                    border_seed: play.bordered.then_some(play.seed),
                    sound_note: self.sound_note(),
                    notice: self.notice.as_ref().map(|(text, _)| text.as_str()),
                    name_entry: play.name.as_deref(),
                    style: st,
                };
                render_play(area, buf, &play.game, &ctx);
            }
            Screen::HighScores { mode, highlight } => {
                let mode = Mode::ALL[*mode];
                scores::render(area, buf, mode, self.scores.top(mode), *highlight, st);
            }
            Screen::HowTo => howto::render(area, buf, st),
            Screen::Bestiary(b) => {
                let view = crate::ui::bestiary::BestiaryView {
                    field: &b.field,
                    layout: b.layout,
                    palette: &self.palette,
                    tuning: &self.tuning,
                    time,
                    smooth,
                    notes: b.notes.map(|(spec, opened)| (spec, time - opened)),
                    style: st,
                };
                crate::ui::bestiary::render(area, buf, &view);
            }
            Screen::Settings { sel } => {
                let view = SettingsView {
                    selected: *sel,
                    config: &self.config,
                    devices: &self.devices,
                    message: self.settings_error.as_deref(),
                };
                settings::render(area, buf, &view, st);
            }
        }
    }
}

/// What the status line says is off: "sound off" only when nothing
/// plays, else the settings that are off (the ambience has no note of
/// its own: it is on or the sound is off).
fn sound_note_for(silent: bool, music: bool, ambience: bool, sfx: bool) -> Option<&'static str> {
    match (silent || !(music || ambience || sfx), music, sfx) {
        (true, _, _) => Some("sound off"),
        (false, false, false) => Some("music and effects off"),
        (false, false, true) => Some("music off"),
        (false, true, false) => Some("effects off"),
        (false, true, true) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_note_names_what_is_off() {
        // (music, ambience, effects) -> the note, with the sound available.
        let cases = [
            ((true, true, true), None),
            ((false, true, true), Some("music off")),
            ((true, false, true), None),
            ((true, true, false), Some("effects off")),
            ((false, false, true), Some("music off")),
            ((false, true, false), Some("music and effects off")),
            ((true, false, false), Some("effects off")),
            ((false, false, false), Some("sound off")),
        ];
        for ((m, a, e), note) in cases {
            assert_eq!(sound_note_for(false, m, a, e), note, "{m} {a} {e}");
            // Muted or no device: silent whatever the settings say.
            assert_eq!(sound_note_for(true, m, a, e), Some("sound off"));
        }
    }

    #[test]
    fn every_event_maps_to_its_sound() {
        let cases = [
            (GameEvent::Moved, Some(Sfx::Move)),
            (GameEvent::CorrectEat, Some(Sfx::Correct)),
            (GameEvent::WrongEat, Some(Sfx::Wrong)),
            (GameEvent::SnarkWarning, Some(Sfx::Warning)),
            (GameEvent::Caught, Some(Sfx::Caught)),
            (GameEvent::LevelClear, Some(Sfx::LevelClear)),
            (GameEvent::ExtraLife, Some(Sfx::ExtraLife)),
            (GameEvent::Intermission, Some(Sfx::Intermission)),
            (GameEvent::GameOver, None),
            (GameEvent::Marked, Some(Sfx::Move)),
            (GameEvent::Unmarked, Some(Sfx::Move)),
            (GameEvent::Hatched, Some(Sfx::Warning)),
            (GameEvent::GateKnock, Some(Sfx::Move)),
            (GameEvent::GateOpened, Some(Sfx::Correct)),
            (GameEvent::GateMissed, Some(Sfx::Wrong)),
            (GameEvent::GateSealed, Some(Sfx::Wrong)),
            (
                GameEvent::PowerUp(crate::game::PowerUp::Heart),
                Some(Sfx::ExtraLife),
            ),
            (GameEvent::Shielded, Some(Sfx::Warning)),
            (GameEvent::HelperAte, Some(Sfx::Correct)),
            (GameEvent::BonusDash, Some(Sfx::ExtraLife)),
        ];

        for (event, sfx) in cases {
            assert_eq!(sfx_for(event), sfx, "{event:?}");
        }
        // Every effect except none is reachable from some event.
        for sfx in Sfx::ALL {
            assert!(cases.iter().any(|(_, s)| *s == Some(sfx)), "{sfx:?}");
        }
    }

    #[test]
    fn every_footstep_maps_to_its_sound() {
        use crate::game::{Footstep, SnarkKind};
        use audio::StepSound;
        let cases = [
            (Footstep::Snark(SnarkKind::Drifter), StepSound::Drifter),
            (Footstep::Snark(SnarkKind::Hopper), StepSound::Hopper),
            (Footstep::Snark(SnarkKind::Stalker), StepSound::Stalker),
            (Footstep::Snark(SnarkKind::Scrambler), StepSound::Scrambler),
            (Footstep::Crouch, StepSound::Crouch),
            (Footstep::Leap, StepSound::Leap),
            (Footstep::Reviver, StepSound::Shimmer),
            (Footstep::Friend, StepSound::Chirp),
        ];
        for (step, sound) in cases {
            assert_eq!(step_sound_for(step), sound, "{step:?}");
        }
        for sound in StepSound::ALL {
            assert!(cases.iter().any(|(_, s)| *s == sound), "{sound:?}");
        }
    }

    /// `board_layout`, which `new_game` calls with the board-size setting
    /// on every start (the menu, or `--mode` straight from the startup
    /// check), gives the fixed normal grid or the fitted one.
    #[test]
    fn new_games_follow_the_board_size_setting() {
        let t = Tuning::default();
        let layout = |size| board_layout(size, &t, (200, 60));
        assert_eq!(
            layout(BoardSize::Normal),
            BoardLayout {
                grid_w: 6,
                grid_h: 5
            }
        );
        assert_eq!(
            layout(BoardSize::Large),
            BoardLayout {
                grid_w: 18,
                grid_h: 14
            }
        );
        // A tuned normal grid too big for the launch size falls back to
        // the one that fits.
        let mut big = Tuning::default();
        big.board.normal_grid = nomnum_tuning::Grid { w: 9, h: 9 };
        assert_eq!(
            board_layout(BoardSize::Normal, &big, (80, 24)),
            BoardLayout {
                grid_w: 6,
                grid_h: 5
            }
        );
    }

    #[test]
    fn timing_constants() {
        assert_eq!(TICK.as_micros(), 16_666);
        assert_eq!(FRAME.as_micros(), 33_333);
        assert!(TICK * MAX_CATCH_UP <= Duration::from_millis(100));
    }
}

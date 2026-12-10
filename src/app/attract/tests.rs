//! The attract mode and `--autoplay`, driven through the app as the main
//! loop drives it: key events, game steps, and the idle check.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use clap::Parser;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

use super::super::*;
use crate::gfx::palette::{ColorDepth, Theme};

/// A folder of its own for one app's files, made only if it saves one.
fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "nomnum-attract-{name}-{}-{nanos}",
        std::process::id()
    ))
}

/// An app on the title screen, past the startup check at 80×24, with no
/// sound device, its files in a folder of its own.
fn app_with(name: &str, args: &[&str]) -> App {
    app_in(&temp_dir(name), args)
}

fn app_in(dir: &Path, args: &[&str]) -> App {
    let store = Store::at(dir.join("config.toml"), dir.join("scores.json"));
    let cli = Cli::parse_from(std::iter::once("nomnum").chain(args.iter().copied()));
    let mut app = App::new(cli, store, Config::default(), Scores::default(), vec![]);
    app.launch_size = (80, 24);
    app.term_size = (80, 24);
    app.screen = Screen::Title { sel: 0 };
    app
}

fn app(name: &str) -> App {
    app_with(name, &[])
}

/// The screen, by name and selection.
fn name(screen: &Screen) -> String {
    match screen {
        Screen::Startup { sound_sel } => format!("Startup {sound_sel}"),
        Screen::Title { sel } => format!("Title {sel}"),
        Screen::Modes { sel } => format!("Modes {sel}"),
        Screen::Play(play) => format!("Play {}", play.game.mode().name()),
        Screen::HighScores { mode, highlight } => format!("HighScores {mode} {highlight:?}"),
        Screen::HowTo => "HowTo".into(),
        Screen::Bestiary(_) => "Bestiary".into(),
        Screen::Settings { sel } => format!("Settings {sel}"),
    }
}

fn press(app: &mut App, code: KeyCode) {
    app.handle_event(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
}

/// The moment the idle timer runs out.
fn idle_out(app: &App) -> Instant {
    app.attract.since + Duration::from_secs_f32(app.tuning.demo.idle_secs)
}

/// One pass of the main loop: the game steps if it runs, then the
/// sounds, game over and the attract mode.
fn frame(app: &mut App) {
    if app.ticking() {
        app.step(TICK);
    }
    app.after_update();
    app.update_attract(Instant::now());
}

/// Main-loop passes for `secs` of game time, or until `done`. True if
/// `done` came.
fn run_until(app: &mut App, secs: f32, done: impl Fn(&App) -> bool) -> bool {
    for _ in 0..(secs * 60.0) as usize {
        frame(app);
        if done(app) {
            return true;
        }
    }
    false
}

fn play(app: &App) -> &Play {
    match &app.screen {
        Screen::Play(play) => play,
        other => panic!("not playing: {}", name(other)),
    }
}

fn play_mut(app: &mut App) -> &mut Play {
    match &mut app.screen {
        Screen::Play(play) => play,
        other => panic!("not playing: {}", name(other)),
    }
}

/// Every menu screen, with a selection that is not the first.
fn menus() -> Vec<Screen> {
    vec![
        Screen::Title { sel: 2 },
        Screen::Modes { sel: 3 },
        Screen::Settings { sel: 4 },
        Screen::HighScores {
            mode: 2,
            highlight: Some(1),
        },
        Screen::HowTo,
    ]
}

#[test]
fn the_idle_timer_starts_a_demo_on_every_menu_screen() {
    for menu in menus() {
        let mut app = app("menus");
        let was = name(&menu);
        app.screen = menu;
        app.update_attract(idle_out(&app) - Duration::from_millis(100));
        assert!(app.attract.demo.is_none(), "{was}: too soon");
        assert_eq!(name(&app.screen), was);
        app.update_attract(idle_out(&app));
        assert_eq!(app.demo_banner(), Some("DEMO"), "{was}");
        assert!(matches!(app.screen, Screen::Play(_)), "{was}");
    }
}

#[test]
fn no_demo_starts_in_play_at_startup_or_over_a_question() {
    let mut app = app("not-menus");
    let later = idle_out(&app) + Duration::from_secs(600);

    app.screen = Screen::Startup { sound_sel: 0 };
    app.update_attract(later);
    assert_eq!(name(&app.screen), "Startup 0");

    app.screen = Screen::Title { sel: 4 };
    app.confirm = Some(Confirm::QuitApp);
    app.update_attract(later);
    assert_eq!(name(&app.screen), "Title 4");
    app.confirm = None;

    // Play, paused, and the name entry at game over are all the play
    // screen.
    app.screen = app.new_game(Mode::Primes);
    app.update_attract(later);
    assert!(app.attract.demo.is_none());
    play_mut(&mut app).game.handle(Action::Continue);
    play_mut(&mut app).game.handle(Action::TogglePause);
    app.update_attract(later);
    assert!(app.attract.demo.is_none());
    play_mut(&mut app).over = true;
    play_mut(&mut app).name = Some(String::new());
    app.update_attract(later);
    assert!(app.attract.demo.is_none());
    assert_eq!(name(&app.screen), "Play Primes");
}

/// A key press on a menu restarts the idle timer.
#[test]
fn a_key_on_a_menu_restarts_the_idle_timer() {
    let mut app = app("touch");
    app.attract.since -= Duration::from_secs(25);
    press(&mut app, KeyCode::Down);
    assert_eq!(name(&app.screen), "Title 1");
    app.update_attract(Instant::now() + Duration::from_secs(20));
    assert!(app.attract.demo.is_none());
}

/// Any key ends the demo and goes back to exactly the screen it came
/// from, with the same selection; the key does nothing there.
#[test]
fn any_key_goes_back_to_the_same_screen_and_is_swallowed() {
    let keys = [
        KeyCode::Enter,
        KeyCode::Esc,
        KeyCode::Char('q'),
        KeyCode::Right,
        KeyCode::Down,
        KeyCode::Char('m'),
        KeyCode::Char('x'),
    ];
    for menu in menus() {
        for key in keys {
            let mut app = app("swallow");
            let was = name(&menu);
            app.screen = match &menu {
                Screen::Title { sel } => Screen::Title { sel: *sel },
                Screen::Modes { sel } => Screen::Modes { sel: *sel },
                Screen::Settings { sel } => Screen::Settings { sel: *sel },
                Screen::HighScores { mode, highlight } => Screen::HighScores {
                    mode: *mode,
                    highlight: *highlight,
                },
                _ => Screen::HowTo,
            };
            let config = app.config.clone();
            app.update_attract(idle_out(&app));
            run_until(&mut app, 3.0, |_| false);
            assert!(app.attract.demo.is_some());
            press(&mut app, key);
            assert_eq!(name(&app.screen), was, "{key:?}");
            assert!(app.attract.demo.is_none(), "{was} {key:?}");
            assert_eq!(app.confirm, None, "{was} {key:?}");
            assert_eq!(app.config, config, "{was} {key:?}");
            // The idle timer starts again from the key.
            app.update_attract(Instant::now() + Duration::from_secs(20));
            assert!(app.attract.demo.is_none());
        }
    }
}

/// Only a key press ends the demo: a resize or focus change does not.
#[test]
fn a_resize_does_not_end_the_demo() {
    let mut app = app("resize");
    app.update_attract(idle_out(&app));
    for event in [Event::Resize(100, 40), Event::FocusLost, Event::FocusGained] {
        app.handle_event(event);
        assert_eq!(app.demo_banner(), Some("DEMO"));
    }
    // A bigger window, as the size check and the idle check see it.
    app.term_size = (100, 40);
    app.apply_size((100, 40));
    app.update_attract(Instant::now());
    assert_eq!(app.demo_banner(), Some("DEMO"));
    assert!(play(&app).grown);
    // Nor does a key's release.
    let mut release = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    release.kind = ratatui::crossterm::event::KeyEventKind::Release;
    app.handle_event(Event::Key(release));
    assert_eq!(app.demo_banner(), Some("DEMO"));
}

/// A demo's game at level 4 (where gates begin) with the computer's turn
/// to play in `phase`: the gate box or the bonus dash. The game gets its
/// phase from the game's own entry points.
fn demo_in(name: &str, phase: Phase) -> App {
    let mut app = app(name);
    app.update_attract(idle_out(&app));
    let game = (1..)
        .map(|seed| {
            let mut g = Game::new(GameConfig {
                mode: Mode::Multiples,
                start_level: 4,
                seed,
                grid_w: 6,
                grid_h: 5,
                tuning: app.tuning.clone(),
                hints: true,
                difficulty: Challenge::Normal,
            });
            g.handle(Action::Continue);
            g
        })
        .find_map(|mut g| {
            let ok = match phase {
                Phase::Gate => g.knock_first_gate(),
                _ => g.start_dash(),
            };
            ok.then_some(g)
        })
        .unwrap();
    assert_eq!(game.phase(), &phase);
    play_mut(&mut app).game = game;
    app
}

/// The bonus dash and a gate box do not break the demo: the computer
/// plays on through the dash or backs out of the box, and a key during
/// either still ends the demo and goes back to the menu.
#[test]
fn a_key_in_the_dash_or_a_gate_box_ends_the_demo() {
    for phase in [Phase::Gate, Phase::BonusDash] {
        for key in [KeyCode::Enter, KeyCode::Esc, KeyCode::Char('x')] {
            let mut app = demo_in("dash", phase.clone());
            let was = "Title 0";
            run_until(&mut app, 0.1, |_| false);
            assert!(app.attract.demo.is_some());
            press(&mut app, key);
            assert!(app.attract.demo.is_none(), "{phase:?} {key:?}");
            assert_eq!(name(&app.screen), was, "{phase:?} {key:?}");
            assert_eq!(app.confirm, None);
        }
    }
}

/// Left to itself the demo comes out of the gate box and the dash and
/// plays on: the computer backs out of the box and grabs the power-ups.
#[test]
fn a_demo_plays_on_through_a_gate_box_and_the_dash() {
    for phase in [Phase::Gate, Phase::BonusDash] {
        let mut app = demo_in("through", phase.clone());
        assert!(
            run_until(&mut app, 20.0, |a| *play(a).game.phase() != phase),
            "{phase:?}"
        );
        assert!(app.attract.demo.is_some());
    }
}

/// A demo's game over shows its box a moment, asks for no name, saves
/// no score, and goes back to the menu.
#[test]
fn a_demo_never_records_a_score() {
    let mut app = app("scores");
    app.screen = Screen::Settings { sel: 6 };
    let config = app.config.clone();
    app.update_attract(idle_out(&app));
    assert!(run_until(&mut app, 60.0, |a| play(a).game.score() > 0));
    // From here on every wrong number it steps on, it eats.
    app.attract
        .demo
        .as_mut()
        .unwrap()
        .bot
        .tuning
        .wrong_eat_chance = 1.0;
    assert!(run_until(&mut app, 120.0, |a| play(a).over));
    let mode = play(&app).game.mode();
    let score = play(&app).game.score();
    assert!(app.scores.qualifies(mode, score), "a score worth a place");
    assert_eq!(play(&app).name, None);
    // The box shows for a moment, then the demo goes back.
    let show = app.tuning.demo.game_over_secs;
    run_until(&mut app, show - 0.5, |_| false);
    assert_eq!(app.demo_banner(), Some("DEMO"));
    assert!(run_until(&mut app, 1.0, |a| a.attract.demo.is_none()));
    assert_eq!(name(&app.screen), "Settings 6");
    assert_eq!(app.scores, Scores::default());
    assert!(!app.store.load_scores().top(mode).iter().any(|_| true));
    assert_eq!(app.config, config);
    assert_eq!(app.last_name, "");
}

/// A demo goes back to its menu when its time is up, and the idle timer
/// starts again from then; the next demo is the next mode.
#[test]
fn a_demo_ends_at_its_time_limit() {
    let mut app = app("limit");
    app.tuning.demo.time_limit_secs = 5.0;
    app.screen = Screen::HowTo;
    app.update_attract(idle_out(&app));
    assert_eq!(play(&app).game.mode(), Mode::Multiples);
    run_until(&mut app, 4.9, |_| false);
    assert!(app.attract.demo.is_some());
    assert!(run_until(&mut app, 0.2, |a| a.attract.demo.is_none()));
    assert_eq!(name(&app.screen), "HowTo");
    let ended = Instant::now();
    app.update_attract(ended + Duration::from_secs(25));
    assert!(app.attract.demo.is_none(), "the idle timer started again");
    app.update_attract(ended + Duration::from_secs(31));
    assert_eq!(play(&app).game.mode(), Mode::Factors);
}

/// Demo games go through the modes in turn, each at the next level of
/// the tuning's list, always on Normal, whatever difficulty is set.
#[test]
fn demos_cycle_modes_and_levels_on_normal() {
    let mut app = app("cycle");
    app.config.difficulty = Challenge::ExtraHard;
    let mut seen = Vec::new();
    for _ in 0..12 {
        app.update_attract(idle_out(&app));
        let game = &play(&app).game;
        seen.push((game.mode(), game.level(), game.difficulty()));
        press(&mut app, KeyCode::Char(' '));
    }
    let n = Challenge::Normal;
    assert_eq!(
        seen,
        [
            (Mode::Multiples, 3, n),
            (Mode::Factors, 6, n),
            (Mode::Primes, 2, n),
            (Mode::Equals, 5, n),
            (Mode::Mixed, 3, n),
            (Mode::Addition, 6, n),
            (Mode::Subtraction, 4, n),
            (Mode::Multiplication, 3, n),
            (Mode::Division, 6, n),
            (Mode::Order, 2, n),
            (Mode::Tables, 5, n),
            (Mode::Multiples, 3, n),
        ]
    );
}

/// The demo keeps the effects quiet; `--autoplay` and the player's own
/// games play them. Checked on the sounds the app would play, the list
/// `after_update` hands the audio.
#[test]
fn a_demo_plays_no_effects() {
    let events = || vec![GameEvent::Moved, GameEvent::CorrectEat, GameEvent::Caught];
    let mut app = app("effects");
    assert_eq!(
        app.effects_to_play(events()),
        [Sfx::Move, Sfx::Correct, Sfx::Caught]
    );
    app.update_attract(idle_out(&app));
    assert!(app.attract.demo.is_some());
    assert!(app.effects_to_play(events()).is_empty());
    press(&mut app, KeyCode::Enter);
    app.attract.quiet_until = None;
    app.screen = app.new_game(Mode::Equals);
    assert_eq!(app.effects_to_play(events()).len(), 3);

    let mut auto = app_with("effects-auto", &["--autoplay"]);
    auto.begin_autoplay((80, 24));
    assert_eq!(auto.effects_to_play(events()).len(), 3);
}

/// The Snarks' steps are effects: quiet in the demo, heard in the
/// player's games and in `--autoplay`.
#[test]
fn a_demo_plays_no_steps() {
    use crate::game::{Footstep, SnarkKind};
    let steps = || vec![Footstep::Snark(SnarkKind::Hopper), Footstep::Leap];
    let mut app = app("steps");
    assert_eq!(
        app.steps_to_play(steps()),
        [audio::StepSound::Hopper, audio::StepSound::Leap]
    );
    app.update_attract(idle_out(&app));
    assert!(app.attract.demo.is_some());
    assert!(app.steps_to_play(steps()).is_empty());

    let mut auto = app_with("steps-auto", &["--autoplay"]);
    auto.begin_autoplay((80, 24));
    assert_eq!(auto.steps_to_play(steps()).len(), 2);
}

/// The banner shows on the key line while the computer plays, and the
/// player's own game keeps its key hints.
#[test]
fn the_banner_shows_while_the_computer_plays() {
    let bottom = |app: &App| {
        let area = Rect::new(0, 0, 80, 24);
        let mut buf = Buffer::empty(area);
        app.render(area, &mut buf);
        let text = crate::ui::snapshot::text(&buf);
        text.lines().last().unwrap().to_string()
    };
    let mut app = app("banner");
    app.update_attract(idle_out(&app));
    assert!(bottom(&app).contains("DEMO"), "{}", bottom(&app));
    assert!(bottom(&app).contains("press any key"));
    press(&mut app, KeyCode::Enter);
    app.screen = app.new_game(Mode::Equals);
    assert!(bottom(&app).contains("Arrows"), "{}", bottom(&app));

    let mut auto = app_with("banner-auto", &["--autoplay"]);
    auto.begin_autoplay((80, 24));
    assert!(bottom(&auto).contains("AUTOPLAY"), "{}", bottom(&auto));
}

#[test]
fn autoplay_parses() {
    let cli = Cli::try_parse_from(["nomnum", "--autoplay"]).unwrap();
    assert!(cli.autoplay);
    assert!(!Cli::try_parse_from(["nomnum"]).unwrap().autoplay);
}

/// `--autoplay` goes straight into a game the computer plays, with the
/// mode, level and seed given; a key goes to the title screen.
#[test]
fn autoplay_starts_playing_and_a_key_goes_to_the_title() {
    let args = [
        "--autoplay",
        "--mode",
        "primes",
        "--level",
        "4",
        "--seed",
        "7",
    ];
    let mut app = app_with("autoplay", &args);
    app.screen = Screen::Startup { sound_sel: 0 };
    app.begin_autoplay((80, 24));
    assert_eq!(app.demo_banner(), Some("AUTOPLAY"));
    let game = &play(&app).game;
    assert_eq!(
        (game.mode(), game.level(), play(&app).seed),
        (Mode::Primes, 4, 7)
    );
    let start = game.nommer().to;
    assert!(run_until(&mut app, 10.0, |a| play(a).game.nommer().to != start));
    assert!(run_until(&mut app, 60.0, |a| play(a).game.score() > 0));
    press(&mut app, KeyCode::Char('p'));
    assert_eq!(name(&app.screen), "Title 0");
    assert!(app.attract.demo.is_none());
    // The app carries on as usual from there, once the quiet is over.
    app.attract.quiet_until = None;
    press(&mut app, KeyCode::Down);
    assert_eq!(name(&app.screen), "Title 1");
}

/// A window too small for a board shows the startup check first; play
/// starts once it passes.
#[test]
fn autoplay_waits_for_the_startup_check_in_a_small_window() {
    let dir = temp_dir("autoplay-small");
    let mut app = app_in(&dir, &["--autoplay", "--mode", "equals"]);
    app.screen = Screen::Startup { sound_sel: 0 };
    app.begin_autoplay((60, 20));
    assert_eq!(name(&app.screen), "Startup 0");
    assert!(app.attract.demo.is_none());
    press(&mut app, KeyCode::Enter);
    assert_eq!(name(&app.screen), "Play Equals");
    assert_eq!(app.demo_banner(), Some("AUTOPLAY"));
    // The startup check saved the sound choice there.
    std::fs::remove_dir_all(dir).unwrap();
}

/// After a game over `--autoplay` starts a new game: the next seed, and
/// without `--mode` the next mode. It never asks for a name.
#[test]
fn autoplay_starts_a_new_game_after_game_over() {
    let mut app = app_with("autoplay-over", &["--autoplay", "--seed", "7"]);
    app.begin_autoplay((80, 24));
    assert_eq!(
        (play(&app).game.mode(), play(&app).seed),
        (Mode::Multiples, 7)
    );
    app.attract
        .demo
        .as_mut()
        .unwrap()
        .bot
        .tuning
        .wrong_eat_chance = 1.0;
    assert!(run_until(&mut app, 120.0, |a| play(a).over));
    assert_eq!(play(&app).name, None);
    let show = app.tuning.demo.game_over_secs;
    assert!(run_until(&mut app, show + 0.5, |a| !play(a).over));
    let game = &play(&app).game;
    assert_eq!((game.mode(), play(&app).seed), (Mode::Factors, 8));
    assert_eq!((game.score(), game.level()), (0, 1));
    assert_eq!(app.demo_banner(), Some("AUTOPLAY"));
    assert_eq!(app.scores, Scores::default());
}

/// No demo starts in a window smaller than the game's board was laid out
/// for, nor than the menus need.
#[test]
fn no_demo_starts_in_a_window_smaller_than_the_games() {
    for (launch, size) in [
        ((100, 30), (90, 30)),
        ((100, 30), (100, 29)),
        ((80, 24), (79, 24)),
    ] {
        let mut app = app("small-window");
        app.launch_size = launch;
        app.term_size = size;
        app.update_attract(idle_out(&app) + Duration::from_secs(60));
        assert!(app.attract.demo.is_none(), "{launch:?} {size:?}");
        assert_eq!(name(&app.screen), "Title 0");
        // Back at the game's size, the demo starts.
        app.term_size = launch;
        app.update_attract(idle_out(&app) + Duration::from_secs(60));
        assert!(app.attract.demo.is_some(), "{launch:?}");
    }
}

/// A demo in a window grown since launch shows no red notice, and a
/// player's game still does.
#[test]
fn a_demo_in_a_grown_window_shows_no_notice() {
    let mut app = app("grown");
    app.term_size = (100, 40);
    app.update_attract(idle_out(&app));
    assert!(app.attract.demo.is_some());
    app.apply_size((100, 40));
    assert!(play(&app).grown);
    assert!(app.notice.is_none());

    let mut own = app_with("grown-own", &[]);
    own.screen = own.new_game(Mode::Equals);
    own.apply_size((100, 40));
    assert!(play(&own).grown);
    assert!(own.notice.is_some());
}

/// A key held down past the end of a demo (sent as repeated presses) does
/// not move the menu; once the quiet is over a press does.
#[test]
fn a_held_key_after_a_demo_does_not_move_the_menu() {
    let mut app = app("held");
    app.update_attract(idle_out(&app));
    press(&mut app, KeyCode::Down);
    assert_eq!(name(&app.screen), "Title 0");
    for _ in 0..5 {
        press(&mut app, KeyCode::Down);
    }
    assert_eq!(name(&app.screen), "Title 0");
    assert!(app.key_quiet(Instant::now()));
    // The quiet runs out.
    app.attract.quiet_until = Some(Instant::now() - Duration::from_millis(1));
    press(&mut app, KeyCode::Down);
    assert_eq!(name(&app.screen), "Title 1");

    // A demo that ends by itself starts the quiet too.
    let mut app = app_with("held-end", &[]);
    app.update_attract(idle_out(&app));
    let limit = Duration::from_secs_f32(app.tuning.demo.time_limit_secs + 1.0);
    app.attract.demo.as_mut().unwrap().elapsed = limit;
    app.update_attract(Instant::now());
    assert!(app.attract.demo.is_none());
    press(&mut app, KeyCode::Down);
    assert_eq!(name(&app.screen), "Title 0");
}

/// The game's state and what it draws at 80×24, after each of `steps`
/// steps of an `--autoplay --seed 7` app launched `launched_ago` ago.
fn autoplay_frames(steps: &[u64], launched_ago: Duration) -> Vec<(String, Buffer)> {
    let mut app = app_with("repeat", &["--autoplay", "--seed", "7"]);
    app.start = Instant::now() - launched_ago;
    app.begin_autoplay((80, 24));
    let area = Rect::new(0, 0, 80, 24);
    let mut out = vec![];
    for n in 1..=*steps.last().unwrap() {
        app.step(TICK);
        app.after_update();
        if steps.contains(&n) {
            let game = &play(&app).game;
            let digest = format!(
                "{} {} {:?} {:?}",
                game.score(),
                game.level(),
                game.nommer().to,
                game.phase()
            );
            let mut buf = Buffer::empty(area);
            app.render(area, &mut buf);
            out.push((digest, buf));
        }
    }
    out
}

/// Two `--autoplay --seed 7` runs play the same game and draw the same
/// frames, whenever each is drawn.
#[test]
fn autoplay_draws_the_same_frames_run_to_run() {
    let steps = [2, 40, 100, 301, 600, 1200, 1801];
    // The second run started 1.7 s before the first, by the wall clock.
    let first = autoplay_frames(&steps, Duration::ZERO);
    let second = autoplay_frames(&steps, Duration::from_millis(1700));
    assert_eq!(first.len(), steps.len());
    for (n, (a, b)) in steps.iter().zip(first.iter().zip(&second)) {
        assert_eq!(a.0, b.0, "state at step {n}");
        assert_eq!(a.1, b.1, "frame at step {n}");
    }
    // The frames do move on: it is not drawing one still picture.
    assert_ne!(first[0].1, first[6].1);
}

/// The too-small screen with a palette of `depth`.
fn too_small_screen(size: (u16, u16), depth: ColorDepth) -> Buffer {
    let mut app = app("too-small");
    app.palette = Palette::new(depth, Theme::Color);
    let area = Rect::new(0, 0, size.0, size.1);
    let mut buf = Buffer::empty(area);
    app.render(area, &mut buf);
    buf
}

/// The too-small screen sits on the menus' wallpaper in truecolor and on
/// plain black in 16 colours, and the message stays whole.
#[test]
fn the_too_small_screen_has_the_wallpaper() {
    let shades = Palette::new(ColorDepth::TrueColor, Theme::Color)
        .wallpaper()
        .unwrap();
    let glyphs = |buf: &Buffer| {
        buf.content()
            .iter()
            .filter(|c| !c.symbol().trim().is_empty() && shades.contains(&c.fg))
            .count()
    };
    let buf = too_small_screen((70, 20), ColorDepth::TrueColor);
    let text = crate::ui::snapshot::text(&buf);
    assert!(glyphs(&buf) > 0, "{text}");
    assert!(text.contains("This window is too small!"), "{text}");
    assert!(text.contains("It is 70 × 20."), "{text}");
    assert!(text.contains("nomnum needs at least 80 × 24."), "{text}");
    assert!(
        text.contains("Make the window bigger to carry on."),
        "{text}"
    );

    let buf = too_small_screen((70, 20), ColorDepth::Ansi16);
    assert_eq!(glyphs(&buf), 0);
}

/// Any tiny window draws without panicking.
#[test]
fn the_too_small_screen_survives_tiny_windows() {
    for size in [(1, 1), (10, 3), (40, 10), (0, 0), (1, 30), (200, 1)] {
        for depth in [ColorDepth::TrueColor, ColorDepth::Ansi16] {
            too_small_screen(size, depth);
        }
    }
}

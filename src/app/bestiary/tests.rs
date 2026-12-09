//! Meet the Snarks through the app: the menu, the keys, the music and the
//! idle timer, driven as the main loop drives them.

use std::time::{Duration, Instant};

use clap::Parser;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

use super::super::*;
use super::MENU_SEL;
use crate::game::{Pos, PowerUp, SnarkKind, Specimen};
use crate::ui::title::{MENU, TitleItem};

/// An app on the title screen, past the startup check at 80×24, with no
/// sound device and its files in a folder of its own.
fn app(name: &str) -> App {
    let dir = std::env::temp_dir().join(format!(
        "nomnum-bestiary-{name}-{}-{:?}",
        std::process::id(),
        Instant::now()
    ));
    let store = Store::at(dir.join("config.toml"), dir.join("scores.json"));
    let cli = Cli::parse_from(["nomnum"]);
    let mut app = App::new(cli, store, Config::default(), Scores::default(), vec![]);
    app.launch_size = (80, 24);
    app.term_size = (80, 24);
    app.screen = Screen::Title { sel: 0 };
    app
}

fn press(app: &mut App, code: KeyCode) {
    app.handle_event(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
}

/// The app on the Meet the Snarks screen, opened from the menu.
fn opened(name: &str) -> App {
    let mut app = app(name);
    for _ in 0..MENU_SEL {
        press(&mut app, KeyCode::Down);
    }
    press(&mut app, KeyCode::Enter);
    app
}

fn field(app: &App) -> &Bestiary {
    match &app.screen {
        Screen::Bestiary(b) => b,
        _ => panic!("not on Meet the Snarks"),
    }
}

fn field_mut(app: &mut App) -> &mut Bestiary {
    match &mut app.screen {
        Screen::Bestiary(b) => b,
        _ => panic!("not on Meet the Snarks"),
    }
}

/// Moves the glass to `to` with the arrow keys, from wherever it is.
fn glass_to(app: &mut App, to: Pos) {
    for _ in 0..20 {
        let at = field(app).field.glass();
        let key = if at.x < to.x {
            KeyCode::Right
        } else if at.x > to.x {
            KeyCode::Left
        } else if at.y < to.y {
            KeyCode::Down
        } else if at.y > to.y {
            KeyCode::Up
        } else {
            return;
        };
        press(app, key);
    }
    assert_eq!(field(app).field.glass(), to);
}

/// The main menu lists "Meet the Snarks" after "How to play", and it
/// opens the screen; Esc goes back to it on the menu.
#[test]
fn the_menu_opens_meet_the_snarks() {
    assert_eq!(MENU[1].0, TitleItem::HowTo);
    assert_eq!(MENU[MENU_SEL], (TitleItem::Bestiary, "Meet the Snarks"));
    let mut app = opened("menu");
    let b = field(&app);
    assert_eq!((b.layout.grid_w, b.layout.grid_h), (6, 5));
    assert!(b.notes.is_none());
    press(&mut app, KeyCode::Esc);
    assert!(matches!(app.screen, Screen::Title { sel: MENU_SEL }));
    // High scores and settings still go back to their own items.
    app.screen = Screen::HighScores {
        mode: 0,
        highlight: None,
    };
    press(&mut app, KeyCode::Esc);
    assert!(matches!(app.screen, Screen::Title { sel } if MENU[sel].0 == TitleItem::HighScores));
    app.screen = Screen::Settings { sel: 0 };
    press(&mut app, KeyCode::Esc);
    assert!(matches!(app.screen, Screen::Title { sel } if MENU[sel].0 == TitleItem::Settings));
}

/// Arrows, WASD and hjkl move the glass, which stops at the board's
/// edge.
#[test]
fn the_keys_move_the_glass() {
    let mut app = opened("glass");
    assert_eq!(field(&app).field.glass(), Pos { x: 2, y: 1 });
    for (key, want) in [
        (KeyCode::Right, Pos { x: 3, y: 1 }),
        (KeyCode::Char('s'), Pos { x: 3, y: 2 }),
        (KeyCode::Char('h'), Pos { x: 2, y: 2 }),
        (KeyCode::Char('k'), Pos { x: 2, y: 1 }),
        (KeyCode::Char('a'), Pos { x: 1, y: 1 }),
    ] {
        press(&mut app, key);
        assert_eq!(field(&app).field.glass(), want, "{key:?}");
    }
    for _ in 0..9 {
        press(&mut app, KeyCode::Left);
        press(&mut app, KeyCode::Char('w'));
    }
    assert_eq!(field(&app).field.glass(), Pos { x: 0, y: 0 });
    for _ in 0..9 {
        press(&mut app, KeyCode::Char('l'));
        press(&mut app, KeyCode::Char('j'));
    }
    assert_eq!(field(&app).field.glass(), Pos { x: 5, y: 4 });
}

/// Enter on each Snark, each badge, the friend, each power-up and the
/// Reviver opens its own notes; on an empty cell it opens none. Esc
/// closes them, and then goes back to the menu.
#[test]
fn enter_opens_the_notes_for_what_is_under_the_glass() {
    let mut app = opened("notes");
    let mut wanted: Vec<(Pos, Specimen)> = Vec::new();
    for s in field(&app).field.snarks() {
        let spec = match s.extras.badge() {
            Some(a) => Specimen::Ability(a),
            None => Specimen::Snark(s.kind),
        };
        wanted.push((s.motion.to, spec));
    }
    for h in field(&app).field.helpers() {
        wanted.push((h.motion.to, Specimen::Friend));
    }
    for p in field(&app).field.power_ups() {
        wanted.push((p.cell, Specimen::PowerUp(p.kind)));
    }
    assert_eq!(wanted.len(), 8 + 1 + 5);
    for (cell, spec) in wanted {
        glass_to(&mut app, cell);
        press(&mut app, KeyCode::Enter);
        assert_eq!(field(&app).notes.map(|n| n.0), Some(spec));
        // Keys other than Esc, Q or Enter leave them open; the glass
        // stays put under them.
        press(&mut app, KeyCode::Left);
        assert_eq!(field(&app).notes.map(|n| n.0), Some(spec));
        assert_eq!(field(&app).field.glass(), cell);
        press(&mut app, KeyCode::Esc);
        assert!(field(&app).notes.is_none());
    }
    // Every kind, every badge and every power-up was among them.
    glass_to(&mut app, Pos { x: 5, y: 4 });
    press(&mut app, KeyCode::Enter);
    assert!(field(&app).notes.is_none(), "an empty cell");

    // The Reviver, once it floats over a cell.
    let reviver = loop {
        app.step(TICK);
        if let Some(r) = field(&app).field.reviver()
            && (0.0..6.0).contains(&r.x.round())
            && (0.0..5.0).contains(&r.y.round())
        {
            break Pos {
                x: r.x.round() as i32,
                y: r.y.round() as i32,
            };
        }
    };
    glass_to(&mut app, reviver);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(field(&app).notes.map(|n| n.0), Some(Specimen::Reviver));
    press(&mut app, KeyCode::Char('q'));
    assert!(field(&app).notes.is_none());
    press(&mut app, KeyCode::Char('q'));
    assert!(matches!(app.screen, Screen::Title { sel: MENU_SEL }));
}

/// Every Snark kind and power-up is there to find.
#[test]
fn every_kind_and_power_up_is_there() {
    let app = opened("kinds");
    let b = field(&app);
    for kind in SnarkKind::ALL {
        assert!(b.field.snarks().iter().any(|s| s.kind == kind), "{kind:?}");
    }
    for p in PowerUp::ALL {
        assert!(b.field.power_ups().iter().any(|v| v.kind == p), "{p:?}");
    }
}

/// The menus' music plays on the screen; the explanation box's quiet
/// cue plays only while the notes are open.
#[test]
fn the_reflect_cue_plays_only_over_the_notes() {
    let mut app = opened("music");
    let want = app.wanted_music();
    assert_eq!(want.track, Some(Track::Title));
    assert!(!want.reflect);
    press(&mut app, KeyCode::Enter);
    assert!(field(&app).notes.is_some());
    let want = app.wanted_music();
    assert_eq!(want.track, Some(Track::Title));
    assert!(want.reflect);
    press(&mut app, KeyCode::Esc);
    assert!(!app.wanted_music().reflect);
    press(&mut app, KeyCode::Esc);
    assert!(!app.wanted_music().reflect, "the menu");
}

/// The creatures walk on game steps, and hold still while a question is
/// up or the window is too small.
#[test]
fn the_creatures_walk_on_game_steps() {
    let mut app = opened("steps");
    let at = |app: &App| -> Vec<Pos> {
        field(app)
            .field
            .snarks()
            .iter()
            .map(|s| s.motion.to)
            .collect()
    };
    assert!(app.ticking());
    let before = at(&app);
    for _ in 0..(5 * 60) {
        app.step(TICK);
    }
    assert_ne!(at(&app), before);
    app.confirm = Some(Confirm::QuitApp);
    assert!(!app.ticking());
    app.confirm = None;
    app.term_size = (79, 24);
    assert!(!app.ticking());
}

/// The creatures' step sounds go to the audio as play's do (the Effects
/// setting mutes them there, as it mutes play's), and none while the
/// field notes are open, where the notes' own cue plays; the ones made
/// meanwhile are dropped, not saved up.
#[test]
fn the_creatures_make_their_step_sounds() {
    let mut app = opened("sounds");
    let mut heard = 0;
    for _ in 0..(10 * 60) {
        app.step(TICK);
        let steps = field_mut(&mut app).take_footsteps();
        heard += app.steps_to_play(steps).len();
    }
    assert!(heard > 0, "no step sound in ten seconds");
    // With the notes open, steps are taken from the field and dropped.
    field_mut(&mut app).notes = Some((Specimen::Reviver, 0.0));
    for _ in 0..(10 * 60) {
        app.step(TICK);
        assert!(field_mut(&mut app).take_footsteps().is_empty());
    }
    field_mut(&mut app).notes = None;
    assert!(field_mut(&mut app).take_footsteps().is_empty());
}

/// The idle timer starts a demo here as on any menu, and a key ends it
/// back on this screen as it was, the glass where it was.
#[test]
fn the_idle_timer_treats_it_as_a_menu() {
    let mut app = opened("attract");
    press(&mut app, KeyCode::Right);
    let glass = field(&app).field.glass();
    let idle = Duration::from_secs_f32(app.tuning.demo.idle_secs);
    app.update_attract(Instant::now() + idle - Duration::from_millis(200));
    assert!(app.attract.demo.is_none(), "too soon");
    app.update_attract(Instant::now() + idle + Duration::from_millis(200));
    assert!(app.attract.demo.is_some());
    assert!(matches!(app.screen, Screen::Play(_)));
    press(&mut app, KeyCode::Enter);
    assert!(app.attract.demo.is_none());
    let b = field_mut(&mut app);
    assert_eq!(b.field.glass(), glass);
    assert!(b.notes.is_none(), "the key did nothing there");
}

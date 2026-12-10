//! The computer player: its pace, its path to right answers, its berth
//! round Snarks, its slips, and the boxes it closes.

use nomnum_tuning::Demo;

use super::*;
use crate::game::Bot;

/// One frame of a game the bot plays: its action, then the tick.
fn frame(g: &mut Game, bot: &mut Bot) {
    if let Some(action) = bot.act(g, FRAME) {
        g.handle(action);
    }
    g.tick(FRAME);
}

/// What happened in a stretch of play, frame by frame.
#[derive(Default)]
struct Log {
    /// Each frame's phase and events.
    frames: Vec<(Phase, Vec<GameEvent>)>,
}

impl Log {
    fn count(&self, event: GameEvent) -> usize {
        self.frames
            .iter()
            .map(|(_, e)| e.iter().filter(|x| **x == event).count())
            .sum()
    }

    /// Longest stretch of play, in seconds, with no move and no eat.
    fn longest_still(&self) -> f32 {
        let (mut run, mut most) = (0usize, 0usize);
        for (phase, events) in &self.frames {
            let acted = events.iter().any(|e| {
                matches!(
                    e,
                    GameEvent::Moved | GameEvent::CorrectEat | GameEvent::WrongEat
                )
            });
            if acted || *phase != Phase::Playing {
                run = 0;
            } else {
                run += 1;
                most = most.max(run);
            }
        }
        most as f32 / 60.0
    }
}

fn play_for(g: &mut Game, bot: &mut Bot, secs: f32) -> Log {
    let mut log = Log::default();
    for _ in 0..(secs * 60.0) as usize {
        frame(g, bot);
        log.frames.push((g.phase().clone(), g.take_events()));
    }
    log
}

/// The demo's games: each mode at a level with walls and Snarks, gates
/// from level 4 on.
fn demo_games() -> Vec<Game> {
    demo_games_with(Tuning::default())
}

/// [`demo_games`] under `tuning`.
fn demo_games_with(tuning: Tuning) -> Vec<Game> {
    (0..10u64)
        .map(|i| {
            let mode = Mode::ALL[i as usize % Mode::ALL.len()];
            Game::new(GameConfig {
                tuning: tuning.clone(),
                ..cfg(mode, 2 + i as u32 % 5, 100 + i)
            })
        })
        .collect()
}

/// A step every quarter to two fifths of a second, never faster, and
/// never more than a few steps' wait in play, Snarks or no Snarks.
#[test]
fn the_bot_keeps_a_human_pace_and_never_stands_still_for_long() {
    let d = Demo::default();
    for (i, mut g) in demo_games().into_iter().enumerate() {
        let mut bot = Bot::new(i as u64, &d);
        let log = play_for(&mut g, &mut bot, 90.0);
        let playing = log.frames.iter().filter(|(p, _)| *p == Phase::Playing);
        let moves = log.count(GameEvent::Moved);
        assert!(moves * 60 >= playing.count(), "game {i}: {moves} moves");
        assert!(
            log.longest_still() < 3.0,
            "game {i}: {}",
            log.longest_still()
        );
        // Moves come no closer together than the shortest step.
        let mut last: Option<usize> = None;
        for (n, (_, events)) in log.frames.iter().enumerate() {
            if events.contains(&GameEvent::Moved) {
                if let Some(l) = last {
                    let gap = (n - l) as f32 / 60.0;
                    assert!(gap >= d.step_secs.min - 1.0 / 60.0, "game {i}: {gap}");
                }
                last = Some(n);
            }
        }
    }
}

/// With no Snarks about, the bot clears a level with walls: it finds
/// every right answer round them.
#[test]
fn the_bot_clears_walled_levels() {
    let d = Demo {
        wrong_eat_chance: 0.0,
        ..Demo::default()
    };
    for (seed, mode) in Mode::ALL.into_iter().enumerate() {
        let mut g = playing(mode, 6, seed as u64);
        assert!(!g.walls().is_empty());
        let mut bot = Bot::new(seed as u64, &d);
        let log = play_for(&mut g, &mut bot, 40.0);
        assert!(log.count(GameEvent::LevelClear) >= 1, "{mode:?}");
        assert_eq!(log.count(GameEvent::WrongEat), 0);
    }
}

/// The bot keeps clear of Snarks: it is caught at most three-quarters as
/// often as the same bot that never dodges, and seldom steps next to one.
/// On boards without gates: a shut gate hems the bot in as it does a
/// human and narrows the gap between dodging and not. The bound once
/// read half, which these ten games met exactly (12 catches to 24) by the
/// luck of their boards; over 30 and 60 such games the careful bot was
/// caught 49 to 74 and 93 to 144 times, about two-thirds as often (0.65
/// to 0.69 over 60 games), and the × and ÷ boards' two-step cells moved
/// one of the ten games, game 7 (Multiplication), from 1 to 4 caught to
/// 2 to 3, so the ten read 13 to 23.
#[test]
fn the_bot_avoids_snarks_most_of_the_time() {
    let careful = Demo::default();
    let careless = Demo {
        dodge_chance: 0.0,
        ..Demo::default()
    };
    let caught = |d: &Demo| -> (usize, usize, usize) {
        let (mut catches, mut near, mut moves) = (0, 0, 0);
        for (i, mut g) in demo_games_with(no_gates()).into_iter().enumerate() {
            let mut bot = Bot::new(i as u64, d);
            for _ in 0..90 * 60 {
                let snarks: Vec<Pos> = g.snarks().iter().map(|s| s.motion.to).collect();
                frame(&mut g, &mut bot);
                let events = g.take_events();
                catches += events.iter().filter(|e| **e == GameEvent::Caught).count();
                if events.contains(&GameEvent::Moved) {
                    moves += 1;
                    let to = g.nommer().to;
                    if snarks.iter().any(|s| manhattan(*s, to) <= 1) {
                        near += 1;
                    }
                }
            }
        }
        (catches, near, moves)
    };
    let (catches, near, moves) = caught(&careful);
    let (careless_catches, _, _) = caught(&careless);
    println!(
        "caught {catches} times, {near} of {moves} moves near a Snark; never dodging, caught {careless_catches} times"
    );
    assert!(
        catches * 4 <= careless_catches * 3,
        "{catches} vs {careless_catches}"
    );
    assert!(
        (near as f32) < 0.1 * moves as f32,
        "{near} of {moves} moves"
    );
}

/// Now and then the bot eats a wrong number, so the explanation shows;
/// far more often it eats right ones.
#[test]
fn the_bot_slips_now_and_then() {
    let d = Demo::default();
    let (mut right, mut wrong) = (0, 0);
    for seed in 0..10 {
        let mut g = playing(Mode::ALL[seed % 5], 3, seed as u64);
        let mut bot = Bot::new(seed as u64, &d);
        let log = play_for(&mut g, &mut bot, 60.0);
        right += log.count(GameEvent::CorrectEat);
        wrong += log.count(GameEvent::WrongEat);
    }
    println!("{right} right, {wrong} wrong");
    assert!(wrong >= 1, "it slips");
    assert!(wrong * 10 <= right, "{wrong} wrong to {right} right");
}

/// It sometimes stops on a right answer before eating it, and mostly
/// eats at its next step.
#[test]
fn the_bot_sometimes_pauses_before_eating() {
    let d = Demo {
        wrong_eat_chance: 0.0,
        ..Demo::default()
    };
    let (mut quick, mut slow) = (0, 0);
    for seed in 0..5u64 {
        let mut g = playing(Mode::Multiples, 1, seed);
        let mut bot = Bot::new(seed, &d);
        let log = play_for(&mut g, &mut bot, 30.0);
        let mut arrived = 0;
        for (n, (_, events)) in log.frames.iter().enumerate() {
            if events.contains(&GameEvent::Moved) {
                arrived = n;
            }
            if events.contains(&GameEvent::CorrectEat) {
                let wait = (n - arrived) as f32 / 60.0;
                if wait <= d.step_secs.max + 0.05 {
                    quick += 1;
                } else {
                    slow += 1;
                }
            }
        }
    }
    println!("{quick} quick, {slow} slow");
    assert!(slow >= 3, "{slow}");
    assert!(quick > slow * 2, "{quick} quick, {slow} slow");
}

/// The bot reads a box for `read_secs`, then closes it: an explanation,
/// a level intro.
#[test]
fn the_bot_reads_then_closes_boxes() {
    let d = Demo::default();
    let mut g = playing(Mode::Primes, 1, 3);
    let wrong = cells(&g)
        .into_iter()
        .find(|(_, s)| !s.cell.correct)
        .unwrap()
        .0;
    put_nommer(&mut g, wrong);
    g.handle(Action::Eat);
    assert!(matches!(g.phase(), Phase::Explaining(_)));
    let mut bot = Bot::new(1, &d);
    let frames_to_close = |g: &mut Game, bot: &mut Bot| {
        let start = discriminant(g.phase());
        (1..600).find(|_| {
            frame(g, bot);
            discriminant(g.phase()) != start
        })
    };
    let n = frames_to_close(&mut g, &mut bot).unwrap();
    let secs = n as f32 / 60.0;
    assert!((d.read_secs..d.read_secs + 0.1).contains(&secs), "{secs}");
    assert_eq!(g.phase(), &Phase::Playing);

    // A level intro closes after the same read, before its own time.
    let mut g = Game::new(cfg(Mode::Equals, 2, 4));
    let mut bot = Bot::new(2, &d);
    let n = frames_to_close(&mut g, &mut bot).unwrap();
    assert!((n as f32 / 60.0) < T.timings.level_intro_secs);
    assert_eq!(g.phase(), &Phase::Playing);
}

/// A paused game is carried on.
#[test]
fn the_bot_carries_on_after_a_pause() {
    let mut g = playing(Mode::Factors, 2, 5);
    g.handle(Action::TogglePause);
    let mut bot = Bot::new(3, &Demo::default());
    play_for(&mut g, &mut bot, 3.0);
    assert_eq!(g.phase(), &Phase::Playing);
}

/// The same seed plays the same game; the bot draws from a stream of
/// its own.
#[test]
fn the_bot_is_deterministic_per_seed() {
    let trace = |bot_seed: u64| {
        let mut g = Game::new(cfg(Mode::Mixed, 4, 77));
        let mut bot = Bot::new(bot_seed, &Demo::default());
        let mut hash = 0xcbf2_9ce4_8422_2325;
        for _ in 0..60 * 60 {
            let action = bot.act(&g, FRAME);
            if let Some(a) = action {
                g.handle(a);
            }
            g.tick(FRAME);
            fnv1a(&mut hash, format!("{action:?}{:?}", g.nommer()).as_bytes());
        }
        hash
    };
    assert_eq!(trace(77), trace(77));
    assert_ne!(trace(77), trace(78));
}

/// A shut gate is a wall to the bot, so it meets no gate box; but put in
/// one it reads it for its read time and backs off, with no try spent.
#[test]
fn the_bot_backs_off_a_gate_box() {
    use super::gates::{bump, gate_game};
    let mut g = gate_game(1);
    bump(&mut g, 0);
    assert_eq!(g.phase(), &Phase::Gate);
    let d = Demo::default();
    let mut bot = Bot::new(1, &d);
    let n = (1..600)
        .find(|_| {
            frame(&mut g, &mut bot);
            g.phase() != &Phase::Gate
        })
        .expect("the bot closes the box");
    let secs = n as f32 / 60.0;
    assert!((d.read_secs..d.read_secs + 0.1).contains(&secs), "{secs}");
    assert_eq!(g.phase(), &Phase::Playing);
    assert_eq!(g.gates[0].wrong, 0, "no try spent");
    assert!(g.gate_box().is_none());
}

/// In the bonus dash the bot walks to every power-up left, through the
/// dropped walls, and the dash ends by its last grab.
#[test]
fn the_bot_grabs_every_power_up_in_the_bonus_dash() {
    use super::gates::{clear_board, gate_game};
    let d = Demo::default();
    for seed in 1..6 {
        let mut g = gate_game(seed);
        let n = g.power_ups().len();
        assert!(n >= 1);
        clear_board(&mut g);
        assert_eq!(g.phase(), &Phase::BonusDash, "seed {seed}");
        let mut bot = Bot::new(seed, &d);
        let mut grabbed = 0;
        let mut frames = 0;
        while g.phase() == &Phase::BonusDash && frames < (T.power_ups.dash_secs * 60.0) as usize {
            frame(&mut g, &mut bot);
            grabbed += g
                .take_events()
                .iter()
                .filter(|e| matches!(e, GameEvent::PowerUp(_)))
                .count();
            frames += 1;
        }
        assert_eq!(grabbed, n, "seed {seed}");
        assert!(g.power_ups().is_empty());
        // Ended by the last grab, not by the timer.
        assert!(
            frames < (T.power_ups.dash_secs * 60.0) as usize - 1,
            "seed {seed}"
        );
        assert_ne!(g.phase(), &Phase::BonusDash, "seed {seed}");
    }
}

use std::mem::discriminant;

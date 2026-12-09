//! Footsteps: the steps the game notes for their sounds, one for each
//! step a Snark, the Reviver or the Helper's friend takes, and none
//! otherwise.

use super::*;
use crate::game::gates::Helper;
use crate::game::reviver::Reviver;

const fn at(x: i32, y: i32) -> Pos {
    Pos { x, y }
}

/// A level-1 game in play with no gates and nothing due, the Nommer in
/// a corner out of the way.
fn quiet_game(seed: u64, tuning: Tuning) -> Game {
    let mut g = Game::new(GameConfig {
        tuning,
        ..cfg(Mode::Multiples, 1, seed)
    });
    g.handle(Action::Continue);
    g.spawn_secs = 1e9;
    put_nommer(&mut g, at(5, 4));
    g.take_events();
    g
}

/// A `kind` on `p` that last moved `heading`, stepping once a second.
fn snark_at(kind: SnarkKind, p: Pos, heading: Dir, extras: &[Ability]) -> Snark {
    Snark::enter(
        kind,
        p,
        heading.opposite(),
        1.0,
        &T,
        &mut StdRng::seed_from_u64(0),
    )
    .with_extras(extras.iter().copied().collect())
}

/// Ticks `g` frame by frame for `secs`, and returns, for every frame, the
/// footsteps noted and whether the one Snark took a step that moved it
/// (`None` once it has gone).
fn watch(g: &mut Game, secs: f32) -> Vec<(Vec<Footstep>, Option<bool>)> {
    let mut out = Vec::new();
    for _ in 0..(secs * 60.0).round() as usize {
        let before = g.snarks.first().map(|s| (s.elapsed, s.motion));
        g.tick(FRAME);
        let moved = match (before, g.snarks.first()) {
            (Some((elapsed, motion)), Some(s)) if s.elapsed < elapsed => {
                Some(s.motion != motion && s.motion.from != s.motion.to)
            }
            (_, Some(_)) => Some(false),
            _ => None,
        };
        out.push((g.take_footsteps(), moved));
    }
    out
}

/// Each kind notes its own footstep on each step that moves it, and
/// nothing between steps.
#[test]
fn each_kind_notes_its_own_step_and_nothing_between() {
    for kind in SnarkKind::ALL {
        let mut g = quiet_game(21, no_gates());
        g.snarks.push(snark_at(kind, at(2, 2), Dir::Right, &[]));
        let frames = watch(&mut g, 4.5);
        let mut steps = 0;
        for (i, (noted, moved)) in frames.into_iter().enumerate() {
            match moved {
                Some(true) => {
                    steps += 1;
                    assert_eq!(noted, [Footstep::Snark(kind)], "{kind:?} frame {i}");
                }
                _ => assert!(noted.is_empty(), "{kind:?} frame {i}: {noted:?}"),
            }
        }
        assert!(steps >= 2, "{kind:?} took {steps} steps");
    }
}

/// A Snark coming in from its warning notes a step as it enters.
#[test]
fn a_snark_entering_notes_a_step() {
    for kind in SnarkKind::ALL {
        let mut g = quiet_game(22, no_gates());
        g.warnings.push(Warning {
            cell: at(0, 1),
            edge: Dir::Left,
            kind,
            remaining: 0.5,
        });
        run(&mut g, 0.45);
        assert!(g.take_footsteps().is_empty());
        run(&mut g, 0.1);
        assert_eq!(g.take_footsteps(), [Footstep::Snark(kind)], "{kind:?}");
    }
}

/// Paused, frozen or between levels the Snarks stand still and note
/// nothing; the Nommer's own moves note nothing either.
#[test]
fn no_footsteps_while_the_snarks_stand_still() {
    let mut g = quiet_game(23, no_gates());
    g.snarks
        .push(snark_at(SnarkKind::Drifter, at(1, 1), Dir::Down, &[]));
    g.handle(Action::TogglePause);
    run(&mut g, 3.0);
    assert!(g.take_footsteps().is_empty(), "paused");
    g.handle(Action::TogglePause);
    g.effects.freeze_secs = 3.0;
    run(&mut g, 2.5);
    assert!(g.take_footsteps().is_empty(), "frozen");
    g.snarks.clear();
    g.handle(Action::Move(Dir::Up));
    run(&mut g, 1.0);
    assert!(g.take_footsteps().is_empty(), "the Nommer moved");
    assert_eq!(g.take_events(), [GameEvent::Moved]);

    // A Hopper walled in on every side takes its steps on the spot.
    for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
        g.board.walls.add(at(2, 2), d);
    }
    g.snarks
        .push(snark_at(SnarkKind::Hopper, at(2, 2), Dir::Right, &[]));
    run(&mut g, 3.5);
    assert_eq!(g.snarks()[0].motion.to, at(2, 2));
    assert!(g.take_footsteps().is_empty(), "walled in");
}

/// A Jumper notes its crouch and then its leap, not its kind's step.
#[test]
fn a_jumper_notes_its_crouch_then_its_leap() {
    let mut keen = no_gates();
    keen.abilities.jump_chance = 1.0;
    let mut g = quiet_game(24, keen);
    g.snarks.push(snark_at(
        SnarkKind::Hopper,
        at(1, 2),
        Dir::Right,
        &[Ability::Jumper],
    ));
    run(&mut g, 1.05);
    assert_eq!(g.take_footsteps(), [Footstep::Crouch]);
    assert!(g.snarks()[0].crouching);
    run(&mut g, 1.0);
    assert_eq!(g.take_footsteps(), [Footstep::Leap]);
    assert_eq!(g.snarks()[0].motion.to, at(3, 2));
}

/// The Reviver notes a shimmer as it comes on and as it restores its
/// ghost, and nothing while it floats between.
#[test]
fn the_reviver_shimmers_on_arrival_and_revival() {
    let mut g = quiet_game(25, no_gates());
    let rule = g.rules()[0];
    let Rule::MultiplesOf(n) = rule else {
        unreachable!()
    };
    g.board.set(at(2, 2), Slot::new(&rule, Value::Num(n)));
    g.board.eat_correct(at(2, 2));
    g.reviver = Reviver::enter(&g.board, &mut StdRng::seed_from_u64(5));
    assert!(g.take_footsteps().is_empty());
    let mut noted = Vec::new();
    for _ in 0..60 * 20 {
        g.tick(FRAME);
        let steps = g.take_footsteps();
        if !steps.is_empty() {
            noted.push((g.ghost(at(2, 2)).is_none(), steps));
        }
        if g.reviver().is_none() {
            break;
        }
    }
    assert!(g.reviver().is_none(), "it left");
    assert_eq!(noted, [(true, vec![Footstep::Reviver])], "one, on revival");

    // One sent in by its clock notes its arrival.
    g.board.eat_correct(at(2, 2));
    g.reviver_secs = 0.0;
    g.tick(FRAME);
    assert!(g.reviver().is_some());
    assert_eq!(g.take_footsteps(), [Footstep::Reviver]);
}

/// The Helper's friend chirps on each step it takes, and not while it
/// stops to eat.
#[test]
fn the_helpers_friend_notes_its_steps() {
    let mut g = quiet_game(26, no_gates());
    g.helpers.push(Helper {
        pos: at(0, 0),
        motion: still(at(0, 0)),
        elapsed: 0.0,
        frame: 0,
        left: 2,
        leaving: false,
    });
    let step = g.cfg.tuning.power_ups.helper_step_secs;
    let mut moved = 0;
    let mut ate = 0;
    for _ in 0..12 {
        let before = g.helpers[0].pos;
        let left = g.helpers[0].left;
        run(&mut g, step);
        if g.helpers.is_empty() {
            break;
        }
        let steps = g.take_footsteps();
        if g.helpers[0].pos != before {
            moved += 1;
            assert_eq!(steps, [Footstep::Friend]);
        } else {
            assert!(steps.is_empty(), "{steps:?}");
            ate += usize::from(g.helpers[0].left < left);
        }
    }
    assert!(moved >= 2 && ate >= 1, "moved {moved}, ate {ate}");
}

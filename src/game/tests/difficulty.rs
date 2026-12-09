//! Difficulty: each one's ability table, the Reviver on Hard and up only,
//! and hatching on Extra hard.

use rand::RngExt;

use super::*;
use crate::game::hatch::Hatch;
use crate::game::snark::draw_extras;

const fn at(x: i32, y: i32) -> Pos {
    Pos { x, y }
}

/// A game in play on `difficulty`, no Snark due, the Nommer on a wrong
/// number it has just eaten and the box closed; returns the game and the
/// cell.
fn after_wrong_eat(difficulty: Challenge, level: u32, seed: u64) -> (Game, Pos) {
    let mut g = playing_on(difficulty, Mode::Multiples, level, seed);
    let wrong = cells(&g)
        .into_iter()
        .find(|(_, s)| !s.cell.correct)
        .map(|(p, _)| p)
        .expect("a wrong cell");
    put_nommer(&mut g, wrong);
    g.handle(Action::Eat);
    assert!(matches!(g.phase(), Phase::Explaining(_)));
    g.handle(Action::Continue);
    assert_eq!(g.phase(), &Phase::Playing);
    g.take_events();
    (g, wrong)
}

/// A cell next to `p` on the board, for the Nommer to step to.
fn beside(p: Pos) -> Pos {
    if p.x > 0 {
        at(p.x - 1, p.y)
    } else {
        at(p.x + 1, p.y)
    }
}

/// The one armed cell's seconds left.
fn secs_left(g: &Game) -> f32 {
    assert_eq!(g.hatches.len(), 1, "{:?}", g.hatches);
    g.hatches[0].secs
}

/// Ticks up to `secs`, stopping at a hatch. Returns the seconds it took,
/// or `None` if nothing hatched.
fn until_hatched(g: &mut Game, secs: f32) -> Option<f32> {
    for i in 0..(secs * 60.0).round() as usize {
        g.tick(FRAME);
        if g.take_events().contains(&GameEvent::Hatched) {
            return Some((i + 1) as f32 / 60.0);
        }
    }
    None
}

// ---- ability tables ----

/// Each difficulty draws a Snark's extras from its own table in the
/// tuning: at level 4 a Drifter on Normal never gets one, on Hard and
/// Extra hard it sometimes does, and only what the table lists.
#[test]
fn extras_come_from_the_difficultys_table() {
    for (difficulty, level) in [
        (Challenge::Normal, 4),
        (Challenge::Hard, 4),
        (Challenge::ExtraHard, 4),
        (Challenge::ExtraHard, 3),
    ] {
        let stage = Tuning::ability_stage(T.abilities.table(difficulty), level).unwrap();
        let mut rng = StdRng::seed_from_u64(9);
        let mut with = 0;
        for _ in 0..2000 {
            let extras = draw_extras(SnarkKind::Drifter, level, difficulty, &T, &mut rng);
            assert!(extras.iter().all(|a| stage.abilities.contains(&a)));
            with += usize::from(!extras.is_empty());
        }
        let share = with as f64 / 2000.0;
        assert!(
            (share - stage.chance).abs() < 0.05,
            "{difficulty:?} level {level}: {share} against {}",
            stage.chance
        );
    }
    let normal = Tuning::ability_stage(&T.abilities.normal, 4).unwrap();
    assert_eq!(normal.chance, 0.0);
}

/// A Snark entering a game takes its extras from the game's difficulty.
#[test]
fn a_game_deals_extras_by_its_difficulty() {
    let extras_seen = |difficulty| {
        let mut seen = 0;
        for seed in 0..30 {
            let mut g = playing_on(difficulty, Mode::Multiples, 5, seed);
            put_nommer(&mut g, at(2, 2));
            g.warnings.push(Warning {
                cell: at(0, 0),
                edge: Dir::Left,
                kind: SnarkKind::Drifter,
                remaining: 0.0,
            });
            g.tick(FRAME);
            seen += g.snarks().iter().filter(|s| !s.extras.is_empty()).count();
        }
        seen
    };
    assert_eq!(extras_seen(Challenge::Normal), 0);
    assert!(extras_seen(Challenge::Hard) > 0);
    assert!(extras_seen(Challenge::ExtraHard) > extras_seen(Challenge::Hard));
}

// ---- the Reviver ----

/// On Normal no Reviver ever comes, at any level, however many ghosts.
#[test]
fn normal_has_no_reviver() {
    assert_eq!(T.reviver_from(Challenge::Normal), None);
    for level in [1, 7, 8, 12, 30] {
        let mut g = playing_on(Challenge::Normal, Mode::Multiples, level, 1);
        assert_eq!(g.reviver_secs, f32::INFINITY, "level {level}");
        eat_some(&mut g);
        run(&mut g, 90.0);
        assert_eq!(g.reviver(), None, "level {level}");
    }
}

/// On Hard and Extra hard the Reviver comes from level 7, as tuned.
#[test]
fn hard_and_up_have_the_reviver() {
    for difficulty in [Challenge::Hard, Challenge::ExtraHard] {
        assert_eq!(T.reviver_from(difficulty), Some(7));
        let g = playing_on(difficulty, Mode::Multiples, 6, 1);
        assert_eq!(g.reviver_secs, f32::INFINITY);
        let mut g = playing_on(difficulty, Mode::Multiples, 7, 1);
        assert!(T.reviver.gap_secs.range().contains(&g.reviver_secs));
        eat_some(&mut g);
        let mut came = false;
        for _ in 0..60 * 60 {
            g.tick(FRAME);
            came |= g.reviver().is_some();
        }
        assert!(came, "{difficulty:?}");
    }
}

/// Eats all but one right answer, leaving ghosts, with no Snark due.
fn eat_some(g: &mut Game) {
    let right: Vec<Pos> = cells(g)
        .into_iter()
        .filter(|(_, s)| s.cell.correct)
        .map(|(p, _)| p)
        .collect();
    for p in &right[1..] {
        g.board.eat_correct(*p);
    }
    put_nommer(g, right[0]);
    g.spawn_secs = 1e9;
}

// ---- hatching ----

/// Only on Extra hard does a wrong eat arm its cell, with a clock drawn
/// from the tuning's 2–10 s; on Normal and Hard it costs a life as it
/// always did and draws nothing from the Snark stream.
#[test]
fn a_wrong_eat_arms_its_cell_only_on_extra_hard() {
    for difficulty in [Challenge::Normal, Challenge::Hard] {
        let (g, wrong) = after_wrong_eat(difficulty, 3, 4);
        assert!(g.hatches.is_empty() && !g.armed(wrong), "{difficulty:?}");
        assert!(g.cell(wrong).is_some());
    }
    for seed in 0..30 {
        let (g, wrong) = after_wrong_eat(Challenge::ExtraHard, 3, seed);
        assert!(g.armed(wrong));
        assert!(T.hatching.secs.range().contains(&secs_left(&g)));
        // The wrong number stays, crossed out as before on these levels.
        assert!(g.cell(wrong).is_some_and(|c| !c.correct));
        assert_eq!(g.mark(wrong), Some(Mark::Proven));
    }
    // A right answer arms nothing.
    let mut g = playing_on(Challenge::ExtraHard, Mode::Multiples, 3, 4);
    let right = cells(&g)
        .into_iter()
        .find(|(_, s)| s.cell.correct)
        .unwrap()
        .0;
    put_nommer(&mut g, right);
    g.handle(Action::Eat);
    assert!(g.hatches.is_empty());
}

/// Normal and Hard draw from the Snark stream on a wrong eat exactly as
/// before: the stream after one is where it was before it. Extra hard
/// draws the hatch clock from it.
#[test]
fn a_wrong_eat_below_extra_hard_draws_nothing() {
    for difficulty in Challenge::ALL {
        let before = playing_on(difficulty, Mode::Multiples, 3, 4)
            .rng
            .random::<u64>();
        let after = after_wrong_eat(difficulty, 3, 4).0.rng.random::<u64>();
        let drew = difficulty == Challenge::ExtraHard;
        assert_eq!(after != before, drew, "{difficulty:?}");
    }
}

/// The clock starts only once the Nommer steps off the cell: standing on
/// it, nothing counts down.
#[test]
fn the_clock_starts_when_the_nommer_leaves() {
    let (mut g, wrong) = after_wrong_eat(Challenge::ExtraHard, 3, 4);
    let secs = secs_left(&g);
    assert_eq!(until_hatched(&mut g, 20.0), None);
    assert_eq!(secs_left(&g), secs);
    assert!(!g.wobbling(wrong));
    put_nommer(&mut g, beside(wrong));
    let took = until_hatched(&mut g, 12.0).expect("it hatches");
    assert!((took - secs).abs() < 0.05, "{took} against {secs}");
}

/// The label wobbles from 1.5 s before the hatch and not before.
#[test]
fn the_label_wobbles_just_before_it_hatches() {
    for seed in 0..10 {
        let (mut g, wrong) = after_wrong_eat(Challenge::ExtraHard, 3, seed);
        let secs = secs_left(&g);
        put_nommer(&mut g, beside(wrong));
        g.tick(FRAME);
        let wobble = T.hatching.wobble_secs;
        assert_eq!(wobble, 1.5);
        assert_eq!(until_hatched(&mut g, secs - wobble - 0.05), None);
        assert!(!g.wobbling(wrong), "seed {seed}: too soon");
        assert_eq!(until_hatched(&mut g, 0.1), None);
        assert!(g.wobbling(wrong), "seed {seed}: should wobble");
        assert!(until_hatched(&mut g, wobble).is_some());
    }
}

/// A hatch takes the wrong number away and puts a Snark of a kind the
/// level has on its cell, standing still, its clock spent; every kind the
/// level has comes up in time, and none it doesn't.
#[test]
fn a_hatch_is_a_snark_of_the_levels_kinds() {
    let mut kinds = Vec::new();
    for seed in 0..60 {
        let (mut g, wrong) = after_wrong_eat(Challenge::ExtraHard, 3, seed);
        put_nommer(&mut g, beside(wrong));
        assert!(until_hatched(&mut g, 11.0).is_some(), "seed {seed}");
        assert_eq!(g.cell(wrong), None);
        assert_eq!(g.ghost(wrong), None);
        assert!(!g.armed(wrong) && !g.wobbling(wrong));
        let snarks = g.snarks();
        assert_eq!(snarks.len(), 1);
        assert_eq!(snarks[0].motion.to, wrong);
        assert_eq!(snarks[0].motion.from, wrong);
        kinds.push(snarks[0].kind);
    }
    for kind in [SnarkKind::Drifter, SnarkKind::Hopper, SnarkKind::Stalker] {
        assert!(kinds.contains(&kind), "{kind:?}: {kinds:?}");
    }
    assert!(!kinds.contains(&SnarkKind::Scrambler), "{kinds:?}");
}

/// Due while the Nommer stands on the cell, it waits, wobbling, and
/// hatches as soon as the Nommer steps off.
#[test]
fn a_hatch_waits_for_the_nommer_to_step_off() {
    let (mut g, wrong) = after_wrong_eat(Challenge::ExtraHard, 3, 4);
    let secs = secs_left(&g);
    put_nommer(&mut g, beside(wrong));
    g.tick(FRAME);
    put_nommer(&mut g, wrong);
    assert_eq!(until_hatched(&mut g, secs + 5.0), None);
    assert!(g.wobbling(wrong) && g.cell(wrong).is_some());
    assert!(g.snarks().is_empty());
    put_nommer(&mut g, beside(wrong));
    assert_eq!(until_hatched(&mut g, 0.1), Some(1.0 / 60.0));
    assert_eq!(g.snarks()[0].motion.to, wrong);
}

/// With the board full of Snarks (entering ones count) a due hatch waits,
/// and comes once there is room.
#[test]
fn a_hatch_waits_for_room_on_the_board() {
    let (mut g, wrong) = after_wrong_eat(Challenge::ExtraHard, 3, 4);
    let cap = T.max_snarks(3);
    let spots: Vec<Pos> = cells(&g)
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| *p != wrong)
        .collect();
    for p in &spots[..cap] {
        g.warnings.push(Warning {
            cell: *p,
            edge: Dir::Up,
            kind: SnarkKind::Drifter,
            remaining: 1e9,
        });
    }
    let secs = secs_left(&g);
    put_nommer(&mut g, beside(wrong));
    assert_eq!(until_hatched(&mut g, secs + 5.0), None);
    assert!(g.wobbling(wrong));
    g.warnings.pop();
    assert_eq!(until_hatched(&mut g, 0.1), Some(1.0 / 60.0));
    assert_eq!(g.snarks().len(), 1);
}

/// An armed cell whose time is up with the Nommer elsewhere, at level 3 on
/// Extra hard: due now, with nothing in its way. Returns the game and cell.
fn due_hatch() -> (Game, Pos) {
    let (mut g, wrong) = after_wrong_eat(Challenge::ExtraHard, 3, 4);
    put_nommer(&mut g, beside(wrong));
    g.hatches[0].started = true;
    g.hatches[0].secs = -1.0;
    assert!(g.hatches[0].due());
    (g, wrong)
}

/// A Snark of `kind` standing on `cell`, not yet stepping.
fn snark_on(cell: Pos, kind: SnarkKind) -> Snark {
    Snark::enter(kind, cell, Dir::Up, 9.0, &T, &mut StdRng::seed_from_u64(1))
}

/// A due hatch holds as the game stands, and goes the moment `lift` clears
/// what holds it.
fn waits_then_hatches(mut g: Game, wrong: Pos, lift: impl FnOnce(&mut Game)) {
    g.tick_hatches(0.0);
    assert_eq!(g.hatches.len(), 1, "it should wait");
    assert!(g.cell(wrong).is_some(), "the wrong number stays");
    lift(&mut g);
    g.tick_hatches(0.0);
    assert!(g.hatches.is_empty(), "it should hatch once free");
    assert_eq!(g.snarks.last().map(|s| s.pos), Some(wrong));
    assert_eq!(g.snarks.iter().filter(|s| s.pos == wrong).count(), 1);
}

/// While the Nommer is moving into the armed cell it is not off it: the
/// hatch waits, and comes when the Nommer is clear of it.
#[test]
fn a_hatch_waits_while_the_nommer_moves_into_the_cell() {
    let (mut g, wrong) = due_hatch();
    g.nommer = Motion {
        from: beside(wrong),
        to: wrong,
        progress: 0.5,
    };
    waits_then_hatches(g, wrong, |g| put_nommer(g, beside(wrong)));
}

/// A Snark standing on the armed cell keeps the hatch waiting.
#[test]
fn a_hatch_waits_while_a_snark_stands_on_the_cell() {
    let (mut g, wrong) = due_hatch();
    g.snarks.push(snark_on(wrong, SnarkKind::Drifter));
    waits_then_hatches(g, wrong, |g| g.snarks.clear());
}

/// An entry warning pending on the armed cell keeps the hatch waiting, so
/// a hatched Snark and an entering one never share a cell.
#[test]
fn a_hatch_waits_while_a_warning_is_pending_on_the_cell() {
    let (mut g, wrong) = due_hatch();
    g.warnings.push(Warning {
        cell: wrong,
        edge: Dir::Up,
        kind: SnarkKind::Drifter,
        remaining: 1e9,
    });
    waits_then_hatches(g, wrong, |g| g.warnings.clear());
}

/// The cap counts Snarks on the board as well as entering ones: a full
/// board of live Snarks with no warning holds a due hatch, and so does one
/// short of full with a warning making up the last place.
#[test]
fn the_cap_counts_live_snarks_and_warnings() {
    let cap = T.max_snarks(3);
    let (mut g, wrong) = due_hatch();
    let spots: Vec<Pos> = cells(&g)
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| *p != wrong)
        .collect();
    for p in &spots[..cap] {
        g.snarks.push(snark_on(*p, SnarkKind::Drifter));
    }
    assert!(g.warnings.is_empty());
    waits_then_hatches(g, wrong, |g| {
        g.snarks.pop();
    });

    let (mut g, wrong) = due_hatch();
    for p in &spots[..cap - 1] {
        g.snarks.push(snark_on(*p, SnarkKind::Drifter));
    }
    g.warnings.push(Warning {
        cell: spots[cap],
        edge: Dir::Up,
        kind: SnarkKind::Drifter,
        remaining: 1e9,
    });
    g.tick_hatches(0.0);
    assert_eq!(g.hatches.len(), 1);
    g.warnings.clear();
    g.tick_hatches(0.0);
    assert!(g.hatches.is_empty());
}

/// Clearing the level calls every pending hatch off.
#[test]
fn a_level_clear_cancels_hatches() {
    let (mut g, wrong) = after_wrong_eat(Challenge::ExtraHard, 3, 4);
    put_nommer(&mut g, beside(wrong));
    g.tick(FRAME);
    assert!(g.armed(wrong));
    eat_all_correct(&mut g);
    assert_eq!(g.phase(), &Phase::LevelClear);
    assert!(g.hatches.is_empty());
    // On to the next level: nothing hatches there.
    run(&mut g, 10.0);
    g.handle(Action::Continue);
    g.spawn_secs = 1e9;
    assert_eq!(g.level(), 4);
    assert_eq!(until_hatched(&mut g, 15.0), None);
}

/// A catch keeps the armed cells and their clocks: the Snarks leave, the
/// wrong number does not, and it hatches once play goes on.
#[test]
fn a_catch_keeps_the_hatch_clock() {
    let (mut g, wrong) = after_wrong_eat(Challenge::ExtraHard, 3, 4);
    put_nommer(&mut g, beside(wrong));
    run(&mut g, 1.0);
    let secs = secs_left(&g);
    g.caught(SnarkKind::Drifter, None);
    assert!(matches!(g.phase(), Phase::Explaining(_)));
    run(&mut g, 30.0);
    assert_eq!(secs_left(&g), secs, "frozen under the box");
    g.handle(Action::Continue);
    g.spawn_secs = 1e9;
    let took = until_hatched(&mut g, 12.0).expect("it hatches");
    assert!((took - secs).abs() < 0.05, "{took} against {secs}");
}

/// A Scrambler rewriting an armed cell takes its wrong number away, so
/// nothing hatches there.
#[test]
fn a_scrambled_cell_no_longer_hatches() {
    let (mut g, wrong) = after_wrong_eat(Challenge::ExtraHard, 4, 4);
    put_nommer(&mut g, at(5, 4));
    let mut s = Snark::enter(
        SnarkKind::Scrambler,
        wrong,
        Dir::Up,
        1.0,
        &T,
        &mut StdRng::seed_from_u64(1),
    );
    s.elapsed = 0.99;
    g.snarks.push(s);
    for _ in 0..30 {
        g.tick(FRAME);
    }
    assert_ne!(g.snarks[0].pos, wrong, "the Scrambler moved on");
    assert!(!g.armed(wrong));
}

/// Hatching draws only from the Snark stream: the boards of an Extra hard
/// game that hatched come out as those of the same game on Normal.
#[test]
fn hatching_leaves_the_board_stream_alone() {
    let boards = |difficulty| {
        let (mut g, wrong) = after_wrong_eat(difficulty, 3, 4);
        put_nommer(&mut g, beside(wrong));
        let hatched = until_hatched(&mut g, 11.0).is_some();
        assert_eq!(hatched, difficulty == Challenge::ExtraHard);
        g.boards.random::<u64>()
    };
    assert_eq!(boards(Challenge::ExtraHard), boards(Challenge::Normal));
}

/// The Extra hard digest game meets hatching: a wrong eat arms a cell
/// and it hatches into a Snark before the game's 3600 frames are out.
#[test]
fn the_extra_hard_digest_game_hatches() {
    let (mode, level, seed, pace, bot, difficulty) = DIGEST_GAMES[7];
    assert_eq!(difficulty, Challenge::ExtraHard);
    let mut g = Game::new(GameConfig {
        difficulty,
        ..cfg(mode, level, seed)
    });
    let (mut armed, mut hatched) = (false, 0);
    for i in 0..3600 {
        scripted_frame(&mut g, i, pace, bot);
        armed |= !g.hatches.is_empty();
        hatched += g
            .take_events()
            .iter()
            .filter(|e| **e == GameEvent::Hatched)
            .count();
    }
    assert!(armed && hatched >= 1, "armed {armed}, hatched {hatched}");
}

/// A hatch is armed with its clock stopped, starts on leaving, and is
/// due only once started and spent.
#[test]
fn a_hatch_clock() {
    let mut h = Hatch::arm(at(1, 1), 2.0);
    h.tick(1.0, at(1, 1));
    assert_eq!((h.started, h.secs), (false, 2.0));
    h.tick(1.0, at(2, 1));
    assert!(h.started && !h.due() && !h.wobbling(1.5));
    h.tick(0.6, at(1, 1));
    assert!(h.wobbling(1.5) && !h.due());
    h.tick(1.5, at(1, 1));
    assert!(h.due() && h.wobbling(1.5));
}

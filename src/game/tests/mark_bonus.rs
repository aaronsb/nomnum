//! The marks bonus: the player's own crosses on wrong numbers raise a
//! multiplier on each right eat's points.

use super::*;

/// The cells of `g` that are right (`correct`) or wrong, in reading
/// order.
fn where_(g: &Game, correct: bool) -> Vec<Pos> {
    cells(g)
        .into_iter()
        .filter(|(_, s)| s.cell.correct == correct)
        .map(|(p, _)| p)
        .collect()
}

/// X on each of `cells`, the Nommer walking to each.
fn cross(g: &mut Game, cells: &[Pos]) {
    for &p in cells {
        put_nommer(g, p);
        g.handle(Action::ToggleMark);
    }
}

/// The live count is the honest one: only the player's own crosses on
/// wrong numbers. A cross on a right answer counts as a mark and a miss
/// but adds nothing to N; a proven cross is the game's and counts as
/// neither; clearing a cross on a wrong number lowers N.
#[test]
fn only_guesses_on_wrong_numbers_count() {
    let mut g = playing(Mode::Factors, 2, 8);
    let (wrong, right) = (where_(&g, false), where_(&g, true));
    assert_eq!(g.mark_bonus(), MarkBonus::default());
    assert_eq!(g.mark_bonus().percent, 100);

    cross(&mut g, &wrong[..5]);
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.misses, b.percent), (5, 5, 0, 150));

    // Two crosses on right answers: seven crosses, still five found, and
    // two misses at 0.2 each.
    cross(&mut g, &right[..2]);
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.misses, b.percent), (7, 5, 2, 110));

    // A proven cross is not the player's.
    g.board.set_mark(wrong[5], Some(Mark::Proven));
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.misses, b.percent), (7, 5, 2, 110));

    // Clearing a cross on a wrong number lowers N; on a right answer,
    // only the marks: the miss stays.
    cross(&mut g, &wrong[..1]);
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.misses, b.percent), (6, 4, 2, 100));
    cross(&mut g, &right[..1]);
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.misses, b.percent), (5, 4, 2, 100));
}

/// Each cross put on a right answer takes 0.2 off for the rest of the
/// level, even once the cross is cleared, and the same cell crossed
/// again counts again.
#[test]
fn a_cross_on_a_right_answer_costs_for_the_level() {
    let mut g = playing(Mode::Factors, 2, 8);
    let (wrong, right) = (where_(&g, false), where_(&g, true));
    cross(&mut g, &wrong[..5]);
    assert_eq!(g.mark_bonus().percent, 150);

    // Placed and cleared: the live count is as it was, the miss is not.
    cross(&mut g, &right[..1]);
    assert_eq!(g.mark_bonus().percent, 130);
    cross(&mut g, &right[..1]);
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.misses, b.percent), (5, 5, 1, 130));

    // The same right cell crossed again is a second miss.
    cross(&mut g, &right[..1]);
    cross(&mut g, &right[..1]);
    let b = g.mark_bonus();
    assert_eq!((b.wrong, b.misses, b.percent), (5, 2, 110));

    // The eat scores at that multiplier: 10 points × 1.1.
    put_nommer(&mut g, right[1]);
    g.handle(Action::Eat);
    assert_eq!(g.score(), 11);
    assert_eq!(g.mark_bonus().points, 1);
}

/// Misses never take the multiplier below ×1.0, so a right eat scores
/// its plain points, never less.
#[test]
fn misses_stop_at_the_floor() {
    let mut g = playing(Mode::Factors, 2, 8);
    let (wrong, right) = (where_(&g, false), where_(&g, true));
    cross(&mut g, &wrong[..1]);
    cross(&mut g, &right[..4]);
    cross(&mut g, &right[..4]);
    let b = g.mark_bonus();
    assert_eq!((b.wrong, b.misses, b.percent), (1, 4, 100));
    put_nommer(&mut g, right[5]);
    g.handle(Action::Eat);
    assert_eq!(g.score(), 10);
    assert_eq!(g.mark_bonus().points, 0);
}

/// The misses start again on the next level.
#[test]
fn misses_reset_with_the_level() {
    let mut g = playing(Mode::Factors, 2, 8);
    let (wrong, right) = (where_(&g, false), where_(&g, true));
    cross(&mut g, &wrong[..2]);
    cross(&mut g, &right[..2]);
    assert_eq!(g.mark_bonus().misses, 2);
    cross(&mut g, &right[..2]);
    eat_all_correct(&mut g);
    assert_eq!(g.phase(), &Phase::LevelClear);
    // The box still has them to show.
    assert_eq!(g.mark_bonus().misses, 2);
    run(&mut g, 2.0);
    assert_eq!((g.phase(), g.level()), (&Phase::LevelIntro, 3));
    assert_eq!(g.mark_bonus(), MarkBonus::default());
}

/// Eat the wrong number at `p` and close the box.
fn eat_wrong(g: &mut Game, p: Pos) {
    put_nommer(g, p);
    g.handle(Action::Eat);
    g.handle(Action::Continue);
    assert_eq!(g.phase(), &Phase::Playing);
}

/// A wrong number the player ate is not one they deduced: crossing it
/// out afterwards is a mark and nothing more. Past level 5, where no red
/// cross is placed for the eat, the game remembers the cell itself.
#[test]
fn a_wrongly_eaten_cell_is_left_out_past_level_5() {
    let mut g = playing(Mode::Factors, 8, 8);
    let wrong = where_(&g, false);
    eat_wrong(&mut g, wrong[0]);
    assert_eq!(g.mark(wrong[0]), None, "no red cross past level 5");

    cross(&mut g, &wrong[..2]);
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.percent), (2, 1, 110));
}

/// Through level 5 the red cross is the game's already; clearing it and
/// crossing the number again still finds nothing.
#[test]
fn a_wrongly_eaten_cell_is_left_out_through_level_5() {
    let mut g = playing(Mode::Factors, 2, 8);
    let wrong = where_(&g, false);
    eat_wrong(&mut g, wrong[0]);
    assert_eq!(g.mark(wrong[0]), Some(Mark::Proven));
    assert_eq!(g.mark_bonus().percent, 100);

    g.board.set_mark(wrong[0], None);
    cross(&mut g, &wrong[..2]);
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.percent), (2, 1, 110));
}

/// A Scrambler rewriting the cell gives a fresh number, a new cell to
/// the marks bonus: crossing it out counts again if it is wrong.
#[test]
fn a_rewritten_cell_counts_again() {
    for seed in 1..40 {
        let mut g = playing(Mode::Factors, 8, 8);
        let wrong = where_(&g, false);
        let cell = wrong
            .iter()
            .copied()
            .find(|p| p.y > 0 && *p != Pos { x: 5, y: 4 })
            .expect("a wrong cell below the top row");
        eat_wrong(&mut g, cell);
        put_nommer(&mut g, Pos { x: 5, y: 4 });
        g.snarks.push(Snark::enter(
            SnarkKind::Scrambler,
            cell,
            Dir::Up,
            0.5,
            &T,
            &mut StdRng::seed_from_u64(seed),
        ));
        run(&mut g, 0.55);
        assert_ne!(g.snarks[0].motion.to, cell, "the Scrambler stepped on");
        let fresh = g.board.get(cell).expect("a number");
        if fresh.cell.correct {
            continue;
        }
        cross(&mut g, &[cell]);
        let b = g.mark_bonus();
        assert_eq!((b.marks, b.wrong, b.percent), (1, 1, 110), "seed {seed}");
        return;
    }
    panic!("no seed drew a wrong number");
}

/// The "X-peck" player crosses every number, keeps the cross where the
/// count rose, and otherwise clears it and eats, at once or after the
/// whole board is probed. Each right answer it probes costs a miss, so
/// over a board it earns less from the multiplier than a player who
/// crosses only the half of the wrong numbers they are sure of and never
/// touches a right one. (The second way, probing first, is the pecker's
/// best case: every wrong number found before the first eat.)
#[test]
fn x_pecking_earns_less_than_crossing_what_you_know() {
    let boards = [
        (Mode::Multiples, 2),
        (Mode::Factors, 2),
        (Mode::Primes, 3),
        (Mode::Equals, 4),
        (Mode::Mixed, 3),
        (Mode::Addition, 3),
        (Mode::Multiplication, 3),
    ];
    for (mode, level) in boards {
        for seed in [3, 11, 29] {
            let sure = crossing_the_sure(mode, level, seed);
            for at_once in [true, false] {
                let peck = x_peck(mode, level, seed, at_once);
                println!(
                    "{mode:?} L{level} seed {seed} at once {at_once}: peck {peck}, sure {sure}"
                );
                assert!(
                    peck < sure,
                    "{mode:?} L{level} seed {seed}, eating at once {at_once}: \
                     pecking earned {peck}, knowing {sure}"
                );
            }
        }
    }
}

/// Points the multiplier added to one board played by the X-peck
/// player, who eats each cleared number at once or once every number has
/// been probed.
fn x_peck(mode: Mode, level: u32, seed: u64, at_once: bool) -> u64 {
    let mut g = playing(mode, level, seed);
    for (p, _) in cells(&g) {
        let before = g.mark_bonus().wrong;
        put_nommer(&mut g, p);
        g.handle(Action::ToggleMark);
        if g.mark_bonus().wrong == before {
            g.handle(Action::ToggleMark);
            if at_once {
                g.handle(Action::Eat);
            }
        }
    }
    eat_all_correct(&mut g);
    g.mark_bonus().points
}

/// Points the multiplier added when the player crosses half the wrong
/// numbers, and no right one, then eats every right answer.
fn crossing_the_sure(mode: Mode, level: u32, seed: u64) -> u64 {
    let mut g = playing(mode, level, seed);
    let wrong = where_(&g, false);
    cross(&mut g, &wrong[..wrong.len() / 2]);
    eat_all_correct(&mut g);
    g.mark_bonus().points
}

/// A wrong eat's red cross, through level 5, raises nothing.
#[test]
fn a_wrong_eats_proven_cross_raises_nothing() {
    let mut g = playing(Mode::Primes, 1, 5);
    let wrong = where_(&g, false)[0];
    put_nommer(&mut g, wrong);
    g.handle(Action::Eat);
    g.handle(Action::Continue);
    assert_eq!(g.mark(wrong), Some(Mark::Proven));
    assert_eq!(g.mark_bonus(), MarkBonus::default());
}

/// Each right eat scores its points times the multiplier as it stands
/// at the eat, to the nearest whole point, a half rounding up; what the
/// multiplier added adds up for the level.
#[test]
fn a_right_eat_scores_the_multiplier_at_the_eat() {
    // Level 1: 5 points; one cross on a wrong number makes 5.5, so 6.
    let mut g = playing(Mode::Primes, 1, 5);
    let (wrong, right) = (where_(&g, false), where_(&g, true));
    cross(&mut g, &wrong[..1]);
    put_nommer(&mut g, right[0]);
    g.handle(Action::Eat);
    assert_eq!(g.score(), 6);
    assert_eq!(g.mark_bonus().points, 1);

    // Two more: ×1.3 makes 6.5, so 7.
    cross(&mut g, &wrong[1..3]);
    put_nommer(&mut g, right[1]);
    g.handle(Action::Eat);
    assert_eq!(g.score(), 13);
    assert_eq!(g.mark_bonus().points, 3);

    // Cleared again, the next eat scores its 5.
    cross(&mut g, &wrong[..3]);
    put_nommer(&mut g, right[2]);
    g.handle(Action::Eat);
    assert_eq!(g.score(), 18);
    assert_eq!(g.mark_bonus().points, 3);

    // Level 3 with three: 15 × 1.3 = 19.5, so 20.
    let mut g = playing(Mode::Multiples, 3, 5);
    let (wrong, right) = (where_(&g, false), where_(&g, true));
    cross(&mut g, &wrong[..3]);
    put_nommer(&mut g, right[0]);
    g.handle(Action::Eat);
    assert_eq!(g.score(), 20);
    assert_eq!(g.mark_bonus().points, 5);
}

/// The multiplier stops at the tuning's cap, and its step and cap are
/// the tuning's.
#[test]
fn the_multiplier_stops_at_its_cap() {
    let mut g = playing(Mode::Factors, 2, 8);
    let (wrong, right) = (where_(&g, false), where_(&g, true));
    assert!(wrong.len() >= 12, "{}", wrong.len());
    cross(&mut g, &wrong[..12]);
    assert_eq!(g.mark_bonus().percent, 200);
    put_nommer(&mut g, right[0]);
    g.handle(Action::Eat);
    assert_eq!(g.score(), 20, "10 points, doubled and no more");

    let mut tuning = Tuning::default();
    tuning.marks.bonus_step = 0.25;
    tuning.marks.bonus_max = 1.5;
    let mut g = Game::new(GameConfig {
        tuning,
        ..cfg(Mode::Factors, 2, 8)
    });
    g.handle(Action::Continue);
    g.spawn_secs = 1e9;
    cross(&mut g, &wrong[..1]);
    assert_eq!(g.mark_bonus().percent, 125);
    cross(&mut g, &wrong[1..3]);
    assert_eq!(g.mark_bonus().percent, 150);
    put_nommer(&mut g, right[0]);
    g.handle(Action::Eat);
    assert_eq!(g.score(), 15);
}

/// The level clear keeps what the marks found and earned for its box,
/// with the clear bonus as ever (no multiplier on it); the next level
/// starts at ×1 with nothing found.
#[test]
fn the_level_clear_counts_the_marks_and_the_next_level_resets() {
    let mut g = playing(Mode::Factors, 2, 8);
    let (wrong, right) = (where_(&g, false), where_(&g, true));
    cross(&mut g, &wrong[..6]);
    eat_all_correct(&mut g);
    assert_eq!(g.phase(), &Phase::LevelClear);
    let eats = right.len() as u64 * T.marked_eat_points(2, 6, 0);
    assert_eq!(g.score(), eats + T.clear_bonus(2));
    let b = g.mark_bonus();
    assert_eq!((b.found, b.points), (6, eats - right.len() as u64 * 10));
    // The crosses are gone with the level, so the live count is too.
    assert_eq!((b.marks, b.wrong, b.percent), (0, 0, 100));

    run(&mut g, 2.0);
    assert_eq!((g.phase(), g.level()), (&Phase::LevelIntro, 3));
    assert_eq!(g.mark_bonus(), MarkBonus::default());
}

/// A level played without crosses finds nothing and earns nothing.
#[test]
fn a_level_without_crosses_finds_nothing() {
    let mut g = playing(Mode::Factors, 2, 8);
    let right = where_(&g, true).len() as u64;
    eat_all_correct(&mut g);
    assert_eq!(g.score(), right * 10 + T.clear_bonus(2));
    assert_eq!(g.mark_bonus(), MarkBonus::default());
}

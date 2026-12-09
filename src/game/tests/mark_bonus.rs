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

/// The count is the honest one: only the player's own crosses on wrong
/// numbers. A cross on a right answer counts as a mark but adds nothing;
/// a proven cross is the game's and counts as neither; clearing a cross
/// lowers the count.
#[test]
fn only_guesses_on_wrong_numbers_count() {
    let mut g = playing(Mode::Factors, 2, 8);
    let (wrong, right) = (where_(&g, false), where_(&g, true));
    assert_eq!(g.mark_bonus(), MarkBonus::default());
    assert_eq!(g.mark_bonus().percent, 100);

    cross(&mut g, &wrong[..3]);
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.percent), (3, 3, 130));

    // Two crosses on right answers: five crosses, still three found.
    cross(&mut g, &right[..2]);
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.percent), (5, 3, 130));

    // A proven cross is not the player's.
    g.board.set_mark(wrong[3], Some(Mark::Proven));
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.percent), (5, 3, 130));

    // Clearing a cross on a wrong number lowers the count; on a right
    // answer, only the marks.
    cross(&mut g, &wrong[..1]);
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.percent), (4, 2, 120));
    cross(&mut g, &right[..1]);
    let b = g.mark_bonus();
    assert_eq!((b.marks, b.wrong, b.percent), (3, 2, 120));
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
    let eats = right.len() as u64 * T.marked_eat_points(2, 6);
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

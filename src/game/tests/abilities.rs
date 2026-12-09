//! Snark abilities: how each extra moves a Snark, which badge it shows,
//! and which Snarks get which extras at which level.

use super::*;
use crate::game::snark::{Surroundings, draw_extras};
use crate::game::walls::Walls;
use nomnum_tuning::AbilityStage;

/// The default tuning with `edit` applied, checked playable.
fn tuned(edit: impl FnOnce(&mut Tuning)) -> Tuning {
    let mut t = Tuning::default();
    edit(&mut t);
    assert_eq!(t.validate(), Ok(()));
    t
}

/// Every extra acts on every step it can.
static KEEN: LazyLock<Tuning> = LazyLock::new(|| {
    tuned(|t| {
        t.abilities.jump_chance = 1.0;
        t.abilities.chase_chance = 1.0;
        t.abilities.wander_chance = 1.0;
    })
});

fn walls_at(list: &[(Pos, Dir)]) -> Walls {
    let mut w = Walls::none(6, 5);
    for &(p, d) in list {
        w.add(p, d);
    }
    w
}

fn around<'a>(
    walls: &'a Walls,
    nommer: Pos,
    others: &'a [Pos],
    tuning: &'a Tuning,
) -> Surroundings<'a> {
    Surroundings {
        walls,
        nommer,
        others,
        tuning,
    }
}

/// A `kind` on `p` that last moved `heading`, with `extras`.
fn snark(kind: SnarkKind, p: Pos, heading: Dir, extras: &[Ability]) -> Snark {
    let mut rng = StdRng::seed_from_u64(0);
    Snark::enter(kind, p, heading.opposite(), 1.0, &T, &mut rng)
        .with_extras(extras.iter().copied().collect())
}

const fn at(x: i32, y: i32) -> Pos {
    Pos { x, y }
}

// ---- Jumper ----

/// A Jumper crouches on (2, 2) for one step, standing still, then leaps
/// two cells on, over the wall on its right and the cell beyond it.
#[test]
fn a_jumper_crouches_then_leaps_over_a_wall() {
    let walls = walls_at(&[(at(2, 2), Dir::Right)]);
    let s = around(&walls, at(0, 0), &[], &KEEN);
    let mut rng = StdRng::seed_from_u64(1);
    let mut j = snark(SnarkKind::Hopper, at(2, 2), Dir::Right, &[Ability::Jumper]);

    j.step(&s, &mut rng);
    let crouch = j.view();
    assert!(crouch.crouching, "the beat before the leap is a crouch");
    assert_eq!((crouch.motion.from, crouch.motion.to), (at(2, 2), at(2, 2)));

    j.step(&s, &mut rng);
    let leap = j.view();
    assert!(!leap.crouching);
    assert_eq!((leap.motion.from, leap.motion.to), (at(2, 2), at(4, 2)));
}

/// With no wall, the leap goes over the next cell all the same, and the
/// walk frame holds still through the crouch.
#[test]
fn a_jumper_leaps_over_a_cell() {
    let walls = Walls::none(6, 5);
    let s = around(&walls, at(0, 0), &[], &KEEN);
    let mut rng = StdRng::seed_from_u64(1);
    let mut j = snark(SnarkKind::Drifter, at(1, 1), Dir::Down, &[Ability::Jumper]);
    let frame = j.view().frame;
    j.step(&s, &mut rng);
    assert!(j.view().crouching);
    assert_eq!(j.view().frame, frame, "a crouch is not a walk step");
    j.step(&s, &mut rng);
    assert_eq!(j.pos, at(1, 3));
}

/// A Jumper never leaps off the board or onto another Snark: it does not
/// crouch toward either, and a Snark that steps onto its landing cell
/// during the crouch calls the leap off.
#[test]
fn a_jumper_never_lands_off_the_board_or_on_a_snark() {
    let walls = Walls::none(6, 5);
    let mut rng = StdRng::seed_from_u64(3);
    // Two cells right of (4, 2) is off the board.
    let s = around(&walls, at(0, 0), &[], &KEEN);
    let mut j = snark(SnarkKind::Hopper, at(4, 2), Dir::Right, &[Ability::Jumper]);
    j.step(&s, &mut rng);
    assert!(!j.view().crouching);
    assert_eq!(manhattan(j.view().motion.from, j.pos), 1, "an ordinary hop");

    // A Snark stands where it would land.
    let blocked = [at(4, 2)];
    let s = around(&walls, at(0, 0), &blocked, &KEEN);
    let mut j = snark(SnarkKind::Hopper, at(2, 2), Dir::Right, &[Ability::Jumper]);
    j.step(&s, &mut rng);
    assert!(!j.view().crouching);
    assert_ne!(j.pos, at(4, 2));

    // A Snark arrives there during the crouch.
    let s = around(&walls, at(0, 0), &[], &KEEN);
    let mut j = snark(SnarkKind::Hopper, at(2, 2), Dir::Right, &[Ability::Jumper]);
    j.step(&s, &mut rng);
    assert!(j.view().crouching);
    let s = around(&walls, at(0, 0), &blocked, &KEEN);
    j.step(&s, &mut rng);
    assert_ne!(j.pos, at(4, 2));
    assert_eq!(manhattan(at(2, 2), j.pos), 1, "it hops instead");
}

/// A Jumper crouched on (1, 2), facing right, with a step every half
/// second: its leap passes (2, 2) and lands on (3, 2).
fn crouched_jumper(g: &mut Game) {
    let mut rng = StdRng::seed_from_u64(0);
    let mut j = Snark::enter(SnarkKind::Hopper, at(1, 2), Dir::Left, 0.5, &T, &mut rng)
        .with_extras(Extras::NONE.with(Ability::Jumper));
    j.crouch = Some(Dir::Right);
    g.snarks.push(j);
}

fn caught(g: &Game) -> bool {
    g.lives() == 2 && matches!(g.phase(), Phase::Explaining(_)) && g.snarks().is_empty()
}

/// A leap that lands on the Nommer is a catch.
#[test]
fn a_jumper_landing_on_the_nommer_is_a_catch() {
    let mut g = playing(Mode::Multiples, 1, 3);
    put_nommer(&mut g, at(3, 2));
    crouched_jumper(&mut g);
    run(&mut g, 0.55);
    assert!(caught(&g));
}

/// A leap over a standing Nommer is a catch too: the cell it jumps over
/// counts, not only the one it lands on.
#[test]
fn a_leap_over_the_nommer_catches_it() {
    let mut g = playing(Mode::Multiples, 1, 3);
    put_nommer(&mut g, at(2, 2));
    crouched_jumper(&mut g);
    run(&mut g, 0.55);
    assert!(caught(&g));

    // The same leap with the Nommer off its path catches nothing.
    let mut g = playing(Mode::Multiples, 1, 3);
    put_nommer(&mut g, at(2, 3));
    crouched_jumper(&mut g);
    run(&mut g, 0.55);
    assert_eq!(g.lives(), 3);
    assert_eq!(g.snarks()[0].motion.to, at(3, 2));
}

/// The Nommer stepping into the cell a leap crosses is caught whichever
/// of the two moves first in the frame.
#[test]
fn a_nommer_stepping_into_a_leap_is_caught_in_either_order() {
    // The Nommer steps first; the leap then passes over it.
    let mut g = playing(Mode::Multiples, 1, 3);
    put_nommer(&mut g, at(2, 1));
    crouched_jumper(&mut g);
    g.handle(Action::Move(Dir::Down));
    assert_eq!(g.lives(), 3, "the Snark is only crouching");
    run(&mut g, 0.55);
    assert!(caught(&g), "the leap passed over the Nommer");

    // The leap first; the Nommer then steps into the cell it crossed.
    let mut g = playing(Mode::Multiples, 1, 3);
    put_nommer(&mut g, at(2, 1));
    crouched_jumper(&mut g);
    run(&mut g, 0.55);
    assert_eq!(g.lives(), 3);
    assert_eq!(g.snarks()[0].motion.to, at(3, 2));
    g.handle(Action::Move(Dir::Down));
    assert!(caught(&g), "the Nommer walked into the leap");
}

/// A Snark that crouches does not scramble the cell it stays on.
#[test]
fn a_crouching_scrambler_leaves_its_own_cell_be() {
    let left = at(0, 0);
    let mut g = Game::new(GameConfig {
        tuning: KEEN.clone(),
        ..cfg(Mode::Primes, 4, 19)
    });
    g.handle(Action::Continue);
    g.spawn_secs = 1e9;
    put_nommer(&mut g, at(5, 4));
    g.board
        .set(left, Slot::new(&Rule::Primes, Value::Num(1000)));
    let mut rng = StdRng::seed_from_u64(2);
    g.snarks.push(
        Snark::enter(SnarkKind::Drifter, left, Dir::Left, 0.5, &T, &mut rng)
            .with_extras(Extras::NONE.with(Ability::Jumper).with(Ability::Scrambling)),
    );
    run(&mut g, 0.55);
    assert!(g.snarks()[0].crouching, "it crouched on the spot");
    assert_eq!(g.board.get(left).unwrap().cell.label, "1000");
}

/// `~` on a Mixed board gives the cell a new number under the rule and
/// the badge it had.
#[test]
fn scrambling_keeps_a_mixed_cells_badge_and_rule() {
    let mut g = playing_without_gates(Mode::Mixed, 4, 2024);
    put_nommer(&mut g, at(5, 4));
    let left = at(0, 0);
    let before = g.board.get(left).unwrap().clone();
    assert!(before.cell.badge.is_some(), "a Mixed cell has a badge");
    let mut rng = StdRng::seed_from_u64(2);
    g.snarks.push(
        Snark::enter(SnarkKind::Drifter, left, Dir::Left, 0.5, &T, &mut rng)
            .with_extras(Extras::NONE.with(Ability::Scrambling)),
    );
    run(&mut g, 0.55);
    assert_eq!(g.snarks()[0].motion.to, at(1, 0));
    let after = g.board.get(left).unwrap();
    assert_eq!(after.rule, before.rule);
    assert!(after.cell.badge.is_some());
}

/// A cell the Nommer has eaten leaves a ghost, not a number: `~` has
/// nothing to scramble there and the ghost stays as it was.
#[test]
fn scrambling_leaves_ghosts_alone() {
    let left = at(0, 0);
    let mut g = playing(Mode::Primes, 4, 19);
    put_nommer(&mut g, at(5, 4));
    g.board.set(left, Slot::new(&Rule::Primes, Value::Num(7)));
    g.board.eat_correct(left);
    assert_eq!(g.board.ghost_at(left), Some("7"));
    let mut rng = StdRng::seed_from_u64(2);
    g.snarks.push(
        Snark::enter(SnarkKind::Drifter, left, Dir::Left, 0.5, &T, &mut rng)
            .with_extras(Extras::NONE.with(Ability::Scrambling)),
    );
    run(&mut g, 0.55);
    assert_eq!(g.snarks()[0].motion.to, at(1, 0));
    assert!(g.board.get(left).is_none(), "no live number appeared");
    assert_eq!(g.board.ghost_at(left), Some("7"));
}

/// A Snark that starts its way off the board drops a crouch it was in.
#[test]
fn a_crouch_ends_when_the_snark_starts_to_exit() {
    let walls = Walls::none(6, 5);
    let s = around(&walls, at(0, 0), &[], &KEEN);
    let mut rng = StdRng::seed_from_u64(1);
    let mut j = snark(SnarkKind::Hopper, at(2, 2), Dir::Right, &[Ability::Jumper]);
    j.step(&s, &mut rng);
    assert!(j.view().crouching);
    j.moves_left = 0;
    j.step(&s, &mut rng);
    assert!(!j.view().crouching);
    assert_eq!(manhattan(at(2, 2), j.pos), 1, "a step, not a leap");
}

/// Played out on walled boards with several Jumpers of every kind, every
/// leap comes straight after a crouch on the cell it leaps from, lands on
/// the board, and lands where no other Snark is.
#[test]
fn every_leap_is_telegraphed_and_lands_well() {
    let tuning = tuned(|t| t.abilities.jump_chance = 0.5);
    let mut leaps = 0;
    for seed in 0..12 {
        let mut g = Game::new(GameConfig {
            tuning: tuning.clone(),
            ..cfg(Mode::Multiples, 9, seed)
        });
        g.handle(Action::Continue);
        g.spawn_secs = 1e9;
        put_nommer(&mut g, at(9, 9));
        for (i, kind) in SnarkKind::ALL.into_iter().enumerate() {
            let p = at(i as i32 + 1, (i % 2) as i32 * 3 + 1);
            let mut rng = StdRng::seed_from_u64(seed);
            g.snarks.push(
                Snark::enter(kind, p, Dir::Left, 0.4, &tuning, &mut rng)
                    .with_extras(Extras::NONE.with(Ability::Jumper)),
            );
        }
        let mut last: Vec<SnarkView> = g.snarks();
        for _ in 0..600 {
            g.tick(FRAME);
            let now = g.snarks();
            if now.len() != last.len() {
                break;
            }
            for (k, v) in now.iter().enumerate() {
                let m = v.motion;
                if m.from != last[k].motion.from || m.to != last[k].motion.to {
                    // A new step began.
                    if manhattan(m.from, m.to) == 2 {
                        leaps += 1;
                        assert!(last[k].crouching, "seed {seed}: leap with no crouch");
                        assert_eq!(last[k].motion.to, m.from);
                        assert!(g.board.walls.in_bounds(m.to), "seed {seed}: off the board");
                        let others: Vec<Pos> = now
                            .iter()
                            .enumerate()
                            .filter(|(j, _)| *j != k)
                            .map(|(_, o)| o.motion.to)
                            .collect();
                        assert!(!others.contains(&m.to), "seed {seed}: onto a Snark");
                    }
                    if last[k].crouching {
                        // A crouch is followed by a leap or, if the landing
                        // was taken meanwhile, by an ordinary step.
                        assert!(manhattan(m.from, m.to) <= 2);
                    }
                }
            }
            last = now;
        }
    }
    assert!(leaps > 20, "only {leaps} leaps");
}

// ---- Chaser ----

/// A Chaser steps toward the Nommer along a shortest path round the
/// walls, not through them: from (0, 2), with a wall on its right and the
/// Nommer two cells beyond, it goes round, one move nearer each step.
#[test]
fn a_chaser_closes_in_round_the_walls() {
    let walls = walls_at(&[(at(0, 2), Dir::Right), (at(1, 2), Dir::Right)]);
    let nommer = at(2, 2);
    let s = around(&walls, nommer, &[], &KEEN);
    let mut rng = StdRng::seed_from_u64(5);
    for kind in [SnarkKind::Drifter, SnarkKind::Hopper, SnarkKind::Scrambler] {
        let mut c = snark(kind, at(0, 2), Dir::Right, &[Ability::Chaser]);
        let mut dist = walls.distance(c.pos, nommer).unwrap();
        assert_eq!(dist, 4);
        while dist > 0 {
            let from = c.pos;
            c.step(&s, &mut rng);
            assert!(
                walls
                    .first_steps(from, nommer)
                    .iter()
                    .any(|d| from.step(*d) == c.pos)
            );
            let now = walls.distance(c.pos, nommer).unwrap();
            assert_eq!(now + 1, dist, "{kind:?}");
            dist = now;
        }
    }
}

// ---- Scrambling ----

/// A Drifter with `~` rewrites the number it leaves under the same rule,
/// drawing the new value from the Snark stream: the board stream is left
/// as a plain Drifter leaves it.
#[test]
fn scrambling_changes_the_cell_it_leaves() {
    let left = at(0, 0);
    let mut games = Vec::new();
    for extras in [&[][..], &[Ability::Scrambling][..]] {
        let mut g = playing(Mode::Primes, 4, 19);
        put_nommer(&mut g, at(5, 4));
        // 1000 is beyond any PRIMES board, so a fresh draw can't repeat it.
        g.board
            .set(left, Slot::new(&Rule::Primes, Value::Num(1000)));
        let mut rng = StdRng::seed_from_u64(2);
        g.snarks.push(
            Snark::enter(SnarkKind::Drifter, left, Dir::Left, 0.5, &T, &mut rng)
                .with_extras(extras.iter().copied().collect()),
        );
        run(&mut g, 0.55);
        assert_eq!(g.snarks()[0].motion.to, at(1, 0), "it has stepped on");
        games.push(g);
    }
    let plain = games[0].board.get(left).unwrap();
    assert_eq!(plain.cell.label, "1000", "a plain Drifter leaves it be");
    let new = games[1].board.get(left).unwrap();
    assert_ne!(new.cell.label, "1000");
    assert_eq!(new.cell.correct, Rule::Primes.fits(&new.value));
    assert!(
        games[0].boards == games[1].boards,
        "the board stream is untouched"
    );
}

// ---- Wanderer ----

/// A Wanderer's steps are open moves only: in a pocket walled on three
/// sides it can only go back out, and on a walled board every step it
/// takes crosses no wall.
#[test]
fn a_wanderer_takes_open_moves_only() {
    let pocket = walls_at(&[
        (at(2, 2), Dir::Right),
        (at(2, 2), Dir::Up),
        (at(2, 2), Dir::Down),
    ]);
    let s = around(&pocket, at(5, 4), &[], &KEEN);
    for seed in 0..30 {
        let mut rng = StdRng::seed_from_u64(seed);
        // A Drifter heading right would turn at the wall; this one wanders.
        let mut w = snark(
            SnarkKind::Drifter,
            at(2, 2),
            Dir::Right,
            &[Ability::Wanderer],
        );
        w.step(&s, &mut rng);
        assert_eq!(w.pos, at(1, 2), "seed {seed}");
    }

    let walls = Walls::generate(6, 5, 12, &mut StdRng::seed_from_u64(4));
    let s = around(&walls, at(5, 4), &[], &KEEN);
    let mut rng = StdRng::seed_from_u64(9);
    let mut w = snark(
        SnarkKind::Stalker,
        at(2, 2),
        Dir::Right,
        &[Ability::Wanderer],
    );
    for _ in 0..12 {
        let from = w.pos;
        w.step(&s, &mut rng);
        let dir = DIRS_ALL.into_iter().find(|d| from.step(*d) == w.pos);
        assert!(
            dir.is_some_and(|d| walls.open(from, d)),
            "{from:?} → {:?}",
            w.pos
        );
    }
}

const DIRS_ALL: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

// ---- badges and recipes ----

/// A Snark shows only its most dangerous extra: ^ over ! over ~ over ?.
/// With none it shows no badge.
#[test]
fn the_badge_shows_the_most_dangerous_extra() {
    use Ability::*;
    let badge = |list: &[Ability]| list.iter().copied().collect::<Extras>().badge();
    assert_eq!(badge(&[]), None);
    assert_eq!(Extras::NONE.badge(), None);
    assert_eq!(badge(&[Wanderer]), Some(Wanderer));
    assert_eq!(badge(&[Wanderer, Scrambling]), Some(Scrambling));
    assert_eq!(badge(&[Scrambling, Chaser, Wanderer]), Some(Chaser));
    assert_eq!(badge(&[Wanderer, Jumper, Chaser]), Some(Jumper));
    assert_eq!(badge(&Ability::ALL), Some(Jumper));
    let glyphs: String = Ability::ALL.into_iter().map(badge_glyph).collect();
    assert_eq!(glyphs, "^!~?");
    let plain = snark(SnarkKind::Drifter, at(0, 0), Dir::Right, &[]);
    assert_eq!(plain.view().extras.badge(), None);
}

/// A kind never gets its own way as an extra: no `!` Stalker, no `~`
/// Scrambler, and no `?` on a Hopper or a Scrambler, whose steps are
/// random anyway. A Drifter can get every one.
#[test]
fn a_kind_never_gets_its_own_way_as_an_extra() {
    let all = tuned(|t| {
        t.abilities.normal = vec![AbilityStage {
            from_level: 1,
            chance: 1.0,
            abilities: Ability::ALL.to_vec(),
            most: 4,
        }];
    });
    let never = |kind| match kind {
        SnarkKind::Drifter => vec![],
        SnarkKind::Hopper => vec![Ability::Wanderer],
        SnarkKind::Stalker => vec![Ability::Chaser],
        SnarkKind::Scrambler => vec![Ability::Scrambling, Ability::Wanderer],
    };
    let mut rng = StdRng::seed_from_u64(7);
    for kind in SnarkKind::ALL {
        let mut seen = Extras::NONE;
        for _ in 0..200 {
            let extras = draw_extras(kind, 1, Challenge::Normal, &all, &mut rng);
            assert!(!extras.is_empty());
            for a in &never(kind) {
                assert!(!extras.has(*a), "{kind:?} got {a:?}");
            }
            seen = extras.iter().fold(seen, Extras::with);
        }
        let can: Vec<Ability> = Ability::ALL
            .into_iter()
            .filter(|a| !never(kind).contains(a))
            .collect();
        assert_eq!(seen.iter().collect::<Vec<_>>(), can, "{kind:?}");
    }
}

/// Extras follow the tuning's table level by level: none before level 6,
/// and not a single draw from the Snark stream there; then only what each
/// stage lists, never more than its `most`.
#[test]
fn extras_follow_the_recipe_for_the_level() {
    for kind in SnarkKind::ALL {
        let (mut a, b) = (StdRng::seed_from_u64(1), StdRng::seed_from_u64(1));
        for level in 1..=5 {
            assert_eq!(
                draw_extras(kind, level, Challenge::Normal, &T, &mut a),
                Extras::NONE
            );
        }
        assert!(a == b, "{kind:?}: levels 1 to 5 draw nothing");
    }
    let mut rng = StdRng::seed_from_u64(2);
    for level in 6..=16 {
        let stage = Tuning::ability_stage(&T.abilities.normal, level).unwrap();
        let mut with = 0;
        for _ in 0..300 {
            let extras = draw_extras(SnarkKind::Drifter, level, Challenge::Normal, &T, &mut rng);
            for e in extras.iter() {
                assert!(stage.abilities.contains(&e), "level {level}: {e:?}");
            }
            assert!(extras.iter().count() <= stage.most as usize);
            with += usize::from(!extras.is_empty());
        }
        // The share with any extra is near the stage's chance.
        let share = with as f64 / 300.0;
        assert!((share - stage.chance).abs() < 0.1, "level {level}: {share}");
    }
    // Another table: Jumpers from level 2, every time.
    let early = tuned(|t| {
        t.abilities.normal = vec![
            AbilityStage {
                from_level: 1,
                chance: 0.0,
                abilities: vec![],
                most: 1,
            },
            AbilityStage {
                from_level: 2,
                chance: 1.0,
                abilities: vec![Ability::Jumper],
                most: 1,
            },
        ];
    });
    assert_eq!(
        draw_extras(SnarkKind::Hopper, 1, Challenge::Normal, &early, &mut rng),
        Extras::NONE
    );
    let jumper = Extras::NONE.with(Ability::Jumper);
    assert_eq!(
        draw_extras(SnarkKind::Hopper, 2, Challenge::Normal, &early, &mut rng),
        jumper
    );
}

/// In play, the Snarks that step in carry their level's extras: none on
/// level 5, some on level 12.
#[test]
fn snarks_enter_with_their_levels_extras() {
    let count = |level| {
        let mut extras = 0;
        for seed in 0..6 {
            let mut g = playing(Mode::Multiples, level, seed);
            g.spawn_secs = 0.0;
            put_nommer(&mut g, at(2, 2));
            for _ in 0..1800 {
                g.tick(FRAME);
                extras += g.snarks().iter().filter(|s| !s.extras.is_empty()).count();
                if g.phase() != &Phase::Playing {
                    g.handle(Action::Continue);
                }
            }
        }
        extras
    };
    assert_eq!(count(5), 0);
    assert!(count(12) > 0);
}

/// A Snark with an extra that catches the Nommer says what its badge
/// means; one without says what its kind does, as before.
#[test]
fn the_catch_names_the_badge() {
    assert_eq!(
        rules::caught_text(SnarkKind::Hopper, Some(Ability::Jumper)),
        "A Hopper with ^ got you! Snarks with ^ crouch, then leap two cells, even over a wall."
    );
    assert_eq!(
        rules::caught_text(SnarkKind::Stalker, None),
        "A Stalker got you! Stalkers follow you, but they are slow. Keep moving."
    );
    // Level 1 has no walls: the Nommer walks into the Snark.
    let mut g = playing(Mode::Multiples, 1, 3);
    put_nommer(&mut g, at(3, 2));
    let mut rng = StdRng::seed_from_u64(0);
    let extras = [Ability::Wanderer, Ability::Scrambling];
    g.snarks.push(
        Snark::enter(SnarkKind::Drifter, at(2, 2), Dir::Left, 9.0, &T, &mut rng)
            .with_extras(extras.into_iter().collect()),
    );
    g.handle(Action::Move(Dir::Left));
    let Phase::Explaining(text) = g.phase() else {
        panic!("not caught: {:?}", g.phase());
    };
    assert_eq!(
        text,
        "A Drifter with ~ got you! Snarks with ~ change the numbers they walk over."
    );
}

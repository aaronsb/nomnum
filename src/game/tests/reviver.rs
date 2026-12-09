//! The Reviver: when it comes, where it flies, what it restores, and
//! that it never harms the Nommer.

use super::*;
use crate::game::reviver::Reviver;

const fn at(x: i32, y: i32) -> Pos {
    Pos { x, y }
}

/// A level-7 game on Hard in play with the right answers at `ghosts`
/// eaten, no Snark due, and a Reviver due at once.
fn reviver_game(seed: u64, ghosts: &[Pos]) -> Game {
    let mut g = playing_on(Challenge::Hard, Mode::Multiples, 7, seed);
    put_nommer(&mut g, at(9, 9));
    let rule = g.rules()[0];
    for &p in ghosts {
        // 7 × 1 fits whatever table the level dealt, as a multiple of n
        // is dealt by `Slot::new` from the rule itself.
        let n = match rule {
            Rule::MultiplesOf(n) => n,
            _ => unreachable!(),
        };
        g.board.set(p, Slot::new(&rule, Value::Num(n)));
        g.board.eat_correct(p);
        assert!(g.ghost(p).is_some());
    }
    g.reviver_secs = 0.0;
    g
}

fn ghosts(g: &Game) -> Vec<Pos> {
    grid_cells(g)
        .into_iter()
        .filter(|p| g.ghost(*p).is_some())
        .collect()
}

/// Ticks until the Reviver has gone, returning every place it was seen.
fn fly_out(g: &mut Game) -> Vec<ReviverView> {
    let mut seen = Vec::new();
    for _ in 0..60 * 30 {
        g.tick(FRAME);
        match g.reviver() {
            Some(r) => seen.push(r),
            None if !seen.is_empty() => return seen,
            None => {}
        }
    }
    panic!("the Reviver never left");
}

/// With no ghost on the board no Reviver comes, however often its clock
/// runs out; and none comes before the tuning's level 7, even on Hard.
#[test]
fn no_reviver_without_a_ghost_or_before_its_level() {
    let mut g = reviver_game(1, &[]);
    for _ in 0..60 * 60 {
        g.reviver_secs = g.reviver_secs.min(0.01);
        g.tick(FRAME);
        assert_eq!(g.reviver(), None);
    }
    let mut g = playing_on(Challenge::Hard, Mode::Multiples, 6, 1);
    assert_eq!(g.reviver_secs, f32::INFINITY);
    eat_all_but_one(&mut g);
    run(&mut g, 60.0);
    assert_eq!(g.reviver(), None);
    assert!(!ghosts(&g).is_empty());
}

fn eat_all_but_one(g: &mut Game) {
    let right: Vec<Pos> = cells(g)
        .into_iter()
        .filter(|(_, s)| s.cell.correct)
        .map(|(p, _)| p)
        .collect();
    for p in &right[1..] {
        g.board.eat_correct(*p);
    }
    g.spawn_secs = 1e9;
}

/// A Reviver comes in from one cell off the board and heads straight for
/// the ghost nearest where it came in.
#[test]
fn the_reviver_flies_to_the_nearest_ghost() {
    let marked = [at(0, 0), at(5, 0), at(0, 4), at(5, 4), at(2, 2)];
    for seed in 0..40 {
        let g = reviver_game(seed, &marked);
        let mut rng = StdRng::seed_from_u64(seed);
        let r = Reviver::enter(&g.board, &mut rng).unwrap();
        let start = r.view();
        let off = start.x <= -1.0 || start.y <= -1.0 || start.x >= 6.0 || start.y >= 5.0;
        assert!(off, "seed {seed}: starts on the board at {start:?}");
        let d = |p: Pos| (p.x as f32 - start.x).hypot(p.y as f32 - start.y);
        let target = r.target().unwrap();
        for p in marked {
            assert!(
                d(target) <= d(p),
                "seed {seed}: {p:?} is nearer than {target:?}"
            );
        }
    }
    // In play, every point of its way in lies on the line to that ghost.
    let mut g = reviver_game(3, &marked);
    g.tick(FRAME);
    let start = g.reviver().unwrap();
    let target = g.reviver.as_ref().unwrap().target().unwrap();
    for _ in 0..60 * 10 {
        g.tick(FRAME);
        let Some(r) = g.reviver() else { break };
        let (ax, ay) = (r.x - start.x, r.y - start.y);
        let (bx, by) = (target.x as f32 - start.x, target.y as f32 - start.y);
        assert!((ax * by - ay * bx).abs() < 1e-3, "off the line at {r:?}");
        if g.reviver.as_ref().unwrap().target().is_none() {
            assert_eq!((r.x, r.y), (target.x as f32, target.y as f32));
            break;
        }
    }
}

/// On arrival it brings back exactly that one ghost, as the live right
/// answer it was: same label, same rule, correct; remaining() rises by
/// one and the other ghosts stay ghosts.
#[test]
fn the_reviver_restores_exactly_one_ghost() {
    for seed in 0..10 {
        let marked = [at(1, 1), at(4, 3)];
        let mut g = reviver_game(seed, &marked);
        let before = g.remaining();
        let labels: Vec<String> = marked.iter().map(|p| g.ghost(*p).unwrap().into()).collect();
        g.tick(FRAME);
        let target = g.reviver.as_ref().unwrap().target().unwrap();
        while g.reviver.as_ref().is_some_and(|r| r.target().is_some()) {
            assert_eq!(g.remaining(), before, "seed {seed}: nothing yet");
            g.tick(FRAME);
        }
        assert_eq!(g.remaining(), before + 1, "seed {seed}");
        let i = marked.iter().position(|p| *p == target).unwrap();
        let cell = g.cell(target).unwrap();
        assert!(cell.correct);
        assert_eq!(cell.label, labels[i]);
        assert_eq!(g.ghost(target), None);
        assert_eq!(ghosts(&g), vec![marked[1 - i]], "seed {seed}");
        // The restored cell eats like any right answer.
        put_nommer(&mut g, target);
        g.handle(Action::Eat);
        assert_eq!(g.remaining(), before);
    }
}

/// Then it turns to a random direction, floats off the board and is
/// gone: its last place is a cell off the board, and it restores nothing
/// more on the way.
#[test]
fn the_reviver_leaves_the_board_and_despawns() {
    let mut ways = std::collections::HashSet::new();
    for seed in 0..12 {
        let mut g = reviver_game(seed, &[at(2, 2), at(3, 3)]);
        g.tick(FRAME);
        let seen = fly_out(&mut g);
        // Last seen within one frame's float of a cell off the board.
        let last = seen.last().unwrap();
        let off = 1.0 - T.reviver.cells_per_sec / 60.0 - 1e-4;
        assert!(
            last.x <= -off || last.y <= -off || last.x >= 5.0 + off || last.y >= 4.0 + off,
            "seed {seed}: gone from {last:?}"
        );
        assert_eq!(g.reviver(), None);
        assert_eq!(ghosts(&g).len(), 1, "seed {seed}: one ghost restored");
        let (dx, dy) = (last.x - 2.0, last.y - 2.0);
        ways.insert(((dy.atan2(dx) + 4.0) * 2.0) as i32);
    }
    assert!(ways.len() >= 4, "it leaves in all directions: {ways:?}");
}

/// It is harmless: it floats over the Nommer and the Nommer walks through
/// it with no catch, no life lost and no event; and it counts toward no
/// limit on the Snarks.
#[test]
fn the_reviver_never_catches_the_nommer() {
    let ghost = at(2, 2);
    let mut g = reviver_game(4, &[ghost]);
    put_nommer(&mut g, ghost);
    g.tick(FRAME);
    let lives = g.lives();
    g.take_events();
    while g.reviver().is_some() {
        g.tick(FRAME);
        assert_eq!(g.phase(), &Phase::Playing);
        if let Some(r) = g.reviver() {
            // Walk into wherever it is.
            let p = at(r.x.round() as i32, r.y.round() as i32);
            if g.board.in_bounds(p) && g.nommer().progress >= 1.0 {
                let here = g.nommer().to;
                if let Some(d) = DIRS_ALL.into_iter().find(|d| here.step(*d) == p) {
                    g.handle(Action::Move(d));
                }
            }
        }
    }
    assert_eq!(g.lives(), lives);
    assert!(!g.take_events().contains(&GameEvent::Caught));

    // As many Snarks as the level allows still let a Reviver in, and the
    // Reviver keeps no Snark out.
    let mut g = reviver_game(5, &[ghost]);
    let most = g.cfg.tuning.max_snarks(g.level());
    let mut rng = StdRng::seed_from_u64(0);
    for x in 0..most as i32 - 1 {
        g.snarks.push(Snark::enter(
            SnarkKind::Hopper,
            at(x, 0),
            Dir::Up,
            9.0,
            &T,
            &mut rng,
        ));
    }
    g.tick(FRAME);
    assert!(g.reviver().is_some());
    g.try_spawn();
    assert_eq!(g.snarks().len() + g.warnings().len(), most);
}

const DIRS_ALL: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

/// A cleared level takes the Reviver with it.
#[test]
fn the_reviver_is_dropped_when_the_level_clears() {
    let mut g = reviver_game(6, &[at(2, 2)]);
    g.tick(FRAME);
    assert!(g.reviver().is_some());
    eat_all_but_one(&mut g);
    let last = cells(&g)
        .into_iter()
        .find(|(_, s)| s.cell.correct)
        .map(|(p, _)| p)
        .unwrap();
    put_nommer(&mut g, last);
    // No power-up is left to grab, so no bonus dash first.
    g.items.clear();
    g.handle(Action::Eat);
    assert_eq!(g.phase(), &Phase::LevelClear);
    assert_eq!(g.reviver(), None);
}

/// A catch sends the Snarks away and the Reviver flies on.
#[test]
fn the_reviver_keeps_flying_through_a_catch() {
    let mut g = reviver_game(7, &[at(2, 2)]);
    g.tick(FRAME);
    let before = g.reviver().unwrap();
    put_nommer(&mut g, at(0, 0));
    let mut rng = StdRng::seed_from_u64(0);
    g.snarks.push(Snark::enter(
        SnarkKind::Hopper,
        at(1, 0),
        Dir::Up,
        9.0,
        &T,
        &mut rng,
    ));
    g.handle(Action::Move(Dir::Right));
    assert!(matches!(g.phase(), Phase::Explaining(_)));
    assert!(g.snarks().is_empty());
    assert!(g.reviver().is_some(), "still there after the catch");
    g.handle(Action::Continue);
    run(&mut g, 0.2);
    let after = g.reviver().expect("still flying");
    assert_ne!(after, before, "and it has moved");
}

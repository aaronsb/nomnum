//! Maze walls: how boards get them, and how the Nommer, the Snarks and
//! the hints go round them.

use super::*;
use crate::game::snark::Surroundings;
use crate::game::walls::Walls;

/// Every cell the flood from (0, 0) reaches, stepping only where the game
/// says there is no wall. Written apart from `Walls` so a fault there
/// cannot hide itself.
fn reachable(g: &Game) -> usize {
    let (w, h) = g.grid_size();
    let (w, h) = (i32::from(w), i32::from(h));
    let mut seen = vec![false; (w * h) as usize];
    let mut todo = vec![Pos { x: 0, y: 0 }];
    seen[0] = true;
    while let Some(p) = todo.pop() {
        for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
            let q = p.step(d);
            let inside = q.x >= 0 && q.y >= 0 && q.x < w && q.y < h;
            if inside && !g.wall(p, d) && !seen[(q.y * w + q.x) as usize] {
                seen[(q.y * w + q.x) as usize] = true;
                todo.push(q);
            }
        }
    }
    seen.iter().filter(|s| **s).count()
}

/// Every board at every level from 1 to 30, at the Normal size and a
/// Large one, with the default density and the densest the tuning allows,
/// lets every cell reach every other. Gates are tuned away here: the
/// pockets they shut are in `gates::every_cell_outside_a_pocket_is_reachable`.
#[test]
fn every_board_is_connected() {
    let mut dense = no_gates();
    dense.walls.density_first = nomnum_tuning::MAX_WALL_DENSITY;
    dense.walls.density_max = nomnum_tuning::MAX_WALL_DENSITY;
    assert_eq!(dense.validate(), Ok(()));
    let mut walled = 0;
    for tuning in [no_gates(), dense] {
        for (w, h) in [(6, 5), (12, 8)] {
            for level in 1..=30 {
                for seed in 0..10 {
                    let g = Game::new(GameConfig {
                        grid_w: w,
                        grid_h: h,
                        tuning: tuning.clone(),
                        ..cfg(Mode::Multiples, level, seed)
                    });
                    let cells = usize::from(w) * usize::from(h);
                    assert_eq!(reachable(&g), cells, "{w}x{h} L{level} seed {seed}");
                    walled += g.walls().len();
                    // Walls stand only between two cells of the board.
                    for (p, d) in g.walls() {
                        let q = p.step(d);
                        assert!(matches!(d, Dir::Right | Dir::Down), "{p:?} {d:?}");
                        assert!(q.x < i32::from(w) && q.y < i32::from(h), "{p:?} {d:?}");
                    }
                }
            }
        }
    }
    assert!(
        walled > 5_000,
        "only {walled} walls: the test proved little"
    );
}

#[test]
fn level_one_has_no_walls() {
    for mode in Mode::ALL {
        for seed in 0..50 {
            let g = Game::new(cfg(mode, 1, seed));
            assert!(g.walls().is_empty(), "{mode:?} seed {seed}");
        }
    }
}

/// A board holds as many walls as the tuning's density asks for, on the
/// level a game starts at and on each level it moves on to. Gates are
/// tuned away: a pocket's walls come on top.
#[test]
fn wall_count_follows_the_tuning() {
    // A 6×5 board has 49 inner edges.
    for level in 1..=30 {
        for seed in 0..10 {
            let g = Game::new(GameConfig {
                tuning: no_gates(),
                ..cfg(Mode::Primes, level, seed)
            });
            assert_eq!(g.walls().len(), T.wall_count(level, 49), "L{level}");
        }
    }
    assert_eq!(T.wall_count(4, 49), 6);

    // Walls start later and grow faster with other numbers.
    let mut tuning = no_gates();
    tuning.walls.from_level = 5;
    tuning.walls.density_per_level = 0.05;
    let count = |level| {
        Game::new(GameConfig {
            tuning: tuning.clone(),
            ..cfg(Mode::Primes, level, 3)
        })
        .walls()
        .len()
    };
    assert_eq!((count(4), count(5), count(6)), (0, 4, 6));

    // A cleared level deals the next level's walls.
    let mut g = playing(Mode::Factors, 2, 8);
    assert_eq!(g.walls().len(), 4);
    eat_all_correct(&mut g);
    run(&mut g, 1.6);
    assert_eq!(g.level(), 3);
    assert_eq!(g.walls().len(), T.wall_count(3, 49));
}

/// Walls come from a random stream of their own: every cell is dealt as
/// it is with walls tuned away, and the same seed deals the same walls.
#[test]
fn walls_leave_the_cells_as_they_were() {
    let mut no_walls = no_gates();
    no_walls.walls.from_level = 99;
    for seed in 0..20 {
        let a = Game::new(GameConfig {
            tuning: no_gates(),
            ..cfg(Mode::Mixed, 5, seed)
        });

        let b = Game::new(GameConfig {
            tuning: no_walls.clone(),
            ..cfg(Mode::Mixed, 5, seed)
        });
        assert!(!a.walls().is_empty() && b.walls().is_empty());
        assert_eq!(cells(&a), cells(&b), "seed {seed}");
        let again = Game::new(GameConfig {
            tuning: no_gates(),
            ..cfg(Mode::Mixed, 5, seed)
        });
        assert_eq!(a.walls(), again.walls());
        // Gates and pockets draw from streams of their own too.
        assert_eq!(cells(&a), cells(&Game::new(cfg(Mode::Mixed, 5, seed))));
        // And the next two levels' boards, each dealt after the walls of
        // the level before (level 6 ends with an intermission).
        let next_two = |mut g: Game| {
            let mut boards = Vec::new();
            for level in [6, 7] {
                g.handle(Action::Continue);
                g.spawn_secs = 1e9;
                eat_all_correct(&mut g);
                run(&mut g, 1.6);
                g.handle(Action::Continue);
                assert_eq!(g.level(), level);
                boards.push((g.rules().to_vec(), cells(&g)));
            }
            boards
        };
        assert_eq!(next_two(a), next_two(b), "seed {seed}, levels 6 and 7");
    }
}

/// A wall stops the Nommer whichever side it was put from, like the board
/// edge: no move, no sound. The bump still makes it look ahead and
/// restarts the hint wait.
#[test]
fn a_wall_blocks_the_nommer_and_a_bump_resets_the_gaze() {
    let mut g = hint_game(&[Pos { x: 2, y: 4 }]);
    // The wall between (2, 2) and (3, 2), put from (3, 2)'s side.
    g.board.walls.add(Pos { x: 3, y: 2 }, Dir::Left);
    assert!(g.wall(Pos { x: 2, y: 2 }, Dir::Right));
    wait_out(&mut g);
    assert_eq!(g.nommer_gaze(), Some(Dir::Down));
    let before = g.gaze.delay;

    g.handle(Action::Move(Dir::Right));
    assert_eq!(g.nommer(), still(Pos { x: 2, y: 2 }), "blocked");
    assert!(g.take_events().is_empty(), "a bump makes no move");
    assert_eq!(g.nommer_legs(), None);
    assert_eq!(g.nommer_gaze(), None, "the bump looks ahead");
    assert_eq!(g.gaze.still_secs, 0.0);
    assert_ne!(g.gaze.delay, before, "a fresh wait");

    // Other ways are open, and from (3, 2) the same wall blocks going left.
    g.handle(Action::Move(Dir::Up));
    assert_eq!(g.nommer().to, Pos { x: 2, y: 1 });
    put_nommer(&mut g, Pos { x: 3, y: 2 });
    g.handle(Action::Move(Dir::Left));
    assert_eq!(g.nommer().to, Pos { x: 3, y: 2 });
}

/// A 6×5 board with walls on the given sides of the given cells.
fn walls_at(list: &[(Pos, Dir)]) -> Walls {
    let mut w = Walls::none(6, 5);
    for &(p, d) in list {
        w.add(p, d);
    }
    w
}

fn around<'a>(walls: &'a Walls, nommer: Pos, tuning: &'a Tuning) -> Surroundings<'a> {
    Surroundings {
        walls,
        nommer,
        others: &[],
        tuning,
    }
}

/// A Drifter on `p` heading `heading`.
fn drifter(p: Pos, heading: Dir) -> Snark {
    let mut rng = StdRng::seed_from_u64(0);
    Snark::enter(SnarkKind::Drifter, p, heading.opposite(), 1.0, &T, &mut rng)
}

/// Where a Drifter on (2, 2) heading right goes next, with walls on the
/// given sides of (2, 2), and then after that.
fn drift(sides: &[Dir], from: Pos) -> (Pos, Pos) {
    let walls = walls_at(&sides.iter().map(|&d| (from, d)).collect::<Vec<_>>());
    let s = around(&walls, Pos { x: 9, y: 9 }, &T);
    let mut rng = StdRng::seed_from_u64(0);
    let mut d = drifter(from, Dir::Right);
    d.step(&s, &mut rng);
    let first = d.pos;
    d.step(&s, &mut rng);
    (first, d.pos)
}

/// A Drifter goes straight; at a wall it turns right if it can, else
/// left, else back; then it goes straight again the new way.
#[test]
fn a_drifter_turns_right_then_left_then_back_at_a_wall() {
    let p = Pos { x: 2, y: 2 };
    let at = |x, y| Pos { x, y };
    assert_eq!(drift(&[], p), (at(3, 2), at(4, 2)), "straight on");
    assert_eq!(drift(&[Dir::Right], p), (at(2, 3), at(2, 4)), "right");
    assert_eq!(
        drift(&[Dir::Right, Dir::Down], p),
        (at(2, 1), at(2, 0)),
        "left"
    );
    assert_eq!(
        drift(&[Dir::Right, Dir::Down, Dir::Up], p),
        (at(1, 2), at(0, 2)),
        "back"
    );
    // The board's edge counts as closed for a turn: on the bottom row the
    // right turn would leave the board, so it turns left.
    assert_eq!(drift(&[Dir::Right], at(2, 4)), (at(2, 3), at(2, 2)));
    // Straight off the board at the edge it leaves, as it always did.
    let walls = walls_at(&[]);
    let mut d = drifter(at(5, 2), Dir::Right);
    d.step(&around(&walls, at(9, 9), &T), &mut StdRng::seed_from_u64(0));
    assert_eq!((d.pos, d.leaving), (at(6, 2), true));
}

/// The cells of a ring round (2, 2) that four walls turn a Drifter
/// round forever, and the walls.
fn ring() -> (Walls, Vec<Pos>) {
    let walls = walls_at(&[
        (Pos { x: 3, y: 1 }, Dir::Right),
        (Pos { x: 3, y: 3 }, Dir::Down),
        (Pos { x: 1, y: 3 }, Dir::Left),
        (Pos { x: 1, y: 1 }, Dir::Up),
    ]);
    let cells = (1..=3)
        .flat_map(|y| (1..=3).map(move |x| Pos { x, y }))
        .filter(|p| *p != Pos { x: 2, y: 2 })
        .collect();
    (walls, cells)
}

/// The Drifter's walk from (1, 1) heading right round the ring: where it
/// is after each step, up to `steps` steps or until it leaves.
fn ring_walk(tuning: &Tuning, steps: usize) -> Vec<Pos> {
    let (walls, _) = ring();
    let s = around(&walls, Pos { x: 9, y: 9 }, tuning);
    let mut rng = StdRng::seed_from_u64(0);
    let mut d = drifter(Pos { x: 1, y: 1 }, Dir::Right);
    let mut path = Vec::new();
    for _ in 0..steps {
        d.step(&s, &mut rng);
        path.push(d.pos);
        if d.leaving {
            break;
        }
    }
    path
}

/// Turned by walls into a loop, a Drifter keeps going for its step cap
/// after its first turn, then heads out by the nearest edge.
#[test]
fn a_drifter_leaves_after_its_step_cap() {
    let (_, on_ring) = ring();
    let cap = T.snarks.drifter_wall_steps as usize;
    let path = ring_walk(&T, 100);
    // Two steps to the first wall, the turn, then the cap: all on the ring.
    let looping = 2 + 1 + cap;
    for (i, p) in path.iter().take(looping).enumerate() {
        assert!(on_ring.contains(p), "step {i}: {p:?}");
    }
    // Every ring cell is one cell from an edge: out in two more steps.
    assert_eq!(path.len(), looping + 2, "{path:?}");
    let last = path[path.len() - 1];
    assert!(
        last.x < 0 || last.y < 0 || last.x > 5 || last.y > 4,
        "{path:?}"
    );

    // With no cap to speak of it goes round and round.
    let mut patient = Tuning::default();
    patient.snarks.drifter_wall_steps = 1000;
    let path = ring_walk(&patient, 100);
    assert_eq!(path.len(), 100);
    assert!(path.iter().all(|p| on_ring.contains(p)));
}

/// The direction of a one-cell step from `a` to `b`.
fn step_dir(a: Pos, b: Pos) -> Dir {
    match (b.x - a.x, b.y - a.y) {
        (1, 0) => Dir::Right,
        (-1, 0) => Dir::Left,
        (0, 1) => Dir::Down,
        (0, -1) => Dir::Up,
        other => panic!("{a:?} to {b:?} is not one step: {other:?}"),
    }
}

/// No Snark ever steps through a wall: Hoppers and Scramblers wander only
/// where it is open, Stalkers chase round, Drifters turn, and all of them
/// leave round the walls.
#[test]
fn snarks_never_cross_a_wall() {
    let mut crossings = 0;
    for seed in 0..150u64 {
        let mut rng = StdRng::seed_from_u64(seed);
        let walls = Walls::generate(6, 5, 16, &mut rng);
        assert_eq!(walls.len(), 16);
        let nommer = Pos {
            x: (seed % 6) as i32,
            y: (seed % 5) as i32,
        };
        let s = around(&walls, nommer, &T);
        for kind in SnarkKind::ALL {
            let start = Pos {
                x: (seed / 3 % 6) as i32,
                y: (seed / 7 % 5) as i32,
            };
            let mut snark = Snark::enter(kind, start, Dir::Up, 1.0, &T, &mut rng);
            for _ in 0..60 {
                let from = snark.pos;
                snark.step(&s, &mut rng);
                let dir = step_dir(from, snark.pos);
                assert!(
                    !walls.blocked(from, dir),
                    "seed {seed} {kind:?} {from:?} {dir:?}"
                );
                crossings += 1;
                if snark.leaving {
                    break;
                }
            }
            assert!(snark.leaving, "seed {seed} {kind:?} never left");
        }
    }
    assert!(crossings > 2000, "only {crossings} steps");
}

/// A Stalker goes round a wall by a shortest path, not into it.
#[test]
fn a_stalker_chases_round_a_wall() {
    // The Nommer at (2, 2), two cells right of the Stalker at (0, 2), with
    // walls on the right of (0, 1) and (0, 2): the shortest way is down
    // and round, 4 moves.
    let walls = walls_at(&[
        (Pos { x: 0, y: 1 }, Dir::Right),
        (Pos { x: 0, y: 2 }, Dir::Right),
    ]);
    let nommer = Pos { x: 2, y: 2 };
    assert_eq!(walls.distance(Pos { x: 0, y: 2 }, nommer), Some(4));
    let mut keen = Tuning::default();
    keen.snarks.stalker_chase_chance = 1.0;
    for seed in 0..20 {
        let mut rng = StdRng::seed_from_u64(seed);
        let s = around(&walls, nommer, &keen);
        let mut stalker = Snark::enter(
            SnarkKind::Stalker,
            Pos { x: 0, y: 2 },
            Dir::Left,
            1.0,
            &keen,
            &mut rng,
        );
        let mut path = Vec::new();
        for _ in 0..4 {
            stalker.step(&s, &mut rng);
            path.push(stalker.pos);
        }
        assert_eq!(path[0], Pos { x: 0, y: 3 }, "seed {seed}: down first");
        assert_eq!(path[3], nommer, "seed {seed}: {path:?}");
    }
}

/// The hint reach counts moves round walls: a right answer next door but
/// behind a wall with a long way round is out of reach; with a way round
/// of three moves it is in reach, and the eyes still look straight at it.
#[test]
fn the_hint_reach_goes_round_walls() {
    let target = Pos { x: 3, y: 2 };
    let fence = |rows: &[i32]| {
        let mut g = hint_game(&[target]);
        for &y in rows {
            g.board.walls.add(Pos { x: 2, y }, Dir::Right);
        }
        g
    };
    // Walls right of (2, 1), (2, 2) and (2, 3): five moves round.
    let mut g = fence(&[1, 2, 3]);
    assert_eq!(g.board.walls.distance(Pos { x: 2, y: 2 }, target), Some(5));
    wait_out(&mut g);
    run(&mut g, 3.0);
    assert_eq!(g.nommer_gaze(), None, "out of reach round the walls");

    // Open above: up, across, down is three moves.
    let mut g = fence(&[2, 3]);
    wait_out(&mut g);
    assert_eq!(g.nommer_gaze(), Some(Dir::Right));
}

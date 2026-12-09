//! Gates, pockets, power-ups and the bonus dash.

use super::*;
use crate::game::gates::{GateBox, GateState, Helper, Item};
use crate::game::reviver::Reviver;
use crate::game::snark::{DIRS, Surroundings};
use crate::game::walls::{Edge, Walls};
use nomnum_tuning::{HELPER_PRIMES, PowerUp};

/// The Gates bot's next move: a power-up it can reach, else a shut gate
/// to bump, else as [`Script::Seek`].
pub(in crate::game) fn gates_move(g: &Game) -> Option<Dir> {
    let here = g.nommer().to;
    let walls = &g.board.walls;
    let moves = walls.distances(here);
    let dist = |p: Pos| moves[(p.y * g.board.w + p.x) as usize];
    let toward = |t: Pos| walls.first_steps(here, t).first().copied();
    if let Some(item) = g
        .items
        .iter()
        .filter_map(|it| Some((it.cell, dist(it.cell)?)))
        .min_by_key(|(_, d)| *d)
    {
        return toward(item.0);
    }
    // The near side of the nearest shut gate, and the way to bump.
    let gate = g
        .gates
        .iter()
        .filter(|t| t.state == GateState::Closed)
        .flat_map(|t| {
            let (a, b) = (t.edge.cell, t.edge.cell.step(t.edge.side));
            [(a, t.edge.side), (b, t.edge.side.opposite())]
        })
        .filter_map(|(p, d)| Some((p, d, dist(p)?)))
        .min_by_key(|(_, _, n)| *n);
    match gate {
        Some((p, d, _)) if p == here => Some(d),
        Some((p, _, _)) => toward(p),
        None => scripted_move(g, Script::Seek),
    }
}

/// Whether the scripted player waits in a gate box: at a gate it has
/// missed already, until the right answer shows.
pub(super) fn box_waits(g: &Game) -> bool {
    let (Phase::Gate, Some(b)) = (g.phase(), &g.gate_box) else {
        return false;
    };
    let gate = &g.gates[b.gate];
    gate.wrong > 0 && g.gate_box().unwrap().showing != gate.problem.answer
}

/// Gates, power-ups, effects, the gate box and the Helpers' friends for
/// a digest line, while there are any (from `gates.from_level`): nothing
/// otherwise, so a game that never meets a gate hashes as it did before
/// gates. Seconds go in to three decimals, as the Reviver's position does.
pub(super) fn gate_part(g: &Game) -> String {
    let e = g.effects;
    if g.gates.is_empty() && g.items.is_empty() && !e.any() && g.helpers.is_empty() {
        return String::new();
    }
    let gates: Vec<String> = g
        .gates
        .iter()
        .map(|t| format!("{:?}{:?}{}:{}", t.edge, t.state, t.wrong, t.problem.label()))
        .collect();
    let gate_box = g
        .gate_box
        .as_ref()
        .map(|b| format!("{}:{:?}:{:.3}", b.gate, b.order, b.secs))
        .unwrap_or_default();
    let helpers: Vec<String> = g
        .helpers
        .iter()
        .map(|h| {
            format!(
                "{:?}>{:?}:{}:{:.3}",
                h.motion.from, h.pos, h.left, h.elapsed
            )
        })
        .collect();
    format!(
        "|{gates:?}|{:?}|{:.3},{:.3},{}|{gate_box}|{helpers:?}",
        g.items, e.freeze_secs, e.peek_secs, e.shield
    )
}

const fn at(x: i32, y: i32) -> Pos {
    Pos { x, y }
}

/// A game in play at level 4 (gates' first level) with at least one
/// pocket, its Snarks held off.
pub(super) fn gate_game(seed: u64) -> Game {
    (seed..)
        .map(|s| playing(Mode::Multiples, 4, s))
        .find(|g| !g.items.is_empty())
        .unwrap()
}

/// The cell beside gate `i` on the board's main side, and the way to
/// bump it from there.
fn near_side(g: &Game, i: usize) -> (Pos, Dir) {
    let e = g.gates[i].edge;
    let (a, b) = (e.cell, e.cell.step(e.side));
    if g.board.walls.cut_off(a) {
        (b, e.side.opposite())
    } else {
        (a, e.side)
    }
}

/// Puts the Nommer beside gate `i` and bumps it.
pub(super) fn bump(g: &mut Game, i: usize) {
    let (p, d) = near_side(g, i);
    put_nommer(g, p);
    g.handle(Action::Move(d));
}

/// Frames pass in the gate box until the answer showing is right (or
/// wrong), then Enter takes it. Returns the answer taken.
fn pick(g: &mut Game, right: bool) -> i64 {
    let (guard, grace, cycle) = (
        T.gates.input_guard_secs,
        T.gates.answer_grace_secs,
        T.gates.cycle_secs,
    );
    for _ in 0..60 * 20 {
        let b = g.gate_box().expect("the gate box is up");
        let inner = g.gate_box.as_ref().unwrap();
        let answer = g.gates[inner.gate].problem.answer;
        // Past the input guard, and past the grace after the answer
        // first showed, so the press takes what is showing.
        let settled = inner.secs >= guard && b.progress * cycle >= grace;
        if settled && (b.showing == answer) == right {
            g.handle(Action::Continue);
            return b.showing;
        }
        g.tick(FRAME);
    }
    panic!(
        "no {} answer came round",
        if right { "right" } else { "wrong" }
    );
}

/// The cells reachable from `from` stepping only where the game says
/// there is no wall or shut gate; with `through_gates`, every gate counts
/// as open. Written apart from `Walls` so a fault there cannot hide.
fn flood(g: &Game, from: Pos, through_gates: bool) -> Vec<bool> {
    let (w, h) = g.grid_size();
    let (w, h) = (i32::from(w), i32::from(h));
    let gate = |p: Pos, d: Dir| {
        g.gates()
            .iter()
            .any(|v| Edge::of(p, d) == Edge::of(v.cell, v.side))
    };
    let mut seen = vec![false; (w * h) as usize];
    seen[(from.y * w + from.x) as usize] = true;
    let mut todo = vec![from];
    while let Some(p) = todo.pop() {
        for d in DIRS {
            let q = p.step(d);
            let inside = q.x >= 0 && q.y >= 0 && q.x < w && q.y < h;
            let open = !g.wall(p, d) || (through_gates && gate(p, d));
            if inside && open && !seen[(q.y * w + q.x) as usize] {
                seen[(q.y * w + q.x) as usize] = true;
                todo.push(q);
            }
        }
    }
    seen
}

// ---- dealing ----

/// Below `gates.from_level` a level has no gate, pocket or power-up, and
/// its board and walls are exactly those of a game with gates tuned
/// away; from it on, gates come.
#[test]
fn no_gates_before_their_level() {
    for mode in Mode::ALL {
        for seed in 0..10 {
            for level in 1..T.gates.from_level {
                let a = Game::new(cfg(mode, level, seed));
                let b = Game::new(GameConfig {
                    tuning: no_gates(),
                    ..cfg(mode, level, seed)
                });
                assert!(a.gates().is_empty() && a.power_ups().is_empty());
                assert_eq!((cells(&a), a.walls()), (cells(&b), b.walls()));
                // Neither gate stream has drawn a thing, so the levels
                // after play as they would have.
                let fresh = |stream| StdRng::seed_from_u64(seed ^ stream);
                assert!(a.gate_layout == fresh(crate::game::gates::GATE_STREAM));
                assert!(a.gate_play == fresh(crate::game::gates::GATE_PLAY_STREAM));
            }
            let g = Game::new(cfg(mode, T.gates.from_level, seed));
            assert!(!g.gates().is_empty(), "{mode:?} seed {seed}");
        }
    }
}

/// Over many seeds, levels, modes and both board sizes: with every gate
/// shut, every right answer (and every cell outside the pockets) can be
/// reached from the Nommer's starting cell, so a level can always be
/// cleared; the cells that can't are the pockets, each holding wrong
/// numbers only and exactly one power-up, and each opened by exactly one
/// gate; with the gates open, every cell can be reached.
#[test]
fn every_cell_outside_a_pocket_is_reachable() {
    let mut pockets = 0;
    let mut shortcuts = 0;
    for mode in Mode::ALL {
        for (w, h) in [(6u16, 5u16), (12, 8)] {
            for level in 4..=16 {
                for seed in 0..6 {
                    let g = Game::new(GameConfig {
                        grid_w: w,
                        grid_h: h,
                        ..cfg(mode, level, seed)
                    });
                    let what = format!("{mode:?} {w}x{h} L{level} seed {seed}");
                    let centre = at(i32::from(w) / 2, i32::from(h) / 2);
                    assert_eq!(g.nommer().to, centre, "{what}");
                    let shut = flood(&g, centre, false);
                    let open = flood(&g, centre, true);
                    assert!(open.iter().all(|r| *r), "{what}: a cell no gate opens");
                    let idx = |p: Pos| (p.y * i32::from(w) + p.x) as usize;
                    for p in grid_cells(&g) {
                        let cell = g.cell(p).unwrap();
                        if cell.correct {
                            assert!(shut[idx(p)], "{what}: right answer at {p:?} behind a gate");
                        }
                        if !shut[idx(p)] {
                            assert!(!cell.correct, "{what}: {p:?}");
                            assert!(g.board.walls.cut_off(p), "{what}: {p:?} not marked cut off");
                        }
                    }
                    // Each pocket: a group of cut-off cells joined by open
                    // edges, with one power-up and one gate.
                    let items = g.power_ups();
                    for it in &items {
                        assert!(!shut[idx(it.cell)], "{what}: power-up outside a pocket");
                    }
                    let pocket_gates = g
                        .gates()
                        .iter()
                        .filter(|v| !shut[idx(v.cell)] || !shut[idx(v.cell.step(v.side))])
                        .count();
                    assert_eq!(pocket_gates, items.len(), "{what}: one gate a pocket");
                    let cut: usize = shut.iter().filter(|r| !**r).count();
                    let max_cells = T.gates.pocket_cells.max as usize * items.len();
                    assert!(cut >= items.len() && cut <= max_cells, "{what}");
                    assert!(items.len() <= T.pocket_count(level, usize::from(w * h)));
                    assert!(
                        g.gates().len() - pocket_gates
                            <= T.shortcut_count(level, usize::from(w * h))
                    );
                    pockets += items.len();
                    shortcuts += g.gates().len() - pocket_gates;
                }
            }
        }
    }
    assert!(
        pockets > 1_000 && shortcuts > 500,
        "{pockets} pockets, {shortcuts} shortcuts: the test proved little"
    );
}

/// A Helper's badge is a prime from 2 to 13 that its level's stage
/// lists, bigger ones likelier at higher levels; no other power-up wears
/// one.
#[test]
fn helper_badges_are_primes_from_the_levels_stage() {
    let mut mean = Vec::new();
    for level in [4, 8, 12] {
        let mut badges = Vec::new();
        for seed in 0..400 {
            let g = Game::new(cfg(Mode::Primes, level, seed));
            for it in g.power_ups() {
                match (it.kind, it.badge) {
                    (PowerUp::Helper, Some(n)) => {
                        assert!(HELPER_PRIMES.contains(&n), "{n}");
                        assert!(T.helper_primes(level).iter().any(|(p, _)| *p == n));
                        badges.push(n);
                    }
                    (PowerUp::Helper, None) => panic!("a Helper with no badge"),
                    (_, badge) => assert_eq!(badge, None, "{:?}", it.kind),
                }
            }
        }
        assert!(badges.len() > 30, "L{level}: {} Helpers", badges.len());
        mean.push(badges.iter().sum::<u32>() as f64 / badges.len() as f64);
    }
    assert!(mean.windows(2).all(|m| m[0] < m[1]), "{mean:?}");
}

// ---- the gate box ----

/// Bumping a shut gate brings up its box, which cycles through its
/// answers one each `gates.cycle_secs`, round and round: the right one
/// and near misses, as many as the tuning's first problem has.
#[test]
fn the_gate_box_cycles_its_answers() {
    let mut g = gate_game(1);
    bump(&mut g, 0);
    assert_eq!(g.phase(), &Phase::Gate);
    assert_eq!(g.take_events(), [GameEvent::GateKnock]);
    let b = g.gate_box().unwrap();
    assert_eq!(b.problem, g.gates[0].problem.label());
    assert_eq!(b.count, T.gate_choices(0));
    assert_eq!(b.tries_left, T.gates.tries);
    let order = g.gate_box.as_ref().unwrap().order.clone();
    let mut shown = Vec::new();
    // Each answer shows for a whole cycle, then the next; the order
    // comes round again. Checked from a little after each change to a
    // little before the next.
    let cycle = T.gates.cycle_secs;
    assert_eq!(g.gate_box().unwrap().index, 0);
    run(&mut g, cycle * 0.1);
    for k in 0..2 * order.len() {
        let b = g.gate_box().unwrap();
        assert_eq!(b.index, k % order.len(), "step {k}");
        shown.push(b.showing);
        run(&mut g, cycle * 0.8);
        assert_eq!(
            g.gate_box().unwrap().index,
            k % order.len(),
            "still step {k}"
        );
        run(&mut g, cycle * 0.2);
    }
    assert_eq!(shown[..order.len()], order[..]);
    let mut sorted = order.clone();
    sorted.sort();
    let mut choices = g.gates[0].problem.choices.clone();
    choices.sort();
    assert_eq!(
        sorted, choices,
        "every answer shows, the right one among them"
    );
    assert_eq!(g.phase(), &Phase::Gate, "the box waits for the player");
}

/// A gate box with a wrong answer first and the right one second in its
/// cycle, so which one a press takes shows in the outcome.
fn box_wrong_then_right(g: &mut Game) -> (i64, i64) {
    bump(g, 0);
    let right = g.gates[0].problem.answer;
    let choices = g.gates[0].problem.choices.clone();
    let wrong = *choices.iter().find(|c| **c != right).unwrap();
    let rest: Vec<i64> = choices
        .into_iter()
        .filter(|c| *c != right && *c != wrong)
        .collect();
    let b = g.gate_box.as_mut().unwrap();
    b.order = [vec![wrong, right], rest].concat();
    (wrong, right)
}

/// A press meant for the game, a moment after the bump, must not take the
/// box's first answer unread: until `gates.input_guard_secs` it does
/// nothing and costs no try; after it, Enter takes the answer showing.
#[test]
fn a_press_just_after_the_bump_is_ignored() {
    let mut g = gate_game(1);
    let (wrong, _) = box_wrong_then_right(&mut g);
    g.handle(Action::Continue);
    assert_eq!(g.phase(), &Phase::Gate, "the box is still up");
    assert_eq!(g.gates[0].wrong, 0, "no try was spent");
    run(&mut g, T.gates.input_guard_secs * 0.8);
    g.handle(Action::Continue);
    assert_eq!(g.phase(), &Phase::Gate, "still inside the guard");
    assert_eq!(g.gates[0].wrong, 0);
    run(&mut g, T.gates.input_guard_secs * 0.4);
    g.handle(Action::Continue);
    let Phase::Explaining(text) = g.phase() else {
        panic!("Enter after the guard takes the answer: {:?}", g.phase());
    };
    assert!(text.contains(&format!("not {wrong}.")), "{text}");
    assert_eq!(g.gates[0].wrong, 1);
}

/// A press a moment after the answer turned over takes the one before,
/// the one the player most likely saw; after the grace it takes the one
/// showing. Never on the very first answer.
#[test]
fn a_press_just_after_a_change_takes_the_answer_before() {
    let grace = T.gates.answer_grace_secs;
    assert!(grace > 0.0 && grace < T.gates.cycle_secs);
    // Wrong shows first, right second.
    let mut g = gate_game(1);
    let (wrong, _) = box_wrong_then_right(&mut g);
    run(&mut g, T.gates.cycle_secs + 1.0 / 60.0);
    assert_eq!(g.gate_box().unwrap().index, 1, "the right answer shows");
    g.handle(Action::Continue);
    let Phase::Explaining(text) = g.phase() else {
        panic!("one tick after the change takes the one before");
    };
    assert!(text.contains(&format!("not {wrong}.")), "{text}");

    let mut g = gate_game(1);
    box_wrong_then_right(&mut g);
    run(&mut g, T.gates.cycle_secs + grace + 0.05);
    g.handle(Action::Continue);
    assert_eq!(g.phase(), &Phase::Playing, "after the grace: the right one");
    assert_eq!(g.gates[0].state, GateState::Open);

    // The very first answer has none before it to take.
    let b = GateBox {
        gate: 0,
        order: vec![5, 6, 7],
        secs: 0.1,
    };
    assert_eq!(b.taken(1.0, 0.25), 5);
    let b = GateBox { secs: 2.1, ..b };
    assert_eq!(b.taken(1.0, 0.25), 6, "and it wraps round");
    let b = GateBox { secs: 3.1, ..b };
    assert_eq!(b.taken(1.0, 0.25), 7, "the last, then the first again");
}

/// Esc backs out of the box: no try, the same problem, back to play.
#[test]
fn back_closes_the_box_with_no_try() {
    let mut g = gate_game(1);
    let before = g.gates[0].problem.clone();
    bump(&mut g, 0);
    run(&mut g, 2.5);
    g.handle(Action::Back);
    assert_eq!(g.phase(), &Phase::Playing);
    assert_eq!(g.gate_box(), None);
    assert_eq!(g.gates[0].wrong, 0);
    assert_eq!(g.gates[0].state, GateState::Closed);
    assert_eq!(g.gates[0].problem, before);
}

/// While the box is up, the game is frozen: no Snark steps, no warning
/// counts down, the spawn clock and the hatch clocks hold.
#[test]
fn the_game_freezes_while_the_box_is_up() {
    let mut g = gate_game(1);
    let mut rng = StdRng::seed_from_u64(3);
    g.snarks.push(Snark::enter(
        SnarkKind::Hopper,
        at(0, 0),
        Dir::Up,
        0.5,
        &T,
        &mut rng,
    ));
    g.warnings.push(Warning {
        cell: at(5, 4),
        edge: Dir::Down,
        kind: SnarkKind::Drifter,
        remaining: 1.0,
    });
    g.spawn_secs = 2.0;
    g.hatches
        .push(crate::game::hatch::Hatch::arm(at(5, 0), 0.5));
    bump(&mut g, 0);
    assert_eq!(g.phase(), &Phase::Gate);
    let snarks = g.snarks();
    let warnings = g.warnings();
    let hatches = format!("{:?}", g.hatches);
    run(&mut g, 4.0);
    assert_eq!(g.snarks(), snarks);
    assert_eq!(g.warnings(), warnings);
    assert_eq!(g.spawn_secs, 2.0);
    assert_eq!(format!("{:?}", g.hatches), hatches);
    assert_eq!(g.phase(), &Phase::Gate);
}

/// The right answer opens the gate for the rest of the level: the
/// Nommer walks through, and bumping is over. No life is lost.
#[test]
fn the_right_answer_opens_the_gate() {
    let mut g = gate_game(1);
    let lives = g.lives();
    let (p, d) = near_side(&g, 0);
    bump(&mut g, 0);
    g.take_events();
    pick(&mut g, true);
    assert_eq!(g.phase(), &Phase::Playing);
    assert_eq!(g.take_events(), [GameEvent::GateOpened]);
    assert_eq!(g.gates()[0].state, GateState::Open);
    assert!(!g.wall(p, d), "an open gate is an open edge");
    g.handle(Action::Move(d));
    assert_eq!(g.nommer().to, p.step(d), "through the gate");
    assert_eq!(g.lives(), lives);
    // Pockets are dealt first, so gate 0 guards power-up 0.
    assert!(
        !g.board.walls.cut_off(g.items[0].cell),
        "an opened pocket is cut off no more"
    );
}

/// A wrong answer explains itself and costs no life; the gate's next
/// problem is a step up the ladder, still no wider than 9 columns, with
/// another answer in the cycle. After `gates.tries` wrong answers the
/// gate seals: it blocks like a wall and bumping it brings no box.
#[test]
fn wrong_answers_climb_the_ladder_then_seal_the_gate() {
    for seed in 0..30 {
        let mut g = gate_game(seed);
        let lives = g.lives();
        let mut problems = vec![g.gates[0].problem.label()];
        for wrong in 1..=T.gates.tries {
            bump(&mut g, 0);
            g.take_events();
            let answer = g.gates[0].problem.answer;
            let label = g.gates[0].problem.label();
            let took = pick(&mut g, false);
            let Phase::Explaining(text) = g.phase().clone() else {
                panic!("no box after a wrong answer");
            };
            assert!(
                text.starts_with(&format!("{label} = {answer}, not {took}.")),
                "{text}"
            );
            assert_eq!(g.lives(), lives, "a gate costs no life");
            g.handle(Action::Continue);
            assert_eq!(g.phase(), &Phase::Playing);
            let events = g.take_events();
            let gate = &g.gates[0];
            assert_eq!(gate.wrong, wrong);
            if wrong < T.gates.tries {
                assert_eq!(events, [GameEvent::GateMissed]);
                assert_eq!(gate.state, GateState::Closed);
                assert!(
                    gate.problem.label().chars().count() <= 9,
                    "{}",
                    gate.problem.label()
                );
                assert_eq!(gate.problem.choices.len(), T.gate_choices(wrong));
                problems.push(gate.problem.label());
            } else {
                assert_eq!(events, [GameEvent::GateSealed]);
                assert_eq!(gate.state, GateState::Sealed);
                assert!(text.contains("sealed"), "{text}");
            }
        }
        // 7×8, then teens times teens, then the comic division plus a
        // number: the third problem a player meets.
        let digits = |s: &str| s.split('×').map(str::len).collect::<Vec<_>>();
        assert_eq!(digits(&problems[0]), [1, 1], "{problems:?}");
        assert_eq!(digits(&problems[1]), [2, 2], "{problems:?}");
        assert!(problems[1].starts_with('1'), "{problems:?}");
        assert!(
            problems[2].contains('÷') && problems[2].contains('+'),
            "{problems:?}"
        );
        let (p, d) = near_side(&g, 0);
        bump(&mut g, 0);
        assert_eq!(g.phase(), &Phase::Playing, "a sealed gate brings no box");
        assert!(g.take_events().is_empty());
        assert!(g.wall(p, d), "a sealed gate blocks");
        assert_eq!(g.nommer().to, p);
    }
}

// ---- Snarks and gates ----

fn around<'a>(walls: &'a Walls, nommer: Pos, tuning: &'a Tuning) -> Surroundings<'a> {
    Surroundings {
        walls,
        nommer,
        others: &[],
        tuning,
    }
}

/// A shut gate turns a Drifter as a wall does; an open one lets it on.
#[test]
fn snarks_treat_a_shut_gate_as_a_wall() {
    let mut walls = Walls::none(6, 5);
    let gate = Edge::of(at(2, 2), Dir::Right);
    walls.set_shut(gate, true);
    let step = |walls: &Walls| {
        let mut rng = StdRng::seed_from_u64(1);
        let mut s = Snark::enter(SnarkKind::Drifter, at(1, 2), Dir::Left, 0.5, &T, &mut rng);
        s.step(&around(walls, at(5, 0), &T), &mut rng);
        s.step(&around(walls, at(5, 0), &T), &mut rng);
        s.pos
    };
    assert_eq!(step(&walls), at(2, 3), "it turned right at the gate");
    walls.set_shut(gate, false);
    assert_eq!(step(&walls), at(3, 2), "straight through the open gate");
}

/// No Snark is warned in at a cell of a pocket still shut, nor leaps
/// into one; once the pocket's gate opens, they may.
#[test]
fn snarks_never_enter_or_land_in_a_shut_pocket() {
    // A one-cell pocket in the top-left corner, its gate below it.
    let mut walls = Walls::none(6, 5);
    walls.add(at(0, 0), Dir::Right);
    walls.set_shut(Edge::of(at(0, 0), Dir::Down), true);
    walls.find_cut_off(at(3, 2));
    assert!(walls.cut_off(at(0, 0)) && !walls.cut_off(at(0, 1)));
    // A Jumper two cells off, facing the pocket, always crouching when
    // it can: it can't, toward the pocket.
    let mut keen = Tuning::default();
    keen.abilities.jump_chance = 1.0;
    let jumper = |walls: &Walls| {
        let mut rng = StdRng::seed_from_u64(1);
        let mut s = Snark::enter(
            SnarkKind::Drifter,
            at(2, 0),
            Dir::Right,
            0.5,
            &keen,
            &mut rng,
        )
        .with_extras(Extras::NONE.with(Ability::Jumper));
        s.step(&around(walls, at(5, 4), &keen), &mut rng);
        s.crouch.is_some()
    };
    assert!(!jumper(&walls), "no leap into a shut pocket");
    walls.set_shut(Edge::of(at(0, 0), Dir::Down), false);
    walls.find_cut_off(at(3, 2));
    assert!(jumper(&walls), "the open pocket is fair game");

    // In a game: no warning ever at a cut-off cell.
    let mut checked = 0;
    for seed in 0..40 {
        let mut g = playing(Mode::Primes, 4, seed);
        let rim: Vec<Pos> = grid_cells(&g)
            .into_iter()
            .filter(|p| g.board.walls.cut_off(*p) && (p.x == 0 || p.y == 0 || p.x == 5 || p.y == 4))
            .collect();
        if rim.is_empty() {
            continue;
        }
        for _ in 0..200 {
            g.warnings.clear();
            g.try_spawn();
            for w in g.warnings() {
                assert!(
                    !rim.contains(&w.cell),
                    "seed {seed}: warned in at {:?}",
                    w.cell
                );
            }
            checked += 1;
        }
    }
    assert!(checked > 1_000, "{checked} spawns: the test proved little");
}

// ---- power-ups ----

/// A game with the Nommer one step from a power-up of `kind`, its pocket
/// open: returns the game and the step that takes it.
fn beside_power_up(kind: PowerUp, badge: Option<u32>) -> (Game, Dir) {
    let mut g = gate_game(1);
    // Open every gate, so the pocket is reachable.
    for i in 0..g.gates.len() {
        g.gates[i].state = GateState::Open;
        g.board.walls.set_shut(g.gates[i].edge, false);
    }
    g.board.walls.find_cut_off(centre(&g.board));
    let cell = g.items[0].cell;
    g.items[0] = Item { cell, kind, badge };
    let d = DIRS
        .into_iter()
        .find(|d| g.board.walls.open(cell, *d))
        .unwrap();
    put_nommer(&mut g, cell.step(d));
    (g, d.opposite())
}

/// Walking onto a power-up takes it.
#[test]
fn walking_onto_a_power_up_takes_it() {
    for kind in PowerUp::ALL {
        let (mut g, d) = beside_power_up(kind, (kind == PowerUp::Helper).then_some(3));
        let n = g.power_ups().len();
        g.handle(Action::Move(d));
        assert_eq!(g.power_ups().len(), n - 1, "{kind:?}");
        assert!(g.take_events().contains(&GameEvent::PowerUp(kind)));
    }
}

/// Freeze: the Snarks stand still for `freeze_secs`, then move again; a
/// frozen Snark still catches a Nommer that walks into it.
#[test]
fn freeze_holds_the_snarks() {
    let (mut g, d) = beside_power_up(PowerUp::Freeze, None);
    let mut rng = StdRng::seed_from_u64(4);
    g.snarks.push(Snark::enter(
        SnarkKind::Hopper,
        at(5, 4),
        Dir::Down,
        0.4,
        &T,
        &mut rng,
    ));
    run(&mut g, 0.5);
    g.handle(Action::Move(d));
    let held = g.snarks();
    run(&mut g, T.power_ups.freeze_secs - 0.1);
    assert_eq!(g.snarks(), held, "frozen");
    assert!(g.effects().freeze_secs > 0.0);
    run(&mut g, 1.0);
    assert_eq!(g.effects().freeze_secs, 0.0);
    assert_ne!(g.snarks(), held, "moving again");

    // Frozen, and walked into: caught all the same.
    let (mut g, d) = beside_power_up(PowerUp::Freeze, None);
    g.handle(Action::Move(d));
    let here = g.nommer().to;
    let next = DIRS
        .into_iter()
        .find(|d| g.board.walls.open(here, *d))
        .unwrap();
    g.snarks.push(Snark::hatch(
        SnarkKind::Drifter,
        here.step(next),
        Dir::Up,
        0.4,
        &T,
        &mut rng,
    ));
    let lives = g.lives();
    run(&mut g, 0.2);
    g.handle(Action::Move(next));
    assert_eq!(g.lives(), lives - 1);
}

/// Shield: the next catch costs no life and says so; the one after does.
/// A shield waits for its catch into the next level.
#[test]
fn shield_forgives_the_next_catch() {
    let (mut g, d) = beside_power_up(PowerUp::Shield, None);
    g.handle(Action::Move(d));
    assert!(g.effects().shield);
    let lives = g.lives();
    g.take_events();
    g.caught(SnarkKind::Stalker, None);
    assert_eq!(g.lives(), lives);
    assert_eq!(g.take_events(), [GameEvent::Shielded]);
    let Phase::Explaining(text) = g.phase().clone() else {
        panic!("no box")
    };
    assert!(text.contains("shield"), "{text}");
    assert!(!g.effects().shield);
    g.handle(Action::Continue);
    g.caught(SnarkKind::Stalker, None);
    assert_eq!(g.lives(), lives - 1);

    let (mut g, d) = beside_power_up(PowerUp::Shield, None);
    g.handle(Action::Move(d));
    g.next_level();
    assert!(g.effects().shield, "kept into the next level");
}

/// Peek: for `peek_secs`, every right answer within `peek_radius` moves
/// of the Nommer, round walls and shut gates, is marked, and no other.
#[test]
fn peek_marks_the_right_answers_in_reach() {
    let (mut g, d) = beside_power_up(PowerUp::Peek, None);
    assert!(g.peeking().is_empty());
    g.handle(Action::Move(d));
    let here = g.nommer().to;
    let moves = g.board.walls.distances(here);
    let radius = T.power_ups.peek_radius;
    let want: Vec<Pos> = grid_cells(&g)
        .into_iter()
        .filter(|p| g.cell(*p).is_some_and(|c| c.correct))
        .filter(|p| moves[(p.y * 6 + p.x) as usize].is_some_and(|m| m <= radius))
        .collect();
    assert!(!want.is_empty());
    assert_eq!(g.peeking(), want);
    run(&mut g, T.power_ups.peek_secs + 0.1);
    assert!(g.peeking().is_empty(), "over after peek_secs");
}

/// Heart: one more life, up to the cap.
#[test]
fn heart_adds_a_life_up_to_the_cap() {
    let (mut g, d) = beside_power_up(PowerUp::Heart, None);
    let lives = g.lives();
    g.handle(Action::Move(d));
    assert_eq!(g.lives(), lives + 1);
    let (mut g, d) = beside_power_up(PowerUp::Heart, None);
    g.lives = T.lives.max;
    g.handle(Action::Move(d));
    assert_eq!(g.lives(), T.lives.max);
}

/// Helper: a friendly Snark appears, walks to the right answers, eats N
/// of them for no points (wrong numbers untouched), harms no one, and
/// then leaves the board.
#[test]
fn a_helper_clears_n_right_answers_for_no_points() {
    for n in [2, 3, 5] {
        let (mut g, d) = beside_power_up(PowerUp::Helper, Some(n));
        let wrong: Vec<(Pos, Slot)> = cells(&g)
            .into_iter()
            .filter(|(_, s)| !s.cell.correct)
            .collect();
        let (score, lives, left) = (g.score(), g.lives(), g.remaining());
        assert!(left as u32 > n);
        g.handle(Action::Move(d));
        assert_eq!(g.helpers().len(), 1);
        assert_eq!(g.helpers()[0].left, n);
        let mut ate = 0;
        for _ in 0..60 * 60 {
            g.tick(FRAME);
            ate += g
                .take_events()
                .iter()
                .filter(|e| **e == GameEvent::HelperAte)
                .count();
            if g.helpers().is_empty() {
                break;
            }
        }
        assert!(g.helpers().is_empty(), "it left");
        assert_eq!(ate as u32, n);
        assert_eq!(g.remaining(), left - n as usize);
        assert_eq!((g.score(), g.lives()), (score, lives));
        let still_wrong: Vec<(Pos, Slot)> = cells(&g)
            .into_iter()
            .filter(|(_, s)| !s.cell.correct)
            .collect();
        assert_eq!(still_wrong, wrong);
    }
}

// ---- the bonus dash ----

/// Clears the board's right answers, the last one with the Nommer's eat.
pub(super) fn clear_board(g: &mut Game) {
    for (p, s) in cells(g) {
        if s.cell.correct {
            put_nommer(g, p);
            g.handle(Action::Eat);
        }
    }
}

/// A cleared board with a power-up left starts the bonus dash: every
/// wall and gate is down, the Snarks stand still and harm no one, and a
/// timer runs; then the level clears.
#[test]
fn the_bonus_dash_drops_the_walls_and_times_out() {
    let mut g = gate_game(1);
    g.gates[0].state = GateState::Sealed;
    assert!(!g.walls().is_empty());
    let mut rng = StdRng::seed_from_u64(4);
    g.snarks.push(Snark::enter(
        SnarkKind::Hopper,
        at(5, 4),
        Dir::Down,
        0.4,
        &T,
        &mut rng,
    ));
    run(&mut g, 0.5);
    clear_board(&mut g);
    assert_eq!(g.phase(), &Phase::BonusDash);
    assert!(g.take_events().contains(&GameEvent::BonusDash));
    assert!(
        g.walls().is_empty() && g.gates().is_empty(),
        "every wall and gate is down"
    );
    for p in grid_cells(&g) {
        for d in DIRS {
            assert!(!g.wall(p, d), "{p:?} {d:?}");
        }
    }
    assert_eq!(g.dash_left(), Some(T.power_ups.dash_secs));
    let snarks = g.snarks();
    run(&mut g, 2.0);
    assert_eq!(g.snarks(), snarks, "the Snarks stand still");
    assert!((g.dash_left().unwrap() - (T.power_ups.dash_secs - 2.0)).abs() < 0.05);
    // Walking into a Snark does nothing now.
    let lives = g.lives();
    let snark = snarks[0].motion.to;
    put_nommer(&mut g, snark.step(Dir::Up));
    g.handle(Action::Move(Dir::Down));
    assert_eq!((g.lives(), g.phase()), (lives, &Phase::BonusDash));
    let score = g.score();
    run(&mut g, T.power_ups.dash_secs - 2.0);
    assert_eq!(g.phase(), &Phase::LevelClear);
    assert!(g.take_events().contains(&GameEvent::LevelClear));
    assert_eq!(g.score(), score + T.clear_bonus(4));
}

/// The dash starts with the level's effects over: Helpers leave with the
/// level, pending entry warnings are gone, Freeze and Peek end (a Shield
/// waits for its catch, across levels), and the Reviver and armed cells
/// are cleared; none of them comes back while the dash runs.
#[test]
fn the_dash_starts_with_the_level_effects_over() {
    let mut g = gate_game(1);
    let right: Vec<Pos> = cells(&g)
        .into_iter()
        .filter(|(_, s)| s.cell.correct)
        .map(|(p, _)| p)
        .collect();
    let (last, first) = right.split_last().unwrap();
    for p in first {
        put_nommer(&mut g, *p);
        g.handle(Action::Eat);
    }
    let mut rng = StdRng::seed_from_u64(4);
    g.reviver = Reviver::enter(&g.board, &mut rng);
    assert!(g.reviver.is_some(), "a ghost for it to fly to");
    g.helpers.push(Helper {
        pos: at(2, 2),
        motion: still(at(2, 2)),
        elapsed: 0.0,
        frame: 0,
        left: 3,
        leaving: false,
    });
    g.warnings.push(Warning {
        cell: at(5, 4),
        edge: Dir::Down,
        kind: SnarkKind::Drifter,
        remaining: 1.0,
    });
    g.hatches
        .push(crate::game::hatch::Hatch::arm(at(5, 0), 0.5));
    g.effects = Effects {
        freeze_secs: 3.0,
        peek_secs: 2.0,
        shield: true,
    };
    put_nommer(&mut g, *last);
    g.handle(Action::Eat);
    assert_eq!(g.phase(), &Phase::BonusDash);
    assert!(g.helpers().is_empty(), "Helpers leave with the level");
    assert!(g.warnings().is_empty());
    assert!(g.reviver().is_none() && g.hatches.is_empty());
    assert!(g.peeking().is_empty());
    assert_eq!(
        g.effects(),
        Effects {
            shield: true,
            ..Effects::default()
        },
        "Freeze and Peek end, the Shield stays"
    );
    run(&mut g, 2.0);
    assert!(g.helpers().is_empty() && g.warnings().is_empty() && g.reviver().is_none());
}

/// Grabbing the last power-up ends the dash at once, and each one
/// grabbed in the dash scores.
#[test]
fn grabbing_every_power_up_ends_the_dash() {
    let mut g = gate_game(1);
    g.items.truncate(1);
    g.items[0].kind = PowerUp::Peek;
    clear_board(&mut g);
    assert_eq!(g.phase(), &Phase::BonusDash);
    // Step onto it from the cell above (below, on the top row), through
    // where the walls stood.
    let cell = g.items[0].cell;
    let d = if cell.y > 0 { Dir::Down } else { Dir::Up };
    put_nommer(&mut g, cell.step(d.opposite()));
    let score = g.score();
    g.handle(Action::Move(d));

    assert!(g.power_ups().is_empty());
    assert_eq!(g.score(), score + T.power_ups.dash_points_per_level * 4);
    g.tick(FRAME);
    assert_eq!(g.phase(), &Phase::LevelClear);
}

/// With no power-up left, a cleared board clears the level straight away.
#[test]
fn no_power_up_no_dash() {
    let mut g = gate_game(1);
    g.items.clear();
    clear_board(&mut g);
    assert_eq!(g.phase(), &Phase::LevelClear);
}

// ---- the digest games ----

/// The gate digest game meets what it was added for: it bumps gates,
/// misses and opens them, and takes power-ups of every kind; and a
/// seeking game plays a bonus dash.
#[test]
fn the_digest_games_meet_gates_power_ups_and_the_dash() {
    let play = |mode, level, seed, bot| {
        let mut g = Game::new(cfg(mode, level, seed));
        let mut seen = Vec::new();
        for i in 0..3600 {
            scripted_frame(&mut g, i, 12, bot);
            seen.extend(g.take_events());
        }
        seen
    };
    let seen = play(Mode::Multiples, 4, 2, Script::Gates);
    for e in [
        GameEvent::GateKnock,
        GameEvent::GateMissed,
        GameEvent::GateOpened,
    ] {
        assert!(seen.contains(&e), "{e:?}");
    }
    for kind in PowerUp::ALL {
        assert!(seen.contains(&GameEvent::PowerUp(kind)), "{kind:?}");
    }
    assert!(seen.contains(&GameEvent::HelperAte));
    let seen = play(Mode::Equals, 4, 99, Script::Seek);
    assert!(seen.contains(&GameEvent::BonusDash));
}

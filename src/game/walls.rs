//! Maze walls: walls on the grid lines between two neighbouring cells.
//!
//! A wall stands on an edge, not in a cell, so every cell keeps its
//! number. Each inner edge is the right or lower side of exactly one cell,
//! so an [`Edge`] is stored that way round and a wall has one key whichever
//! side asks about it. The board's outer edge is never a wall: Snarks come
//! and go through it as they always have.
//!
//! Walls are dealt per level from a random stream of their own (see
//! `WALL_STREAM` in the game module), so the cells are dealt exactly as
//! they were before walls, and every board stays connected: every cell
//! can reach every other.
//!
//! A gate is an edge too: shut, it blocks like a wall; once it opens it
//! is an open edge. Gates shut pockets away (see the `gates` module), so
//! the walls also keep the cells no one can reach from the board's main
//! part (the centre's) with every shut gate closed: no Snark enters or
//! lands there. In the bonus dash every wall and gate is down.

use std::collections::{HashSet, VecDeque};

use rand::rngs::StdRng;
use rand::seq::SliceRandom;

use super::snark::DIRS;
use super::{Dir, Pos};

/// One inner edge: the right side (`Dir::Right`) or the lower side
/// (`Dir::Down`) of `cell`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Edge {
    pub cell: Pos,
    pub side: Dir,
}

impl Edge {
    /// The edge on the `dir` side of `p`, keyed by the cell it is the
    /// right or lower side of.
    pub(crate) fn of(p: Pos, dir: Dir) -> Edge {
        match dir {
            Dir::Right | Dir::Down => Edge { cell: p, side: dir },
            Dir::Left | Dir::Up => Edge {
                cell: p.step(dir),
                side: dir.opposite(),
            },
        }
    }
}

/// The walls of one board, `w × h` cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Walls {
    w: i32,
    h: i32,
    edges: HashSet<Edge>,
    /// Gates that are closed or sealed: they block like walls.
    shut: HashSet<Edge>,
    /// Cells the board's main part cannot reach through the shut gates:
    /// the pockets still closed. Row-major; empty when there are none.
    cut_off: Vec<bool>,
    /// The bonus dash: every wall and gate is down.
    down: bool,
}

impl Walls {
    /// A board with no walls.
    pub(crate) fn none(w: i32, h: i32) -> Walls {
        Walls {
            w,
            h,
            edges: HashSet::new(),
            shut: HashSet::new(),
            cut_off: Vec::new(),
            down: false,
        }
    }

    /// `count` walls on random inner edges, leaving every cell reachable
    /// from every other. A wall that would cut the board in two is left
    /// out and the next edge tried instead, so the board gets fewer only
    /// when no more fit.
    pub(crate) fn generate(w: i32, h: i32, count: usize, rng: &mut StdRng) -> Walls {
        let mut walls = Walls::none(w, h);
        if count == 0 {
            return walls;
        }
        let mut edges = walls.inner_edges();
        edges.shuffle(rng);
        for e in edges {
            if walls.edges.len() >= count {
                break;
            }
            walls.edges.insert(e);
            if !walls.connected() {
                walls.edges.remove(&e);
            }
        }
        walls
    }

    /// Every edge between two cells of the board, in reading order.
    pub(crate) fn inner_edges(&self) -> Vec<Edge> {
        let mut v = Vec::new();
        for y in 0..self.h {
            for x in 0..self.w {
                let cell = Pos { x, y };
                if x + 1 < self.w {
                    v.push(Edge {
                        cell,
                        side: Dir::Right,
                    });
                }
                if y + 1 < self.h {
                    v.push(Edge {
                        cell,
                        side: Dir::Down,
                    });
                }
            }
        }
        v
    }

    /// The board's size in cells, (w, h).
    pub(crate) fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }

    /// How many walls there are.
    pub(crate) fn len(&self) -> usize {
        self.edges.len()
    }

    /// Put a wall on the `dir` side of `p`.
    pub(crate) fn add(&mut self, p: Pos, dir: Dir) {
        self.edges.insert(Edge::of(p, dir));
    }

    /// Take the wall off the `dir` side of `p`, if one stands there.
    pub(crate) fn remove(&mut self, p: Pos, dir: Dir) {
        self.edges.remove(&Edge::of(p, dir));
    }

    /// Whether a wall stands on edge `e`, not counting gates.
    pub(crate) fn has_wall(&self, e: Edge) -> bool {
        self.edges.contains(&e)
    }

    /// Shut a gate on edge `e`, or open it (`shut` false).
    pub(crate) fn set_shut(&mut self, e: Edge, shut: bool) {
        if shut {
            self.shut.insert(e);
        } else {
            self.shut.remove(&e);
        }
    }

    /// Whether the edge `e` holds a shut gate.
    pub(crate) fn is_shut(&self, e: Edge) -> bool {
        self.shut.contains(&e)
    }

    /// The bonus dash: every wall and gate drops.
    pub(crate) fn drop_all(&mut self) {
        self.down = true;
    }

    /// Whether every wall and gate is down.
    pub(crate) fn down(&self) -> bool {
        self.down
    }

    /// Works out again which cells `main` cannot reach through the shut
    /// gates: call it whenever a gate shuts or opens.
    pub(crate) fn find_cut_off(&mut self, main: Pos) {
        self.cut_off = if self.shut.is_empty() {
            Vec::new()
        } else {
            self.distances(main).iter().map(Option::is_none).collect()
        };
    }

    /// Whether `p` lies in a pocket still shut away from the board's
    /// main part: no Snark enters or lands there.
    pub(crate) fn cut_off(&self, p: Pos) -> bool {
        self.in_bounds(p) && self.cut_off.get(self.index(p)).copied().unwrap_or(false)
    }

    /// Whether a wall or a shut gate stands on the `dir` side of `p`. The
    /// board's outer edge is not a wall, and in the bonus dash nothing is.
    pub(crate) fn blocked(&self, p: Pos, dir: Dir) -> bool {
        let e = Edge::of(p, dir);
        !self.down && (self.edges.contains(&e) || self.shut.contains(&e))
    }

    pub(crate) fn in_bounds(&self, p: Pos) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.w && p.y < self.h
    }

    fn index(&self, p: Pos) -> usize {
        (p.y * self.w + p.x) as usize
    }

    /// Whether a step from `p` toward `dir` lands on the board with no
    /// wall in the way.
    pub(crate) fn open(&self, p: Pos, dir: Dir) -> bool {
        self.in_bounds(p.step(dir)) && !self.blocked(p, dir)
    }

    /// The walls, each as the cell and the side (right or below) it
    /// stands on, in reading order; none while they are down. Gates are
    /// not among them.
    pub(crate) fn list(&self) -> Vec<(Pos, Dir)> {
        if self.down {
            return Vec::new();
        }
        self.inner_edges()
            .into_iter()
            .filter(|e| self.edges.contains(e))
            .map(|e| (e.cell, e.side))
            .collect()
    }

    /// Moves from `from` to every cell of the board, going round walls;
    /// row-major, `None` for a cell it cannot reach.
    pub(crate) fn distances(&self, from: Pos) -> Vec<Option<u32>> {
        self.flood(&[from])
    }

    /// Breadth-first moves from the nearest of `sources`.
    fn flood(&self, sources: &[Pos]) -> Vec<Option<u32>> {
        let mut dist = vec![None; (self.w * self.h).max(0) as usize];
        let mut queue = VecDeque::new();
        for &s in sources {
            if self.in_bounds(s) && dist[self.index(s)].is_none() {
                dist[self.index(s)] = Some(0);
                queue.push_back(s);
            }
        }
        while let Some(p) = queue.pop_front() {
            let d = dist[self.index(p)].unwrap_or(0);
            for dir in DIRS {
                let q = p.step(dir);
                if self.open(p, dir) && dist[self.index(q)].is_none() {
                    dist[self.index(q)] = Some(d + 1);
                    queue.push_back(q);
                }
            }
        }
        dist
    }

    /// The path distance from `from` to `to`, going round walls.
    pub(crate) fn distance(&self, from: Pos, to: Pos) -> Option<u32> {
        if !self.in_bounds(to) {
            return None;
        }
        self.distances(from)[self.index(to)]
    }

    /// The directions from `from` that start a shortest path to `to`,
    /// going round walls, in [`DIRS`] order. Empty when `from` is `to`,
    /// or `to` cannot be reached.
    pub(crate) fn first_steps(&self, from: Pos, to: Pos) -> Vec<Dir> {
        if !self.in_bounds(from) || !self.in_bounds(to) {
            return Vec::new();
        }
        self.downhill(from, &self.distances(to))
    }

    /// The directions from `from` that start a shortest way off the
    /// board, going round walls, in [`DIRS`] order: straight off the
    /// board from an edge cell, else toward the nearest edge cell.
    pub(crate) fn exit_steps(&self, from: Pos) -> Vec<Dir> {
        if !self.in_bounds(from) {
            return Vec::new();
        }
        let off = |d: Dir| !self.in_bounds(from.step(d));
        let edge_steps: Vec<Dir> = DIRS.into_iter().filter(|&d| off(d)).collect();
        if !edge_steps.is_empty() {
            return edge_steps;
        }
        let rim: Vec<Pos> = (0..self.h)
            .flat_map(|y| (0..self.w).map(move |x| Pos { x, y }))
            .filter(|p| DIRS.iter().any(|&d| !self.in_bounds(p.step(d))))
            .collect();
        self.downhill(from, &self.flood(&rim))
    }

    /// The open steps from `from` to a cell one move nearer, by `dist`.
    fn downhill(&self, from: Pos, dist: &[Option<u32>]) -> Vec<Dir> {
        let Some(here) = dist[self.index(from)] else {
            return Vec::new();
        };
        DIRS.into_iter()
            .filter(|&d| {
                self.open(from, d) && dist[self.index(from.step(d))].is_some_and(|n| n + 1 == here)
            })
            .collect()
    }

    /// Whether every cell can reach every other, through no shut gate.
    pub(crate) fn connected(&self) -> bool {
        self.distances(Pos { x: 0, y: 0 })
            .iter()
            .all(Option::is_some)
    }
}

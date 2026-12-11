//! The board as plain data ([`Scene`]) and its renderer ([`SceneWidget`]).
//!
//! `BoardWidget` copies what it needs from a `Game` into a `Scene` and
//! hands it here, so everything below can be tested with hand-built
//! scenes.
//!
//! Each grid cell is `CELL_COLS × CELL_ROWS` terminal cells, 20 × 12
//! pixels. Grid lines run between cells only (pixel column 0 and pixel
//! row 0 of every cell but the first); the board's own colour marks its
//! outer edge. The top three terminal rows of a cell are sprite space, the
//! bottom row holds the label as text. A crossed-out cell draws a small X
//! in its sprite space, under any sprite, and its label dimmed. A maze
//! wall thickens a grid line between two cells into a bright bar (see
//! [`WALL_PX`]). On a Mixed board each cell wears its rule's badge at the
//! top of its right margin, clear of all of these (see [`super::badge`]).
//!
//! A gate stands on a grid line as a wall does, drawn in a colour of its
//! own with a marker glyph (see [`draw_gate`]): a shut gate is a dashed
//! yellow bar with a `?`, an open one two green posts with the gap
//! between them, a sealed one a solid red bar with an `x`. Power-ups sit
//! in their cells' sprite space, a Helper's with its badge; the Helper's
//! friend walks like a Snark and wears the count it has still to eat.
//! While a Peek lasts, each right answer it marks has its label in green
//! with a small green arrow over it.
//!
//! On Extra hard a wrong number about to hatch into a Snark wobbles: its
//! label shakes a column either way and flashes (see [`wobble`]).
//!
//! A Snark with an extra ability wears its badge, one glyph, on the
//! terminal cell at the top right of its sprite (see [`snark_badge_cell`]).
//! The Reviver inverts whatever it floats over through the fixed table
//! [`INVERT`], and a label or badge under it swaps its colours; it always
//! wears the [`REVIVER_GLYPH`] badge.
//!
//! On the Meet the Snarks screen a magnifying glass ([`Lens`]) sits over
//! everything, the cell it focuses magnified inside its rim.
//!
//! The board, its grid lines, its ghost and its walls take the colours of
//! the scene's board scheme ([`super::scheme`]), one per level; everything
//! else keeps its colour.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier},
    widgets::Widget,
};

use super::badge;
use super::framebuffer::Framebuffer;
use super::packer;
use super::palette::{INVERT, Palette, idx};
use super::scheme;
use super::sprites::{self, NommerFrame};
use super::{CELL_COLS, CELL_ROWS};
use crate::game::{
    Dir, Game, GateState, GateView, HelperView, Mark, Motion, Pos, PowerUpView, REVIVER_GLYPH,
    ReviverView, Rule, SnarkView, Warning, badge_glyph,
};

/// Pixels per grid cell.
pub const CELL_PX_W: i32 = CELL_COLS as i32 * 2;
pub const CELL_PX_H: i32 = CELL_ROWS as i32 * 3;
/// Where a resting sprite's top-left pixel sits inside its grid cell:
/// centred, on an even column, just under the grid line.
pub const SPRITE_REST: (i32, i32) = (4, 1);

/// The board's colour roles. A palette with the scene's scheme gives
/// their colours; in scheme 0 they are the dark and medium blue.
pub const BOARD: u8 = idx::DARK_BLUE;
pub const GRID_LINE: u8 = idx::MEDIUM_BLUE;
/// A shade a little darker than the board, for faded things on it. As
/// text, draw it on [`BOARD`] with the scheme's palette, as the labels are.
pub const GHOST: u8 = idx::GHOST;
/// Maze walls: thick bright segments on the grid lines.
pub const WALL: u8 = idx::WALL;
/// A wall's thickness in pixels, from its grid line into the next cell: a
/// wall between two cells side by side fills a whole terminal column, the
/// first of the right-hand cell, which labels keep clear; a wall between
/// two cells one above the other fills the top two thirds of the lower
/// cell's first terminal row, its sprite space, well above any label.
pub const WALL_PX: i32 = 2;
pub const LABEL: u8 = idx::WHITE;
/// A crossed-out cell's label.
pub const LABEL_MARKED: u8 = idx::GREY2;
/// The X on a number the player crossed out.
pub const MARK_GUESS: u8 = idx::GREY;
/// The X on a number a wrong eat proved wrong.
pub const MARK_PROVEN: u8 = idx::RED;
/// The X's size in pixels, and where its top-left pixel sits inside its
/// grid cell: centred in the sprite space, its rows in the lower two
/// terminal rows of it.
pub const MARK_SIZE: i32 = 5;
pub const MARK_AT: (i32, i32) = (8, 3);

/// Warnings flash at this rate (full on/off cycles per second).
pub const WARNING_HZ: f32 = 4.0;

/// A hatching label shakes left, back, right and back this many times a
/// second.
pub const WOBBLE_HZ: f32 = 3.0;
/// A hatching label's colour while it is shifted.
pub const LABEL_HATCHING: u8 = idx::YELLOW;

/// The glyph on a Snark's badge, drawn on the Snark's own colour.
pub const SNARK_BADGE_INK: u8 = idx::BLACK;
/// The Reviver's badge: a black ↺ on white.
pub const REVIVER_BADGE_INK: u8 = idx::BLACK;
pub const REVIVER_BADGE_BG: u8 = idx::WHITE;

/// Gates: a shut one yellow, an open one green, a sealed one red, each
/// with its marker glyph in [`GATE_MARK_INK`] on the gate's colour.
pub const GATE_SHUT: u8 = idx::YELLOW;
pub const GATE_OPEN: u8 = idx::GREEN;
pub const GATE_SEALED: u8 = idx::RED;
pub const GATE_MARK_INK: u8 = idx::BLACK;
pub const GATE_SEALED_INK: u8 = idx::WHITE;
/// A right answer a Peek marks: its label, and the arrow over it.
pub const LABEL_PEEK: u8 = idx::GREEN;
/// The number on a Helper's badge, and on its friend.
pub const HELPER_BADGE_INK: u8 = idx::BLACK;

/// Everything the board renderer draws, copied out of the game.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub grid_w: u16,
    pub grid_h: u16,
    /// Row-major, `grid_w × grid_h`; `None` for an eaten cell.
    pub labels: Vec<Option<String>>,
    /// Row-major like `labels`: the cross on each cell, if any.
    pub marks: Vec<Option<Mark>>,
    /// Row-major like `labels`: the faint ghost of a right answer eaten
    /// from each cell, if any. Only on cells with no label.
    pub ghosts: Vec<Option<String>>,
    /// Row-major like `labels`: on a Mixed board, the rule each cell must
    /// fit, drawn as its badge. Only on cells with a label.
    pub badges: Vec<Option<Rule>>,
    /// Row-major like `labels`: whether each cell's number is about to
    /// hatch into a Snark, so its label wobbles.
    pub wobbles: Vec<bool>,
    /// Maze walls, each as a cell and the side it stands on,
    /// `Dir::Right` or `Dir::Down`.
    pub walls: Vec<(Pos, Dir)>,
    /// Gates, each on a cell's right or lower side, shut, open or sealed.
    pub gates: Vec<GateView>,
    /// Power-ups waiting in their cells.
    pub power_ups: Vec<PowerUpView>,
    /// The friendly Snarks Helpers brought.
    pub helpers: Vec<HelperView>,
    /// The right answers a Peek marks.
    pub peek: Vec<Pos>,
    pub nommer: Motion,
    /// Mouth animation after an eat.
    pub chomping: bool,
    /// Hint mode: which way the Nommer's eyes look; `None` is ahead. Shown
    /// only while it rests.
    pub gaze: Option<Dir>,
    /// The Nommer's walk frame while its legs are out; `None` when tucked.
    pub legs: Option<u8>,
    pub snarks: Vec<SnarkView>,
    pub warnings: Vec<Warning>,
    /// The Reviver, while one floats over the board.
    pub reviver: Option<ReviverView>,
    /// Seconds since launch: warning flashes and idle blinks.
    pub time: f32,
    /// The board's colour scheme, from the level ([`scheme::for_level`]).
    pub scheme: u8,
    /// The Meet the Snarks screen's magnifying glass; never in play.
    pub lens: Option<Lens>,
}

impl Scene {
    /// An empty board with the Nommer resting at (0, 0).
    pub fn new(grid_w: u16, grid_h: u16) -> Scene {
        let home = Pos { x: 0, y: 0 };
        Scene {
            grid_w,
            grid_h,
            labels: vec![None; grid_w as usize * grid_h as usize],
            marks: vec![None; grid_w as usize * grid_h as usize],
            ghosts: vec![None; grid_w as usize * grid_h as usize],
            badges: vec![None; grid_w as usize * grid_h as usize],
            wobbles: vec![false; grid_w as usize * grid_h as usize],
            walls: Vec::new(),
            gates: Vec::new(),
            power_ups: Vec::new(),
            helpers: Vec::new(),
            peek: Vec::new(),
            nommer: Motion {
                from: home,
                to: home,
                progress: 1.0,
            },
            chomping: false,
            gaze: None,
            legs: None,
            snarks: Vec::new(),
            warnings: Vec::new(),
            reviver: None,
            time: 0.0,
            scheme: 0,
            lens: None,
        }
    }

    pub fn from_game(game: &Game, time: f32) -> Scene {
        let (grid_w, grid_h) = game.grid_size();
        let mut scene = Scene::new(grid_w, grid_h);
        for y in 0..grid_h as i32 {
            for x in 0..grid_w as i32 {
                if let Some(cell) = game.cell(Pos { x, y }) {
                    scene.set_label(x, y, Some(&cell.label));
                    scene.set_mark(x, y, game.mark(Pos { x, y }));
                    scene.set_badge(x, y, cell.badge);
                    scene.set_wobble(x, y, game.wobbling(Pos { x, y }));
                } else {
                    scene.set_ghost(x, y, game.ghost(Pos { x, y }));
                }
            }
        }
        scene.walls = game.walls();
        scene.gates = game.gates();
        scene.power_ups = game.power_ups();
        scene.helpers = game.helpers();
        scene.peek = game.peeking();
        scene.nommer = game.nommer();
        scene.chomping = game.nommer_chomping();
        scene.gaze = game.nommer_gaze();
        scene.legs = game.nommer_legs();
        scene.snarks = game.snarks();
        scene.warnings = game.warnings();
        scene.reviver = game.reviver();
        scene.time = time;
        scene.scheme = scheme::for_level(game.level());
        scene
    }

    fn slot(&self, x: i32, y: i32) -> Option<usize> {
        let (w, h) = (self.grid_w as i32, self.grid_h as i32);
        (x >= 0 && y >= 0 && x < w && y < h).then(|| (y * w + x) as usize)
    }

    pub fn label(&self, x: i32, y: i32) -> Option<&str> {
        self.slot(x, y).and_then(|i| self.labels[i].as_deref())
    }

    /// Set or clear one cell's label; ignored off the grid.
    pub fn set_label(&mut self, x: i32, y: i32, label: Option<&str>) {
        if let Some(i) = self.slot(x, y) {
            self.labels[i] = label.map(str::to_owned);
        }
    }

    pub fn ghost(&self, x: i32, y: i32) -> Option<&str> {
        self.slot(x, y).and_then(|i| self.ghosts[i].as_deref())
    }

    /// Set or clear one cell's ghost; ignored off the grid.
    pub fn set_ghost(&mut self, x: i32, y: i32, ghost: Option<&str>) {
        if let Some(i) = self.slot(x, y) {
            self.ghosts[i] = ghost.map(str::to_owned);
        }
    }

    pub fn badge(&self, x: i32, y: i32) -> Option<Rule> {
        self.slot(x, y).and_then(|i| self.badges[i])
    }

    /// Set or clear one cell's badge; ignored off the grid.
    pub fn set_badge(&mut self, x: i32, y: i32, badge: Option<Rule>) {
        if let Some(i) = self.slot(x, y) {
            self.badges[i] = badge;
        }
    }

    pub fn wobbling(&self, x: i32, y: i32) -> bool {
        self.slot(x, y).is_some_and(|i| self.wobbles[i])
    }

    /// Set whether one cell's label wobbles; ignored off the grid.
    pub fn set_wobble(&mut self, x: i32, y: i32, on: bool) {
        if let Some(i) = self.slot(x, y) {
            self.wobbles[i] = on;
        }
    }

    pub fn mark(&self, x: i32, y: i32) -> Option<Mark> {
        self.slot(x, y).and_then(|i| self.marks[i])
    }

    /// Set or clear one cell's cross; ignored off the grid.
    pub fn set_mark(&mut self, x: i32, y: i32, mark: Option<Mark>) {
        if let Some(i) = self.slot(x, y) {
            self.marks[i] = mark;
        }
    }

    /// Board size in terminal cells.
    pub fn size(&self) -> (u16, u16) {
        (self.grid_w * CELL_COLS, self.grid_h * CELL_ROWS)
    }

    fn nommer_frame(&self) -> NommerFrame {
        if self.chomping {
            // Alternate open and wide open at 12 Hz; an eat shows ~2 bites.
            if (self.time * 12.0).floor() as i64 % 2 == 0 {
                NommerFrame::Chomp2
            } else {
                NommerFrame::Chomp1
            }
        } else if self.time.rem_euclid(3.7) < 0.15 {
            NommerFrame::Blink
        } else {
            NommerFrame::Idle
        }
    }

    /// Draw the board into a framebuffer of `size()` cells.
    pub fn draw(&self) -> Framebuffer {
        let mut fb = self.draw_board();
        self.draw_sprites(&mut fb);
        self.draw_reviver(&mut fb);
        self.draw_lens(&mut fb);
        fb
    }

    /// Board colour, grid lines, walls and crosses: everything sprites
    /// draw over.
    fn draw_board(&self) -> Framebuffer {
        let (cols, rows) = self.size();
        let mut fb = Framebuffer::for_cells(cols, rows, BOARD);
        let (w, h) = (fb.width() as i32, fb.height() as i32);
        for k in 1..self.grid_w as i32 {
            fb.fill_rect(k * CELL_PX_W, 0, 1, h, GRID_LINE);
        }
        for k in 1..self.grid_h as i32 {
            fb.fill_rect(0, k * CELL_PX_H, w, 1, GRID_LINE);
        }
        for &(cell, side) in &self.walls {
            draw_wall(&mut fb, cell, side);
        }
        for gate in &self.gates {
            draw_gate(&mut fb, gate);
        }
        for p in &self.peek {
            draw_peek(&mut fb, *p);
        }
        for gy in 0..self.grid_h as i32 {
            for gx in 0..self.grid_w as i32 {
                if let Some(mark) = self.mark(gx, gy) {
                    draw_mark(&mut fb, gx, gy, mark);
                }
                if self.badge(gx, gy) == Some(Rule::Primes) {
                    let ink = self.badge_ink(gx, gy, Rule::Primes);
                    let (x, y) = badge::PRIME_AT;
                    let p = badge::prime(ink);
                    fb.blit(&p, gx * CELL_PX_W + x, gy * CELL_PX_H + y, true);
                }
            }
        }
        fb
    }

    /// The colour of the badge on cell (gx, gy): its kind's, or dimmed
    /// like the label on a crossed-out cell.
    fn badge_ink(&self, gx: i32, gy: i32, rule: Rule) -> u8 {
        match self.mark(gx, gy) {
            Some(_) => LABEL_MARKED,
            None => badge::color(&rule),
        }
    }

    fn draw_sprites(&self, fb: &mut Framebuffer) {
        for p in &self.power_ups {
            let (x, y) = sprite_pos(still(p.cell));
            fb.blit(sprites::power_up(p.kind), x, y, false);
        }
        if flash_on(self.time) {
            for w in &self.warnings {
                draw_warning(fb, w);
            }
        }
        for s in &self.snarks {
            let (x, y) = snark_pos(s.motion);
            let sprite = if s.crouching {
                sprites::snark_crouch(s.kind)
            } else {
                sprites::snark(s.kind, s.frame)
            };
            fb.blit(sprite, x, y, snark_at_rest(s.motion));
        }
        for h in &self.helpers {
            let (x, y) = sprite_pos(h.motion);
            fb.blit(sprites::friend(h.frame), x, y, false);
        }
        let (x, y) = sprite_pos(self.nommer);
        // The Nommer rests once it has stopped and tucked its legs away:
        // only then do its edges smooth and its eyes follow the gaze.
        let rest = at_rest(self.nommer) && self.legs.is_none();
        let gaze = self.gaze.filter(|_| rest);
        fb.blit(sprites::nommer(self.nommer_frame(), gaze), x, y, rest);
        if let Some(frame) = self.legs {
            let legs = sprites::nommer_legs(frame);
            fb.blit(legs, x, y + sprites::SPRITE_H as i32, false);
        }
    }
}

impl Scene {
    /// The magnifying glass, over everything, the Reviver included. Its
    /// rim smooths only while it rests, as a sprite's outline does.
    fn draw_lens(&self, fb: &mut Framebuffer) {
        if let Some(lens) = &self.lens {
            lens.draw(fb, at_rest(lens.motion));
        }
    }

    /// Whether the magnifying glass covers terminal cell `at` of the
    /// board, so a badge or marker there would sit on the glass.
    fn under_lens(&self, at: (u16, u16)) -> bool {
        self.lens.as_ref().is_some_and(|l| l.covers(at))
    }

    /// The Reviver, over everything else: each pixel of its shape takes
    /// the [`INVERT`] colour of the pixel under it, and loses any
    /// smoothing hint.
    fn draw_reviver(&self, fb: &mut Framebuffer) {
        let Some(r) = self.reviver else { return };
        let (x, y) = reviver_pos(r);
        let shape = sprites::reviver();
        for sy in 0..shape.h {
            for sx in 0..shape.w {
                if shape.px[sy * shape.w + sx] == sprites::TRANSPARENT {
                    continue;
                }
                let (px, py) = (x + sx as i32, y + sy as i32);
                if let Some(c) = fb.get(px, py) {
                    fb.set(px, py, INVERT[c as usize]);
                }
            }
        }
    }
}

/// The top-left pixel of the Reviver's sprite at `r`, x on an even
/// column, as [`sprite_pos`] places a sprite between cells.
pub fn reviver_pos(r: ReviverView) -> (i32, i32) {
    let x = r.x * CELL_PX_W as f32 + SPRITE_REST.0 as f32;
    let y = r.y * CELL_PX_H as f32 + SPRITE_REST.1 as f32;
    ((x / 2.0).round() as i32 * 2, y.round() as i32)
}

/// The terminal cell of a `cols × rows` board a badge sits on for a
/// sprite whose top-left pixel is `(x, y)`: the top right of the sprite,
/// its last column and the row nearest its top, one row lower for a
/// crouch, whose top rows are empty. At rest that is column 7 and row 0
/// of the grid cell, clear of a Mixed badge (columns 8 and 9, rows 1 and
/// 2) and the label row. A sprite part way off the board keeps its badge
/// on the nearest cell of it still on the board; `None` once none is.
pub fn snark_badge_cell(
    (x, y): (i32, i32),
    crouching: bool,
    (cols, rows): (u16, u16),
) -> Option<(u16, u16)> {
    let (left, top) = (x.div_euclid(2), y.div_euclid(3));
    let right = left + sprites::SPRITE_W as i32 / 2 - 1;
    let bottom = (y + sprites::SPRITE_H as i32 - 1).div_euclid(3);
    let (first_col, last_col) = (left.max(0), right.min(i32::from(cols) - 1));
    let (first_row, last_row) = (top.max(0), bottom.min(i32::from(rows) - 1));
    if first_col > last_col || first_row > last_row {
        return None;
    }
    let row = (y + 1).div_euclid(3) + i32::from(crouching);
    let (col, row) = (
        right.clamp(first_col, last_col),
        row.clamp(first_row, last_row),
    );
    Some((col as u16, row as u16))
}

/// Whether a sprite following `m` stands still. Only then do its smoothing
/// marks count, so a moving sprite draws plain sextants and its edges do
/// not flicker between smooth and stepped.
pub fn at_rest(m: Motion) -> bool {
    m.progress >= 1.0
}

/// Whether flashing warnings are lit at `time`.
pub fn flash_on(time: f32) -> bool {
    (time * WARNING_HZ * 2.0).floor() as i64 % 2 == 0
}

/// A hatching label at `time`: how many columns it shifts (left, back,
/// right, back, [`WOBBLE_HZ`] times a second), and whether it flashes,
/// which it does while shifted.
pub fn wobble(time: f32) -> (i32, bool) {
    let beat = (time * WOBBLE_HZ * 4.0).floor() as i64;
    let shift = [-1, 0, 1, 0][beat.rem_euclid(4) as usize];
    (shift, shift != 0)
}

/// The top-left pixel of a sprite following `m`, interpolated between
/// cells. x snaps to even columns so sprites stay aligned to terminal
/// cells as they slide sideways.
pub fn sprite_pos(m: Motion) -> (i32, i32) {
    placed(m, m.progress, (0.0, 0.0))
}

/// How much of its step a Snark's leap takes on screen: it springs
/// across in this first part and stands on the landing cell for the rest.
/// The game counts it on the landing cell from the step's start, and
/// still catches the Nommer on the jumped-over cell until the step ends.
pub const LEAP_SHARE: f32 = 0.3;
/// How far, in pixels, a leap's arc bows out at its middle: up, for a
/// leap left or right; to the side, for a leap up (left) or down (right).
pub const LEAP_RISE: f32 = 6.0;
pub const LEAP_SWING: f32 = 8.0;

/// The top-left pixel of a Snark following `m`. A step slides as
/// [`sprite_pos`] places it; a leap of two cells straight across springs
/// over in the first [`LEAP_SHARE`] of the step along a low arc.
pub fn snark_pos(m: Motion) -> (i32, i32) {
    if !is_leap(m) {
        return sprite_pos(m);
    }
    let dy = m.to.y - m.from.y;
    let t = (m.progress / LEAP_SHARE).clamp(0.0, 1.0);
    let bow = (t * std::f32::consts::PI).sin();
    let offset = if dy == 0 {
        (0.0, -bow * LEAP_RISE)
    } else {
        (dy.signum() as f32 * bow * LEAP_SWING, 0.0)
    };
    placed(m, t, offset)
}

/// Whether a Snark following `m` stands still on screen: a leap lands
/// after [`LEAP_SHARE`] of its step, any other step at its end.
pub fn snark_at_rest(m: Motion) -> bool {
    if is_leap(m) {
        m.progress >= LEAP_SHARE
    } else {
        at_rest(m)
    }
}

/// Whether `m` is a leap: two cells straight across, as
/// `Snark::leapt_over` counts one.
fn is_leap(m: Motion) -> bool {
    let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
    (dx == 0) != (dy == 0) && dx.abs().max(dy.abs()) == 2
}

/// The top-left pixel `t` of the way along `m`, moved by `offset`
/// pixels, x snapped to an even column.
fn placed(m: Motion, t: f32, (ox, oy): (f32, f32)) -> (i32, i32) {
    let t = t.clamp(0.0, 1.0);
    let at = |p: Pos| {
        (
            (p.x * CELL_PX_W + SPRITE_REST.0) as f32,
            (p.y * CELL_PX_H + SPRITE_REST.1) as f32,
        )
    };
    let (fx, fy) = at(m.from);
    let (tx, ty) = at(m.to);
    let x = fx + (tx - fx) * t + ox;
    let y = fy + (ty - fy) * t + oy;
    ((x / 2.0).round() as i32 * 2, y.round() as i32)
}

/// A triangle just inside the warned cell, on its board-edge side,
/// pointing into the board, in the Snark's colour.
fn draw_warning(fb: &mut Framebuffer, w: &Warning) {
    let c = sprites::snark_color(w.kind);
    let ox = w.cell.x * CELL_PX_W;
    let oy = w.cell.y * CELL_PX_H;
    let mid_x = ox + CELL_PX_W / 2;
    for i in 0..4 {
        let hw = 4 - i;
        match w.edge {
            // Columns of height 8, 6, 4, 2 down the sprite space.
            Dir::Left => fb.fill_rect(ox + i, oy + 1 + i, 1, 2 * hw, c),
            Dir::Right => fb.fill_rect(ox + CELL_PX_W - 1 - i, oy + 1 + i, 1, 2 * hw, c),
            // Rows of width 8, 6, 4, 2; the bottom one stays above the label.
            Dir::Up => fb.fill_rect(mid_x - hw, oy + i, 2 * hw, 1, c),
            Dir::Down => fb.fill_rect(mid_x - hw, oy + 8 - i, 2 * hw, 1, c),
        }
    }
}

/// A wall on the grid line on the `side` of `cell`, [`WALL_PX`] thick
/// into the next cell. It runs on over the crossings at both ends, so
/// walls that meet join at the corner.
fn draw_wall(fb: &mut Framebuffer, cell: Pos, side: Dir) {
    let (x, y) = (cell.x * CELL_PX_W, cell.y * CELL_PX_H);
    match side {
        Dir::Right => fb.fill_rect(x + CELL_PX_W, y, WALL_PX, CELL_PX_H + WALL_PX, WALL),
        Dir::Down => fb.fill_rect(x, y + CELL_PX_H, CELL_PX_W + WALL_PX, WALL_PX, WALL),
        Dir::Left | Dir::Up => draw_wall(fb, cell.step(side), side.opposite()),
    }
}

/// A sprite resting in `cell`.
fn still(cell: Pos) -> Motion {
    Motion {
        from: cell,
        to: cell,
        progress: 1.0,
    }
}

/// The X on a crossed-out cell: two diagonals of [`MARK_SIZE`] pixels.
fn draw_mark(fb: &mut Framebuffer, gx: i32, gy: i32, mark: Mark) {
    let c = match mark {
        Mark::Guess => MARK_GUESS,
        Mark::Proven => MARK_PROVEN,
    };
    let x = gx * CELL_PX_W + MARK_AT.0;
    let y = gy * CELL_PX_H + MARK_AT.1;
    for i in 0..MARK_SIZE {
        fb.set(x + i, y + i, c);
        fb.set(x + MARK_SIZE - 1 - i, y + i, c);
    }
}

/// Renders a [`Scene`]: pixels packed into sextants, then each label as
/// text in its cell's bottom row, and each text badge in its cell's right
/// margin, wherever no sprite covers them.
pub struct SceneWidget<'a> {
    pub scene: &'a Scene,
    /// The depth and theme; the board scheme comes from the scene.
    pub palette: &'a Palette,
    /// Draw diagonal edges with smooth mosaics where the art allows.
    pub smooth: bool,
}

impl Widget for SceneWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let scene = self.scene;
        let palette = self.palette.with_scheme(scene.scheme);
        let base = scene.draw_board();
        let mut sprites = base.clone();
        scene.draw_sprites(&mut sprites);
        let mut fb = sprites.clone();
        scene.draw_reviver(&mut fb);
        scene.draw_lens(&mut fb);
        packer::pack(&fb, &palette, area, buf, Some(BOARD), self.smooth);

        let area = area.intersection(buf.area);
        let text = Text {
            area,
            fb: &fb,
            sprites: &sprites,
            base: &base,
            bg: palette.color(BOARD),
        };
        for gy in 0..scene.grid_h {
            for gx in 0..scene.grid_w {
                let (x, y) = (gx as i32, gy as i32);
                if let Some(rule) = scene.badge(x, y) {
                    let fg = palette.color(scene.badge_ink(x, y, rule));
                    for (col, row, ch) in badge::text_cells(&rule) {
                        let at = (gx * CELL_COLS + col, gy * CELL_ROWS + row);
                        text.put(buf, at, ch, fg, Modifier::BOLD);
                    }
                }
                let peeked = scene.peek.contains(&Pos { x, y });
                let (label, mut fg, mut modifier) = match scene.label(x, y) {
                    Some(label) => match scene.mark(x, y) {
                        Some(_) => (label, palette.color(LABEL_MARKED), Modifier::empty()),
                        None if peeked => (label, palette.color(LABEL_PEEK), Modifier::BOLD),
                        None => (label, palette.color(LABEL), Modifier::BOLD),
                    },
                    None => match scene.ghost(x, y) {
                        Some(ghost) => (ghost, palette.color(GHOST), Modifier::empty()),
                        None => continue,
                    },
                };
                let mut shift = 0;
                if scene.wobbling(x, y) {
                    let (by, flash) = wobble(scene.time);
                    shift = by;
                    if flash {
                        let flashed = (palette.color(LABEL_HATCHING), Modifier::BOLD);
                        if flashed == (fg, modifier) {
                            // The palette has no second ink for it (the
                            // 16-colour green screen): swap fg and bg.
                            modifier |= Modifier::REVERSED;
                        } else {
                            (fg, modifier) = flashed;
                        }
                    }
                }
                let row = gy * CELL_ROWS + CELL_ROWS - 1;
                for (col, ch) in shifted(label, shift) {
                    text.put(buf, (gx * CELL_COLS + col, row), ch, fg, modifier);
                }
            }
        }

        for gate in &scene.gates {
            let (ch, fg, bg) = match gate.state {
                GateState::Closed => ('?', GATE_MARK_INK, GATE_SHUT),
                GateState::Sealed => ('x', GATE_SEALED_INK, GATE_SEALED),
                GateState::Open => continue,
            };
            if scene.under_lens(gate_mark_cell(gate)) {
                continue;
            }
            let (fg, bg) = (palette.color(fg), palette.color(bg));
            text.mark(buf, gate_mark_cell(gate), ch, fg, bg);
        }
        let (ink, pink) = (
            palette.color(HELPER_BADGE_INK),
            palette.color(sprites::FRIEND_COLOR),
        );
        for p in &scene.power_ups {
            if let Some(n) = p.badge {
                // Right-aligned to column 7 of the cell's row 1: inside the
                // sprite space, clear of the grid line and walls on row 0,
                // the margin columns 8 and 9 and the label row.
                let digits = n.to_string();
                let right = p.cell.x as u16 * CELL_COLS + 7;
                let row = p.cell.y as u16 * CELL_ROWS + 1;
                for (i, ch) in digits.chars().rev().enumerate() {
                    let at = (right - i as u16, row);
                    if !scene.under_lens(at) {
                        text.badge(buf, at, ch, ink, pink);
                    }
                }
            }
        }
        let size = scene.size();
        for h in &scene.helpers {
            if let Some((col, row)) = snark_badge_cell(sprite_pos(h.motion), false, size) {
                for (i, ch) in h.left.to_string().chars().rev().enumerate() {
                    if let Some(col) = col.checked_sub(i as u16)
                        && !scene.under_lens((col, row))
                    {
                        text.badge(buf, (col, row), ch, ink, pink);
                    }
                }
            }
        }
        for s in &scene.snarks {
            if let Some(ability) = s.extras.badge()
                && let Some(at) = snark_badge_cell(snark_pos(s.motion), s.crouching, size)
                && !scene.under_lens(at)
            {
                let bg = palette.color(sprites::snark_color(s.kind));
                let fg = palette.color(SNARK_BADGE_INK);
                text.badge(buf, at, badge_glyph(ability), fg, bg);
            }
        }
        if let Some(r) = scene.reviver
            && let Some(at) = snark_badge_cell(reviver_pos(r), false, size)
            && !scene.under_lens(at)
        {
            let (fg, bg) = (REVIVER_BADGE_INK, REVIVER_BADGE_BG);
            text.badge(buf, at, REVIVER_GLYPH, palette.color(fg), palette.color(bg));
        }
        // The badge of what the glass focuses, hung on its rim.
        if let Some(lens) = &scene.lens
            && let Some(tag) = &lens.tag
        {
            let len = tag.text.chars().count();
            let (cx, cy) = lens.tag_cell(scene.size(), len);
            let (fg, bg) = (palette.color(tag.ink), palette.color(tag.paper));
            for (i, ch) in tag.text.chars().enumerate() {
                text.badge(buf, (cx + i as u16, cy), ch, fg, bg);
            }
        }
    }
}

/// Text on the board: labels and badges, on the board's colour.
struct Text<'a> {
    area: Rect,
    /// The pixels as packed; with the sprites but not the Reviver; and
    /// with neither.
    fb: &'a Framebuffer,
    sprites: &'a Framebuffer,
    base: &'a Framebuffer,
    bg: Color,
}

impl Text<'_> {
    /// Writes `ch` at terminal cell `(cx, cy)` of the board, unless it
    /// falls outside the area or a sprite is passing over it: pixels win.
    /// Under the Reviver it swaps its colours, as the Reviver inverts the
    /// pixels round it.
    fn put(&self, buf: &mut Buffer, (cx, cy): (u16, u16), ch: char, fg: Color, modifier: Modifier) {
        if cx >= self.area.width || cy >= self.area.height {
            return;
        }
        let (ux, uy) = (cx as usize, cy as usize);
        if self.sprites.cell(ux, uy, 0) != self.base.cell(ux, uy, 0) {
            return;
        }
        let (fg, bg) = if self.fb.cell(ux, uy, 0) != self.sprites.cell(ux, uy, 0) {
            (self.bg, fg)
        } else {
            (fg, self.bg)
        };
        if let Some(cell) = buf.cell_mut((self.area.x + cx, self.area.y + cy)) {
            cell.set_char(ch);
            cell.fg = fg;
            cell.bg = bg;
            cell.modifier = modifier;
        }
    }

    /// A marker on the board: `ch` in `fg` on `bg` at board cell
    /// `(cx, cy)`, unless it falls outside the area or a sprite is
    /// passing over it, as a label would.
    fn mark(&self, buf: &mut Buffer, (cx, cy): (u16, u16), ch: char, fg: Color, bg: Color) {
        if cx >= self.area.width || cy >= self.area.height {
            return;
        }
        let (ux, uy) = (cx as usize, cy as usize);
        if self.sprites.cell(ux, uy, 0) != self.base.cell(ux, uy, 0) {
            return;
        }
        self.badge(buf, (cx, cy), ch, fg, bg);
    }

    /// A sprite's badge: `ch` in `fg` on `bg` at board cell `(cx, cy)`,
    /// over whatever is there, if it falls inside the area.
    fn badge(&self, buf: &mut Buffer, (cx, cy): (u16, u16), ch: char, fg: Color, bg: Color) {
        if cx >= self.area.width || cy >= self.area.height {
            return;
        }
        if let Some(cell) = buf.cell_mut((self.area.x + cx, self.area.y + cy)) {
            cell.set_char(ch);
            cell.fg = fg;
            cell.bg = bg;
            cell.modifier = Modifier::BOLD;
        }
    }
}

/// A label's characters and their columns inside a grid cell: centred
/// in columns 1..CELL_COLS, keeping column 0 (the grid line) clear.
pub fn label_columns(label: &str) -> impl Iterator<Item = (u16, char)> + '_ {
    let room = CELL_COLS - 1;
    let len = label.chars().count().min(room as usize) as u16;
    let start = 1 + (room - len) / 2;
    label
        .chars()
        .take(room as usize)
        .enumerate()
        .map(move |(i, ch)| (start + i as u16, ch))
}

/// A label's columns as [`label_columns`] places them, moved `shift`
/// columns sideways if it still clears the grid line on its left and the
/// next cell on its right; else where they were.
fn shifted(label: &str, shift: i32) -> impl Iterator<Item = (u16, char)> + '_ {
    let cols: Vec<(u16, char)> = label_columns(label).collect();
    let fits = cols.iter().all(|(c, _)| {
        let to = i32::from(*c) + shift;
        (1..i32::from(CELL_COLS)).contains(&to)
    });
    let shift = if fits { shift } else { 0 };
    cols.into_iter()
        .map(move |(c, ch)| ((i32::from(c) + shift) as u16, ch))
}

/// Snark badges, the crouch and the Reviver on the board.
#[cfg(test)]
mod abilities;

/// Gates and Peek marks: drawn here, and their tests.
mod gates;
/// The Meet the Snarks screen's magnifying glass.
pub mod lens;
pub use gates::gate_mark_cell;
use gates::{draw_gate, draw_peek};
pub use lens::{Lens, LensTag};

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::game::SnarkKind;
    use crate::gfx::palette::{ColorDepth, Theme};
    use ratatui::style::Color;

    fn at(x: i32, y: i32) -> Motion {
        let p = Pos { x, y };
        Motion {
            from: p,
            to: p,
            progress: 1.0,
        }
    }

    /// A 6×5 board with a few labels, the Nommer, every Snark kind and
    /// warnings on all four edges.
    pub(crate) fn sample_scene() -> Scene {
        let mut s = Scene::new(6, 5);
        let labels = ["21", "7+5", "36÷3", "56", "13", "100÷25", "8", "9×12", "1"];
        for (i, l) in labels.iter().enumerate() {
            s.set_label(i as i32 % 6, i as i32 / 6, Some(l));
        }
        s.set_label(4, 3, Some("123456789"));
        s.nommer = at(1, 1);
        s.snarks = vec![
            SnarkView::plain(SnarkKind::Drifter, at(3, 2), 0),
            SnarkView::plain(SnarkKind::Hopper, at(5, 2), 1),
            SnarkView::plain(SnarkKind::Stalker, at(0, 3), 0),
            SnarkView::plain(
                SnarkKind::Scrambler,
                Motion {
                    from: Pos { x: 2, y: 3 },
                    to: Pos { x: 2, y: 4 },
                    progress: 0.5,
                },
                1,
            ),
        ];
        s.warnings = vec![
            Warning {
                cell: Pos { x: 0, y: 4 },
                edge: Dir::Left,
                kind: SnarkKind::Drifter,
                remaining: 1.0,
            },
            Warning {
                cell: Pos { x: 5, y: 0 },
                edge: Dir::Right,
                kind: SnarkKind::Hopper,
                remaining: 1.0,
            },
            Warning {
                cell: Pos { x: 3, y: 0 },
                edge: Dir::Up,
                kind: SnarkKind::Stalker,
                remaining: 1.0,
            },
            Warning {
                cell: Pos { x: 5, y: 4 },
                edge: Dir::Down,
                kind: SnarkKind::Scrambler,
                remaining: 1.0,
            },
        ];
        s
    }

    fn render(scene: &Scene) -> Buffer {
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let (w, h) = scene.size();
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        SceneWidget {
            scene,
            palette: &palette,
            smooth: true,
        }
        .render(area, &mut buf);
        buf
    }

    fn row_text(buf: &Buffer, y: u16, x0: u16, x1: u16) -> String {
        (x0..x1).map(|x| buf[(x, y)].symbol()).collect()
    }

    #[test]
    fn labels_sit_centred_in_each_cells_bottom_row() {
        let buf = render(&sample_scene());
        // Cell (0,0) "21": columns 1..10, row 3.
        assert_eq!(row_text(&buf, 3, 1, 10), "   21    ");
        // Cell (2,0) "36÷3": x 20..30.
        assert_eq!(row_text(&buf, 3, 21, 30), "  36÷3   ");
        // Cell (1,1) "9×12" at row 7, under the resting Nommer.
        assert_eq!(row_text(&buf, 7, 11, 20), "  9×12   ");
        // A nine-column label fills columns 1..=9.
        assert_eq!(row_text(&buf, 15, 41, 50), "123456789");
        let c = &buf[(4, 3)];
        assert_eq!(c.symbol(), "2");
        assert_eq!(c.fg, Color::Rgb(255, 255, 255));
        assert_eq!(
            c.bg,
            Palette::new(ColorDepth::TrueColor, Theme::Color).color(BOARD)
        );
    }

    #[test]
    fn from_game_takes_the_scheme_from_the_level() {
        use crate::game::{GameConfig, Mode};
        for level in 1..=8 {
            let game = Game::new(GameConfig {
                mode: Mode::Equals,
                start_level: level,
                seed: 7,
                grid_w: 6,
                grid_h: 5,
                tuning: nomnum_tuning::Tuning::default(),
                hints: false,
                difficulty: crate::game::Challenge::Normal,
            });
            let scene = Scene::from_game(&game, 0.0);
            assert_eq!(scene.scheme, scheme::for_level(level), "level {level}");
        }
        assert_eq!(scheme::for_level(1), 0, "level 1 is the deep blue");
    }

    /// The scene carries the game's walls: none on level 1, the board's
    /// own on a level with walls.
    #[test]
    fn from_game_takes_the_walls() {
        use crate::game::{GameConfig, Mode};
        let scene = |level| {
            let game = Game::new(GameConfig {
                mode: Mode::Multiples,
                start_level: level,
                seed: 7,
                grid_w: 6,
                grid_h: 5,
                tuning: nomnum_tuning::Tuning {
                    // Gates add a pocket's walls; this is the density's.
                    gates: nomnum_tuning::Gates {
                        from_level: 99,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                hints: false,
                difficulty: crate::game::Challenge::Normal,
            });
            (Scene::from_game(&game, 0.0).walls, game.walls())
        };
        assert_eq!(scene(1), (vec![], vec![]));
        let (drawn, walls) = scene(4);
        assert_eq!(walls.len(), 6);
        assert_eq!(drawn, walls);
    }

    /// A scheme changes the board's colours and nothing else: every glyph
    /// stays, and so does every colour that is not the board's.
    #[test]
    fn a_scheme_recolours_only_the_board() {
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let mut scene = sample_scene();
        scene.set_mark(0, 0, Some(Mark::Guess));
        scene.set_mark(1, 0, Some(Mark::Proven));
        scene.walls = vec![
            (Pos { x: 3, y: 3 }, Dir::Right),
            (Pos { x: 1, y: 2 }, Dir::Down),
        ];
        let before = render(&scene);
        let mut changed = 0;
        for k in 1..scheme::SCHEMES.len() as u8 {
            scene.scheme = k;
            let after = render(&scene);
            let themed = palette.with_scheme(k);
            let recolour = |c: Color| {
                [BOARD, GRID_LINE, GHOST, WALL]
                    .into_iter()
                    .find(|&r| palette.color(r) == c)
                    .map_or(c, |r| themed.color(r))
            };
            for (a, b) in before.content.iter().zip(&after.content) {
                assert_eq!((a.symbol(), a.modifier), (b.symbol(), b.modifier));
                assert_eq!((recolour(a.fg), recolour(a.bg)), (b.fg, b.bg));
                changed += usize::from(a.bg != b.bg);
            }
        }
        assert!(changed > 0);
    }

    /// A wall between two cells side by side fills the grid-line column
    /// of the row it stands in with solid wall colour, joining the
    /// crossings at both ends; one between two cells one above the other
    /// lies on the top of the lower cell. Labels beside a wall keep every
    /// character, and nothing else on the board changes.
    #[test]
    fn walls_draw_as_thick_bright_grid_lines() {
        let mut s = Scene::new(3, 2);
        s.nommer = at(-5, -5);
        s.set_label(0, 0, Some("123456789"));
        s.set_label(1, 0, Some("987654321"));
        let plain = s.draw();
        s.walls = vec![
            (Pos { x: 0, y: 0 }, Dir::Right),
            (Pos { x: 2, y: 0 }, Dir::Down),
        ];
        let fb = s.draw();
        // The wall right of (0, 0): pixel columns 20 and 21, rows 0..=13.
        for y in 0..CELL_PX_H + WALL_PX {
            for x in [CELL_PX_W, CELL_PX_W + 1] {
                assert_eq!(fb.get(x, y), Some(WALL), "({x}, {y})");
            }
        }
        // The wall below (2, 0): rows 12 and 13, from column 40 to the
        // board's right edge.
        for x in 2 * CELL_PX_W..3 * CELL_PX_W {
            for y in [CELL_PX_H, CELL_PX_H + 1] {
                assert_eq!(fb.get(x, y), Some(WALL), "({x}, {y})");
            }
        }
        // Every other pixel is as it was.
        let walled = |x: i32, y: i32| {
            (x == CELL_PX_W || x == CELL_PX_W + 1) && y < CELL_PX_H + WALL_PX
                || x >= 2 * CELL_PX_W && (y == CELL_PX_H || y == CELL_PX_H + 1)
        };
        for y in 0..fb.height() as i32 {
            for x in 0..fb.width() as i32 {
                if !walled(x, y) {
                    assert_eq!(fb.get(x, y), plain.get(x, y), "({x}, {y})");
                }
            }
        }

        let buf = render(&s);
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        // Terminal column 10, rows 0..=3, is solid wall.
        for y in 0..CELL_ROWS {
            let c = &buf[(CELL_COLS, y)];
            let solid = (c.symbol() == "█" && c.fg == palette.color(WALL))
                || (c.symbol() == " " && c.bg == palette.color(WALL));
            assert!(solid, "row {y}: {c:?}");
        }
        // Both labels keep every character either side of it.
        assert_eq!(row_text(&buf, 3, 1, 10), "123456789");
        assert_eq!(row_text(&buf, 3, 11, 20), "987654321");
    }

    #[test]
    fn eaten_cells_have_no_label() {
        let buf = render(&sample_scene());
        // Cell (3,1) was never given a label: its bottom row is board.
        assert_eq!(row_text(&buf, 7, 31, 40), "         ");
    }

    /// A ghost draws its label centred like a live one, plain, in the
    /// ghost colour on the board; a live label in the same scene stays
    /// white, and a sprite passing over it wins.
    #[test]
    fn ghosts_draw_their_label_in_the_ghost_colour() {
        let mut s = Scene::new(3, 1);
        s.nommer = at(-5, -5);
        s.set_label(2, 0, Some("13"));
        s.set_ghost(0, 0, Some("21"));
        s.set_ghost(1, 0, Some("9"));
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let buf = render(&s);
        // "21" in cell 0 at columns 4-5, "9" in cell 1 at 15, "13" in
        // cell 2 at 24-25, as for live labels.
        assert_eq!(row_text(&buf, 3, 1, 10), "   21    ");
        for x in [4, 5, 15] {
            let c = &buf[(x, 3)];
            assert_eq!(c.fg, palette.color(GHOST), "col {x}");
            assert_eq!(c.bg, palette.color(BOARD), "col {x}");
            assert_eq!(c.modifier, Modifier::empty());
        }
        assert_eq!(buf[(24, 3)].fg, palette.color(LABEL));

        // A resting Nommer's sprite hides ghost characters like labels.
        s.nommer = at(0, 0);
        s.time = 0.5;
        s.legs = Some(0);
        let covered = render(&s);
        assert_ne!(row_text(&covered, 3, 1, 10), "   21    ");
    }

    #[test]
    fn a_sprite_crossing_a_label_row_hides_those_characters() {
        let mut s = Scene::new(6, 5);
        s.set_label(2, 0, Some("123456789"));
        // The Nommer half way from (2,0) down to (2,1) covers the label row.
        s.nommer = Motion {
            from: Pos { x: 2, y: 0 },
            to: Pos { x: 2, y: 1 },
            progress: 0.5,
        };
        let buf = render(&s);
        let text = row_text(&buf, 3, 21, 30);
        // The sprite spans pixel columns 44..56 = terminal columns 22..28.
        assert!(text.starts_with('1'), "{text}");
        assert!(text.ends_with('9'), "{text}");
        assert!(
            !text.contains('5'),
            "label under the sprite should be hidden: {text}"
        );
    }

    /// A label about to hatch shakes a column left, back, right and back,
    /// in the hatching colour while it is off centre; a label with no room
    /// to shift only flashes; a label that is not hatching never moves.
    #[test]
    fn a_hatching_label_wobbles_and_flashes() {
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let (white, yellow) = (palette.color(LABEL), palette.color(LABEL_HATCHING));
        let mut s = Scene::new(6, 5);
        s.nommer = at(5, 4);
        s.set_label(0, 0, Some("21"));
        s.set_label(1, 0, Some("21"));
        s.set_label(2, 0, Some("123456789"));
        s.set_wobble(0, 0, true);
        s.set_wobble(2, 0, true);
        let beat = 1.0 / (WOBBLE_HZ * 4.0);
        let frames = [
            ("  21     ", yellow),
            ("   21    ", white),
            ("    21   ", yellow),
            ("   21    ", white),
        ];
        for (i, (want, fg)) in frames.into_iter().enumerate() {
            s.time = (i as f32 + 0.5) * beat;
            let buf = render(&s);
            assert_eq!(row_text(&buf, 3, 1, 10), want, "beat {i}");
            let two = (1..10).find(|x| buf[(*x, 3)].symbol() == "2").unwrap();
            assert_eq!(buf[(two, 3)].fg, fg, "beat {i}");
            // Its neighbour, not hatching, stays put and white.
            assert_eq!(row_text(&buf, 3, 11, 20), "   21    ", "beat {i}");
            assert_eq!(buf[(14, 3)].fg, white, "beat {i}");
            // Nine columns have no room to shake, but flash.
            assert_eq!(row_text(&buf, 3, 21, 30), "123456789", "beat {i}");
            assert_eq!(buf[(21, 3)].fg, fg, "beat {i}");
            // Nothing spills onto the grid line columns.
            for x in [0, 10, 20, 30] {
                let c = buf[(x, 3)].symbol().chars().next().unwrap();
                assert!(!c.is_ascii_digit(), "beat {i}: {c:?} at column {x}");
            }
        }
    }

    /// On every colour depth and theme the flash shows: the flashed label
    /// differs from the resting one in colour or in style, even where the
    /// palette gives the hatching colour and the label the same ink (the
    /// 16-colour green screen), and a label that cannot shake depends on
    /// that alone.
    #[test]
    fn the_flash_shows_on_every_depth_and_theme() {
        let mut s = Scene::new(6, 5);
        s.nommer = at(5, 4);
        s.set_label(2, 0, Some("123456789"));
        s.set_wobble(2, 0, true);
        let beat = 1.0 / (WOBBLE_HZ * 4.0);
        for depth in [
            ColorDepth::TrueColor,
            ColorDepth::Ansi256,
            ColorDepth::Ansi16,
        ] {
            for theme in [Theme::Color, Theme::Green] {
                let palette = Palette::new(depth, theme);
                let (w, h) = s.size();
                let area = Rect::new(0, 0, w, h);
                let mut cell = |beat_no: f32| {
                    s.time = (beat_no + 0.5) * beat;
                    let mut buf = Buffer::empty(area);
                    SceneWidget {
                        scene: &s,
                        palette: &palette,
                        smooth: true,
                    }
                    .render(area, &mut buf);
                    let c = &buf[(21, 3)];
                    assert_eq!(c.symbol(), "1");
                    (c.fg, c.bg, c.modifier)
                };
                let (resting, flashed) = (cell(1.0), cell(0.0));
                assert_ne!(resting, flashed, "{depth:?} {theme:?}");
            }
        }
    }

    /// A scene takes the wobble from the game: on Extra hard, a wrong
    /// number close to hatching.
    #[test]
    fn from_game_takes_the_wobble() {
        use crate::game::{Action, Challenge, GameConfig, Mode, Phase};
        let mut game = Game::new(GameConfig {
            mode: Mode::Multiples,
            start_level: 1,
            seed: 4,
            grid_w: 6,
            grid_h: 5,
            tuning: nomnum_tuning::Tuning::default(),
            hints: false,
            difficulty: Challenge::ExtraHard,
        });
        game.carry_on();
        let wrong = (0..6)
            .flat_map(|x| (0..5).map(move |y| Pos { x, y }))
            .find(|p| game.cell(*p).is_some_and(|c| !c.correct))
            .unwrap();
        // Level 1 has no walls: walk there straight, eat it wrong, walk
        // off and wait it out.
        let walk = |game: &mut Game, to: Pos| {
            while game.nommer().to != to {
                let here = game.nommer().to;
                let dir = match (to.x.cmp(&here.x), to.y.cmp(&here.y)) {
                    (std::cmp::Ordering::Less, _) => Dir::Left,
                    (std::cmp::Ordering::Greater, _) => Dir::Right,
                    (_, std::cmp::Ordering::Less) => Dir::Up,
                    _ => Dir::Down,
                };
                game.handle(Action::Move(dir));
                game.tick(std::time::Duration::from_millis(200));
            }
        };
        assert!(!Scene::from_game(&game, 0.0).wobbling(wrong.x, wrong.y));
        walk(&mut game, wrong);
        game.handle(Action::Eat);
        game.carry_on();
        assert_eq!(game.phase(), &Phase::Playing);
        let off = if wrong.x > 0 {
            Pos {
                x: wrong.x - 1,
                ..wrong
            }
        } else {
            Pos { x: 1, ..wrong }
        };
        walk(&mut game, off);
        let mut seen = false;
        for _ in 0..60 * 12 {
            if game.wobbling(wrong) {
                seen = true;
                assert!(Scene::from_game(&game, 0.0).wobbling(wrong.x, wrong.y));
                break;
            }
            assert!(!Scene::from_game(&game, 0.0).wobbling(wrong.x, wrong.y));
            game.tick(std::time::Duration::from_nanos(16_666_667));
        }
        assert!(seen, "it never wobbled");
    }

    #[test]
    fn resting_nommer_is_packed_into_sprite_space() {
        let buf = render(&sample_scene());
        // The Nommer rests in cell (1,1): terminal columns 12..18, rows 4..7.
        let green = Palette::new(ColorDepth::TrueColor, Theme::Color).color(idx::GREEN);
        let has_green =
            (12..18).any(|x| (4..7).any(|y| buf[(x, y)].fg == green || buf[(x, y)].bg == green));
        assert!(has_green);
    }

    #[test]
    fn sprite_pos_interpolates_and_snaps_x_to_even() {
        let m = Motion {
            from: Pos { x: 0, y: 0 },
            to: Pos { x: 1, y: 0 },
            progress: 0.5,
        };
        assert_eq!(sprite_pos(m), (14, 1));
        let m = Motion {
            from: Pos { x: -1, y: 2 },
            to: Pos { x: 0, y: 2 },
            progress: 0.0,
        };
        assert_eq!(sprite_pos(m), (-16, 25));
        assert_eq!(sprite_pos(at(2, 3)), (44, 37));
    }

    fn leap(from: (i32, i32), to: (i32, i32), progress: f32) -> Motion {
        Motion {
            from: Pos {
                x: from.0,
                y: from.1,
            },
            to: Pos { x: to.0, y: to.1 },
            progress,
        }
    }

    #[test]
    fn a_leap_arcs_over_and_lands_early() {
        let rest = |x, y| sprite_pos(at(x, y));
        // Left to right: up over the middle cell, landed by LEAP_SHARE.
        assert_eq!(snark_pos(leap((1, 1), (3, 1), 0.0)), rest(1, 1));
        let (mx, my) = rest(2, 1);
        let mid = snark_pos(leap((1, 1), (3, 1), LEAP_SHARE / 2.0));
        assert_eq!(mid, (mx, my - LEAP_RISE as i32));
        assert_eq!(snark_pos(leap((1, 1), (3, 1), LEAP_SHARE)), rest(3, 1));
        assert_eq!(snark_pos(leap((1, 1), (3, 1), 0.9)), rest(3, 1));
        // Right to left arcs up too.
        assert!(snark_pos(leap((3, 1), (1, 1), LEAP_SHARE / 2.0)).1 < my);
        // Up curves left, down curves right.
        let (cx, _) = rest(1, 2);
        assert!(snark_pos(leap((1, 3), (1, 1), LEAP_SHARE / 2.0)).0 < cx);
        assert!(snark_pos(leap((1, 1), (1, 3), LEAP_SHARE / 2.0)).0 > cx);
    }

    #[test]
    fn a_landed_leap_rests_while_a_step_rests_only_at_its_end() {
        assert!(!snark_at_rest(leap((1, 1), (3, 1), LEAP_SHARE / 2.0)));
        assert!(snark_at_rest(leap((1, 1), (3, 1), LEAP_SHARE)));
        assert!(snark_at_rest(leap((1, 3), (1, 1), 0.9)));
        assert!(!snark_at_rest(leap((1, 1), (2, 1), 0.9)));
        assert!(snark_at_rest(leap((1, 1), (2, 1), 1.0)));
        assert!(snark_at_rest(at(2, 2)));
    }

    #[test]
    fn an_ordinary_snark_step_slides_as_any_sprite() {
        for m in [
            leap((1, 1), (2, 1), 0.4),
            leap((-1, 2), (0, 2), 0.7),
            at(2, 2),
        ] {
            assert_eq!(snark_pos(m), sprite_pos(m));
        }
    }

    #[test]
    fn off_board_sprites_clip_without_panicking() {
        let mut s = Scene::new(6, 5);
        s.nommer = at(-3, 9);
        s.snarks = vec![SnarkView::plain(
            SnarkKind::Drifter,
            Motion {
                from: Pos { x: 6, y: 0 },
                to: Pos { x: 5, y: 0 },
                progress: 0.3,
            },
            0,
        )];
        let buf = render(&s);
        assert_eq!(buf.area.width, 60);
    }

    #[test]
    fn warnings_flash() {
        let mut s = sample_scene();
        s.snarks.clear();
        s.time = 0.0;
        let on = s.draw();
        s.time = 0.13;
        let off = s.draw();
        // Left-edge marker in cell (0,4): pixel (0, 49).
        assert_eq!(on.get(0, 49), Some(idx::RED));
        assert_eq!(off.get(0, 49), Some(BOARD));
        // Bottom-edge marker stays above the label row.
        assert_eq!(on.get(110, 56), Some(idx::AQUA));
        assert_eq!(on.get(110, 57), Some(BOARD));
    }

    #[test]
    fn rendering_into_a_smaller_area_clips() {
        let s = sample_scene();
        let palette = Palette::new(ColorDepth::Ansi256, Theme::Green);
        let mut buf = Buffer::empty(Rect::new(0, 0, 30, 10));
        SceneWidget {
            scene: &s,
            palette: &palette,
            smooth: true,
        }
        .render(Rect::new(5, 2, 60, 20), &mut buf);
        assert_eq!(buf[(0, 0)], ratatui::buffer::Cell::EMPTY);
    }

    /// Every cell drawn with a smooth mosaic, and its glyph.
    fn mosaics(buf: &Buffer) -> Vec<((u16, u16), char)> {
        let mut v = Vec::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                let ch = buf[(x, y)].symbol().chars().next().unwrap_or(' ');
                if crate::gfx::mosaic::Mosaic::of(ch).is_some() {
                    v.push(((x, y), ch));
                }
            }
        }
        v
    }

    #[test]
    fn marked_edges_smooth_at_rest_and_not_mid_move() {
        let mut s = Scene::new(3, 1);
        s.time = 0.5; // idle frame
        s.nommer = at(1, 0);
        // The Nommer rests at pixel (24, 1): its rounded corners fall in
        // terminal columns 12 and 17, rows 1 and 2.
        assert_eq!(
            mosaics(&render(&s)),
            [
                ((12, 1), '\u{1FB41}'), // a small cut off the top-left
                ((17, 1), '\u{1FB4C}'), // and off the top-right
                ((12, 2), '\u{1FB55}'), // 45° below-left
                ((17, 2), '\u{1FB60}'), // 45° below-right
            ]
        );
        // Almost there: the sprite's pixels are where they are at rest,
        // but it is still moving, so it draws plain sextants.
        s.nommer = Motion {
            from: Pos { x: 0, y: 0 },
            to: Pos { x: 1, y: 0 },
            progress: 0.999,
        };
        assert_eq!(sprite_pos(s.nommer), sprite_pos(at(1, 0)));
        assert_eq!(mosaics(&render(&s)), []);
        s.nommer.progress = 0.5;
        assert_eq!(mosaics(&render(&s)), []);
    }

    /// The black pixels inside the Nommer's eye whites, in sprite
    /// coordinates, when it rests in cell (0, 0).
    fn pupils(fb: &Framebuffer) -> Vec<(i32, i32)> {
        let (ox, oy) = SPRITE_REST;
        let mut v = Vec::new();
        for &(ex, ey, ew, eh) in sprites::NOMMER_EYES[0] {
            for y in ey as i32..(ey + eh) as i32 {
                for x in ex as i32..(ex + ew) as i32 {
                    match fb.get(ox + x, oy + y) {
                        Some(idx::BLACK) => v.push((x, y)),
                        Some(idx::WHITE) => {}
                        other => panic!("eye pixel ({x}, {y}) is {other:?}"),
                    }
                }
            }
        }
        v
    }

    fn in_an_eye(fb_x: i32, fb_y: i32) -> bool {
        let (x, y) = (fb_x - SPRITE_REST.0, fb_y - SPRITE_REST.1);
        sprites::NOMMER_EYES[0].iter().any(|&(ex, ey, ew, eh)| {
            (ex as i32..(ex + ew) as i32).contains(&x) && (ey as i32..(ey + eh) as i32).contains(&y)
        })
    }

    /// Each gaze moves the pupils to the expected pixels, inside eye
    /// whites that stay put; everything else, smoothing marks included,
    /// draws as it does looking ahead.
    #[test]
    fn gaze_moves_only_the_pupils() {
        let cases = [
            (None, vec![(3, 3), (3, 4), (8, 3), (8, 4)]),
            (Some(Dir::Up), vec![(3, 2), (3, 3), (8, 2), (8, 3)]),
            (Some(Dir::Down), vec![(3, 4), (8, 4)]),
            (Some(Dir::Left), vec![(2, 3), (2, 4), (8, 3), (8, 4)]),
            (Some(Dir::Right), vec![(3, 3), (3, 4), (9, 3), (9, 4)]),
        ];
        let mut s = Scene::new(1, 1);
        s.time = 0.5; // idle frame
        let ahead = s.draw();
        let ahead_mosaics = mosaics(&render(&s));
        for (gaze, want) in cases {
            s.gaze = gaze;
            let fb = s.draw();
            assert_eq!(pupils(&fb), want, "{gaze:?}");
            for y in 0..fb.height() as i32 {
                for x in 0..fb.width() as i32 {
                    assert_eq!(
                        fb.hint(x, y),
                        ahead.hint(x, y),
                        "{gaze:?} mark at ({x}, {y})"
                    );
                    if !in_an_eye(x, y) {
                        assert_eq!(fb.get(x, y), ahead.get(x, y), "{gaze:?} at ({x}, {y})");
                    }
                }
            }
            assert_eq!(mosaics(&render(&s)), ahead_mosaics, "{gaze:?}");
        }
    }

    /// The gaze shows only at rest, and frames without pupils (the blink,
    /// the wide chomp) draw the same whatever it is; the half chomp moves
    /// its pupils like the idle face.
    #[test]
    fn gaze_shows_at_rest_on_frames_with_pupils() {
        let mut s = Scene::new(2, 1);
        s.nommer = Motion {
            from: Pos { x: 0, y: 0 },
            to: Pos { x: 1, y: 0 },
            progress: 0.5,
        };
        s.time = 0.5;
        let ahead = s.draw();
        s.gaze = Some(Dir::Left);
        assert_eq!(s.draw(), ahead, "moving: eyes ahead");

        let mut s = Scene::new(1, 1);
        for (t, chomp, moves) in [(0.05, false, false), (0.0, true, false), (0.1, true, true)] {
            (s.time, s.chomping, s.gaze) = (t, chomp, None);
            let ahead = s.draw();
            s.gaze = Some(Dir::Up);
            assert_eq!(s.draw() != ahead, moves, "t={t} chomp={chomp}");
        }
    }

    /// The pixels of the X in grid cell (gx, 0).
    fn x_pixels(gx: i32) -> Vec<(i32, i32)> {
        let (x, y) = (gx * CELL_PX_W + MARK_AT.0, MARK_AT.1);
        (0..MARK_SIZE)
            .flat_map(|i| [(x + i, y + i), (x + MARK_SIZE - 1 - i, y + i)])
            .collect()
    }

    /// A guess draws a muted X and a proven mark a red one, each in its
    /// cell's sprite space, with the label dimmed; an unmarked cell keeps
    /// a white label and no X. Smoothing leaves the X alone, and the
    /// Nommer draws over it.
    #[test]
    fn marks_draw_an_x_and_dim_the_label() {
        let mut s = Scene::new(3, 1);
        s.nommer = at(-5, -5);
        for (x, label) in ["21", "9", "13"].iter().enumerate() {
            s.set_label(x as i32, 0, Some(label));
        }
        s.set_mark(0, 0, Some(Mark::Guess));
        s.set_mark(1, 0, Some(Mark::Proven));
        let fb = s.draw();
        for (gx, colour) in [(0, MARK_GUESS), (1, MARK_PROVEN)] {
            let x = x_pixels(gx);
            assert_eq!(x.len(), 10);
            for &(px, py) in &x {
                assert_eq!(fb.get(px, py), Some(colour), "cell {gx} ({px}, {py})");
            }
            // The rest of the X's box stays board, and so does the cell
            // left unmarked.
            let (ox, oy) = (gx * CELL_PX_W + MARK_AT.0, MARK_AT.1);
            for py in oy..oy + MARK_SIZE {
                for px in ox..ox + MARK_SIZE {
                    if !x.contains(&(px, py)) {
                        assert_eq!(fb.get(px, py), Some(BOARD), "({px}, {py})");
                    }
                }
            }
        }
        for (px, py) in x_pixels(2) {
            assert_eq!(fb.get(px, py), Some(BOARD));
        }

        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        for smooth in [false, true] {
            let (w, h) = s.size();
            let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
            SceneWidget {
                scene: &s,
                palette: &palette,
                smooth,
            }
            .render(buf.area, &mut buf);
            assert_eq!(mosaics(&buf), [], "smooth={smooth}");
            let label = |x| &buf[(x, 3)];
            // "21" in cell 0 at columns 4–5, "9" in cell 1 at 15, "13" in
            // cell 2 at 24–25.
            assert_eq!((label(4).symbol(), label(15).symbol()), ("2", "9"));
            for x in [4, 5, 15] {
                assert_eq!(label(x).fg, palette.color(LABEL_MARKED), "col {x}");
                assert_eq!(label(x).modifier, Modifier::empty());
            }
            assert_eq!(label(24).fg, palette.color(LABEL));
            assert_eq!(label(24).modifier, Modifier::BOLD);
        }

        // The Nommer resting on a crossed-out cell covers the X.
        s.nommer = at(0, 0);
        s.time = 0.5;
        let fb = s.draw();
        let centre = (MARK_AT.0 + MARK_SIZE / 2, MARK_AT.1 + MARK_SIZE / 2);
        assert_eq!(fb.get(centre.0, centre.1), Some(sprites::NOMMER_COLOR));
    }

    /// Legs hang one terminal row below the face, over the label, which
    /// they hide where they cover it. While they are out the Nommer is not
    /// at rest: no smoothing, no gaze. Tucked, the cell draws as before.
    #[test]
    fn legs_hang_below_the_face() {
        let mut s = Scene::new(1, 1);
        s.set_label(0, 0, Some("13"));
        (s.time, s.gaze) = (0.5, Some(Dir::Left));
        let tucked = s.draw();
        let (x0, y0) = SPRITE_REST;
        let leg_row = y0 + sprites::SPRITE_H as i32;
        for frame in 0..2u8 {
            s.legs = Some(frame);
            let fb = s.draw();
            let legs = sprites::nommer_legs(frame);
            for ly in 0..sprites::LEGS_H {
                for lx in 0..legs.w {
                    let (x, y) = (x0 + lx as i32, leg_row + ly as i32);
                    let want = match legs.px[ly * legs.w + lx] {
                        sprites::TRANSPARENT => BOARD,
                        c => c,
                    };
                    assert_eq!(fb.get(x, y), Some(want), "frame {frame} ({x}, {y})");
                }
            }
            // The legs fill the label row, the cell's last terminal row.
            assert_eq!(leg_row + sprites::LEGS_H as i32, CELL_PX_H);
            // The face looks ahead with its legs out.
            s.gaze = None;
            let ahead = s.draw();
            s.gaze = Some(Dir::Left);
            assert_eq!(s.draw(), ahead, "frame {frame}: no gaze while walking");
            let buf = render(&s);
            assert_eq!(mosaics(&buf), [], "frame {frame}: no smoothing");
            // Mid-stride the "13" shows between the feet; passing, the feet
            // stand on both its columns and hide it.
            let shown = row_text(&buf, 3, 0, 10).contains("13");
            assert_eq!(shown, frame == 0, "frame {frame}");
        }
        s.legs = None;
        assert_eq!(s.draw(), tucked);
        let buf = render(&s);
        assert_eq!(row_text(&buf, 3, 4, 6), "13");
        assert_eq!(mosaics(&buf).len(), 4, "smooth again at rest");
    }

    /// Eyes, mouths and feet are never smoothed: at rest, every smoothed
    /// cell of every sprite frame lies between its body and the board.
    #[test]
    fn only_body_edges_are_smoothed() {
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let board = palette.color(BOARD);
        let mut scenes = Vec::new();
        for (t, chomp) in [(0.5, false), (0.05, false), (0.1, true), (0.0, true)] {
            let mut s = Scene::new(1, 1);
            (s.time, s.chomping) = (t, chomp);
            scenes.push((palette.color(sprites::NOMMER_COLOR), s));
        }
        for kind in sprites::SNARK_KINDS {
            for frame in 0..2 {
                let mut s = Scene::new(1, 1);
                s.nommer = at(-5, -5);
                s.snarks.push(SnarkView::plain(kind, at(0, 0), frame));
                scenes.push((palette.color(sprites::snark_color(kind)), s));
            }
        }
        let mut smoothed = 0;
        for (body, s) in &scenes {
            let buf = render(s);
            for ((x, y), ch) in mosaics(&buf) {
                let c = &buf[(x, y)];
                assert_eq!((c.fg, c.bg), (*body, board), "{ch:?} at ({x}, {y})");
                smoothed += 1;
            }
        }
        // The Nommer's four frames and the Hopper's two have marks.
        assert!(smoothed >= 4 * 4 + 2 * 2, "only {smoothed} smoothed cells");
    }
}

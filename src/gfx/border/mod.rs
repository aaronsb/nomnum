//! Decorative borders round the board, when the terminal has room.
//!
//! A border is a ring of art round the Normal board, a gap away from it:
//! [`GAP_ROWS`] and [`GAP_COLS`] of plain screen, then a strip
//! [`STRIP_ROWS`] tall along the top and bottom and [`STRIP_COLS`] wide
//! down the sides, which look about as thick as each other since a cell
//! is twice as tall as it is wide. The board, the status and rule lines
//! above and the message and key lines below stay where the play screen
//! puts them; [`fits`] says when there is room (see the play layout).
//!
//! **Motifs.** Each level draws one of eight motifs ([`motifs`]), picked
//! by [`motif_for`] from the game seed and the level, apart from the
//! level's board scheme, whose colours it takes. A motif's art is made of
//! pieces: a top strip, a side strip, a corner and, if it likes, a
//! medallion for the middle of the top and bottom edges. The other edges
//! and corners are mirror images unless the motif draws its own (trees
//! stand up on every edge). A strip is a tile a few repeats long, laid
//! out from the middle of its edge toward the corners: mirrored about the
//! middle in a symmetric motif, so the two halves match, and continued
//! in one direction in the others. Where an edge ends partway through a
//! tile, a continuous motif (a vine, a pipe) is cut at the corner and a
//! motif of separate things (bats, trees) leaves the partial tile out.
//!
//! **Cells.** A piece is a grid of terminal cells, each either pixel art
//! (six sextant pixels, packed by the same two-colour packer as the board)
//! or a glyph: one vetted single-width character in its own colour, on
//! whatever the pixel art left under it (the screen's black, or a cell of
//! solid pixels). Only glyphs that every terminal draws one column wide
//! and never as an emoji are used; a test holds every motif to that.
//!
//! **Colours.** Art names its inks by role: the scheme's board colour,
//! its grid-line colour, and the two border inks of the palette
//! ([`idx::BORDER_LIGHT`], [`idx::BORDER_ACCENT`]), so a border always
//! matches its level's board at every colour depth. Transparent pixels
//! show the screen behind.
//!
//! **Smooth edges.** With the setting on, a motif that asks for it has
//! its art hinted for automatic smoothing, as the sextant test is: a
//! diagonal that continues across a cell gets a smooth mosaic. Its edges
//! are smoothed against a ground, the screen or one of its own inks (the
//! leading of stained glass); blocky motifs stay square.

pub mod motifs;

use std::sync::LazyLock;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier},
    widgets::Widget,
};

use super::framebuffer::Framebuffer;
use super::mosaic::{self, hint};
use super::packer::pack_cell;
use super::palette::{Palette, idx};
use super::{ROWS_ABOVE, ROWS_BELOW, SIDE_COLS};

/// Rows of the top and bottom strips, and columns of the side strips.
pub const STRIP_ROWS: u16 = 2;
pub const STRIP_COLS: u16 = 4;
/// Plain screen between the board and the border.
pub const GAP_ROWS: u16 = 1;
pub const GAP_COLS: u16 = 2;
/// The whole ring, gap and strip, on each side of the board.
pub const RING_ROWS: u16 = GAP_ROWS + STRIP_ROWS;
pub const RING_COLS: u16 = GAP_COLS + STRIP_COLS;
/// Columns a border needs on each side beyond what the play screen
/// already keeps there ([`SIDE_COLS`]): with them a 6×5 board gets a
/// border from 88 columns.
pub const SPARE_COLS: u16 = 4;

/// Whether a `board_w × board_h` board gets a border on an `area`: the
/// play screen's own room plus [`SPARE_COLS`] a side, and the ring's rows
/// above and below. A Normal board gets one from 88×30.
pub fn fits(area: Rect, board_w: u16, board_h: u16) -> bool {
    let cols = board_w + 2 * (SIDE_COLS + SPARE_COLS);
    let rows = board_h + ROWS_ABOVE + ROWS_BELOW + 2 * RING_ROWS;
    area.width >= cols && area.height >= rows
}

/// The border's outer rect for a board at `board`.
pub fn frame_around(board: Rect) -> Rect {
    Rect::new(
        board.x.saturating_sub(RING_COLS),
        board.y.saturating_sub(RING_ROWS),
        board.width + 2 * RING_COLS,
        board.height + 2 * RING_ROWS,
    )
}

/// A transparent pixel in a piece and in the border's framebuffer.
const CLEAR: u8 = idx::CLEAR;

/// One glyph cell: the character and its ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub ch: char,
    pub ink: u8,
}

/// A piece of a motif, parsed: `cols × rows` cells of pixels (palette
/// indices, [`CLEAR`] for none) and glyphs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub cols: usize,
    pub rows: usize,
    px: Vec<u8>,
    glyphs: Vec<Option<Glyph>>,
}

/// The palette index a pixel key stands for. `.` is transparent.
pub fn ink(key: char) -> Option<u8> {
    Some(match key {
        '.' => CLEAR,
        'd' => idx::DARK_BLUE,
        'm' => idx::MEDIUM_BLUE,
        'l' => idx::BORDER_LIGHT,
        'a' => idx::BORDER_ACCENT,
        'w' => idx::WHITE,
        _ => return None,
    })
}

/// Glyphs whose mirror image is another glyph.
const MIRROR_X: [(char, char); 8] = [
    ('┏', '┓'),
    ('┗', '┛'),
    ('┣', '┫'),
    ('╭', '╮'),
    ('╰', '╯'),
    ('☽', '☾'),
    ('╱', '╲'),
    ('❨', '❩'),
];
const FLIP_Y: [(char, char); 6] = [
    ('┏', '┗'),
    ('┓', '┛'),
    ('┳', '┻'),
    ('╭', '╰'),
    ('╮', '╯'),
    ('╱', '╲'),
];

fn swap(pairs: &[(char, char)], c: char) -> char {
    for &(a, b) in pairs {
        if c == a {
            return b;
        }
        if c == b {
            return a;
        }
    }
    c
}

impl Piece {
    /// Parse a piece's art. Panics on art that does not fit together: the
    /// motif tests parse every piece.
    pub fn parse(art: &motifs::Art, glyph_inks: &[(char, char)]) -> Piece {
        let rows_px = art.px.len();
        assert!(
            rows_px > 0 && rows_px.is_multiple_of(3),
            "{rows_px} pixel rows: not whole cells"
        );
        let w = art.px[0].chars().count();
        assert!(
            w > 0 && w.is_multiple_of(2),
            "{w} pixel columns: not whole cells"
        );
        let (cols, rows) = (w / 2, rows_px / 3);
        let mut px = Vec::with_capacity(w * rows_px);
        for row in art.px {
            assert_eq!(row.chars().count(), w, "ragged pixel row {row:?}");
            for k in row.chars() {
                px.push(ink(k).unwrap_or_else(|| panic!("unknown pixel key {k:?} in {row:?}")));
            }
        }
        let mut glyphs = vec![None; cols * rows];
        if !art.glyphs.is_empty() {
            assert_eq!(art.glyphs.len(), rows, "glyph rows in {:?}", art.glyphs);
            for (cy, row) in art.glyphs.iter().enumerate() {
                assert_eq!(row.chars().count(), cols, "glyph row {row:?}");
                for (cx, ch) in row.chars().enumerate() {
                    if ch == ' ' || ch == '.' {
                        continue;
                    }
                    let key = glyph_inks
                        .iter()
                        .find(|(g, _)| *g == ch)
                        .map(|&(_, k)| k)
                        .unwrap_or_else(|| panic!("glyph {ch:?} has no ink"));
                    let ink = ink(key).filter(|&i| i != CLEAR);
                    let ink = ink.unwrap_or_else(|| panic!("glyph {ch:?}: bad ink {key:?}"));
                    glyphs[cy * cols + cx] = Some(Glyph { ch, ink });
                }
            }
        }
        Piece {
            cols,
            rows,
            px,
            glyphs,
        }
    }

    pub fn px_w(&self) -> usize {
        self.cols * 2
    }

    pub fn px_h(&self) -> usize {
        self.rows * 3
    }

    /// The pixel at (x, y).
    pub fn pixel(&self, x: usize, y: usize) -> u8 {
        self.px[y * self.px_w() + x]
    }

    /// The glyph of cell (cx, cy), if it has one.
    pub fn glyph(&self, cx: usize, cy: usize) -> Option<Glyph> {
        self.glyphs[cy * self.cols + cx]
    }

    /// Every glyph the piece uses.
    pub fn glyph_chars(&self) -> impl Iterator<Item = char> + '_ {
        self.glyphs.iter().flatten().map(|g| g.ch)
    }

    /// The piece seen in a mirror: left and right swapped.
    pub fn mirror_x(&self) -> Piece {
        let w = self.px_w();
        let mut px = Vec::with_capacity(self.px.len());
        for row in self.px.chunks(w) {
            px.extend(row.iter().rev());
        }
        let mut glyphs = Vec::with_capacity(self.glyphs.len());
        for row in self.glyphs.chunks(self.cols) {
            glyphs.extend(row.iter().rev().map(|g| {
                g.map(|g| Glyph {
                    ch: swap(&MIRROR_X, g.ch),
                    ..g
                })
            }));
        }
        Piece {
            px,
            glyphs,
            ..*self
        }
    }

    /// The piece upside down: top and bottom swapped.
    pub fn flip_y(&self) -> Piece {
        let w = self.px_w();
        let px = self.px.chunks(w).rev().flatten().copied().collect();
        let glyphs = self
            .glyphs
            .chunks(self.cols)
            .rev()
            .flatten()
            .map(|g| {
                g.map(|g| Glyph {
                    ch: swap(&FLIP_Y, g.ch),
                    ..g
                })
            })
            .collect();
        Piece {
            px,
            glyphs,
            ..*self
        }
    }

    /// A top strip turned into a left strip: reflected in its diagonal,
    /// so its top (the outer edge) becomes the left, and padded with
    /// transparent pixels on the right to [`STRIP_COLS`]. Only for pure
    /// pixel art whose length makes whole rows (a multiple of three
    /// columns); glyphs cannot be turned.
    pub fn transpose_to_side(&self) -> Piece {
        assert!(
            self.glyphs.iter().all(Option::is_none),
            "glyphs cannot be turned on their side"
        );
        let (w, h) = (self.px_w(), self.px_h());
        let side_w = STRIP_COLS as usize * 2;
        assert!(h <= side_w, "a strip {h} pixels tall is too thick to turn");
        assert!(
            w.is_multiple_of(3),
            "a strip {w} pixels long makes no whole rows"
        );
        let mut px = vec![CLEAR; side_w * w];
        for y in 0..w {
            for x in 0..h {
                px[y * side_w + x] = self.pixel(y, x);
            }
        }
        Piece {
            cols: STRIP_COLS as usize,
            rows: w / 3,
            px,
            glyphs: vec![None; STRIP_COLS as usize * (w / 3)],
        }
    }
}

/// A motif ready to draw: every piece in place for its edge.
#[derive(Clone, Debug)]
pub struct Motif {
    pub name: &'static str,
    pub top: Piece,
    pub bottom: Piece,
    pub left: Piece,
    pub right: Piece,
    /// Top-left, top-right, bottom-left, bottom-right.
    pub corners: [Piece; 4],
    /// For the top and the bottom edge.
    pub medallion: Option<[Piece; 2]>,
    /// For the left and the right edge.
    pub side_medallion: Option<[Piece; 2]>,
    pub mirror: bool,
    pub whole: bool,
    /// What its edges are smoothed against, as a palette index ([`CLEAR`]
    /// for the screen); `None` for no smoothing.
    pub smooth: Option<u8>,
}

impl Motif {
    pub fn build(art: &motifs::MotifArt) -> Motif {
        let parse = |a: &motifs::Art| Piece::parse(a, art.glyph_inks);
        let top = parse(&art.top);
        let bottom = art.bottom.as_ref().map_or_else(|| top.flip_y(), parse);
        assert_eq!(
            bottom.cols, top.cols,
            "motif {}: the bottom edge is {} columns wide but the top is {}",
            art.name, bottom.cols, top.cols
        );
        let left = match &art.side {
            Some(a) => parse(a),
            None => top.transpose_to_side(),
        };
        let right = left.mirror_x();
        let tl = parse(&art.corner);
        let bl = art
            .bottom_corner
            .as_ref()
            .map_or_else(|| tl.flip_y(), parse);
        let corners = [tl.mirror_x(), bl.mirror_x()];
        let [tr, br] = corners;
        let medallion = art.medallion.as_ref().map(|a| {
            let m = parse(a);
            let b = if art.bottom.is_some() {
                m.clone()
            } else {
                m.flip_y()
            };
            [m, b]
        });
        let side_medallion = art.side_medallion.as_ref().map(|a| {
            let m = parse(a);
            [m.clone(), m.mirror_x()]
        });
        Motif {
            name: art.name,
            top,
            bottom,
            left,
            right,
            corners: [tl, tr, bl, br],
            medallion,
            side_medallion,
            mirror: art.mirror,
            whole: art.whole,
            smooth: art
                .smooth
                .map(|k| ink(k).expect("smoothing ground is a pixel key")),
        }
    }

    /// Every piece, for checks.
    pub fn pieces(&self) -> Vec<&Piece> {
        let mut v = vec![&self.top, &self.bottom, &self.left, &self.right];
        v.extend(self.corners.iter());
        v.extend(self.medallion.iter().flatten());
        v.extend(self.side_medallion.iter().flatten());
        v
    }
}

/// Every motif, built from [`motifs::MOTIFS`].
pub static MOTIFS: LazyLock<Vec<Motif>> =
    LazyLock::new(|| motifs::MOTIFS.iter().map(Motif::build).collect());

fn mix(mut z: u64) -> u64 {
    // splitmix64's finaliser.
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The motif for `level` (1-based) of the game with `seed`. Each game
/// deals the motifs in an order of its own, shuffled from the seed by a
/// hash that draws from none of the game's random streams, and the levels
/// go through that order round and round: every motif shows within eight
/// levels and consecutive levels never repeat one.
pub fn motif_for(seed: u64, level: u32) -> usize {
    let n = motifs::MOTIFS.len();
    let mut order: Vec<usize> = (0..n).collect();
    let salt = mix(seed ^ 0x626F_7264_6572); // "border"
    for i in (1..n).rev() {
        let j = (mix(salt.wrapping_add(i as u64)) % (i as u64 + 1)) as usize;
        order.swap(i, j);
    }
    order[(level.max(1) as usize - 1) % n]
}

/// What goes in one cell of an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Empty,
    /// Column (or row) `at` of the tile, from the mirrored tile if
    /// `mirrored`.
    Tile {
        at: usize,
        mirrored: bool,
    },
    /// Column (or row) `at` of the medallion.
    Medallion {
        at: usize,
    },
}

/// Lay out an edge `len` cells long with a tile `tile` cells long and a
/// medallion `medallion` cells long (0 for none) in its middle.
///
/// The tile runs from the middle toward both ends. With `mirror` the half
/// before the middle is the mirror image of the half after it, so the edge
/// is symmetric; without, the tile runs on unbroken through the middle (or
/// up to the medallion from both sides). With `whole` a tile cut short by
/// the end of the edge is left out.
pub fn edge(len: usize, tile: usize, medallion: usize, mirror: bool, whole: bool) -> Vec<Slot> {
    assert!(tile > 0);
    let mut out = vec![Slot::Empty; len];
    let medallion = if medallion + 2 <= len { medallion } else { 0 };
    // Cells before and after the middle: the medallion, or the edge's
    // centre (the middle cell of an odd edge goes after it).
    let (before, after) = if medallion > 0 {
        let m0 = (len - medallion) / 2;
        for (k, slot) in out[m0..m0 + medallion].iter_mut().enumerate() {
            *slot = Slot::Medallion { at: k };
        }
        (m0, m0 + medallion)
    } else {
        (len / 2, len / 2)
    };
    // After: the tile from its start.
    let n = len - after;
    for k in 0..n {
        if !whole || (k / tile + 1) * tile <= n {
            out[after + k] = Slot::Tile {
                at: k % tile,
                mirrored: false,
            };
        }
    }
    // Before, counting k away from the middle.
    let shared = medallion == 0 && len % 2 == 1;
    for k in 0..before {
        let i = before - 1 - k;
        out[i] = if mirror {
            // An odd edge shares its middle cell: mirror around it.
            let k = k + shared as usize;
            if whole && (k / tile + 1) * tile > before + shared as usize {
                continue;
            }
            Slot::Tile {
                at: k % tile,
                mirrored: true,
            }
        } else {
            if whole && (k / tile + 1) * tile > before {
                continue;
            }
            Slot::Tile {
                at: tile - 1 - k % tile,
                mirrored: false,
            }
        };
    }
    out
}

/// Draws a motif round the board. Render it into the border's outer rect
/// ([`frame_around`] the board) before the board itself; it writes only
/// the ring's strips, never the gap or the board, and leaves the screen's
/// background wherever its art is transparent.
pub struct BorderWidget {
    /// Which of [`MOTIFS`].
    pub motif: usize,
    /// The palette with the level's board scheme.
    pub palette: Palette,
    /// The "Smooth edges" setting.
    pub smooth: bool,
}

impl BorderWidget {
    /// The colour of one ink. The border sits on the black screen, not the
    /// board, so where the board's own colour is black (the 16-colour
    /// green screen) its pixels take the grid lines' colour instead, or
    /// tree trunks and pipe bolts would vanish.
    pub fn ink_color(&self, i: u8) -> Color {
        let c = self.palette.color(i);
        if i == idx::DARK_BLUE && c == Color::Black {
            self.palette.color(idx::MEDIUM_BLUE)
        } else {
            c
        }
    }
}

/// The border's art for an outer rect `w × h` cells: pixels and glyphs.
pub struct Canvas {
    pub fb: Framebuffer,
    pub glyphs: Vec<Option<Glyph>>,
    pub cols: usize,
    ground: Option<u8>,
}

impl Canvas {
    /// An empty canvas; with a `ground`, every pixel of another ink is
    /// hinted for smoothing.
    fn new(cols: u16, rows: u16, ground: Option<u8>) -> Canvas {
        Canvas {
            fb: Framebuffer::for_cells(cols, rows, CLEAR),
            glyphs: vec![None; cols as usize * rows as usize],
            cols: cols as usize,
            ground,
        }
    }

    /// Copy cell (sx, sy) of `piece` to cell (cx, cy).
    fn stamp(&mut self, piece: &Piece, sx: usize, sy: usize, cx: usize, cy: usize) {
        for k in 0..6 {
            let (dx, dy) = (k % 2, k / 2);
            let c = piece.pixel(sx * 2 + dx, sy * 3 + dy);
            let art = c != CLEAR && self.ground.is_some_and(|g| g != c);
            let h = if art { hint::AUTO } else { 0 };
            let (x, y) = ((cx * 2 + dx) as i32, (cy * 3 + dy) as i32);
            self.fb.set_hinted(x, y, c, h);
        }
        if let Some(slot) = self.glyphs.get_mut(cy * self.cols + cx) {
            *slot = piece.glyph(sx, sy);
        }
    }

    /// Stamp a whole piece with its top-left at cell (cx, cy).
    fn piece(&mut self, piece: &Piece, cx: usize, cy: usize) {
        for sy in 0..piece.rows {
            for sx in 0..piece.cols {
                self.stamp(piece, sx, sy, cx + sx, cy + sy);
            }
        }
    }
}

/// Draw `motif` round an outer rect of `w × h` cells.
pub fn draw(motif: &Motif, w: u16, h: u16, smooth: bool) -> Canvas {
    let ground = motif.smooth.filter(|_| smooth);
    let mut cv = Canvas::new(w, h, ground);
    let (sc, sr) = (STRIP_COLS as usize, STRIP_ROWS as usize);
    let (w, h) = (w as usize, h as usize);
    if w < 2 * sc || h < 2 * sr {
        return cv;
    }
    // Top and bottom.
    let (top_m, bottom_m) = (motif.top.mirror_x(), motif.bottom.mirror_x());
    let med = motif.medallion.as_ref();
    let mlen = med.map_or(0, |m| m[0].cols);
    let len = w - 2 * sc;
    for (i, slot) in edge(len, motif.top.cols, mlen, motif.mirror, motif.whole)
        .into_iter()
        .enumerate()
    {
        let cx = sc + i;
        for (piece, mirrored, medal, y0) in [
            (&motif.top, &top_m, med.map(|m| &m[0]), 0),
            (&motif.bottom, &bottom_m, med.map(|m| &m[1]), h - sr),
        ] {
            for r in 0..sr {
                match slot {
                    Slot::Empty => {}
                    Slot::Tile {
                        at,
                        mirrored: false,
                    } => cv.stamp(piece, at, r, cx, y0 + r),
                    Slot::Tile { at, mirrored: true } => {
                        cv.stamp(mirrored, piece.cols - 1 - at, r, cx, y0 + r)
                    }
                    Slot::Medallion { at } => {
                        if let Some(m) = medal {
                            cv.stamp(m, at, r, cx, y0 + r);
                        }
                    }
                }
            }
        }
    }
    // Left and right.
    let (left_f, right_f) = (motif.left.flip_y(), motif.right.flip_y());
    let smed = motif.side_medallion.as_ref();
    let mlen = smed.map_or(0, |m| m[0].rows);
    let len = h - 2 * sr;
    for (i, slot) in edge(len, motif.left.rows, mlen, motif.mirror, motif.whole)
        .into_iter()
        .enumerate()
    {
        let cy = sr + i;
        for (piece, flipped, medal, x0) in [
            (&motif.left, &left_f, smed.map(|m| &m[0]), 0),
            (&motif.right, &right_f, smed.map(|m| &m[1]), w - sc),
        ] {
            for c in 0..sc {
                match slot {
                    Slot::Empty => {}
                    Slot::Tile {
                        at,
                        mirrored: false,
                    } => cv.stamp(piece, c, at, x0 + c, cy),
                    Slot::Tile { at, mirrored: true } => {
                        cv.stamp(flipped, c, piece.rows - 1 - at, x0 + c, cy)
                    }
                    Slot::Medallion { at } => {
                        if let Some(m) = medal {
                            cv.stamp(m, c, at, x0 + c, cy);
                        }
                    }
                }
            }
        }
    }
    // Corners last, over any strip.
    let [tl, tr, bl, br] = &motif.corners;
    cv.piece(tl, 0, 0);
    cv.piece(tr, w - sc, 0);
    cv.piece(bl, 0, h - sr);
    cv.piece(br, w - sc, h - sr);
    cv
}

impl Canvas {
    /// The image the smoothing step reads: the art, and where the art
    /// smooths against an ink of its own, that ink in place of the
    /// screen round it, so an edge at the rim of a strip reads as
    /// continuing into its ground rather than meeting a third colour.
    fn smoothing(&self) -> Option<Framebuffer> {
        let g = self.ground?;
        let mut fb = self.fb.clone();
        if g != CLEAR {
            for y in 0..fb.height() as i32 {
                for x in 0..fb.width() as i32 {
                    if fb.get(x, y) == Some(CLEAR) {
                        fb.set(x, y, g);
                    }
                }
            }
        }
        Some(fb)
    }
}

impl Widget for BorderWidget {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let Some(motif) = MOTIFS.get(self.motif) else {
            return;
        };
        let cv = draw(motif, area.width, area.height, self.smooth);
        let smoothing = cv.smoothing();
        let colour = |i: u8| self.ink_color(i);
        for cy in 0..area.height as usize {
            for cx in 0..area.width as usize {
                let px = cv.fb.cell(cx, cy, CLEAR);
                let glyph = cv.glyphs[cy * cv.cols + cx];
                if glyph.is_none() && px.iter().all(|&c| c == CLEAR) {
                    continue;
                }
                let pos = (area.x + cx as u16, area.y + cy as u16);
                let Some(cell) = buf.cell_mut(pos) else {
                    continue;
                };
                let mut p = pack_cell(px, Some(CLEAR));
                if let Some(fb) = &smoothing {
                    p = mosaic::smooth(fb, cx, cy, p);
                }
                if p.fg != CLEAR || p.bg != CLEAR {
                    cell.set_char(p.glyph);
                    cell.fg = colour(p.fg);
                    if p.bg != CLEAR {
                        cell.bg = colour(p.bg);
                    }
                    cell.modifier = Modifier::empty();
                }
                if let Some(g) = glyph {
                    cell.set_char(g.ch);
                    cell.fg = colour(g.ink);
                    cell.modifier = Modifier::empty();
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;

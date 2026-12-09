//! Smooth mosaics: the glyphs U+1FB3C–U+1FB67, and the step of the packer
//! that swaps a cell's sextant for one where a diagonal edge crosses it.
//!
//! Each smooth mosaic splits a terminal cell along one straight line
//! between points of the cell's 2×3 pixel lattice: its corners, the
//! thirds down its sides and the centres of its top and bottom. The glyph
//! is still two colours, foreground on one side and background on the
//! other, so it can stand in for a sextant whenever the cell's two colours
//! are exactly the two sides of an edge.
//!
//! Which cells get one is decided by per-pixel hints in the framebuffer
//! (see [`hint`]): static art asks for automatic detection, and sprites
//! mark the pixels of their outline that may be smoothed.

use std::sync::LazyLock;

use super::framebuffer::Framebuffer;
use super::packer::Packed;

/// Per-pixel hints for the smoothing step. A terminal cell is considered
/// for smoothing when one of its six pixels carries a hint.
pub mod hint {
    /// Part of static art (the logo, the test pattern): smooth a diagonal
    /// edge here when the neighbouring pixels show it continuing.
    pub const AUTO: u8 = 1;
    /// A sprite pixel marked `/` in its art: an edge rising to the right.
    pub const RISING: u8 = 2;
    /// A sprite pixel marked `\` in its art: an edge falling to the right.
    pub const FALLING: u8 = 4;
    /// Either mark.
    pub const MARKED: u8 = RISING | FALLING;
}

/// A point of the cell lattice, in sextant pixels from the cell's
/// top-left: x is 0, 1 or 2 and y is 0 to 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pt {
    pub x: i8,
    pub y: i8,
}

const fn pt(x: i8, y: i8) -> Pt {
    Pt { x, y }
}

// The ten lattice points on the cell's border, named as Unicode names
// them: upper/lower left, centre and right, and the middle-left and
// middle-right thirds.
const UL: Pt = pt(0, 0);
const UC: Pt = pt(1, 0);
const UR: Pt = pt(2, 0);
const UML: Pt = pt(0, 1);
const LML: Pt = pt(0, 2);
const UMR: Pt = pt(2, 1);
const LMR: Pt = pt(2, 2);
const LL: Pt = pt(0, 3);
const LC: Pt = pt(1, 3);
const LR: Pt = pt(2, 3);

/// One smooth mosaic glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mosaic {
    pub ch: char,
    /// The two ends of the dividing line.
    pub line: (Pt, Pt),
    /// A corner of the cell on the filled (foreground) side.
    pub fill: Pt,
    /// The sextant pattern the glyph is nearest (bit k = pixel k, as in
    /// the packer). A pixel the line halves goes to the filled side when
    /// that side is the smaller, so a glyph and its complement have
    /// complementary patterns.
    pub nearest: u8,
}

const fn m(cp: u32, a: Pt, b: Pt, fill: Pt, nearest: u8) -> Mosaic {
    let ch = match char::from_u32(cp) {
        Some(c) => c,
        None => panic!("not a char"),
    };
    Mosaic {
        ch,
        line: (a, b),
        fill,
        nearest,
    }
}

/// U+1FB3C–U+1FB67 in code point order. The first 22 fill the lower part
/// of the cell; the last 22 are their complements, in the same order.
#[rustfmt::skip]
pub const MOSAICS: [Mosaic; 44] = [
    // Lower left block, diagonal from the left side down to the bottom.
    m(0x1FB3C, LML, LC,  LL, 0b010000),
    m(0x1FB3D, LML, LR,  LL, 0b010000),
    m(0x1FB3E, UML, LC,  LL, 0b010000),
    m(0x1FB3F, UML, LR,  LL, 0b110100),
    m(0x1FB40, UL,  LC,  LL, 0b010100),
    // Lower right block, diagonal from the left side up to the top.
    m(0x1FB41, UML, UC,  LR, 0b111110),
    m(0x1FB42, UML, UR,  LR, 0b111110),
    m(0x1FB43, LML, UC,  LR, 0b111110),
    m(0x1FB44, LML, UR,  LR, 0b111000),
    m(0x1FB45, LL,  UC,  LR, 0b111010),
    m(0x1FB46, LML, UMR, LR, 0b111000),
    // Lower right block, diagonal from the bottom up to the right side.
    m(0x1FB47, LC,  LMR, LR, 0b100000),
    m(0x1FB48, LL,  LMR, LR, 0b100000),
    m(0x1FB49, LC,  UMR, LR, 0b100000),
    m(0x1FB4A, LL,  UMR, LR, 0b111000),
    m(0x1FB4B, LC,  UR,  LR, 0b101000),
    // Lower left block, diagonal from the top down to the right side.
    m(0x1FB4C, UC,  UMR, LL, 0b111101),
    m(0x1FB4D, UL,  UMR, LL, 0b111101),
    m(0x1FB4E, UC,  LMR, LL, 0b111101),
    m(0x1FB4F, UL,  LMR, LL, 0b110100),
    m(0x1FB50, UC,  LR,  LL, 0b110101),
    m(0x1FB51, UML, LMR, LL, 0b110100),
    // Upper right blocks: the complements of U+1FB3C–U+1FB40.
    m(0x1FB52, LML, LC,  UR, 0b101111),
    m(0x1FB53, LML, LR,  UR, 0b101111),
    m(0x1FB54, UML, LC,  UR, 0b101111),
    m(0x1FB55, UML, LR,  UR, 0b001011),
    m(0x1FB56, UL,  LC,  UR, 0b101011),
    // Upper left blocks: the complements of U+1FB41–U+1FB46.
    m(0x1FB57, UML, UC,  UL, 0b000001),
    m(0x1FB58, UML, UR,  UL, 0b000001),
    m(0x1FB59, LML, UC,  UL, 0b000001),
    m(0x1FB5A, LML, UR,  UL, 0b000111),
    m(0x1FB5B, LL,  UC,  UL, 0b000101),
    m(0x1FB5C, LML, UMR, UL, 0b000111),
    // Upper left blocks: the complements of U+1FB47–U+1FB4B.
    m(0x1FB5D, LC,  LMR, UL, 0b011111),
    m(0x1FB5E, LL,  LMR, UL, 0b011111),
    m(0x1FB5F, LC,  UMR, UL, 0b011111),
    m(0x1FB60, LL,  UMR, UL, 0b000111),
    m(0x1FB61, LC,  UR,  UL, 0b010111),
    // Upper right blocks: the complements of U+1FB4C–U+1FB51.
    m(0x1FB62, UC,  UMR, UR, 0b000010),
    m(0x1FB63, UL,  UMR, UR, 0b000010),
    m(0x1FB64, UC,  LMR, UR, 0b000010),
    m(0x1FB65, UL,  LMR, UR, 0b001011),
    m(0x1FB66, UC,  LR,  UR, 0b001010),
    m(0x1FB67, UML, LMR, UR, 0b001011),
];

impl Mosaic {
    /// The mosaic drawn by `ch`, if it is one.
    pub fn of(ch: char) -> Option<&'static Mosaic> {
        let i = (ch as u32).checked_sub(0x1FB3C)? as usize;
        MOSAICS.get(i)
    }

    /// The filled side as `a·x + b·y + c ≥ 0`, in pixels from the cell's
    /// top-left.
    fn half_plane(&self) -> (f32, f32, f32) {
        let (p, q) = self.line;
        let (dx, dy) = (f32::from(q.x - p.x), f32::from(q.y - p.y));
        // Cross product of the line with (point − p), sign-fixed so the
        // filled corner is positive.
        let (mut a, mut b) = (-dy, dx);
        let mut c = -(a * f32::from(p.x) + b * f32::from(p.y));
        if a * f32::from(self.fill.x) + b * f32::from(self.fill.y) + c < 0.0 {
            (a, b, c) = (-a, -b, -c);
        }
        (a, b, c)
    }

    /// Whether the point (x, y), in pixels from the cell's top-left, is on
    /// the filled side. The line extends past the cell.
    pub fn covers(&self, x: f32, y: f32) -> bool {
        let (a, b, c) = self.half_plane();
        a * x + b * y + c >= 0.0
    }

    /// The share of the pixel at (px, py), relative to the cell, on the
    /// filled side of the line extended past the cell: 0.0 to 1.0.
    pub fn coverage(&self, px: i32, py: i32) -> f32 {
        let (a, b, c) = self.half_plane();
        let (x0, y0) = (px as f32, py as f32);
        let square = [
            (x0, y0),
            (x0 + 1.0, y0),
            (x0 + 1.0, y0 + 1.0),
            (x0, y0 + 1.0),
        ];
        let side = |(x, y): (f32, f32)| a * x + b * y + c;
        // Clip the square to the half-plane, then take the polygon's area.
        let mut poly: Vec<(f32, f32)> = Vec::with_capacity(5);
        for i in 0..4 {
            let (p, q) = (square[i], square[(i + 1) % 4]);
            let (sp, sq) = (side(p), side(q));
            if sp >= 0.0 {
                poly.push(p);
            }
            if (sp >= 0.0) != (sq >= 0.0) {
                let t = sp / (sp - sq);
                poly.push((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t));
            }
        }
        let n = poly.len();
        let twice: f32 = (0..n)
            .map(|i| {
                let (p, q) = (poly[i], poly[(i + 1) % n]);
                p.0 * q.1 - q.0 * p.1
            })
            .sum();
        twice.abs() / 2.0
    }

    /// Whether the line rises to the right (`/`) rather than falls (`\`).
    pub fn rising(&self) -> bool {
        let (p, q) = self.line;
        (q.x - p.x) * (q.y - p.y) < 0
    }

    /// The filled polygon's corners in pixels from the cell's top-left,
    /// clockwise on screen: the line's ends and the cell corners on the
    /// filled side. For drawing the glyph's true shape.
    pub fn polygon(&self) -> Vec<(f32, f32)> {
        let border = [UL, UC, UR, UMR, LMR, LR, LC, LL, LML, UML];
        let (p, q) = self.line;
        border
            .iter()
            .filter(|&&b| {
                b == p
                    || b == q
                    || ([UL, UR, LR, LL].contains(&b) && self.covers(b.x.into(), b.y.into()))
            })
            .map(|b| (f32::from(b.x), f32::from(b.y)))
            .collect()
    }
}

/// How far around a cell the smoothing step looks, in pixels.
const MARGIN: i32 = 1;
const WIN_W: usize = 2 + 2 * MARGIN as usize;
const WIN_H: usize = 3 + 2 * MARGIN as usize;

/// A pixel the line halves exactly says nothing about which way to round.
const HALF_EPS: f32 = 1e-4;

/// Each mosaic's coverage of its cell and of the pixels around it,
/// computed once.
struct Fit {
    /// Cell pixels more than half covered, and exactly half covered.
    on: u8,
    tie: u8,
    /// Covered area of the cell, in pixels.
    area: f32,
    /// Coverage of each pixel in the window, row-major from (−MARGIN,
    /// −MARGIN) relative to the cell's top-left pixel.
    window: [f32; WIN_W * WIN_H],
}

static FITS: LazyLock<Vec<Fit>> = LazyLock::new(|| {
    MOSAICS
        .iter()
        .map(|m| {
            let (mut on, mut tie, mut area) = (0u8, 0u8, 0.0);
            for k in 0..6 {
                let c = m.coverage(k % 2, k / 2);
                area += c;
                if (c - 0.5).abs() < HALF_EPS {
                    tie |= 1 << k;
                } else if c > 0.5 {
                    on |= 1 << k;
                }
            }
            let window = std::array::from_fn(|i| {
                let x = (i % WIN_W) as i32 - MARGIN;
                let y = (i / WIN_W) as i32 - MARGIN;
                m.coverage(x, y)
            });
            Fit {
                on,
                tie,
                area,
                window,
            }
        })
        .collect()
});

impl Fit {
    /// How far the mosaic is from the cell's own `pattern`: the sum of
    /// |coverage − pixel| over the cell pixels it does not halve.
    fn cell_error(&self, pattern: u8) -> f32 {
        (0..6)
            .filter(|k| self.tie >> k & 1 == 0)
            .map(|k| {
                let cov = self.window[(k / 2 + MARGIN as usize) * WIN_W + k % 2 + MARGIN as usize];
                (cov - f32::from(pattern >> k & 1)).abs()
            })
            .sum()
    }
}

/// The smoothing step for terminal cell (cx, cy) of `fb`, which the packer
/// has turned into `packed`. Returns a smooth mosaic in place of the
/// sextant when the cell carries a hint and its edge fits one; otherwise
/// `packed` unchanged.
///
/// The cell must hold exactly two colours, every pixel one of `packed`'s
/// foreground and background, so the glyph shows the same two colours on
/// either side of the line. A candidate mosaic must agree with the cell's
/// pattern wherever it covers a pixel by more or less than half.
/// Candidates are then scored by how well the line, extended, fits the
/// pixels around the cell: the closest fit wins, and on a tie the one that
/// gives the foreground more room, so a 45° staircase picks the same of
/// its two equally close lines in every cell along it.
///
/// - **Marked** cells (a sprite pixel marked `/` or `\`) take the best
///   candidate whose line runs that way. Pixels of a third colour around
///   the cell (eyes, a mouth) are ignored.
/// - **Auto** cells take the best candidate only if every pixel around the
///   cell that lies wholly on one side of the extended line has that
///   side's colour, as a staircase continuing across the cell does.
///   Pixels the line passes through may go either way, which lets gentle
///   curves (the ring, the logo's round corners) through. A third colour
///   nearby, or the art's colour without the hint (another object), rules
///   the candidate out. A lone notch such as an eye fails, because the
///   line through it does not continue into its neighbours.
pub fn smooth(fb: &Framebuffer, cx: usize, cy: usize, packed: Packed) -> Packed {
    let (x0, y0) = (cx as i32 * 2, cy as i32 * 3);
    if packed.fg == packed.bg || x0 + 2 > fb.width() as i32 || y0 + 3 > fb.height() as i32 {
        return packed;
    }
    let hints = fb.cell_hints(cx, cy);
    if hints == 0 {
        return packed;
    }
    let px = fb.cell(cx, cy, 0);
    let mut pattern = 0u8;
    for (k, &c) in px.iter().enumerate() {
        if c == packed.fg {
            pattern |= 1 << k;
        } else if c != packed.bg {
            return packed;
        }
    }
    let marked = hints & hint::MARKED;
    // Automatic: the colour the hinted pixels are drawn in.
    let art = if marked == 0 {
        let mut art = None;
        for (k, &c) in px.iter().enumerate() {
            let h = fb.hint(x0 + (k % 2) as i32, y0 + (k / 2) as i32);
            if h & hint::AUTO != 0 {
                if art.is_some_and(|a| a != c) {
                    return packed;
                }
                art = Some(c);
            }
        }
        art
    } else {
        None
    };

    // Lower keys win, compared in order.
    let mut best: Option<([f32; 3], char)> = None;
    for (m, fit) in MOSAICS.iter().zip(FITS.iter()) {
        if (pattern ^ fit.on) & !fit.tie != 0 {
            continue;
        }
        if marked != 0 {
            let dir = if m.rising() {
                hint::RISING
            } else {
                hint::FALLING
            };
            if marked & dir == 0 {
                continue;
            }
        }
        let Some(around) = window_error(fb, x0, y0, packed, fit, art) else {
            continue;
        };
        let key = if marked != 0 {
            [fit.cell_error(pattern), -fit.area, around]
        } else {
            [around, -fit.area, 0.0]
        };
        if best.is_none_or(|(b, _)| less(key, b)) {
            best = Some((key, m.ch));
        }
    }
    match best {
        Some((_, ch)) => Packed {
            glyph: ch,
            ..packed
        },
        None => packed,
    }
}

/// Whether key `a` ranks before `b`: the first entry that differs by more
/// than rounding decides.
fn less(a: [f32; 3], b: [f32; 3]) -> bool {
    for (x, y) in a.into_iter().zip(b) {
        if x < y - HALF_EPS {
            return true;
        }
        if x > y + HALF_EPS {
            return false;
        }
    }
    false
}

/// How far the pixels around the cell at pixel (x0, y0) are from a
/// candidate's extended line: the sum of |coverage − actual| over pixels
/// not halved by the line. `None` rules the candidate out; only automatic
/// cells (`art` is the hinted colour) do that.
fn window_error(
    fb: &Framebuffer,
    x0: i32,
    y0: i32,
    p: Packed,
    fit: &Fit,
    art: Option<u8>,
) -> Option<f32> {
    let mut err = 0.0;
    for (i, &cov) in fit.window.iter().enumerate() {
        if (cov - 0.5).abs() < HALF_EPS {
            continue;
        }
        let x = x0 + (i % WIN_W) as i32 - MARGIN;
        let y = y0 + (i / WIN_W) as i32 - MARGIN;
        let Some(c) = fb.get(x, y) else {
            continue;
        };
        let actual = if c == p.fg {
            1.0
        } else if c == p.bg {
            0.0
        } else if art.is_some() {
            return None;
        } else {
            continue;
        };
        let miss = (cov - actual).abs();
        if let Some(art) = art {
            // A pixel wholly on the wrong side, or another object.
            if miss > 1.0 - HALF_EPS || (c == art && fb.hint(x, y) & hint::AUTO == 0) {
                return None;
            }
        }
        err += miss;
    }
    Some(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::packer::{SEXTANTS, pack_cell};
    use crate::gfx::palette::idx::*;
    use std::collections::HashSet;

    /// Coverage of pixel (px, py) of the cell by point sampling on a fine
    /// grid: independent of the exact clipping in `coverage`.
    fn sampled(m: &Mosaic, px: i32, py: i32) -> f32 {
        const N: i32 = 64;
        let mut n = 0;
        for i in 0..N {
            for j in 0..N {
                let x = px as f32 + (i as f32 + 0.5) / N as f32;
                let y = py as f32 + (j as f32 + 0.5) / N as f32;
                if m.covers(x, y) {
                    n += 1;
                }
            }
        }
        n as f32 / (N * N) as f32
    }

    #[test]
    fn every_smooth_mosaic_has_exactly_one_entry() {
        let chars: Vec<u32> = MOSAICS.iter().map(|m| m.ch as u32).collect();
        let expected: Vec<u32> = (0x1FB3C..=0x1FB67).collect();
        assert_eq!(chars, expected);
        for cp in 0x1FB3C..=0x1FB67u32 {
            let ch = char::from_u32(cp).unwrap();
            assert_eq!(Mosaic::of(ch).map(|m| m.ch), Some(ch));
        }
        assert_eq!(Mosaic::of('\u{1FB3B}'), None);
        assert_eq!(Mosaic::of('\u{1FB68}'), None);
        assert_eq!(Mosaic::of('█'), None);
    }

    #[test]
    fn every_line_runs_between_two_border_points_across_the_cell() {
        let mut lines = HashSet::new();
        for m in &MOSAICS {
            let (p, q) = m.line;
            for e in [p, q] {
                let on_border = e.x == 0 || e.x == 2 || e.y == 0 || e.y == 3;
                assert!(on_border && (0..=2).contains(&e.x) && (0..=3).contains(&e.y));
            }
            // Not along one side of the cell, so it really splits it.
            assert!(p.x != q.x && p.y != q.y, "{:?}", m.ch);
            assert!([UL, UR, LL, LR].contains(&m.fill));
            assert!(m.fill != p && m.fill != q, "{:?}", m.ch);
            lines.insert((p, q));
        }
        // 22 lines, each with both sides filled once.
        assert_eq!(lines.len(), 22);
    }

    #[test]
    fn the_second_half_complements_the_first() {
        for i in 0..22 {
            let (a, b) = (&MOSAICS[i], &MOSAICS[i + 22]);
            assert_eq!(a.line, b.line, "{:?}", b.ch);
            assert_eq!(a.nearest, !b.nearest & 63, "{:?}", b.ch);
            for k in 0..6 {
                let (x, y) = (k % 2, k / 2);
                let sum = a.coverage(x, y) + b.coverage(x, y);
                assert!((sum - 1.0).abs() < 1e-4, "{:?} pixel {k}", a.ch);
            }
        }
    }

    #[test]
    fn nearest_patterns_match_the_sampled_coverage() {
        for m in &MOSAICS {
            let mut area = 0.0;
            for k in 0..6 {
                let (x, y) = (k % 2, k / 2);
                let s = sampled(m, x, y);
                area += s;
                // The exact clip agrees with the sampling.
                assert!((m.coverage(x, y) - s).abs() < 0.02, "{:?} px {k}", m.ch);
                let bit = m.nearest >> k & 1 == 1;
                if (s - 0.5).abs() > 0.02 {
                    assert_eq!(bit, s > 0.5, "{:?} pixel {k} covered {s}", m.ch);
                } else {
                    // Halved: on exactly when the filled side is the smaller.
                    let small = m.coverage(0, 0)
                        + m.coverage(1, 0)
                        + m.coverage(0, 1)
                        + m.coverage(1, 1)
                        + m.coverage(0, 2)
                        + m.coverage(1, 2)
                        < 3.0;
                    assert_eq!(bit, small, "{:?} halved pixel {k}", m.ch);
                }
            }
            // A plausible sextant: neither empty nor full, and as many
            // pixels as the area rounds to, give or take the halved ones.
            assert!(m.nearest != 0 && m.nearest != 63, "{:?}", m.ch);
            let lit = m.nearest.count_ones() as f32;
            assert!(
                (lit - area).abs() <= 1.5,
                "{:?}: {lit} pixels, area {area}",
                m.ch
            );
            assert!(SEXTANTS.contains(&crate::gfx::packer::glyph(m.nearest)));
        }
    }

    #[test]
    fn polygons_have_the_filled_area() {
        for m in &MOSAICS {
            let poly = m.polygon();
            let n = poly.len();
            assert!((3..=5).contains(&n), "{:?}", m.ch);
            let twice: f32 = (0..n)
                .map(|i| poly[i].0 * poly[(i + 1) % n].1 - poly[(i + 1) % n].0 * poly[i].1)
                .sum();
            let area: f32 = (0..6).map(|k| m.coverage(k % 2, k / 2)).sum();
            assert!((twice.abs() / 2.0 - area).abs() < 1e-4, "{:?}", m.ch);
        }
    }

    #[test]
    fn rising_and_falling() {
        let dir = |cp: u32| Mosaic::of(char::from_u32(cp).unwrap()).unwrap().rising();
        assert!(dir(0x1FB45)); // lower left to upper centre: /
        assert!(dir(0x1FB4A)); // lower left to upper middle right: /
        assert!(!dir(0x1FB4F)); // upper left to lower middle right: \
        assert!(!dir(0x1FB3C)); // lower middle left to lower centre: \
    }

    /// A framebuffer of `w × h` cells with `on` pixels in YELLOW on CLEAR,
    /// all hinted for automatic smoothing.
    fn auto_art(cols: u16, rows: u16, on: impl Fn(i32, i32) -> bool) -> Framebuffer {
        let mut fb = Framebuffer::for_cells(cols, rows, CLEAR);
        for y in 0..fb.height() as i32 {
            for x in 0..fb.width() as i32 {
                if on(x, y) {
                    fb.set_hinted(x, y, YELLOW, hint::AUTO);
                }
            }
        }
        fb
    }

    fn smoothed(fb: &Framebuffer, cx: usize, cy: usize) -> char {
        smooth(fb, cx, cy, pack_cell(fb.cell(cx, cy, 0), Some(CLEAR))).glyph
    }

    #[test]
    fn a_staircase_becomes_the_matching_slope() {
        // Filled below a 45° staircase rising to the right: pixel (x, y)
        // is on when x + y ≥ 7. Cell (1, 1) spans pixels x 2–3, y 3–5, so
        // its middle-right and bottom pixels are on. Two lattice lines fit
        // that staircase equally well, half a pixel either side of it;
        // the one giving the foreground more room wins: from the
        // lower-middle left to the upper right.
        let fb = auto_art(4, 3, |x, y| x + y >= 7);
        assert_eq!(smoothed(&fb, 1, 1), '\u{1FB44}');
        // Falling to the right: on when y ≥ x + 2. Same tie, same rule:
        // from the upper left to the lower-middle right.
        let fb = auto_art(4, 3, |x, y| y >= x + 2);
        assert_eq!(smoothed(&fb, 1, 1), '\u{1FB4F}');
        // A shallow staircase, one pixel up for every two across: on when
        // x + 2y ≥ 13. In cell (2, 1) (x 4–5, y 3–5) its edge runs from
        // the lower-middle left to the upper-middle right.
        let fb = auto_art(6, 3, |x, y| x + 2 * y >= 13);
        assert_eq!(smoothed(&fb, 2, 1), '\u{1FB46}');
    }

    #[test]
    fn an_isolated_notch_stays_a_sextant() {
        // An eye: one dark pixel in the top-left of a cell, field all round.
        let mut fb = auto_art(3, 3, |_, _| true);
        fb.set_hinted(2, 3, CLEAR, 0);
        let p = pack_cell(fb.cell(1, 1, 0), Some(CLEAR));
        assert_eq!(smooth(&fb, 1, 1, p), p);
        // The same pixel pattern as the corner of a staircase does smooth,
        // so it is the neighbourhood that decides.
        let fb = auto_art(3, 3, |x, y| x + y >= 6);
        let p = pack_cell(fb.cell(1, 1, 0), Some(CLEAR));
        assert_eq!(p.glyph, '\u{1FB3B}'); // all but the top-left pixel
        assert_ne!(smooth(&fb, 1, 1, p), p);
    }

    #[test]
    fn straight_edges_and_unhinted_cells_stay_sextants() {
        // A horizontal edge: top row lit.
        let fb = auto_art(3, 3, |_, y| y <= 3);
        let p = pack_cell(fb.cell(1, 1, 0), Some(CLEAR));
        assert_eq!(smooth(&fb, 1, 1, p), p);
        // A staircase drawn without hints.
        let mut fb = Framebuffer::for_cells(4, 3, CLEAR);
        for y in 0..9 {
            for x in 0..8 {
                if x + y >= 6 {
                    fb.set(x, y, YELLOW);
                }
            }
        }
        let p = pack_cell(fb.cell(1, 1, 0), Some(CLEAR));
        assert_eq!(smooth(&fb, 1, 1, p), p);
    }

    #[test]
    fn three_colour_cells_stay_as_they_are() {
        let mut fb = auto_art(4, 3, |x, y| x + y >= 6);
        fb.set_hinted(3, 5, RED, hint::AUTO);
        let p = pack_cell(fb.cell(1, 1, 0), Some(CLEAR));
        assert_eq!(smooth(&fb, 1, 1, p), p);
    }

    #[test]
    fn marks_pick_a_line_running_their_way() {
        // All but the top-left pixel, on a board: a rounded corner.
        let mut fb = Framebuffer::for_cells(3, 3, DARK_BLUE);
        fb.fill_rect(3, 3, 3, 6, GREEN);
        fb.fill_rect(2, 4, 1, 5, GREEN);
        let p = pack_cell(fb.cell(1, 1, 0), Some(DARK_BLUE));
        // No mark: nothing happens.
        assert_eq!(smooth(&fb, 1, 1, p), p);
        // Marked rising, as the top-left of a round outline is.
        fb.set_hinted(3, 3, GREEN, hint::RISING);
        let s = smooth(&fb, 1, 1, p);
        let m = Mosaic::of(s.glyph).expect("a smooth mosaic");
        assert!(m.rising());
        assert_eq!((s.fg, s.bg), (GREEN, DARK_BLUE));
        // Marked falling: no falling line fits this corner.
        fb.set_hinted(3, 3, GREEN, hint::FALLING);
        assert_eq!(smooth(&fb, 1, 1, p), p);
    }
}

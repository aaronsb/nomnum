//! A faint wallpaper of math symbols for the menu screens: `+ − × ÷ = √
//! π %` and a few digits in chunky sextant pixels, two very dark shades
//! on the black background.
//!
//! The wallpaper is drawn after the screen and only into the space the
//! screen left empty. Its non-blank cells are grouped into blocks (cells
//! up to [`REACH_X`] columns or [`REACH_Y`] rows apart join one block), and
//! a symbol goes only where it and a margin ([`MARGIN_X`] columns,
//! [`MARGIN_Y`] rows) miss every block's bounding box and every
//! `keep_clear` rect. Blocks rather than single cells keep symbols out of
//! the ragged edges of text and lists.
//!
//! What the screen shows can change while the wallpaper should not: a
//! menu's selection moves, and the selected row grows a cursor or
//! arrows. The caller passes the screen drawn with each choice selected
//! as `ink`, which counts as the screen's own, so the wallpaper keeps
//! clear of all of them and stays put. A `keep_clear` rect covers what
//! moves on its own, such as the animated logo; ink inside one does not
//! join any block.
//!
//! Symbols sit on a jittered grid of slots from a fixed seed, so the same
//! area always gets the same wallpaper. No smoothing: plain sextants.
//!
//! The grid is laid out for the menus' 80×24 and up. A smaller area (the
//! too-small screen) gets slots placed across it at the same density
//! instead.

use ratatui::{buffer::Buffer, layout::Rect, style::Color, style::Modifier, widgets::Widget};

use super::packer::glyph;
use super::palette::Palette;

/// The symbols as pixel art, `#` lit. Strokes are 2 pixels; heights run
/// from 6 to 9 pixels (2 to 3 terminal rows).
#[rustfmt::skip]
const SYMBOLS: [&[&str]; 15] = [
    // + small and large
    &["...##...", "...##...", "########", "########", "...##...", "...##..."],
    &["....##....", "....##....", "....##....", "##########", "##########",
      "....##....", "....##....", "....##...."],
    // −
    &["........", "........", "########", "########", "........", "........"],
    // × small and large
    &["##....##", ".##..##.", "..####..", "..####..", ".##..##.", "##....##"],
    &["##......##", ".##....##.", "..##..##..", "...####...", "...####...",
      "..##..##..", ".##....##.", "##......##"],
    // ÷
    &["...##...", "...##...", "........", "########", "########", "........",
      "...##...", "...##..."],
    // =
    &["########", "########", "........", "........", "########", "########"],
    // √
    &[".....#####", ".....##...", "....##....", "....##....", "...##.....",
      "#..##.....", "####......", ".###......", "..##......"],
    // π
    &["##########", "##########", "..##...##.", "..##...##.", "..##...##.",
      "..##...##.", ".##....###", "##......##"],
    // %
    &["##.....##", "##....##.", ".....##..", "....##...", "...##....",
      "..##.....", ".##....##", "##.....##"],
    // 1 2 3 4 7
    &["..##..", ".###..", "####..", "..##..", "..##..", "..##..", "..##..",
      "######", "######"],
    &[".####.", "######", "##..##", "....##", "...###", "..###.", ".###..",
      "######", "######"],
    &["#####.", "######", "....##", ".####.", ".#####", "....##", "....##",
      "######", "#####."],
    &["...##.", "..###.", ".####.", "##.##.", "######", "######", "...##.",
      "...##.", "...##."],
    &["######", "######", "....##", "...##.", "...##.", "..##..", "..##..",
      "..##..", "..##.."],
];

/// Slot size in cells. Each slot holds at most one symbol, kept
/// [`GAP`] cells clear of the slot's right and bottom edges, so symbols
/// never touch.
const SLOT_W: u16 = 14;
const SLOT_H: u16 = 7;
const GAP: u16 = 2;
/// One slot in this many stays empty, so the grid does not show.
const SKIP_ONE_IN: u64 = 3;
/// Places a slot tries, in turn, for a symbol that fits round the
/// screen's text. Open space takes the first; a narrow margin beside
/// a menu often only fits a later one.
const TRIES: u64 = 8;
const SEED: u64 = 0x6E6F_6D6E_756D; // "nomnum"

/// Clear cells kept between a symbol and the screen's ink: two columns
/// and one row, which look about the same since a cell is twice as tall
/// as it is wide.
const MARGIN_X: u16 = 2;
const MARGIN_Y: u16 = 1;
/// Clear cells kept between a symbol and the edge of the screen, so no
/// symbol looks cut off.
const EDGE: u16 = 1;

/// How far apart two non-blank cells may be and still join one block.
pub const REACH_X: u16 = 3;
pub const REACH_Y: u16 = 2;

/// Size of symbol `s` in terminal cells.
fn size(s: usize) -> (u16, u16) {
    let art = SYMBOLS[s];
    (
        (art[0].len() as u16).div_ceil(2),
        (art.len() as u16).div_ceil(3),
    )
}

/// One symbol's place, relative to the area's top-left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub x: u16,
    pub y: u16,
    pub symbol: usize,
    pub shade: usize,
}

fn mix(mut z: u64) -> u64 {
    // splitmix64's finaliser.
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The smallest area the menus are drawn in. From this size up the
/// slots are the menu grid; below it, [`small_slots`].
const MENU_W: u16 = 80;
const MENU_H: u16 = 24;
/// Places each slot of a small area tries, anywhere in the area.
const SMALL_TRIES: u64 = 40;

/// The slots of a `w × h` area: the menu grid from 80×24 up, a layout of
/// the same density for anything smaller.
pub fn slots(w: u16, h: u16) -> Vec<Vec<Placement>> {
    if w >= MENU_W && h >= MENU_H {
        menu_slots(w, h)
    } else {
        small_slots(w, h)
    }
}

/// Slots for an area under 80×24, such as the too-small screen. The
/// menu grid is laid out for 80 columns and mostly falls outside or
/// under the message here, so instead there is one slot per slot-sized
/// stretch of area (the menu's density, none skipped), and each slot
/// tries places anywhere in the area until one is clear.
fn small_slots(w: u16, h: u16) -> Vec<Vec<Placement>> {
    let n = (w as u64 * h as u64).div_ceil((SLOT_W * SLOT_H) as u64);
    (0..n)
        .filter_map(|i| {
            let r = mix(SEED ^ mix(i ^ (1 << 48)));
            let shade = (r >> 8) as usize % 2;
            let tries: Vec<Placement> = (0..SMALL_TRIES)
                .filter_map(|k| {
                    let r = mix(r.wrapping_add(k));
                    let symbol = (r >> 8) as usize % SYMBOLS.len();
                    let (sw, sh) = size(symbol);
                    let (rw, rh) = (w.checked_sub(sw + 2 * EDGE)?, h.checked_sub(sh + 2 * EDGE)?);
                    Some(Placement {
                        x: EDGE + (r >> 16) as u16 % (rw + 1),
                        y: EDGE + (r >> 32) as u16 % (rh + 1),
                        symbol,
                        shade,
                    })
                })
                .collect();
            (!tries.is_empty()).then_some(tries)
        })
        .collect()
}

/// The menu slots of a `w × h` area, from the fixed seed: for each slot
/// that is not left empty, the places it may put its symbol, best first,
/// all inside the area and the slot. Slot rows are staggered by half a
/// slot.
fn menu_slots(w: u16, h: u16) -> Vec<Vec<Placement>> {
    let mut out = Vec::new();
    for j in 0..h.div_ceil(SLOT_H) {
        let shift = if j % 2 == 1 { SLOT_W / 2 } else { 0 };
        for i in 0..=w.div_ceil(SLOT_W) {
            let r = mix(SEED ^ mix(((i as u64) << 32) | j as u64));
            if r.is_multiple_of(SKIP_ONE_IN) {
                continue;
            }
            let shade = (r >> 8) as usize % 2;
            let tries = (0..TRIES).filter_map(|k| {
                let r = mix(r.wrapping_add(k));
                let symbol = (r >> 8) as usize % SYMBOLS.len();
                let (sw, sh) = size(symbol);
                let jx = (r >> 16) as u16 % (SLOT_W - GAP - sw + 1);
                let jy = (r >> 24) as u16 % (SLOT_H - GAP - sh + 1);
                let x = (i * SLOT_W + jx).checked_sub(shift)?;
                let y = j * SLOT_H + jy;
                let inside = x >= EDGE && y >= EDGE && x + sw + EDGE <= w && y + sh + EDGE <= h;
                inside.then_some(Placement {
                    x,
                    y,
                    symbol,
                    shade,
                })
            });
            let tries: Vec<Placement> = tries.collect();
            if !tries.is_empty() {
                out.push(tries);
            }
        }
    }
    out
}

/// Whether a cell shows nothing: a space on the screen's black or the
/// terminal's own background.
fn blank(buf: &Buffer, x: u16, y: u16) -> bool {
    let c = &buf[(x, y)];
    c.symbol() == " "
        && matches!(c.bg, Color::Reset | Color::Black)
        && !c.modifier.contains(Modifier::REVERSED)
}

/// Cells of `area` the wallpaper must leave alone, row-major: the
/// bounding box of every block of ink (non-blank in `buf` or in any of
/// `others`) outside `keep_clear`, and the `keep_clear` rects themselves.
fn taken(area: Rect, buf: &Buffer, others: &[Buffer], keep_clear: &[Rect]) -> Vec<bool> {
    let (w, h) = (area.width as usize, area.height as usize);
    let mut taken = vec![false; w * h];
    let mut mark = |r: Rect| {
        let r = r.intersection(area);
        for y in r.top()..r.bottom() {
            let row = (y - area.y) as usize * w;
            taken[row + (r.left() - area.x) as usize..row + (r.right() - area.x) as usize]
                .fill(true);
        }
    };
    let kept = |x: u16, y: u16| keep_clear.iter().any(|r| r.contains((x, y).into()));
    let mut ink = vec![false; w * h];
    for (i, cell) in ink.iter_mut().enumerate() {
        let (x, y) = (area.x + (i % w) as u16, area.y + (i / w) as u16);
        let inked = |b: &Buffer| b.area.contains((x, y).into()) && !blank(b, x, y);
        *cell = !kept(x, y) && (inked(buf) || others.iter().any(inked));
    }
    // Flood-fill each block and mark its bounding box.
    let mut seen = vec![false; w * h];
    let mut stack = Vec::new();
    for start in 0..w * h {
        if !ink[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            let (rx, ry) = (REACH_X as usize, REACH_Y as usize);
            for ny in y.saturating_sub(ry)..(y + ry + 1).min(h) {
                for nx in x.saturating_sub(rx)..(x + rx + 1).min(w) {
                    let n = ny * w + nx;
                    if ink[n] && !seen[n] {
                        seen[n] = true;
                        stack.push(n);
                    }
                }
            }
        }
        mark(Rect::new(
            area.x + x0 as u16,
            area.y + y0 as u16,
            (x1 - x0 + 1) as u16,
            (y1 - y0 + 1) as u16,
        ));
    }
    for &r in keep_clear {
        mark(r);
    }
    taken
}

/// The wallpaper. Render it last, over the finished screen; it fills
/// only empty space (see the module notes) and draws nothing in 16
/// colours.
pub struct Wallpaper<'a> {
    pub palette: &'a Palette,
    /// Rects to keep clear besides the screen's own ink, for things that
    /// change from frame to frame.
    pub keep_clear: &'a [Rect],
    /// Other drawings of the same screen whose ink counts too: a menu
    /// with each choice selected, so the wallpaper does not move with the
    /// selection.
    pub ink: &'a [Buffer],
}

impl Widget for Wallpaper<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        let Some(shades) = self.palette.wallpaper() else {
            return;
        };
        let taken = taken(area, buf, self.ink, self.keep_clear);
        let w = area.width as usize;
        let free = |p: &Placement| {
            let (sw, sh) = size(p.symbol);
            let x1 = (p.x + sw + MARGIN_X).min(area.width);
            let y1 = (p.y + sh + MARGIN_Y).min(area.height);
            (p.y.saturating_sub(MARGIN_Y)..y1).all(|y| {
                (p.x.saturating_sub(MARGIN_X)..x1).all(|x| !taken[y as usize * w + x as usize])
            })
        };
        // Symbols already drawn, which a later one keeps a cell clear of.
        // Menu slots never touch, so this only ever trims small areas.
        let mut drawn: Vec<Placement> = Vec::new();
        let apart = |p: &Placement, q: &Placement| {
            let ((pw, ph), (qw, qh)) = (size(p.symbol), size(q.symbol));
            p.x + pw < q.x || q.x + qw < p.x || p.y + ph < q.y || q.y + qh < p.y
        };
        for slot in slots(area.width, area.height) {
            if let Some(p) = slot
                .iter()
                .find(|p| free(p) && drawn.iter().all(|q| apart(p, q)))
            {
                draw(p, shades[p.shade], area, buf);
                drawn.push(*p);
            }
        }
    }
}

/// Draw one symbol: each cell it covers becomes a sextant in `color`
/// over the cell's own background.
fn draw(p: &Placement, color: Color, area: Rect, buf: &mut Buffer) {
    let art = SYMBOLS[p.symbol];
    let (sw, sh) = size(p.symbol);
    for cy in 0..sh {
        for cx in 0..sw {
            let mut pattern = 0u8;
            for k in 0..6 {
                let (px, py) = (cx as usize * 2 + k % 2, cy as usize * 3 + k / 2);
                let lit = art
                    .get(py)
                    .and_then(|row| row.as_bytes().get(px))
                    .is_some_and(|&b| b == b'#');
                if lit {
                    pattern |= 1 << k;
                }
            }
            if pattern != 0 {
                let cell = &mut buf[(area.x + p.x + cx, area.y + p.y + cy)];
                cell.set_char(glyph(pattern));
                cell.fg = color;
                cell.modifier = Modifier::empty();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const GOLD_80X24: (usize, u64) = (36, 12215667857827768058);
    const GOLD_100X32: (usize, u64) = (136, 8728763260200400385);
    use crate::gfx::palette::{ColorDepth, Theme};
    use crate::gfx::{LOGO_H, LOGO_W, Logo};
    use crate::ui::{UiStyle, modes, title};

    fn truecolor() -> Palette {
        Palette::new(ColorDepth::TrueColor, Theme::Color)
    }

    /// Cells whose glyph the wallpaper drew, by comparing with the screen
    /// alone.
    fn wallpaper_cells(before: &Buffer, after: &Buffer) -> Vec<(u16, u16)> {
        let a = before.area;
        (a.top()..a.bottom())
            .flat_map(|y| (a.left()..a.right()).map(move |x| (x, y)))
            .filter(|&p| before[p] != after[p])
            .collect()
    }

    fn with_wallpaper(buf: &Buffer, palette: &Palette, keep_clear: &[Rect]) -> Buffer {
        let mut out = buf.clone();
        Wallpaper {
            palette,
            keep_clear,
            ink: &[],
        }
        .render(buf.area, &mut out);
        out
    }

    fn title_screen(w: u16, h: u16, sel: usize, time: f32, palette: &Palette) -> (Buffer, Rect) {
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        let st = UiStyle::new(palette.theme);
        let logo = Logo { palette, time };
        title::render(area, &mut buf, sel, logo, &st);
        (buf, title::logo_area(area))
    }

    #[test]
    fn symbols_are_rectangular_and_fit_their_slots() {
        for (s, art) in SYMBOLS.iter().enumerate() {
            assert!(art.iter().all(|r| r.len() == art[0].len()), "symbol {s}");
            assert!(
                (6..=9).contains(&art.len()),
                "symbol {s} is {} px",
                art.len()
            );
            let (w, h) = size(s);
            assert!(w + GAP <= SLOT_W && h + GAP <= SLOT_H, "symbol {s}");
        }
    }

    #[test]
    fn slots_are_deterministic_and_never_overlap() {
        for (w, h) in [(80, 24), (120, 40), (200, 60)] {
            let a = slots(w, h);
            assert_eq!(a, slots(w, h));
            assert!(a.len() as u32 > (w as u32 * h as u32) / (SLOT_W * SLOT_H) as u32 / 2);
            // Whichever place each slot ends up using, no two symbols
            // touch: there is a clear cell between any two.
            let apart = |p: &Placement, q: &Placement| {
                let ((pw, ph), (qw, qh)) = (size(p.symbol), size(q.symbol));
                p.x + pw < q.x || q.x + qw < p.x || p.y + ph < q.y || q.y + qh < p.y
            };
            for (i, s) in a.iter().enumerate() {
                for p in s {
                    let (pw, ph) = size(p.symbol);
                    assert!(p.x >= EDGE && p.y >= EDGE);
                    assert!(p.x + pw + EDGE <= w && p.y + ph + EDGE <= h);
                    for q in a[i + 1..].iter().flatten() {
                        assert!(apart(p, q), "{p:?} and {q:?} touch");
                    }
                }
            }
        }
    }

    #[test]
    fn same_screen_same_wallpaper() {
        let palette = truecolor();
        for (w, h) in [(80, 24), (120, 40)] {
            let (buf, logo) = title_screen(w, h, 0, 1.0, &palette);
            let a = with_wallpaper(&buf, &palette, &[logo]);
            let b = with_wallpaper(&buf, &palette, &[logo]);
            assert_eq!(a, b);
            assert!(!wallpaper_cells(&buf, &a).is_empty(), "{w}×{h} has none");
        }
    }

    #[test]
    fn nothing_within_a_cell_of_text_logo_or_keep_clear() {
        let palette = truecolor();
        let (buf, logo) = title_screen(120, 40, 0, 2.5, &palette);
        let extra = Rect::new(2, 20, 20, 6);
        let out = with_wallpaper(&buf, &palette, &[logo, extra]);
        let drawn = wallpaper_cells(&buf, &out);
        assert!(!drawn.is_empty());
        let grow = |r: Rect| {
            Rect::new(
                r.x.saturating_sub(1),
                r.y.saturating_sub(1),
                r.width + 2,
                r.height + 2,
            )
        };
        for &(x, y) in &drawn {
            assert!(
                !grow(logo).contains((x, y).into()),
                "({x}, {y}) by the logo"
            );
            assert!(
                !grow(extra).contains((x, y).into()),
                "({x}, {y}) by keep-clear"
            );
            // Every cell near a wallpaper cell was blank on the screen.
            for ny in y.saturating_sub(MARGIN_Y)..=y + MARGIN_Y {
                for nx in x.saturating_sub(MARGIN_X)..=x + MARGIN_X {
                    if buf.area.contains((nx, ny).into()) {
                        assert!(
                            blank(&buf, nx, ny),
                            "({x}, {y}) next to ink at ({nx}, {ny})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn logo_background_stays_clear_while_it_animates() {
        // The logo's transparent cells are blank, but the logo rect keeps
        // them clear: the wallpaper never shows round the letters, and
        // the walking Nommer never makes it come and go.
        let palette = truecolor();
        let mut first = None;
        for i in 0..24 {
            let (buf, logo) = title_screen(80, 24, 0, i as f32 * 0.25, &palette);
            assert_eq!((logo.width, logo.height), (LOGO_W, LOGO_H));
            let out = with_wallpaper(&buf, &palette, &[logo]);
            for y in logo.top()..logo.bottom() {
                for x in logo.left()..logo.right() {
                    assert_eq!(buf[(x, y)], out[(x, y)], "({x}, {y})");
                }
            }
            let drawn = wallpaper_cells(&buf, &out);
            assert_eq!(*first.get_or_insert(drawn.clone()), drawn, "frame {i}");
        }
    }

    /// The wallpaper cells of a menu drawn by `draw(sel, buf)` with each
    /// of `n` choices selected, given all of them as `ink`.
    fn menu_wallpaper(
        area: Rect,
        n: usize,
        draw: impl Fn(usize, &mut Buffer),
        keep_clear: &[Rect],
    ) -> Vec<Vec<(u16, u16)>> {
        let palette = truecolor();
        let ink: Vec<Buffer> = (0..n)
            .map(|sel| {
                let mut b = Buffer::empty(area);
                draw(sel, &mut b);
                b
            })
            .collect();
        ink.iter()
            .map(|buf| {
                let mut out = buf.clone();
                Wallpaper {
                    palette: &palette,
                    keep_clear,
                    ink: &ink,
                }
                .render(area, &mut out);
                wallpaper_cells(buf, &out)
            })
            .collect()
    }

    #[test]
    fn moving_the_selection_leaves_the_wallpaper_still() {
        let palette = truecolor();
        let st = UiStyle::new(Theme::Color);
        for (w, h) in [(80, 24), (100, 30), (120, 40)] {
            let area = Rect::new(0, 0, w, h);
            let logo = || Logo {
                palette: &palette,
                time: 0.0,
            };
            let title = |sel, b: &mut Buffer| title::render(area, b, sel, logo(), &st);
            let titles = menu_wallpaper(area, title::MENU.len(), title, &[title::logo_area(area)]);
            let modes = |selected, b: &mut Buffer| {
                let view = modes::ModesView {
                    selected,
                    start_level: 1,
                    difficulty: crate::game::Challenge::Normal,
                };
                modes::render(area, b, &view, &st)
            };
            let modes = menu_wallpaper(area, 5, modes, &[]);
            for screens in [titles, modes] {
                assert!(!screens[0].is_empty(), "{w}×{h}");
                assert!(screens.iter().all(|s| *s == screens[0]), "{w}×{h}");
            }
        }
    }

    #[test]
    fn truecolor_uses_only_the_two_shades() {
        for theme in [Theme::Color, Theme::Green] {
            let palette = Palette::new(ColorDepth::TrueColor, theme);
            let shades = palette.wallpaper().unwrap();
            let (buf, logo) = title_screen(120, 40, 0, 0.0, &palette);
            let out = with_wallpaper(&buf, &palette, &[logo]);
            let drawn = wallpaper_cells(&buf, &out);
            let mut used: Vec<Color> = drawn.iter().map(|&p| out[p].fg).collect();
            used.sort_by_key(|c| format!("{c:?}"));
            used.dedup();
            assert_eq!(used.len(), 2, "{theme:?}: {used:?}");
            assert!(used.iter().all(|c| shades.contains(c)));
            for &p in &drawn {
                // The background stays the screen's own.
                assert_eq!(out[p].bg, buf[p].bg);
            }
        }
    }

    /// FNV-1a over the wallpaper cells' positions, glyphs and colours.
    fn fingerprint(buf: &Buffer, out: &Buffer) -> (usize, u64) {
        let cells = wallpaper_cells(buf, out);
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for &(x, y) in &cells {
            let c = &out[(x, y)];
            let text = format!("{x},{y},{},{:?};", c.symbol(), c.fg);
            for b in text.bytes() {
                h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
            }
        }
        (cells.len(), h)
    }

    #[test]
    fn menu_wallpaper_is_pinned_at_menu_sizes() {
        // Recorded from the layout before small windows got their own:
        // areas of 80×24 and up must not change.
        let palette = truecolor();
        for ((w, h), want) in [((80, 24), GOLD_80X24), ((100, 32), GOLD_100X32)] {
            let (buf, logo) = title_screen(w, h, 0, 1.0, &palette);
            let out = with_wallpaper(&buf, &palette, &[logo]);
            assert_eq!(fingerprint(&buf, &out), want, "{w}×{h}");
        }
    }

    /// The too-small screen for a `w × h` window, with and without the
    /// wallpaper.
    fn too_small(w: u16, h: u16) -> (Buffer, Buffer) {
        let palette = truecolor();
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        let st = UiStyle::new(Theme::Color);
        crate::ui::startup::render_too_small(area, &mut buf, (80, 24), "(Q quits)", &st);
        let out = with_wallpaper(&buf, &palette, &[]);
        (buf, out)
    }

    /// How many symbols a set of wallpaper cells makes: symbols are never
    /// adjacent, so each 8-connected group is one.
    fn symbol_count(cells: &[(u16, u16)]) -> usize {
        let mut left: Vec<(u16, u16)> = cells.to_vec();
        let mut n = 0;
        while let Some(c) = left.pop() {
            n += 1;
            let mut stack = vec![c];
            while let Some((x, y)) = stack.pop() {
                let (near, far): (Vec<_>, Vec<_>) = left
                    .iter()
                    .partition(|&&(a, b)| a.abs_diff(x) <= 1 && b.abs_diff(y) <= 1);
                stack.extend(near);
                left = far;
            }
        }
        n
    }

    #[test]
    fn small_windows_get_a_filled_wallpaper_round_the_message() {
        // An 80×24 menu carries about a dozen symbols over 1920 cells; a
        // 50×15 window has 750, and the message takes its middle.
        let (buf, out) = too_small(50, 15);
        let drawn = wallpaper_cells(&buf, &out);
        let n = symbol_count(&drawn);
        assert!(n >= 4, "{n} symbols at 50×15");
        for &(x, y) in &drawn {
            for ny in y.saturating_sub(MARGIN_Y)..=y + MARGIN_Y {
                for nx in x.saturating_sub(MARGIN_X)..=x + MARGIN_X {
                    if buf.area.contains((nx, ny).into()) {
                        assert!(
                            blank(&buf, nx, ny),
                            "({x}, {y}) next to text at ({nx}, {ny})"
                        );
                    }
                }
            }
        }
        // And it is the same every time.
        assert_eq!(out, too_small(50, 15).1);
    }

    #[test]
    fn tiny_windows_do_not_panic() {
        for (w, h) in [(0, 0), (1, 1), (10, 3), (3, 40), (79, 23), (200, 2)] {
            too_small(w, h);
            let _ = slots(w, h);
        }
    }

    #[test]
    fn no_wallpaper_in_sixteen_colours() {
        let palette = Palette::new(ColorDepth::Ansi16, Theme::Color);
        let (buf, logo) = title_screen(120, 40, 0, 0.0, &palette);
        assert_eq!(with_wallpaper(&buf, &palette, &[logo]), buf);
    }
}

use super::*;
use crate::gfx::palette::{ColorDepth, Theme};
use crate::gfx::preview::to_ansi;
use crate::gfx::scene::{Scene, SceneWidget};
use crate::gfx::scheme::SCHEMES;
use crate::gfx::{CELL_COLS, CELL_ROWS};
use ratatui::style::{Color, Style};

fn truecolor() -> Palette {
    Palette::new(ColorDepth::TrueColor, Theme::Color)
}

/// A small board with a few labels, for previews.
fn mini_scene(grid_w: u16, grid_h: u16, scheme: u8) -> Scene {
    let mut s = Scene::new(grid_w, grid_h);
    let labels = ["21", "7+5", "36÷3", "56", "13", "8", "9×12", "1", "42"];
    for (i, l) in labels.iter().enumerate() {
        s.set_label(i as i32 % grid_w as i32, i as i32 / grid_w as i32, Some(l));
    }
    s.scheme = scheme;
    s
}

/// A board of `grid_w × grid_h` cells in its border, drawn at (x, y) of
/// `buf`, the way the play screen draws them: border first, then board.
fn panel(buf: &mut Buffer, x: u16, y: u16, motif: usize, scene: &Scene, palette: &Palette) {
    let (w, h) = scene.size();
    let board = Rect::new(x + RING_COLS, y + RING_ROWS, w, h);
    BorderWidget {
        motif,
        palette: palette.with_scheme(scene.scheme),
        smooth: true,
    }
    .render(frame_around(board), buf);
    SceneWidget {
        scene,
        palette,
        smooth: true,
    }
    .render(board, buf);
}

/// A contact sheet: each motif (a row) round a 4×3 board in each column's
/// palette and scheme, labelled.
fn sheet(motifs: &[usize], columns: &[(String, Palette, u8)]) -> Buffer {
    let (gw, gh) = (4, 3);
    let (pw, ph) = (
        gw * CELL_COLS + 2 * RING_COLS,
        gh * CELL_ROWS + 2 * RING_ROWS,
    );
    let area = Rect::new(
        0,
        0,
        columns.len() as u16 * (pw + 2),
        motifs.len() as u16 * (ph + 2),
    );
    let mut buf = Buffer::empty(area);
    buf.set_style(area, Style::new().bg(Color::Black));
    for (row, &m) in motifs.iter().enumerate() {
        for (col, (label, palette, k)) in columns.iter().enumerate() {
            let (x, y) = (col as u16 * (pw + 2), row as u16 * (ph + 2));
            let name = format!("{} · {label}", MOTIFS[m].name);
            buf.set_string(x, y, name, Style::new().fg(Color::White));
            panel(&mut buf, x, y + 1, m, &mini_scene(gw, gh, *k), palette);
        }
    }
    buf
}

/// Contact sheets of every motif in every scheme, through the real
/// renderer, as ANSI text for `tools/ansi2png.py`:
///
/// ```text
/// NOMNUM_PREVIEW_DIR=dir cargo test gfx::border::tests::contact_sheet -- --ignored
/// python3 tools/ansi2png.py dir/borders/sheet_0.png < dir/borders/sheet_0.ans
/// ```
///
/// `sheet_<k>.ans` holds four motifs (rows) in three schemes (columns),
/// on a 4×3 board; `modes_<k>.ans` the same in 256 colours, on the green
/// screen and in 16 colours; `full_<motif>.ans` one motif round a full
/// 6×5 board.
#[test]
#[ignore = "writes preview files; set NOMNUM_PREVIEW_DIR"]
fn contact_sheet() {
    let root = std::env::var("NOMNUM_PREVIEW_DIR").expect("set NOMNUM_PREVIEW_DIR");
    let dir = std::path::Path::new(&root).join("borders");
    std::fs::create_dir_all(&dir).expect("make preview dir");
    let palette = truecolor();
    let column = |k: u8| (SCHEMES[k as usize].name.to_string(), palette, k);
    let sets = [
        ("sheet", [0, 1, 2].map(column)),
        ("sheet", [3, 4, 5].map(column)),
        (
            "modes",
            [
                (
                    "256 colours, plum".into(),
                    Palette::new(ColorDepth::Ansi256, Theme::Color),
                    3,
                ),
                (
                    "green screen".into(),
                    Palette::new(ColorDepth::TrueColor, Theme::Green),
                    1,
                ),
                (
                    "16 colours".into(),
                    Palette::new(ColorDepth::Ansi16, Theme::Color),
                    0,
                ),
            ],
        ),
    ];
    let mut count = std::collections::HashMap::new();
    for (stem, columns) in &sets {
        for first in (0..MOTIFS.len()).step_by(4) {
            let motifs: Vec<usize> = (first..MOTIFS.len().min(first + 4)).collect();
            let buf = sheet(&motifs, columns);
            let k = count.entry(stem).or_insert(0);
            std::fs::write(dir.join(format!("{stem}_{k}.ans")), to_ansi(&buf)).expect("write");
            *k += 1;
        }
    }
    for (m, motif) in MOTIFS.iter().enumerate() {
        let scene = Scene {
            scheme: (m % SCHEMES.len()) as u8,
            ..crate::gfx::scene::tests::sample_scene()
        };
        let (w, h) = scene.size();
        let area = Rect::new(0, 0, w + 2 * RING_COLS, h + 2 * RING_ROWS);
        let mut buf = Buffer::empty(area);
        buf.set_style(area, Style::new().bg(Color::Black));
        panel(&mut buf, 0, 0, m, &scene, &palette);
        let path = dir.join(format!("full_{}.ans", motif.name.replace(' ', "_")));
        std::fs::write(path, to_ansi(&buf)).expect("write");
    }
}

/// Code points below U+3000 with the Unicode `Emoji` property (Emoji 16.0
/// `emoji-data.txt`). A terminal may draw any of them as a colour emoji
/// two columns wide, after a VS16 or by its font's own choice, which
/// shifts every column after it. Above U+1F000 almost everything is an
/// emoji, so the check refuses that whole range.
#[rustfmt::skip]
const EMOJI: &[(u32, u32)] = &[
    (0x00A9, 0x00A9), (0x00AE, 0x00AE), (0x203C, 0x203C), (0x2049, 0x2049),
    (0x2122, 0x2122), (0x2139, 0x2139), (0x2194, 0x2199), (0x21A9, 0x21AA),
    (0x231A, 0x231B), (0x2328, 0x2328), (0x23CF, 0x23CF), (0x23E9, 0x23F3),
    (0x23F8, 0x23FA), (0x24C2, 0x24C2), (0x25AA, 0x25AB), (0x25B6, 0x25B6),
    (0x25C0, 0x25C0), (0x25FB, 0x25FE), (0x2600, 0x2604), (0x260E, 0x260E),
    (0x2611, 0x2611), (0x2614, 0x2615), (0x2618, 0x2618), (0x261D, 0x261D),
    (0x2620, 0x2620), (0x2622, 0x2623), (0x2626, 0x2626), (0x262A, 0x262A),
    (0x262E, 0x262F), (0x2638, 0x263A), (0x2640, 0x2640), (0x2642, 0x2642),
    (0x2648, 0x2653), (0x265F, 0x2660), (0x2663, 0x2663), (0x2665, 0x2666),
    (0x2668, 0x2668), (0x267B, 0x267B), (0x267E, 0x267F), (0x2692, 0x2697),
    (0x2699, 0x2699), (0x269B, 0x269C), (0x26A0, 0x26A1), (0x26A7, 0x26A7),
    (0x26AA, 0x26AB), (0x26B0, 0x26B1), (0x26BD, 0x26BE), (0x26C4, 0x26C5),
    (0x26C8, 0x26C8), (0x26CE, 0x26CF), (0x26D1, 0x26D1), (0x26D3, 0x26D4),
    (0x26E9, 0x26EA), (0x26F0, 0x26F5), (0x26F7, 0x26FA), (0x26FD, 0x26FD),
    (0x2702, 0x2702), (0x2705, 0x2705), (0x2708, 0x270D), (0x270F, 0x270F),
    (0x2712, 0x2712), (0x2714, 0x2714), (0x2716, 0x2716), (0x271D, 0x271D),
    (0x2721, 0x2721), (0x2728, 0x2728), (0x2733, 0x2734), (0x2744, 0x2744),
    (0x2747, 0x2747), (0x274C, 0x274C), (0x274E, 0x274E), (0x2753, 0x2755),
    (0x2757, 0x2757), (0x2763, 0x2764), (0x2795, 0x2797), (0x27A1, 0x27A1),
    (0x27B0, 0x27B0), (0x27BF, 0x27BF), (0x2934, 0x2935), (0x2B05, 0x2B07),
    (0x2B1B, 0x2B1C), (0x2B50, 0x2B50), (0x2B55, 0x2B55),
];

/// The glyphs motifs may use: each one column wide and never an emoji.
/// Look at a new one in kitty and in vtium before adding it here.
const VETTED: &[char] = &[
    '❦', // FLORAL HEART
    '✿', // BLACK FLORETTE
    '❀', // WHITE FLORETTE
    '❁', // EIGHT PETALLED OUTLINED BLACK FLORETTE
    '✦', // BLACK FOUR POINTED STAR
    '✧', // WHITE FOUR POINTED STAR
    '◉', // FISHEYE
    '━', '┃', '┏', '┓', '┗', '┛', '┳', '┻', '┣', '┫', // heavy box drawing
];

/// Glyphs considered and turned down, each an emoji to some terminals:
/// ☘ shamrock, ♣ club, ♠ spade, ♦ diamond, ⚜ fleur-de-lis, ❇ sparkle,
/// ☀ sun; ⭐ star and 🌸 blossom are two columns as well.
const REJECTED: &[char] = &['☘', '♣', '♠', '♦', '⚜', '❇', '☀', '⭐', '🌸'];

/// Why `c` may not be a border glyph, if it may not.
pub(crate) fn unsafe_glyph(c: char) -> Option<String> {
    use unicode_width::UnicodeWidthChar;
    let cp = c as u32;
    match c.width() {
        Some(1) => {}
        w => return Some(format!("{c:?} (U+{cp:04X}) is {w:?} columns")),
    }
    let emoji = cp >= 0x1F000 || EMOJI.iter().any(|&(a, b)| (a..=b).contains(&cp));
    emoji.then(|| format!("{c:?} (U+{cp:04X}) can show as an emoji"))
}

#[test]
fn every_glyph_is_vetted_one_column_and_never_an_emoji() {
    let mut bad = Vec::new();
    for motif in MOTIFS.iter() {
        for c in motif.pieces().iter().flat_map(|p| p.glyph_chars()) {
            if !VETTED.contains(&c) {
                bad.push(format!("{}: {c:?} is not in VETTED", motif.name));
            }
        }
    }
    for &c in VETTED {
        bad.extend(unsafe_glyph(c));
    }
    // What mirroring a piece can turn a glyph into.
    for &(a, b) in MIRROR_X.iter().chain(&FLIP_Y) {
        bad.extend(unsafe_glyph(a));
        bad.extend(unsafe_glyph(b));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // The check turns down what it should.
    for &c in REJECTED {
        assert!(unsafe_glyph(c).is_some(), "{c:?} passes");
    }
}

/// Every motif builds, every piece has the size its place needs, and no
/// cell of art holds more than two keys (the packer would drop the rest).
#[test]
fn every_motif_fits_its_places() {
    let (sc, sr) = (STRIP_COLS as usize, STRIP_ROWS as usize);
    assert_eq!(MOTIFS.len(), 8);
    for m in MOTIFS.iter() {
        let name = m.name;
        for p in [&m.top, &m.bottom] {
            assert_eq!(p.rows, sr, "{name}: top and bottom are {sr} rows");
        }
        assert_eq!(m.bottom.cols, m.top.cols, "{name}: bottom and top widths");
        for p in [&m.left, &m.right] {
            assert_eq!(p.cols, sc, "{name}: sides are {sc} columns");
        }
        for p in &m.corners {
            assert_eq!((p.cols, p.rows), (sc, sr), "{name}: corner size");
        }
        for p in m.medallion.iter().flatten() {
            assert_eq!(p.rows, sr, "{name}: medallion");
        }
        for p in m.side_medallion.iter().flatten() {
            assert_eq!(p.cols, sc, "{name}: side medallion");
        }
        for p in m.pieces() {
            for cy in 0..p.rows {
                for cx in 0..p.cols {
                    let (px, _) = piece_cell(p, cx, cy);
                    let mut keys = px.to_vec();
                    keys.sort_unstable();
                    keys.dedup();
                    assert!(keys.len() <= 2, "{name}: cell ({cx}, {cy}) has {keys:?}");
                }
            }
        }
    }
}

/// Every edge length from short to long, odd and even, with and without
/// a medallion: the edge is the tile laid from the middle out and cut off
/// at the ends, or for a whole-tile motif stopped at the last whole tile.
#[test]
fn edges_clip_cleanly_at_odd_lengths() {
    for len in 1..=70 {
        for tile in [1, 3, 4, 7, 16] {
            for medallion in [0, 5, 8] {
                for mirror in [false, true] {
                    for whole in [false, true] {
                        check_edge(len, tile, medallion, mirror, whole);
                    }
                }
            }
        }
    }
}

fn check_edge(len: usize, tile: usize, medallion: usize, mirror: bool, whole: bool) {
    let e = edge(len, tile, medallion, mirror, whole);
    let what = format!("len {len} tile {tile} medallion {medallion} mirror {mirror} whole {whole}");
    assert_eq!(e.len(), len, "{what}");
    let medallion = if medallion + 2 <= len { medallion } else { 0 };
    let (before, after) = if medallion > 0 {
        let m0 = (len - medallion) / 2;
        for k in 0..medallion {
            assert_eq!(e[m0 + k], Slot::Medallion { at: k }, "{what}");
        }
        (m0, m0 + medallion)
    } else {
        (len / 2, len / 2)
    };
    // After the middle: the tile from its first column.
    let n = len - after;
    for k in 0..n {
        let drawn = !whole || k < n / tile * tile;
        let want = drawn.then_some(Slot::Tile {
            at: k % tile,
            mirrored: false,
        });
        assert_eq!(
            e[after + k],
            want.unwrap_or(Slot::Empty),
            "{what}: cell {}",
            after + k
        );
    }
    // Before it: the same mirrored, or the tile carried on backwards.
    let shared = (medallion == 0 && len % 2 == 1) as usize;
    for k in 0..before {
        let i = before - 1 - k;
        let want = if mirror {
            let k = k + shared;
            let drawn = !whole || k < (before + shared) / tile * tile;
            drawn.then_some(Slot::Tile {
                at: k % tile,
                mirrored: true,
            })
        } else {
            let drawn = !whole || k < before / tile * tile;
            drawn.then_some(Slot::Tile {
                at: tile - 1 - k % tile,
                mirrored: false,
            })
        };
        assert_eq!(e[i], want.unwrap_or(Slot::Empty), "{what}: cell {i}");
    }
}

/// The six pixels and the glyph of cell (cx, cy) of a piece.
fn piece_cell(p: &Piece, cx: usize, cy: usize) -> ([u8; 6], Option<Glyph>) {
    let px = std::array::from_fn(|k| p.pixel(cx * 2 + k % 2, cy * 3 + k / 2));
    (px, p.glyph(cx, cy))
}

/// The same for a cell of a drawn border.
fn canvas_cell(cv: &Canvas, cx: usize, cy: usize) -> ([u8; 6], Option<Glyph>) {
    (cv.fb.cell(cx, cy, CLEAR), cv.glyphs[cy * cv.cols + cx])
}

/// Drawn at widths that cut the tile anywhere, the top and bottom edges
/// show exactly the cells [`edge`] lays out, and nothing where it lays
/// none.
#[test]
fn strips_draw_their_tiles_cell_for_cell() {
    let (sc, sr) = (STRIP_COLS as usize, STRIP_ROWS as usize);
    let h = 12;
    for m in MOTIFS.iter() {
        for w in [17u16, 23, 31, 45, 72, 73] {
            let cv = draw(m, w, h as u16, false);
            let mlen = m.medallion.as_ref().map_or(0, |p| p[0].cols);
            let slots = edge(w as usize - 2 * sc, m.top.cols, mlen, m.mirror, m.whole);
            for (i, slot) in slots.iter().enumerate() {
                for (piece, medal, y0) in [
                    (&m.top, m.medallion.as_ref().map(|p| &p[0]), 0),
                    (&m.bottom, m.medallion.as_ref().map(|p| &p[1]), h - sr),
                ] {
                    for r in 0..sr {
                        let want = match *slot {
                            Slot::Empty => ([CLEAR; 6], None),
                            Slot::Tile {
                                at,
                                mirrored: false,
                            } => piece_cell(piece, at, r),
                            Slot::Tile { at, mirrored: true } => {
                                piece_cell(&piece.mirror_x(), piece.cols - 1 - at, r)
                            }
                            Slot::Medallion { at } => piece_cell(medal.unwrap(), at, r),
                        };
                        let got = canvas_cell(&cv, sc + i, y0 + r);
                        assert_eq!(
                            got,
                            want,
                            "{} w {w}: cell {} row {}",
                            m.name,
                            sc + i,
                            y0 + r
                        );
                    }
                }
            }
        }
    }
}

/// The four corner pieces land in the four corners, the right ones the
/// mirror images of the left.
#[test]
fn corners_land_at_the_four_corners() {
    let (sc, sr) = (STRIP_COLS as usize, STRIP_ROWS as usize);
    for m in MOTIFS.iter() {
        assert_eq!(m.corners[1], m.corners[0].mirror_x(), "{}", m.name);
        assert_eq!(m.corners[3], m.corners[2].mirror_x(), "{}", m.name);
        for (w, h) in [(72u16, 26u16), (53, 19), (9, 5)] {
            let cv = draw(m, w, h, false);
            let (w, h) = (w as usize, h as usize);
            let at = [(0, 0), (w - sc, 0), (0, h - sr), (w - sc, h - sr)];
            for (corner, (x0, y0)) in m.corners.iter().zip(at) {
                for cy in 0..sr {
                    for cx in 0..sc {
                        assert_eq!(
                            canvas_cell(&cv, x0 + cx, y0 + cy),
                            piece_cell(corner, cx, cy),
                            "{} {w}×{h}: corner at ({x0}, {y0}), cell ({cx}, {cy})",
                            m.name
                        );
                    }
                }
            }
        }
    }
}

/// The border writes only its strips: never the gap, never the board,
/// never outside its rect.
#[test]
fn the_border_draws_only_in_its_strips() {
    let screen = Rect::new(0, 0, 90, 32);
    let outer = Rect::new(5, 3, 72, 26);
    let inner = Rect::new(
        outer.x + STRIP_COLS,
        outer.y + STRIP_ROWS,
        outer.width - 2 * STRIP_COLS,
        outer.height - 2 * STRIP_ROWS,
    );
    for smooth in [false, true] {
        for motif in 0..MOTIFS.len() {
            let name = MOTIFS[motif].name;
            let mut buf = Buffer::empty(screen);
            buf.set_style(screen, Style::new().bg(Color::Black));
            for y in 0..screen.height {
                for x in 0..screen.width {
                    buf[(x, y)].set_char('Z');
                }
            }
            let before = buf.clone();
            BorderWidget {
                motif,
                palette: truecolor(),
                smooth,
            }
            .render(outer, &mut buf);
            let mut drawn = 0;
            for y in 0..screen.height {
                for x in 0..screen.width {
                    if buf[(x, y)] != before[(x, y)] {
                        drawn += 1;
                        let p = (x, y).into();
                        let in_strip = outer.contains(p) && !inner.contains(p);
                        assert!(in_strip, "{name}: drew at ({x}, {y})");
                    }
                }
            }
            assert!(drawn > 100, "{name}: drew only {drawn} cells");
        }
    }
}

#[test]
fn each_game_deals_every_motif_and_never_repeats_one() {
    let n = MOTIFS.len();
    let mut orders = std::collections::HashSet::new();
    for seed in [0, 7, 42, 0x5eed, u64::MAX] {
        let order: Vec<usize> = (1..=n as u32).map(|l| motif_for(seed, l)).collect();
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..n).collect::<Vec<_>>(), "seed {seed}");
        for level in 1..=40 {
            assert_ne!(
                motif_for(seed, level),
                motif_for(seed, level + 1),
                "seed {seed}"
            );
            assert_eq!(motif_for(seed, level), motif_for(seed, level + n as u32));
        }
        orders.insert(order);
    }
    assert!(orders.len() > 1, "the seed shuffles the order");
}

/// The border inks stand out on the screen's black, and from each other,
/// wherever schemes show.
#[test]
fn every_border_ink_shows_on_the_black_screen() {
    for (depth, theme) in [
        (ColorDepth::TrueColor, Theme::Color),
        (ColorDepth::Ansi256, Theme::Color),
        (ColorDepth::Ansi16, Theme::Color),
        (ColorDepth::TrueColor, Theme::Green),
        (ColorDepth::Ansi256, Theme::Green),
        (ColorDepth::Ansi16, Theme::Green),
    ] {
        for k in 0..SCHEMES.len() as u8 {
            let w = BorderWidget {
                motif: 0,
                palette: Palette::new(depth, theme).with_scheme(k),
                smooth: false,
            };
            for key in ['d', 'm', 'l', 'a', 'w'] {
                let c = w.ink_color(ink(key).unwrap());
                assert_ne!(c, Color::Black, "{depth:?} {theme:?} {k} '{key}'");
                assert_ne!(c, Color::Reset, "{depth:?} {theme:?} {k} '{key}'");
            }
        }
    }
}

#[test]
fn border_inks_show_on_black() {
    use crate::gfx::palette::{luma, xterm_rgb};
    let rgb = |c: Color| match c {
        Color::Rgb(r, g, b) => [r, g, b],
        Color::Indexed(n) => xterm_rgb(n),
        other => panic!("{other:?}"),
    };
    for (depth, theme) in [
        (ColorDepth::TrueColor, Theme::Color),
        (ColorDepth::Ansi256, Theme::Color),
        (ColorDepth::TrueColor, Theme::Green),
        (ColorDepth::Ansi256, Theme::Green),
    ] {
        for k in 0..SCHEMES.len() as u8 {
            let p = Palette::new(depth, theme).with_scheme(k);
            let [light, accent] = [idx::BORDER_LIGHT, idx::BORDER_ACCENT].map(|i| p.color(i));
            assert_ne!(light, accent, "{depth:?} {theme:?} {k}");
            for c in [light, accent, p.color(idx::MEDIUM_BLUE)] {
                assert!(luma(rgb(c)) >= 60, "{depth:?} {theme:?} {k}: {c:?}");
            }
        }
    }
    let p = Palette::new(ColorDepth::Ansi16, Theme::Color);
    assert_eq!(
        [idx::BORDER_LIGHT, idx::BORDER_ACCENT].map(|i| p.color(i)),
        [Color::Cyan, Color::LightYellow]
    );
    let p = Palette::new(ColorDepth::Ansi16, Theme::Green);
    assert_eq!(
        [idx::BORDER_LIGHT, idx::BORDER_ACCENT].map(|i| p.color(i)),
        [Color::Green, Color::LightGreen]
    );
}

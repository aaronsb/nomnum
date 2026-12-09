//! The border motifs as text art. Original art, drawn for this game.
//!
//! Each piece has two layers:
//!
//! - **Pixels**, `px`: rows of sextant pixels, two to a terminal cell
//!   across and three down, so a piece `c` cells wide and `r` tall has
//!   `r × 3` rows of `c × 2` keys. Keys: `.` transparent, `d` the
//!   scheme's board colour, `m` its grid-line colour, `l` the light border
//!   ink, `a` the accent, `w` white. The packer keeps two colours a cell,
//!   so keep each 2×3 block to two keys (`.` counts).
//! - **Glyphs**, `glyphs`: one row of characters per cell row, one
//!   character per cell; a space or `.` is none. A glyph is drawn in the
//!   ink [`MotifArt::glyph_inks`] gives it, over whatever background the
//!   pixels give its cell, so leave its pixels empty (or one solid key
//!   for a coloured ground). Only single-width, never-emoji characters
//!   (see the vetted list in the tests); an empty slice is no glyphs.
//!
//! Sizes: the top strip and medallion are [`STRIP_ROWS`] cells tall, any
//! length; the side strip and side medallion [`STRIP_COLS`] wide; the
//! corner exactly `STRIP_COLS × STRIP_ROWS`. The top strip's first row is
//! the outer edge, the side strip's first column too. Unless a motif says
//! otherwise the bottom is the top upside down, the right side the left
//! in a mirror, and the other corners the top-left's mirror images.
//!
//! To add a motif, draw its pieces here and append it to [`MOTIFS`]: the
//! tests check every piece's size, keys and glyphs.
//!
//! [`STRIP_ROWS`]: super::STRIP_ROWS
//! [`STRIP_COLS`]: super::STRIP_COLS

/// One piece's two layers.
#[derive(Clone, Copy, Debug)]
pub struct Art {
    pub px: &'static [&'static str],
    pub glyphs: &'static [&'static str],
}

/// A motif as drawn.
#[derive(Clone, Copy, Debug)]
pub struct MotifArt {
    pub name: &'static str,
    /// The ink of each glyph the art uses, as a pixel key.
    pub glyph_inks: &'static [(char, char)],
    /// The top edge's tile.
    pub top: Art,
    /// The bottom edge's tile; `None` turns the top upside down.
    pub bottom: Option<Art>,
    /// The left edge's tile; `None` turns the top on its side (pixel art
    /// only, a multiple of three cells long).
    pub side: Option<Art>,
    /// The top-left corner.
    pub corner: Art,
    /// The bottom-left corner; `None` turns the top-left upside down.
    pub bottom_corner: Option<Art>,
    /// In the middle of the top edge, and of the bottom (upside down
    /// unless the motif has its own bottom).
    pub medallion: Option<Art>,
    /// In the middle of the left edge, and mirrored on the right.
    pub side_medallion: Option<Art>,
    /// Mirror each edge about its middle.
    pub mirror: bool,
    /// Leave out tiles the corners would cut short.
    pub whole: bool,
    /// With the "Smooth edges" setting on, smooth diagonal edges with
    /// mosaics against this pixel key: `.` for the screen, or an ink the
    /// art uses as a ground (the leading of stained glass). `None` keeps
    /// blocky art (pieces, pipes) square.
    pub smooth: Option<char>,
}

const NO_GLYPHS: &[&str] = &[];

/// A curling vine: a pixel stem, floral-heart leaves and florettes.
#[rustfmt::skip]
const VINES: MotifArt = MotifArt {
    name: "vines",
    glyph_inks: &[('❦', 'l'), ('✿', 'a'), ('❀', 'a')],
    top: Art {
        px: &[
            "................................",
            "................................",
            "mmmmmmmm........mmmmmmmm........",
            "........mmmmmmmm........mmmmmmmm",
            "................................",
            "................................",
        ],
        glyphs: &[".....✿.......❦..", ".❦.......❀......"],
    },
    bottom: None,
    side: Some(Art {
        px: &[
            "...m....",
            "...m....",
            "...m....",
            "...m....",
            "...m....",
            "...m....",
            "....m...",
            "....m...",
            "....m...",
            "....m...",
            "....m...",
            "....m...",
        ],
        glyphs: &["..❦.", "....", ".✿..", "...."],
    }),
    corner: Art {
        px: &[
            "........",
            "........",
            "........",
            "...mmmmm",
            "...m....",
            "...m....",
        ],
        glyphs: &[".❀❦.", "...."],
    },
    bottom_corner: None,
    medallion: Some(Art {
        px: &[
            "..............",
            "..............",
            "mmmmm....mmmmm",
            ".....mmmm.....",
            "..............",
            "..............",
        ],
        glyphs: &["..❦.❦..", "..❀✿❀.."],
    }),
    side_medallion: None,
    mirror: true,
    whole: false,
    smooth: None,
};

/// Florettes on short stems, standing on a line of ground.
#[rustfmt::skip]
const FLOWERS: MotifArt = MotifArt {
    name: "flowers",
    glyph_inks: &[('✿', 'a'), ('❀', 'l'), ('❁', 'a')],
    top: FLOWER_BED,
    bottom: Some(FLOWER_BED),
    side: Some(Art {
        px: &[
            ".......m",
            "....mmmm",
            ".....m.m",
            ".......m",
            ".......m",
            ".......m",
            ".......m",
            "....mmmm",
            "....m..m",
            ".......m",
            ".......m",
            ".......m",
        ],
        glyphs: &[".✿..", "....", ".❀..", "...."],
    }),
    corner: Art {
        px: &[
            "........",
            "........",
            "........",
            "....m...",
            "...mm...",
            "mmmmmmmm",
        ],
        glyphs: &["..❁.", "...."],
    },
    bottom_corner: Some(Art {
        px: &[
            ".......m",
            ".......m",
            ".......m",
            "....m..m",
            "...mm..m",
            "mmmmmmmm",
        ],
        glyphs: &["..❁.", "...."],
    }),
    medallion: Some(Art {
        px: &[
            "..............",
            "..............",
            "..............",
            "..m.m.m.m.m...",
            ".mm.m.mmm.mm..",
            "mmmmmmmmmmmmmm",
        ],
        glyphs: &[".✿❀❁❀✿.", "......."],
    }),
    side_medallion: None,
    mirror: true,
    whole: false,
    smooth: None,
};

/// The flower motif's top and bottom: upright on both.
#[rustfmt::skip]
const FLOWER_BED: Art = Art {
    px: &[
        "............",
        "............",
        "............",
        "..m......m..",
        ".mm......mm.",
        "mmmmmmmmmmmm",
    ],
    glyphs: &[".✿..❀.", "......"],
};

/// Plumbing: a fat pixel pipe along the board with couplings, and a
/// thin box-drawn line beside it, joined at each coupling.
#[rustfmt::skip]
const PIPES: MotifArt = MotifArt {
    name: "pipes",
    glyph_inks: &[
        ('━', 'm'),
        ('┃', 'm'),
        ('┳', 'm'),
        ('┣', 'm'),
        ('┏', 'm'),
        ('◉', 'd'),
    ],
    top: Art {
        px: &[
            "................",
            "................",
            "................",
            "llllllllllllaall",
            "llllllllllllaall",
            "mmmmmmmmmmmmaamm",
        ],
        glyphs: &["━━━━━━┳━", "........"],
    },
    bottom: None,
    side: Some(Art {
        px: &[
            "....llm.",
            "....llm.",
            "....llm.",
            "....llm.",
            "....llm.",
            "....llm.",
            "....llm.",
            "....llm.",
            "....llm.",
            "....aaa.",
            "....aaa.",
            "....aaa.",
        ],
        glyphs: &[".┃..", ".┃..", ".┃..", ".┣.."],
    }),
    corner: Art {
        px: &[
            "........",
            "........",
            "........",
            "....aaaa",
            "....aaaa",
            "....aaaa",
        ],
        glyphs: &[".┏━━", ".┃.."],
    },
    bottom_corner: None,
    medallion: Some(Art {
        px: &[
            "............",
            "............",
            "............",
            "llllaaaallll",
            "llllaaaallll",
            "mmmmaaaammmm",
        ],
        glyphs: &["━━┳┳━━", "..◉◉.."],
    }),
    side_medallion: None,
    mirror: true,
    whole: false,
    smooth: None,
};

/// A wall of falling-block pieces, two rows deep: L and J, two long
/// bars and a square, each piece's blocks joined and a gap between
/// pieces. The sides are the same pieces stood on end; a square in each
/// corner.
#[rustfmt::skip]
const TETROMINOES: MotifArt = MotifArt {
    name: "tetrominoes",
    glyph_inks: &[],
    top: Art {
        px: &[
            "aaaaaaaaaaa.mmm.lllllllllllllll.mmmmmmm.",
            "aaaaaaaaaaa.mmm.lllllllllllllll.mmmmmmm.",
            "aaa.........mmm.................mmmmmmm.",
            "aaa.mmmmmmmmmmm.aaaaaaaaaaaaaaa.mmmmmmm.",
            "aaa.mmmmmmmmmmm.aaaaaaaaaaaaaaa.mmmmmmm.",
            "........................................",
        ],
        glyphs: NO_GLYPHS,
    },
    bottom: None,
    side: Some(Art {
        px: &[
            "aaaaaaa.",
            "aaaaaaa.",
            "aaa.....",
            "aaa.mmm.",
            "aaa.mmm.",
            "aaa.mmm.",
            "aaa.mmm.",
            "aaa.mmm.",
            "....mmm.",
            "mmmmmmm.",
            "mmmmmmm.",
            "........",
            "lll.aaa.",
            "lll.aaa.",
            "lll.aaa.",
            "lll.aaa.",
            "lll.aaa.",
            "lll.aaa.",
            "lll.aaa.",
            "lll.aaa.",
            "lll.aaa.",
            "lll.aaa.",
            "lll.aaa.",
            "........",
            "mmmmmmm.",
            "mmmmmmm.",
            "mmmmmmm.",
            "mmmmmmm.",
            "mmmmmmm.",
            "........",
        ],
        glyphs: NO_GLYPHS,
    }),
    corner: Art {
        px: &[
            "lllllll.",
            "lllllll.",
            "lllllll.",
            "lllllll.",
            "lllllll.",
            "........",
        ],
        glyphs: NO_GLYPHS,
    },
    bottom_corner: None,
    medallion: None,
    side_medallion: None,
    mirror: false,
    whole: false,
    smooth: None,
};

/// Bats on the wing among the stars, a full moon in each corner.
#[rustfmt::skip]
const BATS: MotifArt = MotifArt {
    name: "bats",
    glyph_inks: &[('✦', 'a'), ('✧', 'l')],
    top: Art {
        px: &[
            "..............l..l..............",
            "......l.......llll.......l......",
            "......lll....llllll....lll......",
            ".......llllllllllllllllll.......",
            "........llll.llllll.llll........",
            ".........l..l..ll..l..l.........",
        ],
        glyphs: &[".✦..............", "..............✧."],
    },
    bottom: None,
    side: Some(Art {
        px: &[
            "........",
            "........",
            "........",
            "........",
            "l..ll..l",
            "ll.ll.ll",
            "llllllll",
            ".l.ll.l.",
            "........",
        ],
        glyphs: &["..✦.", "....", "...."],
    }),
    corner: Art {
        px: &[
            "..wwww..",
            ".wwlwww.",
            "wwwwwwww",
            "wwwwwwww",
            ".wwwlww.",
            "..wwww..",
        ],
        glyphs: NO_GLYPHS,
    },
    bottom_corner: None,
    medallion: None,
    side_medallion: None,
    mirror: true,
    whole: true,
    smooth: Some('.'),
};

/// The tree motif's top and bottom: upright on both.
#[rustfmt::skip]
const ORCHARD: Art = Art {
    px: &[
        "..mm.....llll...",
        ".mmmm...llalll..",
        "..mm....llllll..",
        ".mmmm....llll...",
        "mmmmmm....dd....",
        "..dd......dd....",
    ],
    glyphs: NO_GLYPHS,
};

/// The tree motif's corners: a big apple tree.
#[rustfmt::skip]
const APPLE_TREE: Art = Art {
    px: &[
        "..mmmm..",
        ".mmmmam.",
        "mmammmmm",
        ".mmmmmm.",
        "....dd..",
        "....dd..",
    ],
    glyphs: NO_GLYPHS,
};

/// A row of pines and round trees; a cottage in the middle.
#[rustfmt::skip]
const TREES: MotifArt = MotifArt {
    name: "trees",
    glyph_inks: &[],
    top: ORCHARD,
    bottom: Some(ORCHARD),
    side: Some(Art {
        px: &[
            "..mm....",
            ".mmmm...",
            "..mm....",
            ".mmmm...",
            "mmmmmm..",
            "..dd....",
            ".llll...",
            "llalll..",
            "llllll..",
            ".llll...",
            "..dd....",
            "..dd....",
        ],
        glyphs: NO_GLYPHS,
    }),
    corner: APPLE_TREE,
    bottom_corner: Some(APPLE_TREE),
    medallion: Some(Art {
        px: &[
            "......aaaa......",
            "....aaaaaaaa....",
            "..aaaaaaaaaaaa..",
            "...llllllllll...",
            "...lallllddll...",
            "...llllllddll...",
        ],
        glyphs: NO_GLYPHS,
    }),
    side_medallion: None,
    mirror: false,
    whole: true,
    smooth: None,
};

/// Harlequin glass: diamonds of three colours on dark leading.
#[rustfmt::skip]
const STAINED_GLASS: MotifArt = MotifArt {
    name: "stained glass",
    glyph_inks: &[],
    top: Art {
        px: &[
            "ddddaaddddddllddddddmmdd",
            "dddaaaaddddllllddddmmmmd",
            "ddaaaaaaddllllllddmmmmmm",
            "ddaaaaaaddllllllddmmmmmm",
            "dddaaaaddddllllddddmmmmd",
            "ddddaaddddddllddddddmmdd",
        ],
        glyphs: NO_GLYPHS,
    },
    bottom: None,
    side: None,
    corner: Art {
        px: &[
            "dddwwddd",
            "ddwwwwdd",
            "dwwwwwwd",
            "dwwwwwwd",
            "ddwwwwdd",
            "dddwwddd",
        ],
        glyphs: NO_GLYPHS,
    },
    bottom_corner: None,
    medallion: None,
    side_medallion: None,
    mirror: true,
    whole: false,
    smooth: Some('d'),
};

/// A dry-stone wall of round boulders, lit from above on the top and
/// bottom and from the left down the sides; gems in the corners and the
/// middle.
#[rustfmt::skip]
const ROCKS: MotifArt = MotifArt {
    name: "rocks",
    glyph_inks: &[('✦', 'a')],
    top: Art {
        px: &[
            "..llll....mm....llllll....mm..",
            ".llllll..mmmm..llllllll..mmmm.",
            "llllllllmmmmmmllllllllllmmmmmm",
            "mmmmmmmmddddddmmmmmmmmmmdddddd",
            ".mmmmmm..dddd..mmmmmmmm..dddd.",
            "..mmmm....dd....mmmmmm....dd..",
        ],
        glyphs: NO_GLYPHS,
    },
    bottom: None,
    side: Some(Art {
        px: &[
            "..llmm..",
            ".lllmmm.",
            "llllmmmm",
            "llllmmmm",
            ".lllmmm.",
            "..llmm..",
            "..mmdd..",
            ".mmmddd.",
            "mmmmdddd",
            "mmmmdddd",
            "mmmmdddd",
            "mmmmdddd",
            "mmmmdddd",
            ".mmmddd.",
            "..mmdd..",
        ],
        glyphs: NO_GLYPHS,
    }),
    corner: Art {
        px: &[
            "..llll..",
            ".llllll.",
            "llllllll",
            "mmmmmmmm",
            ".mmmmmm.",
            "..mmmm..",
        ],
        glyphs: &[".✦..", "...."],
    },
    bottom_corner: None,
    medallion: Some(Art {
        px: &[
            "..llllllll..",
            ".llllllllll.",
            "llllllllllll",
            "mmmmmmmmmmmm",
            ".mmmmmmmmmm.",
            "..mmmmmmmm..",
        ],
        glyphs: &["..✦...", "...✦.."],
    }),
    side_medallion: None,
    mirror: true,
    whole: false,
    smooth: Some('.'),
};

/// Every motif, in no particular order: [`super::motif_for`] shuffles.
pub const MOTIFS: [MotifArt; 8] = [
    VINES,
    FLOWERS,
    PIPES,
    TETROMINOES,
    BATS,
    TREES,
    STAINED_GLASS,
    ROCKS,
];

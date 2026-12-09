//! Big blocky letters for "LEVEL 3", "PAUSED", "GAME OVER" and the names
//! on the Meet the Snarks screen's field notes: a 5-pixel
//! tall font packed two pixel rows per terminal row with half blocks, so
//! each line of big text is 3 rows tall. Plain block characters, so it
//! reads in any font.

use ratatui::text::Line;

fn glyph(c: char) -> &'static [&'static str; 5] {
    match c.to_ascii_uppercase() {
        '0' => &["###", "#.#", "#.#", "#.#", "###"],
        '1' => &[".#.", "##.", ".#.", ".#.", "###"],
        '2' => &["###", "..#", "###", "#..", "###"],
        '3' => &["###", "..#", ".##", "..#", "###"],
        '4' => &["#.#", "#.#", "###", "..#", "..#"],
        '5' => &["###", "#..", "###", "..#", "###"],
        '6' => &["###", "#..", "###", "#.#", "###"],
        '7' => &["###", "..#", ".#.", ".#.", ".#."],
        '8' => &["###", "#.#", "###", "#.#", "###"],
        '9' => &["###", "#.#", "###", "..#", "###"],
        'A' => &["###", "#.#", "###", "#.#", "#.#"],
        'B' => &["##.", "#.#", "##.", "#.#", "##."],
        'C' => &["###", "#..", "#..", "#..", "###"],
        'D' => &["##.", "#.#", "#.#", "#.#", "##."],
        'E' => &["###", "#..", "##.", "#..", "###"],
        'F' => &["###", "#..", "##.", "#..", "#.."],
        'G' => &["###", "#..", "#.#", "#.#", "###"],
        'H' => &["#.#", "#.#", "###", "#.#", "#.#"],
        'I' => &["###", ".#.", ".#.", ".#.", "###"],
        'J' => &["..#", "..#", "..#", "#.#", "###"],
        'K' => &["#.#", "#.#", "##.", "#.#", "#.#"],
        'L' => &["#..", "#..", "#..", "#..", "###"],
        'M' => &["#...#", "##.##", "#.#.#", "#...#", "#...#"],
        'N' => &["#..#", "##.#", "#.##", "#..#", "#..#"],
        'O' => &["###", "#.#", "#.#", "#.#", "###"],
        'P' => &["###", "#.#", "###", "#..", "#.."],
        'R' => &["###", "#.#", "##.", "#.#", "#.#"],
        'S' => &["###", "#..", "###", "..#", "###"],
        'T' => &["###", ".#.", ".#.", ".#.", ".#."],
        'U' => &["#.#", "#.#", "#.#", "#.#", "###"],
        'V' => &["#.#", "#.#", "#.#", "#.#", ".#."],
        'W' => &["#...#", "#...#", "#.#.#", "##.##", "#...#"],
        'Y' => &["#.#", "#.#", "###", ".#.", ".#."],
        'Z' => &["###", "..#", ".#.", "#..", "###"],
        '!' => &["#", "#", "#", ".", "#"],
        _ => &["..", "..", "..", "..", ".."],
    }
}

/// `text` as big letters: three lines, one column between letters.
pub fn big(text: &str) -> [String; 3] {
    let mut pixels: [String; 5] = Default::default();
    for (i, c) in text.chars().enumerate() {
        for (row, bits) in pixels.iter_mut().zip(glyph(c)) {
            if i > 0 {
                row.push('.');
            }
            row.push_str(bits);
        }
    }
    let pair = |top: &str, bottom: Option<&str>| -> String {
        let bottom: Vec<char> = bottom.map(|b| b.chars().collect()).unwrap_or_default();
        top.chars()
            .enumerate()
            .map(|(x, t)| {
                let b = bottom.get(x).copied().unwrap_or('.');
                match (t == '#', b == '#') {
                    (true, true) => '█',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (false, false) => ' ',
                }
            })
            .collect()
    };
    [
        pair(&pixels[0], Some(&pixels[1])),
        pair(&pixels[2], Some(&pixels[3])),
        pair(&pixels[4], None),
    ]
}

/// Big text as styled lines.
pub fn big_lines(text: &str, style: ratatui::style::Style) -> Vec<Line<'static>> {
    big(text)
        .into_iter()
        .map(|s| Line::styled(s, style))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_one() {
        assert_eq!(
            big("L1"),
            ["█   ▄█ ".to_string(), "█    █ ".into(), "▀▀▀ ▀▀▀".into()]
        );
    }

    #[test]
    fn every_glyph_is_rectangular() {
        for c in "0123456789ABCDEFGHIJKLMNOPRSTUVWYZ! ".chars() {
            let g = glyph(c);
            assert!(g.iter().all(|r| r.len() == g[0].len()), "{c}");
        }
        let lines = big("GAME OVER");
        assert!(
            lines
                .iter()
                .all(|l| l.chars().count() == lines[0].chars().count())
        );
    }
}

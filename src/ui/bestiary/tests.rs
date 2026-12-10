//! Meet the Snarks: the screen, the field notes and their portraits.

use ratatui::style::Color;

use super::*;
use crate::game::{Ability, SnarkKind};
use crate::gfx::Theme;
use crate::gfx::palette::ColorDepth;
use crate::gfx::scene::lens::RIM_INK;
use crate::ui::bigtext::big;
use crate::ui::snapshot::{assert_snapshot, text};
use nomnum_tuning::Challenge;

const NORMAL: BoardLayout = BoardLayout {
    grid_w: 6,
    grid_h: 5,
};

/// Every specimen, in the order the notes list them.
fn every_specimen() -> Vec<Specimen> {
    let mut all: Vec<Specimen> = SnarkKind::ALL.into_iter().map(Specimen::Snark).collect();
    all.extend(Ability::ALL.into_iter().map(Specimen::Ability));
    all.push(Specimen::Reviver);
    all.extend(PowerUp::ALL.into_iter().map(Specimen::PowerUp));
    all.push(Specimen::Friend);
    all
}

fn field() -> Menagerie {
    Menagerie::new(6, 5, &Tuning::default(), 7)
}

/// The screen at `w × h`, the notes for `notes` open for `open` seconds.
fn screen(
    w: u16,
    h: u16,
    palette: &Palette,
    notes: Option<(Specimen, f32)>,
    smooth: bool,
) -> Buffer {
    let st = UiStyle::new(Theme::Color);
    let field = field();
    let tuning = Tuning::default();
    let view = BestiaryView {
        field: &field,
        layout: NORMAL,
        palette,
        tuning: &tuning,
        time: 0.0,
        smooth,
        notes,
        style: &st,
    };
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    render(area, &mut buf, &view);
    buf
}

fn truecolor() -> Palette {
    Palette::new(ColorDepth::TrueColor, Theme::Color)
}

/// The words of each specimen's notes, as one string.
fn words(spec: Specimen, t: &Tuning) -> String {
    let n = notes(spec, t);
    let mut all = vec![n.aka];
    all.extend(
        n.facts
            .into_iter()
            .map(|(label, text)| format!("{label}: {text}")),
    );
    all.push(format!("{}: {}", n.tip.0, n.tip.1));
    // The notes keep a difficulty and its level together with no-break
    // spaces.
    all.join("\n").replace('\u{a0}', " ")
}

fn line_text(line: &Line) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

/// Every specimen's notes fit their box: the name in big letters and
/// the line under it across the box, the facts beside the portrait, the
/// tip under them; and on an 80×24 screen every line of them shows.
#[test]
fn every_note_fits_its_box() {
    let st = UiStyle::new(Theme::Color);
    let palette = truecolor();
    let inner = NOTES_W - 2 - 1;
    for spec in every_specimen() {
        let n = notes(spec, &Tuning::default());
        assert!(
            big(n.name)[0].chars().count() <= usize::from(inner),
            "{spec:?} name"
        );
        assert!(n.aka.chars().count() <= usize::from(inner), "{spec:?} aka");
        let (facts, tip) = laid_out(&n, &st);
        assert!(
            facts.len() <= FACT_ROWS,
            "{spec:?}: {} fact rows",
            facts.len()
        );
        assert!(tip.len() <= TIP_ROWS, "{spec:?}: {} tip rows", tip.len());
        for line in &facts {
            assert!(line.width() <= usize::from(FACTS_W), "{spec:?}: {line:?}");
        }
        for line in &tip {
            assert!(line.width() <= usize::from(TIP_W), "{spec:?}: {line:?}");
        }
        let shown = text(&screen(80, 24, &palette, Some((spec, 0.0)), false));
        for line in facts.iter().chain(&tip) {
            let want = line_text(line);
            assert!(shown.contains(want.trim()), "{spec:?}: {want:?}\n{shown}");
        }
        assert!(shown.contains(&n.aka), "{spec:?}");
    }
}

/// The notes read their numbers from the tuning: the defaults say what
/// the design says, and a tuned number changes the text.
#[test]
fn the_notes_follow_the_tuning() {
    let t = Tuning::default();
    let says = |spec, t: &Tuning, what: &str| {
        let w = words(spec, t);
        assert!(w.contains(what), "{spec:?} should say {what:?}:\n{w}");
    };
    use Specimen::*;
    says(
        Snark(SnarkKind::Drifter),
        &t,
        "a step every 1.03 s at level 1, 0.4 s at level 10",
    );
    says(Snark(SnarkKind::Drifter), &t, "floater, from level 1");
    says(
        Snark(SnarkKind::Drifter),
        &t,
        "Can learn: ? at 6, ~ at 7, ! at 8, ^ at 9 on Normal; sooner on Hard and Extra hard",
    );
    says(
        Snark(SnarkKind::Stalker),
        &t,
        "a step every 1.25 s at level 3, 0.56 s at level 10",
    );
    // The pace is the one it is first met at.
    says(
        Snark(SnarkKind::Scrambler),
        &t,
        "a step every 0.82 s at level 4, 0.4 s at level 10",
    );
    // A Hopper never takes the ? that level 6 offers on Normal, and a
    // Stalker never the !.
    says(
        Snark(SnarkKind::Hopper),
        &t,
        "Can learn: ~ at 7, ! at 8, ^ at 9 on Normal; sooner on Hard and Extra hard",
    );
    says(
        Snark(SnarkKind::Stalker),
        &t,
        "Can learn: ? at 6, ~ at 7, ^ at 9 on Normal",
    );
    says(
        Snark(SnarkKind::Scrambler),
        &t,
        "Can learn: ! at 8, ^ at 9 on Normal",
    );
    says(
        Specimen::Ability(crate::game::Ability::Jumper),
        &t,
        "level 9 on Normal (Hard 7, Extra hard 6)",
    );
    says(
        Specimen::Ability(crate::game::Ability::Jumper),
        &t,
        "At 25% of its steps",
    );
    says(
        Specimen::Ability(crate::game::Ability::Wanderer),
        &t,
        "Drifters and Stalkers",
    );
    says(Reviver, &t, "1.5 cells a second");
    says(Reviver, &t, "Hard and Extra hard, from level 7");
    says(Reviver, &t, "every 15 to 25 s");
    says(PowerUp(crate::game::PowerUp::Freeze), &t, "still for 5 s");
    says(PowerUp(crate::game::PowerUp::Freeze), &t, "from level 4");
    says(
        PowerUp(crate::game::PowerUp::Peek),
        &t,
        "For 5 s, every right answer within 4 moves",
    );
    says(PowerUp(crate::game::PowerUp::Heart), &t, "up to 8");
    says(
        PowerUp(crate::game::PowerUp::Helper),
        &t,
        "2 to 7 from level 4, 2 to 11 from 7, 2 to 13 from 10",
    );
    says(Friend, &t, "a step every 0.4 s");

    let mut tuned = Tuning::default();
    tuned.difficulty.step_secs_base = 2.0;
    tuned.snarks.hopper_level = 5;
    tuned.abilities.jump_chance = 0.6;
    tuned.reviver.cells_per_sec = 2.5;
    tuned.reviver.from_difficulty = Challenge::ExtraHard;
    tuned.power_ups.freeze_secs = 7.0;
    tuned.gates.from_level = 6;
    tuned.lives.max = 9;
    tuned.power_ups.helper_step_secs = 0.25;
    tuned.abilities.normal[1].abilities = vec![crate::game::Ability::Chaser];
    says(
        Snark(SnarkKind::Drifter),
        &tuned,
        "a step every 1.93 s at level 1",
    );
    says(Snark(SnarkKind::Hopper), &tuned, "big feet, from level 5");
    // The Hopper is met at level 5 now, and level 6 offers it its !.
    says(Snark(SnarkKind::Hopper), &tuned, "at level 5, ");
    says(
        Snark(SnarkKind::Hopper),
        &tuned,
        "Can learn: ! at 6, ~ at 7, ^ at 9 on Normal",
    );
    says(
        Specimen::Ability(crate::game::Ability::Jumper),
        &tuned,
        "At 60% of its steps",
    );
    says(Reviver, &tuned, "2.5 cells a second");
    says(Reviver, &tuned, "Comes on: Extra hard, from level 7");
    says(
        PowerUp(crate::game::PowerUp::Freeze),
        &tuned,
        "still for 7 s",
    );
    says(
        PowerUp(crate::game::PowerUp::Shield),
        &tuned,
        "from level 6",
    );
    says(PowerUp(crate::game::PowerUp::Heart), &tuned, "up to 9");
    says(Friend, &tuned, "a step every 0.25 s");
}

/// Each portrait moves: some later pose differs from the first, and the
/// Jumper's shows its crouch, unlike either walk frame.
#[test]
fn every_portrait_animates() {
    let palette = truecolor();
    let draw = |spec, open: f32| {
        let area = Rect::new(0, 0, 14, 6);
        let mut buf = Buffer::empty(area);
        render_portrait(area, &mut buf, spec, &palette, open);
        text(&buf)
    };
    let frame = 1.0 / portrait::PORTRAIT_FPS;
    for spec in every_specimen() {
        let first = draw(spec, 0.0);
        let later: Vec<String> = (1..8)
            .map(|i| draw(spec, i as f32 * frame + 0.01))
            .collect();
        assert!(later.iter().any(|f| *f != first), "{spec:?} never moves");
    }
    let jumper = Specimen::Ability(crate::game::Ability::Jumper);
    let walks = [draw(jumper, 0.0), draw(jumper, frame + 0.01)];
    let crouch = draw(jumper, 4.0 * frame + 0.01);
    assert!(walks.iter().all(|w| *w != crouch), "no crouch");
}

/// The screen at 80×24: its title, the line on what is under the glass,
/// its keys and the board, none of it cut off.
#[test]
fn the_screen_at_80x24() {
    let buf = screen(80, 24, &truecolor(), None, false);
    let shown = text(&buf);
    assert!(shown.contains("Meet the Snarks"), "{shown}");
    assert!(shown.contains("Move the glass onto a creature, then press Enter."));
    assert!(shown.contains("Under the glass: Hopper"));
    assert!(shown.contains("Arrows move the glass"));
    assert!(shown.contains("Esc back"));
    assert_snapshot("bestiary", &shown);
}

/// The Drifter's field notes, for the snapshot.
#[test]
fn the_drifters_notes() {
    let buf = screen(
        80,
        24,
        &truecolor(),
        Some((Specimen::Snark(SnarkKind::Drifter), 0.0)),
        false,
    );
    let shown = text(&buf);
    assert!(shown.contains("Field notes"));
    assert!(shown.contains("Esc close the notes"));
    assert_snapshot("bestiary_drifter", &shown);
}

/// At every size, depth and theme, with smooth edges on and off, the
/// screen draws its board with the glass's brass rim on it, and the notes
/// draw over it; in 16 colours and on the green screen too.
#[test]
fn it_draws_at_every_depth_and_size() {
    for depth in [
        ColorDepth::TrueColor,
        ColorDepth::Ansi256,
        ColorDepth::Ansi16,
    ] {
        for theme in [Theme::Color, Theme::Green] {
            let palette = Palette::new(depth, theme);
            let rim = palette.color(RIM_INK);
            for (w, h) in [(80, 24), (100, 33), (120, 40)] {
                for smooth in [false, true] {
                    let buf = screen(w, h, &palette, None, smooth);
                    let has_rim = buf.content().iter().any(|c| c.fg == rim || c.bg == rim);
                    assert!(has_rim, "{depth:?} {theme:?} {w}x{h} {smooth}");
                    // The glass itself is what changes cells: the same
                    // screen with the board drawn again, without it, is
                    // not the same screen.
                    let board = play_rects(buf.area, NORMAL, true).board;
                    let mut bare = buf.clone();
                    let mut no_glass = scene(&field(), NORMAL, 0.0);
                    no_glass.lens = None;
                    SceneWidget {
                        scene: &no_glass,
                        palette: &palette,
                        smooth,
                    }
                    .render(board, &mut bare);
                    assert!(
                        buf.content() != bare.content(),
                        "the glass changes no cell: {depth:?} {theme:?} {w}x{h} {smooth}"
                    );
                    assert!(
                        buf.content().iter().all(|c| c.bg != Color::Reset),
                        "{depth:?} {theme:?} {w}x{h}"
                    );
                    let notes = Some((Specimen::Reviver, 0.5));
                    let shown = text(&screen(w, h, &palette, notes, smooth));
                    assert!(shown.contains("Field notes"), "{depth:?} {theme:?} {w}x{h}");
                }
            }
        }
    }
}

/// The board gets a border, its trees drawn in the ring round it, when
/// the window has room for one, as a Normal board in play does.
#[test]
fn a_border_when_there_is_room() {
    let palette = truecolor();
    let drawn_left_of_board = |w: u16, h: u16| {
        let buf = screen(w, h, &palette, None, false);
        let board = play_rects(buf.area, NORMAL, false).board;
        // The cells left of the board, beside it, from the screen's edge.
        (board.y..board.bottom())
            .flat_map(|y| (0..board.x).map(move |x| (x, y)))
            .filter(|&p| buf[p].symbol() != " ")
            .count()
    };
    assert!(drawn_left_of_board(100, 33) > 20);
    assert_eq!(drawn_left_of_board(80, 24), 0);
}

/// Prints every specimen's notes as they wrap, to read them over:
/// `cargo test print_notes -- --ignored --nocapture`.
#[test]
#[ignore]
fn print_notes() {
    let st = UiStyle::new(Theme::Color);
    for spec in every_specimen() {
        let n = notes(spec, &Tuning::default());
        let (facts, tip) = laid_out(&n, &st);
        println!("== {} ({} / {})  {}", n.name, facts.len(), tip.len(), n.aka);
        for l in facts.iter().chain(&tip) {
            println!("  |{}|", line_text(l));
        }
    }
}

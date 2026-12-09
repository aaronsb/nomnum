//! The gate box and the power-up effects on the message line.

use super::*;

/// The power-ups in play, for the message line: each Freeze and Peek
/// with its seconds left, and a Shield while it waits for a catch.
pub(super) fn effect_spans(e: &Effects, st: &UiStyle) -> Vec<Span<'static>> {
    let mut out = Vec::new();
    let mut add = |text: String, style| {
        out.push(Span::styled("  ·  ", st.dim));
        out.push(Span::styled(text, style));
    };
    if e.freeze_secs > 0.0 {
        add(
            format!("Freeze {} s", e.freeze_secs.ceil() as u32),
            st.accent,
        );
    }
    if e.peek_secs > 0.0 {
        add(format!("Peek {} s", e.peek_secs.ceil() as u32), st.good);
    }
    if e.shield {
        add("Shield up".to_string(), st.title);
    }
    out
}

/// Width of the bar under a gate box's answer that runs down while the
/// answer shows.
const GATE_BAR: usize = 16;

/// The gate box: the problem, the answer showing in big digits with a
/// bar that runs down until the next one, a dot for each answer in the
/// cycle, the keys, and the tries the gate has left.
pub(super) fn render_gate_box(board: Rect, buf: &mut Buffer, gate: &GateBoxView, st: &UiStyle) {
    let inner = popup(board, buf, 36, 13, "Gate", st);
    let left = ((1.0 - gate.progress) * GATE_BAR as f32).ceil() as usize;
    let bar = format!(
        "{}{}",
        "━".repeat(left.min(GATE_BAR)),
        " ".repeat(GATE_BAR - left.min(GATE_BAR))
    );
    let dots: Vec<Span> = (0..gate.count)
        .map(|i| {
            if i == gate.index {
                Span::styled("● ", st.title)
            } else {
                Span::styled("· ", st.dim)
            }
        })
        .collect();
    let tries = match gate.tries_left {
        1 => "Last try! A wrong answer seals the gate.".to_string(),
        n => format!("{n} tries before it seals."),
    };
    let mut lines = vec![
        Line::from(vec![
            Span::styled("What is ", st.text),
            Span::styled(gate.problem.clone(), st.title),
            Span::styled(" ?", st.text),
        ]),
        Line::raw(""),
    ];
    lines.extend(big_lines(&gate.showing.to_string(), st.good));
    lines.push(Line::styled(bar, st.accent));
    lines.push(Line::from(dots));
    lines.push(Line::raw(""));
    lines.push(Line::from(vec![
        Span::styled("Enter", st.accent),
        Span::styled(" take it  ·  ", st.text),
        Span::styled("Esc", st.accent),
        Span::styled(" back off", st.text),
    ]));
    lines.push(Line::styled(tries, st.dim));
    centered_lines(
        Rect {
            y: inner.y + 1,
            height: inner.height.saturating_sub(1),
            ..inner
        },
        buf,
        lines,
    );
}

#[cfg(test)]
mod tests {
    use super::super::tests::{frame, info};
    use super::*;
    use crate::ui::bigtext;
    use crate::ui::snapshot::assert_snapshot;

    /// The gate box shows the problem, the answer showing in big digits,
    /// a dot for each answer with the one showing lit, the keys, and the
    /// tries left; on the last try it says so.
    #[test]
    fn the_gate_box() {
        let gate = GateBoxView {
            problem: "7×8".into(),
            showing: 54,
            index: 1,
            count: 3,
            progress: 0.25,
            tries_left: 3,
        };
        let t = frame(80, 24, &info(), &Overlay::Gate(gate.clone()), None);
        assert!(t.contains("What is 7×8 ?"), "{t}");
        assert!(t.contains(&bigtext::big("54")[0]), "{t}");
        assert!(t.contains("·  ●  ·") || t.contains("· ● ·"), "{t}");
        assert!(t.contains("Enter take it  ·  Esc back off"), "{t}");
        assert!(t.contains("3 tries before it seals."), "{t}");
        // Under the box the footer offers only what works there.
        let footer = t.lines().rev().find(|l| !l.trim().is_empty()).unwrap();
        assert_eq!(footer.trim(), "Enter take it  ·  Esc back off", "{t}");
        assert_snapshot("play_gate", &t);
        let last = GateBoxView {
            tries_left: 1,
            ..gate
        };
        let t = frame(80, 24, &info(), &Overlay::Gate(last), None);
        assert!(t.contains("Last try!"), "{t}");
    }

    /// The message line shows each effect in play; the bonus dash counts
    /// down on the rule line, and the walls are down.
    #[test]
    fn effects_and_the_dash_on_the_hud() {
        let i = PlayInfo {
            effects: Effects {
                freeze_secs: 3.2,
                peek_secs: 0.4,
                shield: true,
            },
            ..info()
        };
        let t = frame(80, 24, &i, &Overlay::None, None);
        let message = t.lines().nth(22).unwrap().trim();
        assert_eq!(message, "Freeze 4 s  ·  Peek 1 s  ·  Shield up", "{t}");
        let i = PlayInfo {
            dash_left: Some(7.3),
            remaining: 0,
            ..info()
        };
        let t = frame(80, 24, &i, &Overlay::None, None);
        assert!(t.contains("BONUS DASH! 8 s to grab the power-ups!"), "{t}");
        assert!(!t.contains("MULTIPLES OF 7"), "{t}");
        assert!(t.contains("The walls are down!"), "{t}");
        let footer = t.lines().rev().find(|l| !l.trim().is_empty()).unwrap();
        assert_eq!(footer.trim(), "Arrows move  ·  grab the power-ups!", "{t}");
        assert_snapshot("play_dash", &t);
    }

    /// A live game's gate box comes from the game, its answer the one
    /// showing; other phases map as before.
    #[test]
    fn the_gate_box_comes_from_the_game() {
        use crate::game::{Action, GameConfig, Pos};
        let mut game = Game::new(GameConfig {
            mode: Mode::Multiples,
            start_level: 4,
            seed: 7,
            grid_w: 6,
            grid_h: 5,
            tuning: nomnum_tuning::Tuning::default(),
            hints: false,
            difficulty: crate::game::Challenge::Normal,
        });
        game.handle(Action::Continue);
        assert_eq!(Overlay::from_game(&game, None), Overlay::None);
        // Seed 7's pocket at (4, 2) opens from above.
        let gate = game.gates()[0];
        assert_eq!(
            (gate.cell, gate.side),
            (Pos { x: 4, y: 1 }, crate::game::Dir::Down)
        );
        for d in [crate::game::Dir::Up, crate::game::Dir::Right] {
            game.handle(Action::Move(d));
        }
        game.handle(Action::Move(crate::game::Dir::Down));
        assert_eq!(game.phase(), &Phase::Gate);
        let Overlay::Gate(view) = Overlay::from_game(&game, None) else {
            panic!("no gate box");
        };
        assert_eq!(Some(view), game.gate_box());
    }
}

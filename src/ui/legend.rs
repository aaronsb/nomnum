//! The rule line: a legend of the rules on the board, each after its
//! badge, e.g. `×7 MULTIPLES OF 7 · ÷36 FACTORS OF 36`. A single mode's
//! board has one rule and its cells no badges, so its legend is that rule
//! alone; a Mixed board lists each kind its cells wear.
//!
//! The legend takes the widest form that fits its line: each rule in
//! full, then without the number its badge already shows
//! (`×7 MULTIPLES · ÷36 FACTORS · P PRIMES · =24 EQUALS`), then the badges
//! alone. At 80 columns four kinds take the shorter form.

use nomnum_builders::op_verb;
use ratatui::text::{Line, Span};

use super::UiStyle;
use crate::game::Rule;
use crate::gfx::{Palette, badge};

/// Between two rules of the legend.
const SEPARATOR: &str = " · ";

/// How much of each rule the legend writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// The badge and the rule's whole title: `×7 MULTIPLES OF 7`.
    Full,
    /// The badge and the rule's name: `×7 MULTIPLES`.
    Short,
    /// The badge alone: `×7`.
    Badge,
}

/// The rule's name after its badge in `form`, if any.
fn name(rule: &Rule, form: Form) -> Option<String> {
    match (form, rule) {
        (Form::Badge, _) => None,
        (Form::Full, _) => Some(rule.title()),
        (Form::Short, Rule::MultiplesOf(_)) => Some("MULTIPLES".into()),
        (Form::Short, Rule::FactorsOf(_)) => Some("FACTORS".into()),
        (Form::Short, Rule::Primes) => Some("PRIMES".into()),
        (Form::Short, Rule::Equals(_)) => Some("EQUALS".into()),
        (Form::Short, Rule::Using(op, _)) => Some(op_verb(*op).into()),
        (Form::Short, Rule::Order(_)) => Some("MAKE".into()),
        (Form::Short, Rule::Table(_)) => Some("TIMES TABLE".into()),
    }
}

/// Each rule as (badge, name) in the widest form whose legend is at most
/// `width` columns; the badges alone if none is.
fn pieces(rules: &[Rule], width: usize) -> Vec<(String, Option<String>)> {
    let in_form = |form| -> Vec<(String, Option<String>)> {
        rules.iter().map(|r| (r.badge(), name(r, form))).collect()
    };
    [Form::Full, Form::Short]
        .into_iter()
        .map(in_form)
        .find(|p| text_of(p).chars().count() <= width)
        .unwrap_or_else(|| in_form(Form::Badge))
}

fn text_of(pieces: &[(String, Option<String>)]) -> String {
    pieces
        .iter()
        .map(|(badge, name)| match name {
            Some(name) => format!("{badge} {name}"),
            None => badge.clone(),
        })
        .collect::<Vec<_>>()
        .join(SEPARATOR)
}

/// The legend as plain text, in the widest form that fits `width`.
#[cfg(test)]
fn text(rules: &[Rule], width: usize) -> String {
    text_of(&pieces(rules, width))
}

/// The legend as one styled line, in the widest form that fits `width`:
/// each badge in its board colour, the names in the title style.
pub fn line(rules: &[Rule], width: usize, palette: &Palette, st: &UiStyle) -> Line<'static> {
    let mut spans = Vec::new();
    for (i, (rule, (badge, name))) in rules.iter().zip(pieces(rules, width)).enumerate() {
        if i > 0 {
            spans.push(Span::styled(SEPARATOR, st.dim));
        }
        spans.push(Span::styled(badge, badge_style(rule, palette, st)));
        if let Some(name) = name {
            spans.push(Span::styled(format!(" {name}"), st.title));
        }
    }
    Line::from(spans)
}

/// One line per rule, each in full, for the level intro.
pub fn lines(rules: &[Rule], palette: &Palette, st: &UiStyle) -> Vec<Line<'static>> {
    rules
        .iter()
        .map(|rule| {
            Line::from(vec![
                Span::styled(rule.badge(), badge_style(rule, palette, st)),
                Span::styled(format!(" {}", rule.title()), st.accent),
            ])
        })
        .collect()
}

fn badge_style(rule: &Rule, palette: &Palette, st: &UiStyle) -> ratatui::style::Style {
    st.title.fg(palette.color(badge::color(rule)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nomnum_tuning::Tuning;
    use unicode_width::UnicodeWidthStr;

    /// The widest rules each kind can have with the default tuning: the
    /// largest table, the largest two-digit Factors target and the largest
    /// Equals target.
    const WIDEST: [Rule; 4] = [
        Rule::MultiplesOf(12),
        Rule::FactorsOf(96),
        Rule::Primes,
        Rule::Equals(60),
    ];

    /// The rule line at 80×24 is the board's width, 60 columns.
    const LINE_AT_80: usize = 60;

    #[test]
    fn one_rule_reads_as_its_badge_and_title() {
        assert_eq!(text(&[Rule::MultiplesOf(7)], 60), "×7 MULTIPLES OF 7");
        assert_eq!(text(&[Rule::Primes], 60), "P PRIMES");
        assert_eq!(text(&[Rule::Equals(12)], 60), "=12 EQUALS 12");
    }

    #[test]
    fn two_rules_are_written_in_full() {
        assert_eq!(
            text(&[Rule::MultiplesOf(7), Rule::FactorsOf(36)], LINE_AT_80),
            "×7 MULTIPLES OF 7 · ÷36 FACTORS OF 36"
        );
    }

    /// Every two, three and four kinds a tuning could deal, each at its
    /// widest, fit the 60-column rule line of an 80-column screen, and so
    /// the screen. The kinds the default tuning deals (two, three, then
    /// four) still fit in full below four kinds, and four drop the numbers
    /// their badges show.
    #[test]
    fn every_legend_fits_eighty_columns() {
        let fits = |rules: &[Rule]| {
            let t = text(rules, LINE_AT_80);
            assert!(t.width() <= LINE_AT_80, "{rules:?}: {t:?}");
            assert_eq!(t.chars().count(), t.width(), "one column a character");
            t
        };
        for mask in 0..16_usize {
            let rules: Vec<Rule> = (0..4)
                .filter(|i| mask >> i & 1 == 1)
                .map(|i| WIDEST[i])
                .collect();
            if (2..=4).contains(&rules.len()) {
                fits(&rules);
            }
        }
        for stage in &Tuning::default().mixed.stages {
            let rules: Vec<Rule> = stage
                .kinds
                .iter()
                .map(|k| *WIDEST.iter().find(|r| r.kind() == *k).unwrap())
                .collect();
            let t = fits(&rules);
            let full = rules.iter().all(|r| t.contains(&r.title()));
            assert_eq!(full, rules.len() < 4, "{:?}: {t:?}", stage.kinds);
        }
        assert_eq!(
            text(&WIDEST, LINE_AT_80),
            "×12 MULTIPLES · ÷96 FACTORS · P PRIMES · =60 EQUALS"
        );
    }

    /// An operation mode's rule line names its operation after a badge of
    /// its sign and target, in full at its widest target, within the
    /// 60-column line and one column a character.
    #[test]
    fn operation_rules_read_in_full() {
        use nomnum_builders::Op;
        assert_eq!(text(&[Rule::Using(Op::Add, 12)], 60), "+12 ADD TO MAKE 12");
        assert_eq!(
            text(&[Rule::Using(Op::Sub, 7)], 60),
            "−7 TAKE AWAY TO MAKE 7"
        );
        assert_eq!(
            text(&[Rule::Using(Op::Mul, 24)], 60),
            "×24 MULTIPLY TO MAKE 24"
        );
        assert_eq!(text(&[Rule::Using(Op::Div, 6)], 60), "÷6 DIVIDE TO MAKE 6");
        // The largest target any default stage can draw: a sum of 150,
        // a product of 144.
        for rule in [
            Rule::Using(Op::Add, 150),
            Rule::Using(Op::Sub, 85),
            Rule::Using(Op::Mul, 144),
            Rule::Using(Op::Div, 25),
        ] {
            let t = text(&[rule], LINE_AT_80);
            assert!(t.width() <= LINE_AT_80, "{t:?}");
            assert_eq!(t.chars().count(), t.width(), "{t:?}");
            assert_eq!(t, format!("{} {}", rule.badge(), rule.title()));
        }
        // On a narrow line the name goes before the number.
        assert_eq!(text(&[Rule::Using(Op::Sub, 85)], 13), "−85 TAKE AWAY");
    }

    /// Order's rule line asks for the target after an `=` badge, as
    /// Equals does: MAKE t, or on a narrow line MAKE alone.
    #[test]
    fn the_order_rule_reads_make() {
        assert_eq!(text(&[Rule::Order(14)], 60), "=14 MAKE 14");
        assert_eq!(text(&[Rule::Order(60)], 8), "=60 MAKE");
    }

    /// Tables' rule line names the table after its `×` badge: THE n
    /// TIMES TABLE, or on a narrow line TIMES TABLE alone.
    #[test]
    fn the_tables_rule_names_the_table() {
        assert_eq!(text(&[Rule::Table(6)], 60), "×6 THE 6 TIMES TABLE");
        assert_eq!(text(&[Rule::Table(1)], 60), "×1 THE 1 TIMES TABLE");
        assert_eq!(text(&[Rule::Table(12)], 16), "×12 TIMES TABLE");
    }

    #[test]
    fn a_narrow_line_keeps_the_badges() {
        assert_eq!(text(&WIDEST, 30), "×12 · ÷96 · P · =60");
    }

    /// Each badge takes its board colour; the names take the title style.
    #[test]
    fn badges_take_their_board_colours() {
        use crate::gfx::{ColorDepth, Theme};
        let palette = Palette::new(ColorDepth::TrueColor, Theme::Color);
        let st = UiStyle::new(Theme::Color);
        let line = line(&WIDEST, LINE_AT_80, &palette, &st);
        for rule in &WIDEST {
            let span = line
                .spans
                .iter()
                .find(|s| s.content == rule.badge())
                .unwrap();
            assert_eq!(span.style.fg, Some(palette.color(badge::color(rule))));
        }
        let names = line.spans.iter().find(|s| s.content == " FACTORS").unwrap();
        assert_eq!(names.style, st.title);
    }
}

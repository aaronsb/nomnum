//! The field notes' words: for each specimen its name, a line on its
//! looks, a few facts and a tip, every number read from the tuning.

use nomnum_tuning::{Challenge, Tuning};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::super::UiStyle;
use crate::game::{
    Ability, Menagerie, PACE_LEVEL, PowerUp, REVIVER_GLYPH, SnarkKind, Specimen, badge_glyph,
};

/// The room the facts beside the portrait have, and the tip under them.
pub const FACTS_W: u16 = 35;
pub const FACT_ROWS: usize = 8;
pub const TIP_W: u16 = 52;
pub const TIP_ROWS: usize = 2;
/// The level the second pace in the notes is given at.
const LATER_LEVEL: u32 = 10;

/// One creature's or power-up's field notes.
#[derive(Clone, Debug, PartialEq)]
pub struct Notes {
    /// In big letters.
    pub name: &'static str,
    /// A line under the name: what it looks like, or who wears it.
    pub aka: String,
    /// Each fact, a label and what it says.
    pub facts: Vec<(&'static str, String)>,
    /// The last word, under the facts: how to beat it, or what to know.
    pub tip: (&'static str, String),
}

/// What the screen calls a specimen in a line of text.
pub fn title(spec: Specimen) -> String {
    match spec {
        Specimen::Snark(kind) => kind_name(kind).to_string(),
        Specimen::Ability(a) => format!("the {} badge, {}", badge_glyph(a), ability_name(a)),
        Specimen::Reviver => format!("the Reviver {REVIVER_GLYPH}"),
        Specimen::PowerUp(p) => format!("the {} power-up", p.name()),
        Specimen::Friend => "the Helper's friend".into(),
    }
}

fn kind_name(kind: SnarkKind) -> &'static str {
    match kind {
        SnarkKind::Drifter => "Drifter",
        SnarkKind::Hopper => "Hopper",
        SnarkKind::Stalker => "Stalker",
        SnarkKind::Scrambler => "Scrambler",
    }
}

fn ability_name(a: Ability) -> &'static str {
    match a {
        Ability::Jumper => "Jumper",
        Ability::Chaser => "Chaser",
        Ability::Scrambling => "Scrambling",
        Ability::Wanderer => "Wanderer",
    }
}

/// Seconds as the notes print them: at most two decimals, no trailing
/// zeros ("1.03", "0.4", "5").
fn secs(s: f32) -> String {
    let text = format!("{s:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// "a, b and c".
fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A space the notes never break a line at.
const NBSP: &str = "\u{a0}";

/// "level 6 on Normal (Hard 4, Extra hard 3)": the first level on the
/// easiest difficulty that has one, then on each harder one, leaving out
/// those with none. A difficulty and its level never wrap apart: they are
/// joined by no-break spaces, which [`wrap`] does not break at.
fn per_difficulty(levels: impl Fn(Challenge) -> Option<u32>) -> String {
    let mut each = Challenge::ALL
        .into_iter()
        .filter_map(|c| levels(c).map(|l| (c, l)));
    let Some((first, level)) = each.next() else {
        return "never".into();
    };
    let rest: Vec<String> = each
        .map(|(c, l)| format!("{} {l}", c.name()).replace(' ', NBSP))
        .collect();
    match rest.as_slice() {
        [] => format!("level {level} on {}", first.name()),
        _ => format!("level {level} on {} ({})", first.name(), rest.join(", ")),
    }
}

/// The first level a Snark of `kind` can draw an extra on `difficulty`,
/// and with `only`, that extra: the first stage with a chance that offers
/// one the kind can take.
fn extras_from(t: &Tuning, d: Challenge, kind: SnarkKind, only: Option<Ability>) -> Option<u32> {
    t.abilities
        .table(d)
        .iter()
        .find(|s| {
            s.chance > 0.0
                && s.abilities
                    .iter()
                    .any(|a| kind.takes(*a) && only.is_none_or(|o| o == *a))
        })
        .map(|s| s.from_level)
}

/// The first level any Snark can draw `a` on `difficulty`.
fn ability_from(t: &Tuning, d: Challenge, a: Ability) -> Option<u32> {
    SnarkKind::ALL
        .into_iter()
        .filter_map(|k| extras_from(t, d, k, Some(a)))
        .min()
}

fn percent(p: f64) -> String {
    format!("{}%", (p * 100.0).round() as u32)
}

/// The field notes for `spec`, every number from `t`.
pub fn notes(spec: Specimen, t: &Tuning) -> Notes {
    match spec {
        Specimen::Snark(kind) => snark_notes(kind, t),
        Specimen::Ability(a) => ability_notes(a, t),
        Specimen::Reviver => reviver_notes(t),
        Specimen::PowerUp(p) => power_up_notes(p, t),
        Specimen::Friend => friend_notes(t),
    }
}

fn snark_notes(kind: SnarkKind, t: &Tuning) -> Notes {
    let s = &t.snarks;
    let factor = match kind {
        SnarkKind::Stalker => s.stalker_step_factor,
        _ => 1.0,
    };
    // Its pace as it is first met, and as it is later.
    let met = PACE_LEVEL.max(kind.first_level(t));
    let later = LATER_LEVEL.max(met + 1);
    let pace = format!(
        "a step every {} s at level {met}, {} s at level {later}",
        secs(t.step_secs(met) * factor),
        secs(t.step_secs(later) * factor),
    );
    let learns = learns(t, kind);
    let (name, aka, moves, beat) = match kind {
        SnarkKind::Drifter => (
            "DRIFTER",
            "a spiky one-eyed floater",
            format!(
                "Goes straight. At a wall it turns right (or left), and {} steps later heads off.",
                s.drifter_wall_steps
            ),
            "Step out of its line. It never turns to follow you.".to_string(),
        ),
        SnarkKind::Hopper => (
            "HOPPER",
            "long ears, wall eyes, big feet",
            format!(
                "Hops through a random open side, {} to {} times, then leaves by the nearest edge.",
                s.hopper_moves.min, s.hopper_moves.max
            ),
            "It can't plan. Keep a cell or two away and let it hop past.".to_string(),
        ),
        SnarkKind::Stalker => (
            "STALKER",
            "a spider with close-set red eyes",
            format!(
                "Comes for you {} of its steps, the short way round walls, for {} to {} steps.",
                percent(s.stalker_chase_chance),
                s.stalker_moves.min,
                s.stalker_moves.max
            ),
            "You are faster. Keep moving and lead it round a wall.".to_string(),
        ),
        SnarkKind::Scrambler => (
            "SCRAMBLER",
            "a crab with eyes on stalks",
            format!(
                "Wanders for {} to {} steps, swapping each number it walks off for a new one.",
                s.scrambler_moves.min, s.scrambler_moves.max
            ),
            "Eat the right answers near it first, before it swaps them away.".to_string(),
        ),
    };
    Notes {
        name,
        aka: format!("{aka}, from level {}", kind.first_level(t)),
        facts: vec![
            ("Pace", pace),
            ("Can learn", learns),
            ("How it moves", moves),
        ],
        tip: ("How to beat it", beat),
    }
}

/// "? at 6, ~ at 7 on Normal; sooner on Hard and Extra hard": each badge
/// the kind can take with the first level a stage offers it on the
/// easiest difficulty that offers any, then the harder difficulties: in
/// one "sooner" if every badge comes earlier on them, else listed on
/// their own. Each pair and difficulty is held together by no-break
/// spaces.
fn learns(t: &Tuning, kind: SnarkKind) -> String {
    let badges: Vec<Ability> = Ability::ALL
        .into_iter()
        .filter(|a| kind.takes(*a))
        .collect();
    let levels = |d: Challenge| -> Vec<(Ability, Option<u32>)> {
        let mut each: Vec<_> = badges
            .iter()
            .map(|a| (*a, extras_from(t, d, kind, Some(*a))))
            .collect();
        each.sort_by_key(|(_, l)| l.unwrap_or(u32::MAX));
        each
    };
    let list = |each: &[(Ability, Option<u32>)]| {
        each.iter()
            .filter_map(|(a, l)| {
                l.map(|l| format!("{} at {l}", badge_glyph(*a)).replace(' ', NBSP))
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut ds = Challenge::ALL
        .into_iter()
        .filter(|d| levels(*d).iter().any(|(_, l)| l.is_some()));
    let Some(first) = ds.next() else {
        return "never".into();
    };
    let base = levels(first);
    let mut text = format!("{} on {}", list(&base), first.name().replace(' ', NBSP));
    let (mut sooner, mut own) = (vec![], vec![]);
    for d in ds {
        let each = levels(d);
        let earlier = base.iter().zip(&each).all(|((_, b), (_, l))| match (b, l) {
            (Some(b), Some(l)) => l < b,
            _ => false,
        });
        // The same badges in the same order, or the list could not be
        // read against the first one.
        if earlier && base.iter().map(|x| x.0).eq(each.iter().map(|x| x.0)) {
            sooner.push(d.name().replace(' ', NBSP));
        } else {
            own.push(format!(
                "on {}: {}",
                d.name().replace(' ', NBSP),
                list(&each)
            ));
        }
    }
    if !sooner.is_empty() {
        text += &format!("; sooner on {}", and_list(&sooner));
    }
    for o in own {
        text += &format!("; {o}");
    }
    text
}

fn ability_notes(a: Ability, t: &Tuning) -> Notes {
    let ab = &t.abilities;
    let wearer = Menagerie::wearer(a);
    let worn_by: Vec<String> = SnarkKind::ALL
        .into_iter()
        .filter(|k| k.takes(a))
        .map(|k| format!("{}s", kind_name(k)))
        .collect();
    let worn_by = if worn_by.len() == SnarkKind::ALL.len() {
        "any kind of Snark".to_string()
    } else {
        and_list(&worn_by)
    };
    let (name, how, beat) = match a {
        Ability::Jumper => (
            "JUMPER",
            format!(
                "At {} of its steps it crouches low, then leaps two cells straight on, even over a wall.",
                percent(ab.jump_chance)
            ),
            "When it crouches, get out of the two cells in front of it!",
        ),
        Ability::Chaser => (
            "CHASER",
            format!(
                "{} of its steps come straight for you, the short way round walls.",
                percent(ab.chase_chance)
            ),
            "Don't wait near it. Keep moving, and keep a wall between you.",
        ),
        Ability::Scrambling => (
            "SCRAMBLING",
            "It walks its own way, and swaps each number it walks off for a new one, as a Scrambler does.".to_string(),
            "Eat the right answers in its path before it swaps them.",
        ),
        Ability::Wanderer => (
            "WANDERER",
            format!(
                "{} of its steps go a random way instead of its own.",
                percent(ab.wander_chance)
            ),
            "You can't tell where it goes next: give it an extra cell of room.",
        ),
    };
    Notes {
        name,
        aka: format!(
            "the {} badge, here on a {}",
            badge_glyph(a),
            kind_name(wearer)
        ),
        facts: vec![
            ("First seen", per_difficulty(|d| ability_from(t, d, a))),
            ("Worn by", worn_by),
            ("How it moves", how),
        ],
        tip: ("How to beat it", beat.to_string()),
    }
}

fn reviver_notes(t: &Tuning) -> Notes {
    let r = &t.reviver;
    let on: Vec<String> = Challenge::ALL
        .into_iter()
        .filter(|c| t.reviver_from(*c).is_some())
        .map(|c| c.name().to_string())
        .collect();
    let on = match on.as_slice() {
        [] => "never".to_string(),
        _ => format!("{}, from level {}", and_list(&on), r.from_level),
    };
    Notes {
        name: "REVIVER",
        aka: format!("a see-through floater that crosses walls, badge {REVIVER_GLYPH}"),
        facts: vec![
            ("Speed", format!("{} cells a second", secs(r.cells_per_sec))),
            ("Comes on", on),
            (
                "How often",
                format!(
                    "every {} to {} s, while a ghost waits",
                    secs(r.gap_secs.min),
                    secs(r.gap_secs.max)
                ),
            ),
            (
                "What it does",
                "Floats to a ghost (an eaten number's faint mark) and makes it right again.".into(),
            ),
        ],
        tip: (
            "Good to know",
            "The number it brings back is right: eat it again for more points! It never hurts you."
                .into(),
        ),
    }
}

fn power_up_notes(p: PowerUp, t: &Tuning) -> Notes {
    let pu = &t.power_ups;
    let (name, aka, does, tip) = match p {
        PowerUp::Freeze => (
            "FREEZE",
            "a light blue snowflake",
            format!(
                "Every Snark, and every Snark on its way in, holds still for {} s.",
                secs(pu.freeze_secs)
            ),
            "A frozen Snark still catches you if you walk into it!".to_string(),
        ),
        PowerUp::Shield => (
            "SHIELD",
            "grey, with a gold band",
            "Your next catch costs no life, even if it comes levels later.".into(),
            "It saves one catch only, so stay careful once it's used.".into(),
        ),
        PowerUp::Peek => (
            "PEEK",
            "an open eye",
            format!(
                "For {} s, every right answer within {} moves turns green with an arrow.",
                secs(pu.peek_secs),
                pu.peek_radius
            ),
            "Grab it, then race to the green numbers before it fades!".into(),
        ),
        PowerUp::Heart => (
            "HEART",
            "a red heart with a glint",
            format!("+1 life, up to {}.", t.lives.max),
            format!(
                "You also get a life every {} points.",
                t.lives.points_per_extra
            ),
        ),
        PowerUp::Helper => (
            "HELPER",
            "a pink smiling face with a prime on it",
            "A friendly pink Snark comes and eats right answers for you: as many as its badge says."
                .into(),
            "Its friend's meals score no points, so keep eating too.".into(),
        ),
    };
    let mut facts = vec![("What it does", does)];
    if p == PowerUp::Helper {
        facts.push(("Badge", helper_badges(t)));
    }
    facts.push((
        "Found",
        format!("in pockets behind gates, from level {}", t.gates.from_level),
    ));
    facts.push((
        "Bonus dash",
        format!("{} × level points", pu.dash_points_per_level),
    ));
    Notes {
        name,
        aka: aka.into(),
        facts,
        tip: ("Good to know", tip),
    }
}

/// "2 to 7 from level 1, 2 to 11 from 7, ...": the primes a Helper's
/// badge draws from at each stage.
fn helper_badges(t: &Tuning) -> String {
    let stages = &t.power_ups.helper_primes;
    let found = t.gates.from_level;
    let parts: Vec<String> = stages
        .iter()
        .enumerate()
        // A stage the next one has already replaced when Helpers first
        // turn up is never seen.
        .filter(|(i, _)| stages.get(i + 1).is_none_or(|n| n.from_level > found))
        .enumerate()
        .filter_map(|(i, (_, s))| {
            let lo = s.weights.iter().map(|w| w.0).min()?;
            let hi = s.weights.iter().map(|w| w.0).max()?;
            // A Helper is found from the gates' first level, so no stage
            // starts before it.
            let from = s.from_level.max(found);
            let level = if i == 0 { "level " } else { "" };
            Some(format!("{lo} to {hi} from {level}{from}"))
        })
        .collect();
    parts.join(", ")
}

fn friend_notes(t: &Tuning) -> Notes {
    Notes {
        name: "FRIEND",
        aka: "the friendly pink Snark a Helper brings".into(),
        facts: vec![
            (
                "Pace",
                format!(
                    "a step every {} s",
                    secs(t.power_ups.helper_step_secs)
                ),
            ),
            (
                "How it moves",
                "Walks the short way to the nearest right answer and eats it, until its count runs out. Then it leaves."
                    .into(),
            ),
            (
                "Comes with",
                format!("a Helper, from level {}", t.gates.from_level),
            ),
        ],
        tip: (
            "Good to know",
            "It harms no one and nothing harms it. Its number is how many it still eats."
                .into(),
        ),
    }
}

/// `label: text` word-wrapped to `width` columns, the label in `key` and
/// the text in `plain`, each line after the first indented two columns.
pub fn wrap<'a>(label: &str, text: &str, width: u16, key: Style, plain: Style) -> Vec<Line<'a>> {
    let width = usize::from(width.max(8));
    let mut lines: Vec<Vec<Span<'a>>> = vec![vec![]];
    let mut used = 0;
    let words = std::iter::once((format!("{label}:"), key))
        .chain(text.split(' ').map(|w| (w.to_string(), plain)));
    for (word, style) in words {
        let len = word.chars().count();
        if used > 0 && used + 1 + len > width {
            lines.push(vec![Span::raw("  ")]);
            used = 2;
        } else if used > 0 {
            lines.last_mut().unwrap().push(Span::styled(" ", plain));
            used += 1;
        }
        lines.last_mut().unwrap().push(Span::styled(word, style));
        used += len;
    }
    lines.into_iter().map(Line::from).collect()
}

/// The facts as they wrap beside the portrait, and the tip under them.
/// The labels are bold too, so they stand out on the green screen, where
/// the accent is the text's own colour.
pub fn laid_out<'a>(n: &Notes, st: &UiStyle) -> (Vec<Line<'a>>, Vec<Line<'a>>) {
    let key = st.accent.add_modifier(Modifier::BOLD);
    let facts = n
        .facts
        .iter()
        .flat_map(|(label, text)| wrap(label, text, FACTS_W, key, st.text))
        .collect();
    let tip = wrap(n.tip.0, &n.tip.1, TIP_W, st.title, st.text);
    (facts, tip)
}

//! Settings: difficulty, colour depth, theme, smooth edges, hints, board
//! size, volume, sound device, and the music, ambience and effects each
//! on or off.
//! The app saves each change as soon as it is made.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use super::{UiStyle, centered, centered_lines, clear, hint_line, row};
use crate::game::Challenge;
use crate::gfx::{BoardSize, Theme};
use crate::store::{ColorSetting, Config};
use nomnum_tuning::Tuning;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Difficulty,
    Color,
    Theme,
    Smooth,
    Hints,
    Board,
    Volume,
    Sound,
    Music,
    Ambience,
    Effects,
    Back,
}

pub const ROWS: [Row; 12] = [
    Row::Difficulty,
    Row::Color,
    Row::Theme,
    Row::Smooth,
    Row::Hints,
    Row::Board,
    Row::Volume,
    Row::Sound,
    Row::Music,
    Row::Ambience,
    Row::Effects,
    Row::Back,
];

fn row_label(r: Row) -> &'static str {
    match r {
        Row::Difficulty => "Difficulty",
        Row::Color => "Colours",
        Row::Theme => "Look",
        Row::Smooth => "Smooth edges",
        Row::Hints => "Hints",
        Row::Board => "Board size",
        Row::Volume => "Volume",
        Row::Sound => "Sound",
        Row::Music => "Music",
        Row::Ambience => "Ambience",
        Row::Effects => "Effects",
        Row::Back => "Back",
    }
}

/// A blank line goes above these rows, grouping the list into the game,
/// the look, the sound, and Back.
fn starts_group(r: Row) -> bool {
    matches!(r, Row::Color | Row::Volume | Row::Back)
}

/// Said under the list while a sound row is selected.
pub const MUSIC_NOTE: &str = "The tunes. M turns them on or off in play.";
pub const AMBIENCE_NOTE: &str = "The wind, footsteps and creaks between a level's tunes.";
pub const EFFECTS_NOTE: &str = "Every effect and the Snarks' steps. N switches them in play.";

fn color_label(c: ColorSetting) -> &'static str {
    match c {
        ColorSetting::Auto => "Automatic",
        ColorSetting::TrueColor => "Millions (24-bit)",
        ColorSetting::Ansi256 => "256 colours",
        ColorSetting::Ansi16 => "16 colours",
    }
}

fn board_label(b: BoardSize) -> String {
    match b {
        BoardSize::Normal => {
            let g = Tuning::default().board.normal_grid;
            format!("Normal ({}×{})", g.w, g.h)
        }
        BoardSize::Large => "Large (fills the window)".to_string(),
    }
}

/// Said under the list while the board size is selected.
pub const BOARD_NOTE: &str = "The board size applies from the next game.";

/// Said under the list while the difficulty is selected: what it changes.
pub fn difficulty_note(d: Challenge) -> &'static str {
    match d {
        Challenge::Normal => "Snarks learn extra tricks from level 6.",
        Challenge::Hard => "Snark tricks come sooner, and the Reviver comes.",
        Challenge::ExtraHard => "As Hard, trickier still, and wrong answers hatch Snarks!",
    }
}

fn theme_label(t: Theme) -> &'static str {
    match t {
        Theme::Color => "Colour",
        Theme::Green => "Green screen",
    }
}

pub const NO_SOUND: &str = "No sound";

/// The sound choices: every device, then "No sound" (`None`).
pub fn sound_options(devices: &[String]) -> Vec<Option<&str>> {
    devices
        .iter()
        .map(|d| Some(d.as_str()))
        .chain(std::iter::once(None))
        .collect()
}

/// Which sound option the config picks. A saved device that is not
/// plugged in now falls back to the first (default) device.
pub fn sound_index(cfg: &Config, devices: &[String]) -> usize {
    if !cfg.sound || devices.is_empty() {
        return devices.len();
    }
    cfg.audio_device
        .as_ref()
        .and_then(|name| devices.iter().position(|d| d == name))
        .unwrap_or(0)
}

/// Store a sound option in the config.
pub fn set_sound(cfg: &mut Config, choice: Option<&str>) {
    match choice {
        Some(name) => {
            cfg.sound = true;
            cfg.audio_device = Some(name.to_string());
        }
        None => cfg.sound = false,
    }
}

fn cycle<T: Copy + PartialEq>(all: &[T], current: T, delta: i32) -> T {
    let i = all.iter().position(|x| *x == current).unwrap_or(0) as i32;
    let n = all.len() as i32;
    all[(i + delta).rem_euclid(n) as usize]
}

/// Change the setting on `row` one step left (`delta < 0`) or right.
/// Returns true when the config changed.
pub fn adjust(cfg: &mut Config, row: Row, delta: i32, devices: &[String]) -> bool {
    let before = cfg.clone();
    match row {
        Row::Difficulty => cfg.difficulty = cycle(&Challenge::ALL, cfg.difficulty, delta),
        Row::Color => cfg.color = cycle(&ColorSetting::ALL, cfg.color, delta),
        Row::Theme => cfg.theme = cycle(&[Theme::Color, Theme::Green], cfg.theme, delta),
        Row::Smooth => cfg.smooth = !cfg.smooth,
        Row::Hints => cfg.hints = !cfg.hints,
        Row::Board => {
            cfg.board = cycle(&[BoardSize::Normal, BoardSize::Large], cfg.board, delta);
        }
        Row::Volume => {
            let steps = (cfg.volume * 10.0).round() as i32 + delta.signum();
            cfg.volume = steps.clamp(0, 10) as f32 / 10.0;
        }
        Row::Sound => {
            let options = sound_options(devices);
            let i = sound_index(cfg, devices) as i32;
            let next = options[(i + delta).rem_euclid(options.len() as i32) as usize];
            set_sound(cfg, next);
        }
        Row::Music => cfg.music = !cfg.music,
        Row::Ambience => cfg.ambience = !cfg.ambience,
        Row::Effects => cfg.sfx = !cfg.sfx,
        Row::Back => {}
    }
    *cfg != before
}

fn on_off(on: bool) -> String {
    if on { "On" } else { "Off" }.to_string()
}

fn volume_bar(volume: f32) -> String {
    let n = (volume * 10.0).round() as usize;
    format!(
        "{}{} {:>3}%",
        "■".repeat(n),
        "□".repeat(10 - n.min(10)),
        n * 10
    )
}

fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max - 1).collect();
        out.push('…');
        out
    }
}

pub struct SettingsView<'a> {
    pub selected: usize,
    pub config: &'a Config,
    /// Output devices, default first.
    pub devices: &'a [String],
    /// Shown under the list, e.g. "Could not save settings".
    pub message: Option<&'a str>,
}

pub fn render(area: Rect, buf: &mut Buffer, view: &SettingsView, st: &UiStyle) {
    clear(area, buf, st);
    centered_lines(row(area, 1), buf, vec![Line::styled("Settings", st.title)]);

    let cfg = view.config;
    let mut lines = Vec::new();
    for (i, r) in ROWS.into_iter().enumerate() {
        let value = match r {
            Row::Difficulty => cfg.difficulty.name().to_string(),
            Row::Color => color_label(cfg.color).to_string(),
            Row::Theme => theme_label(cfg.theme).to_string(),
            Row::Smooth => on_off(cfg.smooth),
            Row::Hints => on_off(cfg.hints),
            Row::Board => board_label(cfg.board),
            Row::Volume => volume_bar(cfg.volume),
            Row::Sound => {
                let options = sound_options(view.devices);
                let name = options[sound_index(cfg, view.devices)].unwrap_or(NO_SOUND);
                shorten(name, 40)
            }
            Row::Music => on_off(cfg.music),
            Row::Ambience => on_off(cfg.ambience),
            Row::Effects => on_off(cfg.sfx),
            Row::Back => String::new(),
        };
        if starts_group(r) {
            lines.push(Line::raw(""));
        }
        let sel = i == view.selected;
        let label_style = if sel { st.selected } else { st.text };
        let mut spans = vec![
            Span::styled(if sel { "▶ " } else { "  " }, st.title),
            Span::styled(format!(" {:<12} ", row_label(r)), label_style),
        ];
        if r != Row::Back {
            let (l, rr) = if sel {
                ("  ◀ ", " ▶")
            } else {
                ("    ", "  ")
            };
            spans.push(Span::styled(l, st.accent));
            spans.push(Span::styled(value, st.text));
            spans.push(Span::styled(rr, st.accent));
        }
        lines.push(Line::from(spans));
    }
    lines.push(Line::raw(""));
    let note = match ROWS.get(view.selected) {
        Some(Row::Board) => Some(BOARD_NOTE),
        Some(Row::Difficulty) => Some(difficulty_note(cfg.difficulty)),
        Some(Row::Music) => Some(MUSIC_NOTE),
        Some(Row::Ambience) => Some(AMBIENCE_NOTE),
        Some(Row::Effects) => Some(EFFECTS_NOTE),
        _ => None,
    };
    if let Some(note) = note {
        lines.push(Line::styled(format!("  {note}"), st.dim));
    }
    if view.devices.is_empty() {
        lines.push(Line::styled("  No sound devices were found.", st.dim));
    }
    if let Some(msg) = view.message {
        lines.push(Line::styled(format!("  {msg}"), st.bad));
    }
    let body = centered(area, 64, lines.len() as u16);
    let body = Rect {
        y: area.y + 3,
        ..body
    }
    .intersection(area);
    Paragraph::new(lines).render(body, buf);

    let hints = hint_line(&[("↑↓", "choose"), ("←→", "change"), ("Esc", "back")], st);
    centered_lines(row(area, area.height.saturating_sub(1)), buf, vec![hints]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::snapshot::{assert_snapshot, render as draw};

    fn devices() -> Vec<String> {
        vec!["Built-in Audio".into(), "USB Headset".into()]
    }

    #[test]
    fn settings_screen() {
        let st = UiStyle::new(Theme::Color);
        let cfg = Config {
            volume: 0.5,
            audio_device: Some("USB Headset".into()),
            ..Config::default()
        };
        let devices = devices();
        let view = SettingsView {
            selected: 0,
            config: &cfg,
            devices: &devices,
            message: None,
        };
        let text = draw(80, 24, |area, buf| render(area, buf, &view, &st));
        for needle in [
            "Difficulty",
            "Normal",
            difficulty_note(Challenge::Normal),
            "Colours",
            "Automatic",
            "Colour",
            "Smooth edges",
            "Hints",
            "Board size",
            "Normal (6×5)",
            "■■■■■□□□□□  50%",
            "USB Headset",
        ] {
            assert!(text.contains(needle), "{needle}\n{text}");
        }
        assert_snapshot("settings", &text);
    }

    #[test]
    fn board_sizes_say_what_they_do() {
        let st = UiStyle::new(Theme::Color);
        let cfg = Config {
            board: BoardSize::Large,
            ..Config::default()
        };
        let view = SettingsView {
            selected: 1,
            config: &cfg,
            devices: &[],
            message: None,
        };
        let text = draw(80, 24, |area, buf| render(area, buf, &view, &st));
        assert!(text.contains("Large (fills the window)"), "{text}");
        assert!(
            !text.contains(BOARD_NOTE),
            "the note shows with the row selected"
        );
        let board = ROWS.iter().position(|r| *r == Row::Board).unwrap();
        let view = SettingsView {
            selected: board,
            ..view
        };
        let text = draw(80, 24, |area, buf| render(area, buf, &view, &st));
        assert!(text.contains(BOARD_NOTE), "{text}");
    }

    /// Each difficulty shows by name and says what it changes; the notes
    /// fit the list's width.
    #[test]
    fn difficulties_say_what_they_do() {
        let st = UiStyle::new(Theme::Color);
        for d in Challenge::ALL {
            let cfg = Config {
                difficulty: d,
                ..Config::default()
            };
            let view = SettingsView {
                selected: 0,
                config: &cfg,
                devices: &[],
                message: Some("Could not save settings"),
            };
            let text = draw(80, 24, |area, buf| render(area, buf, &view, &st));
            assert!(text.contains(&format!("◀ {} ▶", d.name())), "{text}");
            assert!(text.contains(difficulty_note(d)), "{text}");
            // Every note and the error still clear the key hints.
            let lines: Vec<&str> = text.lines().collect();
            let error = lines
                .iter()
                .position(|l| l.contains("Could not save settings"));
            assert!(error.is_some_and(|i| i < 23), "{text}");
            assert!(lines[23].contains("back"), "{text}");
            assert!(difficulty_note(d).chars().count() <= 62);
        }
    }

    #[test]
    fn no_devices_note() {
        let st = UiStyle::new(Theme::Green);
        let cfg = Config::default();
        let view = SettingsView {
            selected: 0,
            config: &cfg,
            devices: &[],
            message: Some("Could not save settings"),
        };
        let text = draw(80, 24, |area, buf| render(area, buf, &view, &st));
        assert!(text.contains(NO_SOUND), "{text}");
        assert!(text.contains("No sound devices were found."));
        assert!(text.contains("Could not save settings"));
    }

    #[test]
    fn adjusting_values() {
        let d = devices();
        let mut cfg = Config::default();
        assert_eq!(cfg.difficulty, Challenge::Normal);
        assert!(adjust(&mut cfg, Row::Difficulty, 1, &d));
        assert_eq!(cfg.difficulty, Challenge::Hard);
        assert!(adjust(&mut cfg, Row::Difficulty, 1, &d));
        assert_eq!(cfg.difficulty, Challenge::ExtraHard);
        assert!(adjust(&mut cfg, Row::Difficulty, 1, &d));
        assert_eq!(cfg.difficulty, Challenge::Normal);
        assert!(adjust(&mut cfg, Row::Difficulty, -1, &d));
        assert_eq!(cfg.difficulty, Challenge::ExtraHard);
        cfg.difficulty = Challenge::Normal;

        assert!(adjust(&mut cfg, Row::Color, 1, &d));
        assert_eq!(cfg.color, ColorSetting::TrueColor);
        adjust(&mut cfg, Row::Color, -1, &d);
        adjust(&mut cfg, Row::Color, -1, &d);
        assert_eq!(cfg.color, ColorSetting::Ansi16);

        adjust(&mut cfg, Row::Theme, 1, &d);
        assert_eq!(cfg.theme, Theme::Green);

        assert!(cfg.smooth);
        assert!(adjust(&mut cfg, Row::Smooth, 1, &d));
        assert!(!cfg.smooth);
        assert!(adjust(&mut cfg, Row::Smooth, -1, &d));
        assert!(cfg.smooth);

        assert!(cfg.hints);
        assert!(adjust(&mut cfg, Row::Hints, 1, &d));
        assert!(!cfg.hints);
        assert!(adjust(&mut cfg, Row::Hints, -1, &d));
        assert!(cfg.hints);

        assert_eq!(cfg.board, BoardSize::Normal);
        assert!(adjust(&mut cfg, Row::Board, 1, &d));
        assert_eq!(cfg.board, BoardSize::Large);
        assert!(adjust(&mut cfg, Row::Board, 1, &d));
        assert_eq!(cfg.board, BoardSize::Normal);

        cfg.volume = 0.95;
        assert!(adjust(&mut cfg, Row::Volume, 1, &d));
        assert_eq!(cfg.volume, 1.0);
        assert!(!adjust(&mut cfg, Row::Volume, 1, &d));
        cfg.volume = 0.1;
        adjust(&mut cfg, Row::Volume, -1, &d);
        assert_eq!(cfg.volume, 0.0);

        assert!(!adjust(&mut cfg, Row::Back, 1, &d));
    }

    /// Music, Ambience and Effects each flip their own flag, either way,
    /// and leave the other two alone.
    #[test]
    fn sound_rows_toggle_their_own_flag() {
        let d = devices();
        let flags = |c: &Config| (c.music, c.ambience, c.sfx);
        let mut cfg = Config::default();
        assert_eq!(flags(&cfg), (true, true, true));
        assert!(adjust(&mut cfg, Row::Music, 1, &d));
        assert_eq!(flags(&cfg), (false, true, true));
        assert!(adjust(&mut cfg, Row::Ambience, -1, &d));
        assert_eq!(flags(&cfg), (false, false, true));
        assert!(adjust(&mut cfg, Row::Effects, 1, &d));
        assert_eq!(flags(&cfg), (false, false, false));
        assert!(adjust(&mut cfg, Row::Ambience, 1, &d));
        assert_eq!(flags(&cfg), (false, true, false));
        assert!(adjust(&mut cfg, Row::Music, -1, &d));
        assert!(adjust(&mut cfg, Row::Effects, -1, &d));
        assert_eq!(flags(&cfg), (true, true, true));
        assert!(cfg.sound, "the device choice is untouched");
    }

    /// Each sound row shows its state and, selected, says what it covers;
    /// with every note up, the list still clears the key hints.
    #[test]
    fn sound_rows_show_and_explain() {
        let st = UiStyle::new(Theme::Color);
        let cfg = Config {
            music: false,
            ambience: true,
            sfx: false,
            ..Config::default()
        };
        for (row, note, value) in [
            (Row::Music, MUSIC_NOTE, "◀ Off ▶"),
            (Row::Ambience, AMBIENCE_NOTE, "◀ On ▶"),
            (Row::Effects, EFFECTS_NOTE, "◀ Off ▶"),
        ] {
            let selected = ROWS.iter().position(|r| *r == row).unwrap();
            let view = SettingsView {
                selected,
                config: &cfg,
                devices: &[],
                message: Some("Could not save settings"),
            };
            let text = draw(80, 24, |area, buf| render(area, buf, &view, &st));
            let lines: Vec<&str> = text.lines().collect();
            let label = row_label(row);
            let shown = lines.iter().find(|l| l.contains(&format!(" {label} ")));
            assert!(shown.is_some_and(|l| l.contains(value)), "{label}\n{text}");
            assert!(text.contains(note), "{text}");
            assert!(note.chars().count() <= 62, "{note}");
            let error = lines
                .iter()
                .position(|l| l.contains("Could not save settings"));
            assert!(error.is_some_and(|i| i < 23), "{text}");
        }
    }

    #[test]
    fn sound_choices_cycle_through_no_sound() {
        let d = devices();
        let mut cfg = Config::default();
        assert_eq!(sound_index(&cfg, &d), 0);
        adjust(&mut cfg, Row::Sound, 1, &d);
        assert_eq!(cfg.audio_device.as_deref(), Some("USB Headset"));
        adjust(&mut cfg, Row::Sound, 1, &d);
        assert!(!cfg.sound);
        assert_eq!(sound_index(&cfg, &d), 2);
        adjust(&mut cfg, Row::Sound, 1, &d);
        assert!(cfg.sound);
        assert_eq!(cfg.audio_device.as_deref(), Some("Built-in Audio"));

        // A device that is gone falls back to the default.
        cfg.audio_device = Some("Unplugged".into());
        assert_eq!(sound_index(&cfg, &d), 0);
        // No devices: only "No sound".
        assert_eq!(sound_index(&Config::default(), &[]), 0);
        assert_eq!(sound_options(&[]), vec![None]);
    }
}

//! Config (`~/.config/nomnum/config.toml`) and high scores
//! (`~/.local/share/nomnum/scores.json`).
//!
//! Loading never fails: a missing or broken file gives the defaults, and a
//! broken field in an otherwise good config file falls back on its own.
//! Saving writes a temp file beside the target and renames it into place.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::game::{Challenge, Mode};
use crate::gfx::{BoardSize, ColorDepth, Theme};

/// The `color` setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorSetting {
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "truecolor")]
    TrueColor,
    #[serde(rename = "256")]
    Ansi256,
    #[serde(rename = "16")]
    Ansi16,
}

impl ColorSetting {
    pub const ALL: [ColorSetting; 4] = [
        ColorSetting::Auto,
        ColorSetting::TrueColor,
        ColorSetting::Ansi256,
        ColorSetting::Ansi16,
    ];

    /// The depth to draw with. `Auto` asks the terminal via `COLORTERM`.
    pub fn depth(self) -> ColorDepth {
        match self {
            ColorSetting::Auto => ColorDepth::detect(),
            ColorSetting::TrueColor => ColorDepth::TrueColor,
            ColorSetting::Ansi256 => ColorDepth::Ansi256,
            ColorSetting::Ansi16 => ColorDepth::Ansi16,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub color: ColorSetting,
    pub theme: Theme,
    /// 0.0–1.0.
    pub volume: f32,
    /// The output device chosen at startup. `None` means the default one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_device: Option<String>,
    /// False when the player picked "No sound".
    pub sound: bool,
    /// The tunes on (M key, or Settings).
    pub music: bool,
    /// The ambience between a level's tunes on (Settings). A config
    /// saved before the setting turns it on.
    pub ambience: bool,
    /// Sound effects, the Snarks' steps among them, on (N key, or
    /// Settings).
    pub sfx: bool,
    /// Draw diagonal edges with smooth mosaic glyphs where the art allows.
    pub smooth: bool,
    /// Hint mode: a Nommer left standing still may peek at a nearby right
    /// answer.
    pub hints: bool,
    /// Normal (6×5) or Large (fills the window). Read when a game starts.
    pub board: BoardSize,
    /// Normal, Hard or Extra hard. Read when a game starts.
    pub difficulty: Challenge,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            color: ColorSetting::Auto,
            theme: Theme::Color,
            volume: 0.7,
            audio_device: None,
            sound: true,
            music: true,
            ambience: true,
            sfx: true,
            smooth: true,
            hints: true,
            board: BoardSize::Normal,
            difficulty: Challenge::Normal,
        }
    }
}

impl Config {
    /// Parse a config file, keeping every field that parses and using the
    /// default for the rest.
    pub fn parse(text: &str) -> Config {
        let mut cfg = Config::default();
        let Ok(table) = text.parse::<toml::Table>() else {
            return cfg;
        };
        if let Some(v) = table.get("color").and_then(|v| v.clone().try_into().ok()) {
            cfg.color = v;
        }
        if let Some(v) = table.get("theme").and_then(|v| v.clone().try_into().ok()) {
            cfg.theme = v;
        }
        let volume = table.get("volume").and_then(|v| match v {
            toml::Value::Float(f) => Some(*f as f32),
            toml::Value::Integer(i) => Some(*i as f32),
            _ => None,
        });
        if let Some(v) = volume.filter(|v| v.is_finite()) {
            cfg.volume = v.clamp(0.0, 1.0);
        }
        if let Some(toml::Value::String(s)) = table.get("audio_device")
            && !s.is_empty()
        {
            cfg.audio_device = Some(s.clone());
        }
        if let Some(toml::Value::Boolean(b)) = table.get("sound") {
            cfg.sound = *b;
        }
        if let Some(toml::Value::Boolean(b)) = table.get("music") {
            cfg.music = *b;
        }
        if let Some(toml::Value::Boolean(b)) = table.get("ambience") {
            cfg.ambience = *b;
        }
        if let Some(toml::Value::Boolean(b)) = table.get("sfx") {
            cfg.sfx = *b;
        }
        if let Some(toml::Value::Boolean(b)) = table.get("smooth") {
            cfg.smooth = *b;
        }
        if let Some(toml::Value::Boolean(b)) = table.get("hints") {
            cfg.hints = *b;
        }
        if let Some(v) = table.get("board").and_then(|v| v.clone().try_into().ok()) {
            cfg.board = v;
        }
        if let Some(v) = table
            .get("difficulty")
            .and_then(|v| v.clone().try_into().ok())
        {
            cfg.difficulty = v;
        }
        cfg
    }
}

/// One high-score line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreEntry {
    pub name: String,
    pub score: u64,
    pub level: u32,
    /// YYYY-MM-DD.
    pub date: String,
    /// The difficulty it was played on. A line saved before there was a
    /// setting, or with one this version does not know, reads as Normal.
    #[serde(default, deserialize_with = "lenient_difficulty")]
    pub difficulty: Challenge,
}

/// A score line's difficulty, or Normal for anything else in its place.
fn lenient_difficulty<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Challenge, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Lenient {
        Known(Challenge),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Lenient::deserialize(d)? {
        Lenient::Known(c) => c,
        Lenient::Other(_) => Challenge::Normal,
    })
}

pub const MAX_SCORES: usize = 10;

/// The top ten scores for each mode, best first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scores {
    tables: HashMap<Mode, Vec<ScoreEntry>>,
}

fn mode_key(mode: Mode) -> String {
    mode.name().to_ascii_lowercase()
}

impl Scores {
    pub fn top(&self, mode: Mode) -> &[ScoreEntry] {
        self.tables.get(&mode).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Whether `score` would earn a place in the top ten for `mode`.
    pub fn qualifies(&self, mode: Mode, score: u64) -> bool {
        if score == 0 {
            return false;
        }
        let top = self.top(mode);
        top.len() < MAX_SCORES || top.last().is_some_and(|last| score > last.score)
    }

    /// Insert an entry, keeping best first. A new score goes below older
    /// equal scores. Returns its place (0-based), or `None` if it did not
    /// make the top ten.
    pub fn insert(&mut self, mode: Mode, entry: ScoreEntry) -> Option<usize> {
        if !self.qualifies(mode, entry.score) {
            return None;
        }
        let table = self.tables.entry(mode).or_default();
        let at = table
            .iter()
            .position(|e| e.score < entry.score)
            .unwrap_or(table.len());
        table.insert(at, entry);
        table.truncate(MAX_SCORES);
        Some(at)
    }

    pub fn to_json(&self) -> String {
        let map: BTreeMap<String, &Vec<ScoreEntry>> = self
            .tables
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(m, v)| (mode_key(*m), v))
            .collect();
        serde_json::to_string_pretty(&map).unwrap_or_else(|_| "{}".into())
    }

    /// Parse a scores file. Unknown modes and broken tables are skipped.
    pub fn parse(text: &str) -> Scores {
        let mut scores = Scores::default();
        let Ok(serde_json::Value::Object(map)) = serde_json::from_str(text) else {
            return scores;
        };
        for mode in Mode::ALL {
            let Some(value) = map.get(&mode_key(mode)) else {
                continue;
            };
            let Ok(mut entries) = Vec::<ScoreEntry>::deserialize(value) else {
                continue;
            };
            entries.sort_by_key(|e| std::cmp::Reverse(e.score));
            entries.truncate(MAX_SCORES);
            scores.tables.insert(mode, entries);
        }
        scores
    }
}

/// Where the files live. Paths are `None` when there is no home directory;
/// then loads give defaults and saves do nothing.
#[derive(Clone, Debug)]
pub struct Store {
    config_path: Option<PathBuf>,
    scores_path: Option<PathBuf>,
}

impl Store {
    /// The XDG locations: `~/.config/nomnum/config.toml` and
    /// `~/.local/share/nomnum/scores.json`.
    pub fn open() -> Store {
        match directories::ProjectDirs::from("", "", "nomnum") {
            Some(dirs) => Store::at(
                dirs.config_dir().join("config.toml"),
                dirs.data_dir().join("scores.json"),
            ),
            None => Store {
                config_path: None,
                scores_path: None,
            },
        }
    }

    pub fn at(config_path: impl Into<PathBuf>, scores_path: impl Into<PathBuf>) -> Store {
        Store {
            config_path: Some(config_path.into()),
            scores_path: Some(scores_path.into()),
        }
    }

    pub fn load_config(&self) -> Config {
        self.config_path
            .as_deref()
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|t| Config::parse(&t))
            .unwrap_or_default()
    }

    pub fn save_config(&self, cfg: &Config) -> io::Result<()> {
        let Some(path) = &self.config_path else {
            return Ok(());
        };
        let text = toml::to_string(cfg).map_err(io::Error::other)?;
        write_atomic(path, text.as_bytes())
    }

    pub fn load_scores(&self) -> Scores {
        self.scores_path
            .as_deref()
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|t| Scores::parse(&t))
            .unwrap_or_default()
    }

    pub fn save_scores(&self, scores: &Scores) -> io::Result<()> {
        let Some(path) = &self.scores_path else {
            return Ok(());
        };
        write_atomic(path, scores.to_json().as_bytes())
    }
}

/// Write to `<path>.tmp` in the same directory, then rename over `path`.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

/// Today's date (UTC) as YYYY-MM-DD.
pub fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    date_from_days((secs / 86_400) as i64)
}

/// Days since 1970-01-01 → "YYYY-MM-DD" (Howard Hinnant's civil_from_days).
fn date_from_days(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("nomnum-test-{name}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn store_in(dir: &Path) -> Store {
        Store::at(dir.join("config/config.toml"), dir.join("data/scores.json"))
    }

    fn entry(name: &str, score: u64) -> ScoreEntry {
        ScoreEntry {
            name: name.into(),
            score,
            level: 1,
            date: "2026-12-08".into(),
            difficulty: Challenge::Normal,
        }
    }

    #[test]
    fn missing_files_give_defaults() {
        let dir = temp_dir("missing");
        let store = store_in(&dir);
        assert_eq!(store.load_config(), Config::default());
        assert_eq!(store.load_scores(), Scores::default());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn config_round_trip() {
        let dir = temp_dir("config");
        let store = store_in(&dir);
        let cfg = Config {
            color: ColorSetting::Ansi256,
            theme: Theme::Green,
            volume: 0.25,
            audio_device: Some("USB Speakers".into()),
            sound: true,
            music: false,
            ambience: false,
            sfx: true,
            smooth: false,
            hints: false,
            board: BoardSize::Large,
            difficulty: Challenge::ExtraHard,
        };
        store.save_config(&cfg).unwrap();
        assert_eq!(store.load_config(), cfg);
        let text = fs::read_to_string(dir.join("config/config.toml")).unwrap();
        assert!(text.contains("color = \"256\""), "{text}");
        assert!(text.contains("theme = \"green\""), "{text}");
        assert!(text.contains("hints = false"), "{text}");
        assert!(text.contains("music = false"), "{text}");
        assert!(text.contains("ambience = false"), "{text}");
        assert!(text.contains("sfx = true"), "{text}");
        assert!(text.contains("board = \"large\""), "{text}");
        assert!(text.contains("difficulty = \"extra_hard\""), "{text}");
        assert!(!dir.join("config/config.toml.tmp").exists());

        let silent = Config {
            audio_device: None,
            sound: false,
            ..cfg
        };
        store.save_config(&silent).unwrap();
        assert_eq!(store.load_config(), silent);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bad_config_file_gives_defaults() {
        let dir = temp_dir("badconfig");
        let store = store_in(&dir);
        fs::create_dir_all(dir.join("config")).unwrap();
        fs::write(dir.join("config/config.toml"), "this is = = not toml [[[").unwrap();
        assert_eq!(store.load_config(), Config::default());
        fs::write(dir.join("config/config.toml"), [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(store.load_config(), Config::default());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bad_fields_fall_back_one_by_one() {
        let cfg = Config::parse(
            "color = \"lots\"\ntheme = \"green\"\nvolume = 7\naudio_device = 3\nsound = \"yes\"\nsmooth = \"no\"\nhints = 0\nboard = \"huge\"\n",
        );
        assert_eq!(cfg.color, ColorSetting::Auto);
        assert_eq!(cfg.theme, Theme::Green);
        assert_eq!(cfg.volume, 1.0);
        assert_eq!(cfg.audio_device, None);
        assert!(cfg.sound);
        assert!(cfg.smooth);
        assert!(cfg.hints);
        assert_eq!(cfg.board, BoardSize::Normal);
        assert_eq!(Config::parse("board = \"large\"").board, BoardSize::Large);
        assert_eq!(
            Config::parse("volume = nan").volume,
            Config::default().volume
        );
        assert_eq!(Config::parse("color = \"16\"").color, ColorSetting::Ansi16);
        assert!(!Config::parse("smooth = false").smooth);
        assert!(!Config::parse("hints = false").hints);
        // A config saved before these settings existed turns them on.
        let old = Config::parse("theme = \"green\"\nsfx = false\n");
        assert!(old.smooth && old.hints);
        assert_eq!(old.board, BoardSize::Normal);
    }

    /// A config saved before the ambience setting keeps its music and
    /// effects choices and has the ambience on; each of the three reads
    /// back on its own.
    #[test]
    fn music_ambience_and_effects_load_apart() {
        let old = Config::parse("volume = 0.5\nsound = true\nmusic = false\nsfx = false\n");
        assert!(!old.music && !old.sfx);
        assert!(old.ambience);
        for (music, ambience, sfx) in [(true, false, true), (false, true, false)] {
            let cfg = Config {
                music,
                ambience,
                sfx,
                ..Config::default()
            };
            let back = Config::parse(&toml::to_string(&cfg).unwrap());
            assert_eq!(
                (back.music, back.ambience, back.sfx),
                (music, ambience, sfx)
            );
        }
        assert!(!Config::parse("ambience = false").ambience);
        assert!(Config::parse("ambience = 0").ambience);
    }

    /// Each difficulty reads back as saved; a config from before the
    /// setting, or with a value this version does not know, plays Normal.
    #[test]
    fn difficulty_round_trips_and_falls_back_to_normal() {
        for d in Challenge::ALL {
            let text = toml::to_string(&Config {
                difficulty: d,
                ..Config::default()
            })
            .unwrap();
            assert!(
                text.contains(&format!("difficulty = \"{}\"", d.key())),
                "{text}"
            );
            assert_eq!(Config::parse(&text).difficulty, d);
        }
        assert_eq!(
            Config::parse("difficulty = \"hard\"").difficulty,
            Challenge::Hard
        );
        for old in [
            "theme = \"green\"\n",
            "difficulty = \"brutal\"\n",
            "difficulty = 3\n",
            "difficulty = \"Hard\"\n",
        ] {
            assert_eq!(Config::parse(old).difficulty, Challenge::Normal, "{old}");
        }
        assert_eq!(Config::default().difficulty, Challenge::Normal);
    }

    #[test]
    fn scores_round_trip() {
        let dir = temp_dir("scores");
        let store = store_in(&dir);
        let mut scores = Scores::default();
        scores.insert(Mode::Primes, entry("Ada", 120));
        scores.insert(Mode::Primes, entry("Bo", 300));
        scores.insert(Mode::Equals, entry("Cy", 45));
        store.save_scores(&scores).unwrap();
        let loaded = store.load_scores();
        assert_eq!(loaded, scores);
        assert_eq!(loaded.top(Mode::Primes)[0].name, "Bo");
        assert!(loaded.top(Mode::Factors).is_empty());
        let text = fs::read_to_string(dir.join("data/scores.json")).unwrap();
        assert!(text.contains("\"primes\""), "{text}");
        fs::remove_dir_all(dir).unwrap();
    }

    /// A score keeps the difficulty it was played on; one from a file
    /// written before scores had it, or with one unknown here, is Normal,
    /// and the rest of its table still loads.
    #[test]
    fn scores_carry_their_difficulty() {
        let mut scores = Scores::default();
        for (name, score, difficulty) in [
            ("Hu", 500, Challenge::Hard),
            ("Ex", 400, Challenge::ExtraHard),
            ("No", 300, Challenge::Normal),
        ] {
            let e = ScoreEntry {
                difficulty,
                ..entry(name, score)
            };
            scores.insert(Mode::Factors, e);
        }
        let text = scores.to_json();
        assert!(text.contains("\"difficulty\": \"extra_hard\""), "{text}");
        let back = Scores::parse(&text);
        assert_eq!(back, scores);
        let got: Vec<Challenge> = back
            .top(Mode::Factors)
            .iter()
            .map(|e| e.difficulty)
            .collect();
        assert_eq!(
            got,
            [Challenge::Hard, Challenge::ExtraHard, Challenge::Normal]
        );

        let old = Scores::parse(
            r#"{"equals": [
                {"name":"Old","score":90,"level":3,"date":"2026-01-02"},
                {"name":"Odd","score":80,"level":2,"date":"2026-01-03","difficulty":"nightmare"},
                {"name":"Num","score":70,"level":2,"date":"2026-01-04","difficulty":7},
                {"name":"Hrd","score":60,"level":2,"date":"2026-01-05","difficulty":"hard"}
            ]}"#,
        );
        let got: Vec<(&str, Challenge)> = old
            .top(Mode::Equals)
            .iter()
            .map(|e| (e.name.as_str(), e.difficulty))
            .collect();
        assert_eq!(
            got,
            [
                ("Old", Challenge::Normal),
                ("Odd", Challenge::Normal),
                ("Num", Challenge::Normal),
                ("Hrd", Challenge::Hard),
            ]
        );
    }

    /// Each operation mode, Order and Tables keeps a table of its own,
    /// under its own name, beside the others; a file from before them
    /// loads as it was, with their tables empty.
    #[test]
    fn operation_modes_keep_their_own_tables() {
        let mut scores = Scores::default();
        scores.insert(Mode::Addition, entry("Ad", 40));
        scores.insert(Mode::Subtraction, entry("Su", 30));
        scores.insert(Mode::Multiplication, entry("Mu", 20));
        scores.insert(Mode::Division, entry("Di", 10));
        scores.insert(Mode::Order, entry("Or", 60));
        scores.insert(Mode::Tables, entry("Ta", 70));
        scores.insert(Mode::Equals, entry("Eq", 50));
        let text = scores.to_json();
        for key in [
            "addition",
            "subtraction",
            "multiplication",
            "division",
            "order",
            "tables",
        ] {
            assert!(text.contains(&format!("\"{key}\"")), "{key}: {text}");
        }
        let back = Scores::parse(&text);
        assert_eq!(back, scores);
        assert_eq!(back.top(Mode::Multiplication)[0].name, "Mu");
        assert_eq!(back.top(Mode::Division)[0].name, "Di");
        assert_eq!(back.top(Mode::Order)[0].name, "Or");
        assert_eq!(back.top(Mode::Tables)[0].name, "Ta");

        let old = Scores::parse(
            r#"{"equals": [{"name":"Old","score":90,"level":3,"date":"2026-01-02"}],
                "mixed": [{"name":"Mix","score":70,"level":2,"date":"2026-01-04","difficulty":"hard"}]}"#,
        );
        assert_eq!(old.top(Mode::Equals)[0].name, "Old");
        assert_eq!(old.top(Mode::Mixed)[0].name, "Mix");
        for mode in [
            Mode::Addition,
            Mode::Subtraction,
            Mode::Multiplication,
            Mode::Division,
            Mode::Order,
            Mode::Tables,
        ] {
            assert!(old.top(mode).is_empty(), "{mode:?}");
        }
    }

    #[test]
    fn bad_scores_file_gives_empty_table() {
        let dir = temp_dir("badscores");
        let store = store_in(&dir);
        fs::create_dir_all(dir.join("data")).unwrap();
        fs::write(dir.join("data/scores.json"), "{ not json").unwrap();
        assert_eq!(store.load_scores(), Scores::default());
        // One broken table does not lose the others.
        fs::write(
            dir.join("data/scores.json"),
            r#"{"primes": "oops", "equals": [{"name":"A","score":9,"level":2,"date":"2026-01-02"}], "bogus": []}"#,
        )
        .unwrap();
        let s = store.load_scores();
        assert!(s.top(Mode::Primes).is_empty());
        assert_eq!(s.top(Mode::Equals).len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn top_ten_insertion_order() {
        let mut s = Scores::default();
        let m = Mode::Multiples;
        for (i, score) in [50, 90, 10, 70, 30, 100, 20, 80, 60, 40]
            .into_iter()
            .enumerate()
        {
            assert!(s.insert(m, entry(&format!("p{i}"), score)).is_some());
        }
        let got: Vec<u64> = s.top(m).iter().map(|e| e.score).collect();
        assert_eq!(got, [100, 90, 80, 70, 60, 50, 40, 30, 20, 10]);

        // Full table: too low or equal to the last does not get in.
        assert!(!s.qualifies(m, 10));
        assert_eq!(s.insert(m, entry("low", 5)), None);
        assert_eq!(s.insert(m, entry("tie-last", 10)), None);

        // A tie goes below the older equal score.
        assert_eq!(s.insert(m, entry("tie", 70)), Some(4));
        assert_eq!(s.top(m)[3].name, "p3");
        assert_eq!(s.top(m)[4].name, "tie");
        assert_eq!(s.top(m).len(), MAX_SCORES);
        assert_eq!(s.top(m).last().unwrap().score, 20);

        assert_eq!(s.insert(m, entry("best", 1000)), Some(0));
        // Zero never counts, even in an empty table.
        assert!(!s.qualifies(Mode::Factors, 0));
        assert!(s.qualifies(Mode::Factors, 1));
    }

    #[test]
    fn dates() {
        assert_eq!(date_from_days(0), "1970-01-01");
        assert_eq!(date_from_days(59), "1970-03-01");
        assert_eq!(date_from_days(11_016), "2000-02-29");
        assert_eq!(date_from_days(20_795), "2026-12-08");
        assert_eq!(today().len(), 10);
    }
}

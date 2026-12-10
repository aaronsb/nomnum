//! Command-line flags.

use std::path::PathBuf;

use clap::Parser;
use clap::builder::{PossibleValuesParser, TypedValueParser};

use crate::game::Mode;

/// A math arcade game: eat the numbers that fit the rule, dodge the Snarks.
#[derive(Parser, Debug, Clone, PartialEq, Eq)]
#[command(name = "nomnum", version, about)]
pub struct Cli {
    /// Start playing this mode right away.
    #[arg(long, value_parser = mode_parser())]
    pub mode: Option<Mode>,

    /// Start at this level (1–99).
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=99))]
    pub level: Option<u32>,

    /// Seed for the boards, so a game can be played again exactly.
    #[arg(long)]
    pub seed: Option<u64>,

    /// Start with all sound off for this session (music and effects).
    #[arg(long)]
    pub mute: bool,

    /// Let the computer play, game after game, until a key is pressed;
    /// then go to the title screen. Takes --mode, --level and --seed for
    /// its games.
    #[arg(long)]
    pub autoplay: bool,

    /// Write every sound effect and music loop as a WAV file into DIR, then exit.
    #[arg(long, value_name = "DIR")]
    pub dump_sfx: Option<PathBuf>,
}

/// Mode names on the command line, matching `Mode::ALL`.
const MODE_NAMES: [&str; 11] = [
    "multiples",
    "factors",
    "primes",
    "equals",
    "mixed",
    "addition",
    "subtraction",
    "multiplication",
    "division",
    "order",
    "tables",
];

fn mode_parser() -> impl TypedValueParser<Value = Mode> {
    PossibleValuesParser::new(MODE_NAMES).map(|s| {
        Mode::ALL
            .into_iter()
            .find(|m| m.name().eq_ignore_ascii_case(&s))
            .expect("possible values come from Mode::ALL")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn command_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_all_flags() {
        let cli = Cli::try_parse_from([
            "nomnum", "--mode", "equals", "--level", "3", "--seed", "42", "--mute",
        ])
        .unwrap();
        assert_eq!(cli.mode, Some(Mode::Equals));
        assert_eq!(cli.level, Some(3));
        assert_eq!(cli.seed, Some(42));
        assert!(cli.mute);
        assert_eq!(cli.dump_sfx, None);

        let cli = Cli::try_parse_from(["nomnum", "--dump-sfx", "out"]).unwrap();
        assert_eq!(cli.dump_sfx, Some(PathBuf::from("out")));
    }

    #[test]
    fn every_mode_parses() {
        for mode in Mode::ALL {
            let name = mode.name().to_ascii_lowercase();
            let cli = Cli::try_parse_from(["nomnum", "--mode", &name]).unwrap();
            assert_eq!(cli.mode, Some(mode));
        }
    }

    /// The operation modes, Order and Tables take their own names on
    /// the command line.

    #[test]
    fn parses_the_operation_modes() {
        for (name, mode) in [
            ("addition", Mode::Addition),
            ("subtraction", Mode::Subtraction),
            ("multiplication", Mode::Multiplication),
            ("division", Mode::Division),
            ("order", Mode::Order),
            ("tables", Mode::Tables),
        ] {
            let cli = Cli::try_parse_from(["nomnum", "--mode", name, "--level", "3"]).unwrap();
            assert_eq!(cli.mode, Some(mode), "{name}");
        }
        assert!(Cli::try_parse_from(["nomnum", "--mode", "add"]).is_err());
    }

    #[test]
    fn rejects_bad_values() {
        assert!(Cli::try_parse_from(["nomnum", "--mode", "fractions"]).is_err());
        assert!(Cli::try_parse_from(["nomnum", "--level", "0"]).is_err());
        assert!(Cli::try_parse_from(["nomnum", "--seed", "-1"]).is_err());
    }
}

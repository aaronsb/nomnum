mod app;
mod audio;
mod cli;
mod game;
mod gfx;
mod mixdown;
mod store;
mod ui;

use clap::Parser;

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    let cli = cli::Cli::parse();

    if let Some(dir) = &cli.dump_sfx {
        audio::dump_sfx(dir)?;
        mixdown::write_snark_mix(dir)?;
        println!(
            "Wrote {} sound effects, {} step sounds, a mix of Snarks stepping and the music loops to {}",
            audio::Sfx::ALL.len(),
            audio::StepSound::ALL.len(),
            dir.display()
        );
        return Ok(());
    }

    match app::run(cli)? {
        app::Outcome::Quit => {}
        app::Outcome::NoSextants => println!("{}", ui::startup::FONT_NOTE),
    }
    Ok(())
}

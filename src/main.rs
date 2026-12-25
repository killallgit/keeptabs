mod logging;
mod run;

use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};

/// Keep tabs on your work.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print and log a run marker.
    Run,
}

fn main() -> ExitCode {
    match execute() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn execute() -> Result<()> {
    load_dotenv()?;
    let cli = Cli::parse();
    let subscriber = logging::subscriber()?;
    tracing::subscriber::with_default(subscriber, || match cli.command {
        Command::Run => run::run(),
    });
    Ok(())
}

fn load_dotenv() -> Result<()> {
    match dotenvy::dotenv() {
        Ok(_) => Ok(()),
        Err(error) if error.not_found() => Ok(()),
        // The original parse error includes the line, which could contain secrets.
        Err(dotenvy::Error::LineParse(..)) => bail!(".env has an invalid line"),
        Err(error) => Err(error).context("could not load .env"),
    }
}

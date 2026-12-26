mod capture;
mod config;
mod hooks;
mod logging;
mod run;
mod summarize;

use std::path::PathBuf;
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
    /// Capture the first prompt hook payload per session from stdin.
    Capture {
        #[arg(long, value_enum, hide = true)]
        managed_hook: Option<capture::Host>,
        // Accepted for older installed hooks; never used to choose the capture directory.
        #[arg(long, hide = true)]
        project_dir: Option<PathBuf>,
    },
    /// Manage Keeptabs capture hooks for Claude Code or Pi.
    Hooks {
        #[command(subcommand)]
        action: hooks::Action,
    },
    /// Summarize a captured first prompt with OpenRouter and append it to the log.
    Summarize { session_id: String },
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
    match Cli::parse().command {
        Command::Run => {
            let config_dir = config::dir()?;
            load_dotenv()?;
            let subscriber = logging::subscriber(&config_dir)?;
            tracing::subscriber::with_default(subscriber, run::run);
            Ok(())
        }
        Command::Capture { managed_hook, .. } => {
            capture::capture(std::io::stdin().lock(), managed_hook, &config::dir()?)
        }
        Command::Hooks { action } => hooks::run(action),
        Command::Summarize { session_id } => {
            let config_dir = config::dir()?;
            load_dotenv()?;
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .context("could not start the summary runtime")?
                .block_on(summarize::run(&config_dir, &session_id))
        }
    }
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

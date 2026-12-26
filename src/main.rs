mod capture;
mod hooks;
mod logging;
mod run;
mod summarize;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail, ensure};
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
            load_dotenv()?;
            let subscriber = logging::subscriber()?;
            tracing::subscriber::with_default(subscriber, run::run);
            Ok(())
        }
        Command::Capture {
            managed_hook,
            project_dir,
        } => {
            ensure!(
                project_dir.as_deref().is_none_or(Path::is_absolute),
                "hook project directory must be absolute"
            );
            capture::capture(
                std::io::stdin().lock(),
                managed_hook,
                project_dir.as_deref(),
            )
        }
        Command::Hooks { action } => hooks::run(action),
        Command::Summarize { session_id } => {
            load_dotenv()?;
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .context("could not start the summary runtime")?
                .block_on(summarize::run(&session_id))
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

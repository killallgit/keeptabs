use std::fs;
use std::sync::Mutex;

use anyhow::{Context, Result};
use time::macros::format_description;
use tracing::{Level, Subscriber};
use tracing_subscriber::fmt::time::UtcTime;

const LOG_PATH: &str = ".tabs/stdout.log";

pub fn subscriber() -> Result<impl Subscriber + Send + Sync> {
    fs::create_dir_all(".tabs").context("could not create .tabs")?;
    // Replace the file so `tail -F` can detect a new run even if the log size is unchanged.
    let file = tempfile::NamedTempFile::new_in(".tabs")
        .context("could not create a new log in .tabs")?
        .persist(LOG_PATH)
        .context("could not replace .tabs/stdout.log")?;
    Ok(file_subscriber(file))
}

pub fn append_subscriber() -> Result<impl Subscriber + Send + Sync> {
    let mut options = fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options
        .open(LOG_PATH)
        .context("could not open .tabs/stdout.log")?;
    Ok(file_subscriber(file))
}

fn file_subscriber(file: fs::File) -> impl Subscriber + Send + Sync {
    let timer = UtcTime::new(format_description!(
        "[year]-[month]-[day] [hour]:[minute]:[second]Z"
    ));
    tracing_subscriber::fmt()
        .with_timer(timer)
        .with_writer(Mutex::new(file))
        .with_max_level(Level::INFO)
        .with_ansi(false)
        .finish()
}

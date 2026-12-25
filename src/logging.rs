use std::fs;
use std::sync::Mutex;

use anyhow::{Context, Result};
use time::macros::format_description;
use tracing::{Level, Subscriber};
use tracing_subscriber::fmt::time::UtcTime;

pub fn subscriber() -> Result<impl Subscriber + Send + Sync> {
    fs::create_dir_all(".tabs").context("could not create .tabs")?;
    // Replace the file so `tail -F` can detect a new run even if the log size is unchanged.
    let file = tempfile::NamedTempFile::new_in(".tabs")
        .context("could not create a new log in .tabs")?
        .persist(".tabs/stdout.log")
        .context("could not replace .tabs/stdout.log")?;

    let timer = UtcTime::new(format_description!(
        "[year]-[month]-[day] [hour]:[minute]:[second]Z"
    ));
    Ok(tracing_subscriber::fmt()
        .with_timer(timer)
        .with_writer(Mutex::new(file))
        .with_max_level(Level::INFO)
        .with_ansi(false)
        .finish())
}

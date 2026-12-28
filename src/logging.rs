use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context, Result};
use time::{OffsetDateTime, macros::format_description};
use tracing::{Level, Subscriber};
use tracing_subscriber::fmt::time::UtcTime;

const LOG_FILE: &str = "stdout.log";

pub fn subscriber(config_dir: &Path) -> Result<impl Subscriber + Send + Sync> {
    fs::create_dir_all(config_dir).context("could not create the Keeptabs directory")?;
    // Replace the file so `tail -F` can detect a new run even if the log size is unchanged.
    let file = tempfile::NamedTempFile::new_in(config_dir)
        .context("could not create a new log in the Keeptabs directory")?
        .persist(config_dir.join(LOG_FILE))
        .context("could not replace stdout.log")?;
    Ok(file_subscriber(file))
}

pub fn append_summary(config_dir: &Path, session_id: &str, summary: &str) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options
        .open(config_dir.join(LOG_FILE))
        .context("could not open stdout.log")?;
    write_summary(file, session_id, summary).context("could not write summary to stdout.log")
}

fn write_summary(mut output: impl Write, session_id: &str, summary: &str) -> Result<()> {
    let timestamp = OffsetDateTime::now_utc().format(format_description!(
        "[year]-[month]-[day] [hour]:[minute]:[second]Z"
    ))?;
    // Debug formatting escapes newlines and control characters in the summary.
    let line = format!(
        "{timestamp}  INFO Summary session_id={session_id} summary={:?}\n",
        summary.trim()
    );
    output.write_all(line.as_bytes())?;
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_write_propagates_io_errors() {
        let mut no_space = &mut [][..];
        let error = write_summary(&mut no_space, "test-session", "test summary").unwrap_err();
        assert_eq!(
            error.downcast_ref::<std::io::Error>().unwrap().kind(),
            std::io::ErrorKind::WriteZero
        );
    }

    #[test]
    fn summary_appends_one_line_without_replacing_the_log() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LOG_FILE);
        fs::write(&path, "existing\n").unwrap();
        append_summary(dir.path(), "test-session", "first\nsecond").unwrap();
        let log = fs::read_to_string(path).unwrap();
        assert_eq!(log.lines().count(), 2);
        assert!(log.starts_with("existing\n"));
        assert!(log.ends_with("Summary session_id=test-session summary=\"first\\nsecond\"\n"));
    }
}

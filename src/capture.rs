use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;

use anyhow::{Context, Result, anyhow, ensure};
use serde_json::Value;
use tempfile::NamedTempFile;

pub fn capture(input: impl Read) -> Result<()> {
    let payload: Value = serde_json::from_reader(input)
        .map_err(|_| anyhow!("expected a Claude Code hook JSON payload on stdin"))?;
    ensure!(
        payload["hook_event_name"].as_str() == Some("UserPromptSubmit"),
        "expected a UserPromptSubmit hook event"
    );
    ensure!(payload["prompt"].is_string(), "expected a prompt string");
    let session_id = payload["session_id"]
        .as_str()
        .filter(|id| {
            !id.is_empty()
                && id.len() <= 128
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
        .context("expected a valid session_id")?;

    let dir = Path::new(".tabs/captures");
    let path = dir.join(format!("{session_id}.jsonl"));
    if path
        .try_exists()
        .context("could not check for existing capture")?
    {
        return Ok(());
    }

    fs::create_dir_all(dir).context("could not create .tabs/captures")?;
    let mut line = serde_json::to_vec(&payload).context("could not encode hook payload")?;
    line.push(b'\n');
    let mut file = NamedTempFile::new_in(dir).context("could not create temporary capture")?;
    file.write_all(&line).context("could not write capture")?;

    // Publish only a complete record; if another hook wins the race, keep its capture.
    match file.persist_noclobber(path) {
        Ok(_) => Ok(()),
        Err(error) if error.error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error.error).context("could not save capture"),
    }
}

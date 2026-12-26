use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, ensure};
use clap::ValueEnum;
use serde_json::Value;
use tempfile::NamedTempFile;

const CAPTURES_DIR: &str = "captures";

#[derive(Clone, Copy, ValueEnum)]
pub enum Host {
    Claude,
    Pi,
}

pub fn path_for_session(config_dir: &Path, session_id: &str) -> Result<PathBuf> {
    ensure!(
        !session_id.is_empty()
            && session_id.len() <= 128
            && session_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
        "expected a valid session_id"
    );
    Ok(config_dir
        .join(CAPTURES_DIR)
        .join(format!("{session_id}.jsonl")))
}

pub fn capture(input: impl Read, legacy_host: Option<Host>, config_dir: &Path) -> Result<()> {
    let payload: Value = serde_json::from_reader(input)
        .map_err(|_| anyhow!("expected a hook JSON payload on stdin"))?;
    let host = legacy_host.unwrap_or_else(|| {
        if payload["host"] == "pi" {
            Host::Pi
        } else {
            Host::Claude
        }
    });
    match host {
        Host::Claude => ensure!(
            payload["hook_event_name"].as_str() == Some("UserPromptSubmit"),
            "expected a UserPromptSubmit hook event"
        ),
        Host::Pi => ensure!(
            payload["host"].as_str() == Some("pi") && payload["event"].as_str() == Some("input"),
            "expected a Pi input hook event"
        ),
    }
    ensure!(payload["prompt"].is_string(), "expected a prompt string");
    let session_id = payload["session_id"]
        .as_str()
        .context("expected a valid session_id")?;
    let path = path_for_session(config_dir, session_id)?;
    if path
        .try_exists()
        .context("could not check for existing capture")?
    {
        return Ok(());
    }

    let dir = config_dir.join(CAPTURES_DIR);
    fs::create_dir_all(&dir).context("could not create the capture directory")?;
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

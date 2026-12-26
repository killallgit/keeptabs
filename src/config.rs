use std::env;
use std::path::PathBuf;

use anyhow::{Context, Result};

pub fn dir() -> Result<PathBuf> {
    Ok(env::home_dir()
        .context("could not locate the home directory")?
        .join(".config")
        .join("keeptabs"))
}

use std::env;
use std::path::PathBuf;

use anyhow::{Context, Result};

pub fn dir() -> Result<PathBuf> {
    if let Some(path) = env::var_os("KEEPTABS_CONFIG_DIR").filter(|path| !path.is_empty()) {
        return Ok(PathBuf::from(path));
    }

    let xdg = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let base = xdg.or_else(|| env::home_dir().map(|home| home.join(".config")));
    Ok(base
        .context("could not locate the home directory; set KEEPTABS_CONFIG_DIR")?
        .join(".tabs"))
}

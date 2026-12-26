use std::env;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, ensure};
use clap::{Args, Subcommand, ValueEnum};
use serde_json::{Value, json};
use tempfile::NamedTempFile;

const COMMAND: &str = "keeptabs";
const CLAUDE_EVENT: &str = "UserPromptSubmit";
const CLAUDE_ARGS: [&str; 1] = ["capture"];
const CLAUDE_STATUS: &str = "Keeptabs: capture first prompt";
const PI_EXTENSION: &[u8] = include_bytes!("keeptabs-capture.ts");
const PI_FILENAME: &str = "extensions/keeptabs-capture.ts";

#[derive(Clone, Copy, ValueEnum)]
enum Host {
    Claude,
    Pi,
}

#[derive(Subcommand)]
pub enum Action {
    /// Install the Keeptabs capture hook in the selected scope.
    Install(Target),
    /// Uninstall only the Keeptabs-managed capture hook in the selected scope.
    Uninstall(Target),
}

#[derive(Args)]
pub struct Target {
    #[arg(value_enum)]
    host: Host,
    /// Use the host's user configuration instead of the current project.
    #[arg(long)]
    global: bool,
}

pub fn run(action: Action) -> Result<()> {
    let (target, install) = match action {
        Action::Install(target) => (target, true),
        Action::Uninstall(target) => (target, false),
    };
    if install {
        ensure!(
            keeptabs_on_path(),
            "keeptabs is not executable on PATH; install it or add its directory to PATH first"
        );
    }
    let path = target.path()?;
    let changed = match target.host {
        Host::Claude => update_claude(&path, install),
        Host::Pi => update_pi(&path, install),
    }
    .with_context(|| format!("could not update {}", path.display()))?;
    let status = match (changed, install) {
        (true, true) => "Installed",
        (true, false) => "Removed",
        (false, true) => "Already installed",
        (false, false) => "No managed hook found",
    };
    println!("{status}: {}", path.display());
    Ok(())
}

fn keeptabs_on_path() -> bool {
    let Some(path) = env::var_os("PATH") else {
        return false;
    };
    let binary = if cfg!(windows) {
        "keeptabs.exe"
    } else {
        COMMAND
    };
    env::split_paths(&path).any(|dir| {
        let Ok(metadata) = fs::metadata(dir.join(binary)) else {
            return false;
        };
        if !metadata.is_file() {
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            metadata.permissions().mode() & 0o111 != 0
        }
        #[cfg(not(unix))]
        true
    })
}

impl Target {
    fn path(&self) -> Result<PathBuf> {
        if !self.global {
            let cwd = env::current_dir().context("could not read the project directory")?;
            return Ok(match self.host {
                Host::Claude => cwd.join(".claude/settings.local.json"),
                Host::Pi => cwd.join(".pi").join(PI_FILENAME),
            });
        }

        let (var, default, file) = match self.host {
            Host::Claude => ("CLAUDE_CONFIG_DIR", ".claude", "settings.json"),
            Host::Pi => ("PI_CODING_AGENT_DIR", ".pi/agent", PI_FILENAME),
        };
        let dir = match env::var_os(var).filter(|dir| !dir.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => env::home_dir()
                .context("could not locate the home directory")?
                .join(default),
        };
        Ok(dir.join(file))
    }
}

fn update_claude(path: &Path, install: bool) -> Result<bool> {
    let original = Snapshot::read(path)?;
    let mut settings: Value = match &original {
        Some(file) => serde_json::from_slice(&file.bytes)
            .map_err(|_| anyhow!("settings are not valid JSON; left unchanged"))?,
        None if !install => return Ok(false),
        None => json!({}),
    };
    let settings = settings
        .as_object_mut()
        .context("settings must be a JSON object")?;
    if !install && !settings.contains_key("hooks") {
        return Ok(false);
    }
    let hooks = settings
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .context("hooks must be a JSON object")?;
    if !install && !hooks.contains_key(CLAUDE_EVENT) {
        return Ok(false);
    }
    let event = hooks
        .entry(CLAUDE_EVENT)
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .context("UserPromptSubmit must be a JSON array")?;

    validate_claude_event(event)?;
    if install {
        if event
            .iter()
            .filter_map(|group| group["hooks"].as_array())
            .flatten()
            .any(is_our_claude_hook)
        {
            return Ok(false);
        }
        event.push(json!({"hooks": [{
            "type": "command", "command": COMMAND, "args": CLAUDE_ARGS,
            "async": true, "timeout": 5, "statusMessage": CLAUDE_STATUS
        }]}));
    } else {
        let mut changed = false;
        event.retain_mut(|group| {
            let only_hooks = group.as_object().is_some_and(|group| group.len() == 1);
            let entries = group["hooks"].as_array_mut().expect("validated hook group");
            let before = entries.len();
            entries.retain(|hook| !is_our_claude_hook(hook));
            let removed = entries.len() != before;
            changed |= removed;
            !(removed && only_hooks && entries.is_empty())
        });
        if !changed {
            return Ok(false);
        }
        if event.is_empty() {
            hooks.remove(CLAUDE_EVENT);
        }
    }
    let mut bytes = serde_json::to_vec_pretty(settings).context("could not encode settings")?;
    bytes.push(b'\n');
    save(path, original.as_ref(), &bytes)?;
    Ok(true)
}

fn validate_claude_event(event: &[Value]) -> Result<()> {
    for group in event {
        ensure!(
            group.get("matcher").is_none_or(Value::is_string),
            "UserPromptSubmit matcher must be a string"
        );
        let entries = group["hooks"]
            .as_array()
            .context("each UserPromptSubmit group must have a hooks array")?;
        for hook in entries {
            let kind = hook["type"]
                .as_str()
                .context("each UserPromptSubmit hook must have a string type")?;
            if kind == "command" {
                ensure!(
                    hook["command"].is_string()
                        && hook.get("args").is_none_or(|args| {
                            args.as_array()
                                .is_some_and(|args| args.iter().all(Value::is_string))
                        }),
                    "UserPromptSubmit command hooks must have a command string and optional string arguments"
                );
            }
        }
    }
    Ok(())
}

fn is_our_claude_hook(hook: &Value) -> bool {
    hook["type"] == "command"
        && hook["command"] == COMMAND
        && hook["args"] == json!(CLAUDE_ARGS)
        && hook["statusMessage"] == CLAUDE_STATUS
}

fn update_pi(path: &Path, install: bool) -> Result<bool> {
    match (Snapshot::read(path)?, install) {
        (None, false) => Ok(false),
        (None, true) => {
            save(path, None, PI_EXTENSION)?;
            Ok(true)
        }
        (Some(file), _) if file.bytes != PI_EXTENSION => Err(anyhow!(
            "Pi extension differs from the generated file; left unchanged"
        )),
        (Some(_), true) => Ok(false),
        (Some(file), false) => {
            check_unchanged(path, &file)?;
            fs::remove_file(path).context("could not remove the Keeptabs extension")?;
            Ok(true)
        }
    }
}

struct Snapshot {
    bytes: Vec<u8>,
    permissions: fs::Permissions,
}

impl Snapshot {
    fn read(path: &Path) -> Result<Option<Self>> {
        match fs::symlink_metadata(path) {
            Ok(metadata) => {
                ensure!(
                    metadata.is_file(),
                    "expected a regular file, not a symlink or directory"
                );
                Ok(Some(Self {
                    bytes: fs::read(path).context("could not read the existing file")?,
                    permissions: metadata.permissions(),
                }))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error).context("could not inspect the existing file"),
        }
    }
}

fn check_unchanged(path: &Path, original: &Snapshot) -> Result<()> {
    ensure!(
        Snapshot::read(path)?.is_some_and(|current| current.bytes == original.bytes),
        "file changed during the update; try again"
    );
    Ok(())
}

fn save(path: &Path, original: Option<&Snapshot>, bytes: &[u8]) -> Result<()> {
    let dir = path
        .parent()
        .context("target does not have a parent directory")?;
    fs::create_dir_all(dir).context("could not create the configuration directory")?;
    let mut file = NamedTempFile::new_in(dir).context("could not create a temporary file")?;
    file.write_all(bytes)
        .context("could not write the temporary file")?;
    if let Some(original) = original {
        file.as_file()
            .set_permissions(original.permissions.clone())
            .context("could not preserve file permissions")?;
        check_unchanged(path, original)?;
        file.persist(path)
            .context("could not replace the configuration file")?;
    } else {
        file.persist_noclobber(path)
            .context("could not create the configuration file")?;
    }
    Ok(())
}

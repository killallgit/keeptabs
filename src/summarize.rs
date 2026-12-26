use std::fs;
use std::path::Path;

use anyhow::{Context, Result, anyhow, ensure};
use keeptabs::llm::openrouter::OpenRouter;
use serde_json::Value;

use crate::{capture, logging};

const PROMPT_PATH: &str = "config/prompts/summarize.txt";

pub async fn run(config_dir: &Path, session_id: &str) -> Result<()> {
    let path = capture::path_for_session(config_dir, session_id)?;
    let record = fs::read(&path).with_context(|| format!("could not read {}", path.display()))?;
    let payload: Value = serde_json::from_slice(&record)
        .map_err(|_| anyhow!("capture is not a valid JSON record"))?;
    let text = payload["prompt"]
        .as_str()
        .filter(|text| !text.trim().is_empty())
        .context("capture does not contain a nonempty prompt")?;
    let instructions =
        fs::read_to_string(PROMPT_PATH).with_context(|| format!("could not read {PROMPT_PATH}"))?;
    let instructions = instructions.trim();
    ensure!(!instructions.is_empty(), "{PROMPT_PATH} is empty");

    let summary = OpenRouter::from_env()?
        .summarize(instructions, text)
        .await?;
    let subscriber = logging::append_subscriber(config_dir)?;
    tracing::subscriber::with_default(subscriber, || {
        // Quote newlines and control characters so the summary stays one log entry.
        tracing::info!(%session_id, summary = ?summary.trim(), "Summary");
    });
    Ok(())
}

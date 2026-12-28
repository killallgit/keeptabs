use std::env;

use anyhow::{Result, anyhow, ensure};
use rig_core::completion::CompletionRequest;
use rig_core::providers::{openai::OpenAI, openrouter};

const SUMMARY_MODEL_ENV: &str = "TABS_OPENROUTER__SUMMARY_MODEL";
const DEFAULT_SUMMARY_MODEL: &str = "openai/gpt-4.1-mini";

pub struct OpenRouter {
    client: OpenAI,
    summary_model: String,
}

impl OpenRouter {
    /// Configure the summary client from the environment. Load `.env` first if needed.
    pub fn from_env() -> Result<Self> {
        let api_key = env::var("OPENROUTER_API_KEY")
            .map_err(|_| anyhow!("OPENROUTER_API_KEY is missing or invalid"))?;
        ensure!(
            !api_key.trim().is_empty(),
            "OPENROUTER_API_KEY is missing or invalid"
        );
        let summary_model = match env::var(SUMMARY_MODEL_ENV) {
            Ok(model) => model,
            Err(env::VarError::NotPresent) => DEFAULT_SUMMARY_MODEL.to_owned(),
            Err(env::VarError::NotUnicode(_)) => {
                return Err(anyhow!("{SUMMARY_MODEL_ENV} must be valid UTF-8"));
            }
        };
        ensure!(
            !summary_model.trim().is_empty(),
            "{SUMMARY_MODEL_ENV} must not be empty"
        );
        Ok(Self {
            client: openrouter::new(api_key),
            summary_model,
        })
    }

    /// Send `text` to OpenRouter using the supplied instructions.
    pub async fn summarize(&self, instructions: &str, text: &str) -> Result<String> {
        ensure!(
            !text.trim().is_empty(),
            "text to summarize must not be empty"
        );
        let request = CompletionRequest::new(text).preamble(instructions);
        let response = self
            .client
            .chat(&self.summary_model)
            .call(request)
            .await
            // Provider errors may include input text. Do not surface their bodies.
            .map_err(|_| anyhow!("OpenRouter summary request failed"))?;
        let summary = response.text();
        ensure!(!summary.trim().is_empty(), "OpenRouter returned no summary");
        Ok(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rig_core::providers::openai::wire::{OPENROUTER, OpenAIConfig};
    use rig_core::test_utils::RecordingHttpClient;

    #[tokio::test]
    async fn summarizes_with_the_configured_model_and_supplied_prompt() {
        let transport = RecordingHttpClient::new(
            r#"{"id":"test","model":"test/summary-model","choices":[{"index":0,"message":{"role":"assistant","content":"A short summary."},"finish_reason":"stop"}]}"#,
        );
        let router = OpenRouter {
            client: OpenAIConfig::with_key(&OPENROUTER, "test-key").connect(transport.clone()),
            summary_model: "test/summary-model".to_owned(),
        };

        assert_eq!(
            router
                .summarize("Summarize in one sentence", "Text to summarize.")
                .await
                .unwrap(),
            "A short summary."
        );

        let requests = transport.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.uri, "https://openrouter.ai/api/v1/chat/completions");
        assert_eq!(request.headers["authorization"], "Bearer test-key");
        let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        assert_eq!(body["model"], "test/summary-model");
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(
            body["messages"][0]["content"][0]["text"],
            "Summarize in one sentence"
        );
        assert_eq!(body["messages"][1]["role"], "user");
        assert_eq!(body["messages"][1]["content"], "Text to summarize.");
    }
}

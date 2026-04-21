use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::config::build_http_client;

const RESPONSES_URL: &str = "https://api.openai.com/v1/responses";

#[derive(Debug, Error)]
pub enum OpenAiError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("api returned no text output")]
    NoContent,

    #[error("failed to parse model response as json: {0}")]
    Parse(String),
}

#[derive(Debug, Clone)]
pub struct OpenAiClient {
    http: Client,
    api_key: String,
    model: String,
}

impl OpenAiClient {
    pub fn new(api_key: String, model: String) -> Self {
        Self {
            http: build_http_client(),
            api_key,
            model,
        }
    }

    /// Send a developer + user message through the Responses API and
    /// deserialise the structured JSON reply into `T`.
    pub async fn chat<T>(&self, system: &str, user: &str) -> Result<T, OpenAiError>
    where
        T: for<'de> serde::Deserialize<'de>,
    {
        let body = ResponseRequest {
            model: self.model.clone(),
            instructions: system.to_string(),
            input: vec![ResponseInputItem {
                role: "user".to_string(),
                content: vec![ResponseInputText {
                    kind: "input_text".to_string(),
                    text: user.to_string(),
                }],
            }],
            text: ResponseTextConfig {
                format: ResponseFormat {
                    kind: "json_object".to_string(),
                },
            },
            max_output_tokens: 2048,
        };

        let response = self
            .http
            .post(RESPONSES_URL)
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await?
            .error_for_status()?;

        let envelope: ResponseEnvelope = response.json().await?;
        let content = envelope
            .output
            .into_iter()
            .filter(|item| item.kind == "message")
            .flat_map(|item| item.content.into_iter())
            .find_map(|item| {
                if item.kind == "output_text" {
                    item.text
                } else {
                    None
                }
            })
            .ok_or(OpenAiError::NoContent)?;

        serde_json::from_str(&content).map_err(|e| OpenAiError::Parse(e.to_string()))
    }
}

// ── request shapes ───────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
struct ResponseRequest {
    model: String,
    instructions: String,
    input: Vec<ResponseInputItem>,
    text: ResponseTextConfig,
    max_output_tokens: u32,
}

#[derive(Debug, Serialize)]
struct ResponseInputItem {
    role: String,
    content: Vec<ResponseInputText>,
}

#[derive(Debug, Serialize)]
struct ResponseInputText {
    #[serde(rename = "type")]
    kind: String,
    text: String,
}

#[derive(Debug, Serialize)]
struct ResponseTextConfig {
    format: ResponseFormat,
}

#[derive(Debug, Serialize)]
struct ResponseFormat {
    #[serde(rename = "type")]
    kind: String,
}

// ── response shapes ──────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct ResponseEnvelope {
    output: Vec<ResponseOutputItem>,
}

#[derive(Debug, Deserialize)]
struct ResponseOutputItem {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    content: Vec<ResponseContentItem>,
}

#[derive(Debug, Deserialize)]
struct ResponseContentItem {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

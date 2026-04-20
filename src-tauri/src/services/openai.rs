use reqwest::Client;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const CHAT_URL: &str = "https://api.openai.com/v1/chat/completions";

#[derive(Debug, Error)]
pub enum OpenAiError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("api returned no choices")]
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
            http: Client::new(),
            api_key,
            model,
        }
    }

    /// Send a system + user message and deserialise the JSON reply into `T`.
    /// The model is instructed to respond with `response_format: json_object`,
    /// so the content field is always valid JSON when the call succeeds.
    pub async fn chat<T>(&self, system: &str, user: &str) -> Result<T, OpenAiError>
    where
        T: for<'de> serde::Deserialize<'de>,
    {
        let body = ChatRequest {
            model: self.model.clone(),
            messages: vec![
                ChatMessage {
                    role: "system".to_string(),
                    content: system.to_string(),
                },
                ChatMessage {
                    role: "user".to_string(),
                    content: user.to_string(),
                },
            ],
            response_format: ResponseFormat {
                kind: "json_object".to_string(),
            },
            max_tokens: 2048,
        };

        let response = self
            .http
            .post(CHAT_URL)
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await?
            .error_for_status()?;

        let envelope: ChatResponse = response.json().await?;

        let content = envelope
            .choices
            .into_iter()
            .next()
            .ok_or(OpenAiError::NoContent)?
            .message
            .content;

        serde_json::from_str(&content).map_err(|e| OpenAiError::Parse(e.to_string()))
    }
}

// ── request shapes ───────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    response_format: ResponseFormat,
    max_tokens: u32,
}

#[derive(Debug, Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Serialize)]
struct ResponseFormat {
    #[serde(rename = "type")]
    kind: String,
}

// ── response shapes ──────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatResponseMessage,
}

#[derive(Debug, Deserialize)]
struct ChatResponseMessage {
    content: String,
}

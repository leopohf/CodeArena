//! OpenAI-compatible chat completions (OpenAI, Ollama, LM Studio, …).
#![allow(dead_code)] // `stream` is wired into the generation commands in a later task

use serde_json::{json, Value};

use super::provider::Prompt;
use super::settings::AiConfig;

/// JSON is requested in the prompt: not every server accepts `response_format`.
pub fn openai_body(c: &AiConfig, p: &Prompt) -> Value {
    let system = format!(
        "{}\n\nResponde únicamente con un objeto JSON que cumpla este esquema JSON:\n{}",
        p.system, p.schema
    );
    let mut body = json!({
        "model": c.model,
        "max_tokens": 16000,
        "stream": true,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": p.user },
        ],
    });
    if let Some(t) = c.temperature {
        body["temperature"] = json!(t);
    }
    body
}

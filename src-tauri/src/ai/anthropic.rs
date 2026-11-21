//! Anthropic Messages API (raw HTTP).
#![allow(dead_code)] // `stream` is wired into the generation commands in a later task

use serde_json::{json, Value};

use super::provider::Prompt;
use super::settings::{AiConfig, ANTHROPIC_URL};

pub const VERSION: &str = "2026-10-21";
pub const BETA: &str = "server-side-fallback-2026-07-01";

pub fn is_default_url(c: &AiConfig) -> bool {
    c.base_url == ANTHROPIC_URL
}

/// No `temperature`/`top_p`/`top_k`: this API version rejects them.
pub fn anthropic_body(c: &AiConfig, p: &Prompt) -> Value {
    let mut body = json!({
        "model": c.model,
        "max_tokens": 32000,
        "stream": true,
        "system": p.system,
        "messages": [{ "role": "user", "content": p.user }],
        "output_config": {
            "effort": "medium",
            "format": { "type": "json_schema", "schema": p.schema },
        },
    });
    if is_default_url(c) {
        body["fallbacks"] = json!("default");
    }
    body
}

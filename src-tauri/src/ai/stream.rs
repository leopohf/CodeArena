//! Maps provider SSE events to what the UI cares about. Only `text_delta`
//! text is surfaced; thinking blocks and everything else are ignored.

use serde_json::Value;

use super::sse::SseEvent;

#[allow(dead_code)] // consumed by the stream client in a later task
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamItem {
    Text(String),
    Done { truncated: bool },
    Error(String),
    Ignore,
}

/// Anthropic Messages stream. Remembers a `max_tokens` stop reason until
/// `message_stop`.
#[allow(dead_code)] // consumed by the stream client in a later task
#[derive(Debug, Default)]
pub struct AnthropicStream {
    truncated: bool,
}

#[allow(dead_code)] // consumed by the stream client in a later task
impl AnthropicStream {
    pub fn item(&mut self, e: &SseEvent) -> StreamItem {
        let Ok(v) = serde_json::from_str::<Value>(&e.data) else {
            return StreamItem::Ignore;
        };
        match v["type"].as_str() {
            Some("content_block_delta") => {
                let d = &v["delta"];
                match (d["type"].as_str(), d["text"].as_str()) {
                    (Some("text_delta"), Some(t)) if !t.is_empty() => {
                        StreamItem::Text(t.to_string())
                    }
                    _ => StreamItem::Ignore,
                }
            }
            Some("message_delta") => match v["delta"]["stop_reason"].as_str() {
                Some("max_tokens") => {
                    self.truncated = true;
                    StreamItem::Ignore
                }
                Some("refusal") => StreamItem::Error("La IA rechazó la solicitud.".to_string()),
                _ => StreamItem::Ignore,
            },
            Some("message_stop") => StreamItem::Done {
                truncated: self.truncated,
            },
            Some("error") => StreamItem::Error(
                v["error"]["message"]
                    .as_str()
                    .unwrap_or("Error del proveedor de IA.")
                    .to_string(),
            ),
            _ => StreamItem::Ignore,
        }
    }
}

/// OpenAI chat-completions stream. Remembers `finish_reason: "length"`
/// until `[DONE]`.
#[allow(dead_code)] // consumed by the stream client in a later task
#[derive(Debug, Default)]
pub struct OpenAiStream {
    truncated: bool,
}

#[allow(dead_code)] // consumed by the stream client in a later task
impl OpenAiStream {
    pub fn item(&mut self, e: &SseEvent) -> StreamItem {
        if e.data.trim() == "[DONE]" {
            return StreamItem::Done {
                truncated: self.truncated,
            };
        }
        let Ok(v) = serde_json::from_str::<Value>(&e.data) else {
            return StreamItem::Ignore;
        };
        if let Some(err) = v.get("error") {
            return StreamItem::Error(
                err["message"]
                    .as_str()
                    .unwrap_or("Error del proveedor de IA.")
                    .to_string(),
            );
        }
        let choice = &v["choices"][0];
        if choice["finish_reason"].as_str() == Some("length") {
            self.truncated = true;
        }
        match choice["delta"]["content"].as_str() {
            Some(t) if !t.is_empty() => StreamItem::Text(t.to_string()),
            _ => StreamItem::Ignore,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(data: &str) -> SseEvent {
        SseEvent {
            event: None,
            data: data.to_string(),
        }
    }

    #[test]
    fn anthropic_text_and_stop() {
        let mut s = AnthropicStream::default();
        let d = r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hola"}}"#;
        assert_eq!(s.item(&e(d)), StreamItem::Text("Hola".into()));
        let md = r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"}}"#;
        assert_eq!(s.item(&e(md)), StreamItem::Ignore);
        assert_eq!(
            s.item(&e(r#"{"type":"message_stop"}"#)),
            StreamItem::Done { truncated: false }
        );
        assert_eq!(s.item(&e(r#"{"type":"ping"}"#)), StreamItem::Ignore);
        assert_eq!(s.item(&e("not json")), StreamItem::Ignore);
        let err = r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
        assert_eq!(s.item(&e(err)), StreamItem::Error("Overloaded".into()));
    }

    #[test]
    fn anthropic_ignores_thinking_deltas() {
        let mut s = AnthropicStream::default();
        let d = r#"{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hmm"}}"#;
        assert_eq!(s.item(&e(d)), StreamItem::Ignore);
        let d = r#"{"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"x"}}"#;
        assert_eq!(s.item(&e(d)), StreamItem::Ignore);
    }

    #[test]
    fn anthropic_max_tokens_is_truncated() {
        let mut s = AnthropicStream::default();
        let md = r#"{"type":"message_delta","delta":{"stop_reason":"max_tokens"}}"#;
        assert_eq!(s.item(&e(md)), StreamItem::Ignore);
        assert_eq!(
            s.item(&e(r#"{"type":"message_stop"}"#)),
            StreamItem::Done { truncated: true }
        );
    }

    #[test]
    fn anthropic_refusal_is_error() {
        let mut s = AnthropicStream::default();
        let md = r#"{"type":"message_delta","delta":{"stop_reason":"refusal"}}"#;
        assert_eq!(
            s.item(&e(md)),
            StreamItem::Error("La IA rechazó la solicitud.".into())
        );
    }

    #[test]
    fn openai_text_and_done() {
        let mut s = OpenAiStream::default();
        let d = r#"{"choices":[{"index":0,"delta":{"content":"Hi"},"finish_reason":null}]}"#;
        assert_eq!(s.item(&e(d)), StreamItem::Text("Hi".into()));
        let role = r#"{"choices":[{"index":0,"delta":{"role":"assistant"},"finish_reason":null}]}"#;
        assert_eq!(s.item(&e(role)), StreamItem::Ignore);
        let stop = r#"{"choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}"#;
        assert_eq!(s.item(&e(stop)), StreamItem::Ignore);
        assert_eq!(s.item(&e("[DONE]")), StreamItem::Done { truncated: false });
    }

    #[test]
    fn openai_error_payload_is_error() {
        let mut s = OpenAiStream::default();
        let d = r#"{"error":{"message":"modelo caído","type":"server_error"}}"#;
        assert_eq!(s.item(&e(d)), StreamItem::Error("modelo caído".into()));
        let bare = r#"{"error":{}}"#;
        assert_eq!(
            s.item(&e(bare)),
            StreamItem::Error("Error del proveedor de IA.".into())
        );
    }

    #[test]
    fn openai_length_is_truncated() {
        let mut s = OpenAiStream::default();
        let d = r#"{"choices":[{"index":0,"delta":{},"finish_reason":"length"}]}"#;
        assert_eq!(s.item(&e(d)), StreamItem::Ignore);
        assert_eq!(s.item(&e("[DONE]")), StreamItem::Done { truncated: true });
    }
}

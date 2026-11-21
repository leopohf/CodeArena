//! Incremental Server-Sent Events parser. Pure: Task 3 feeds it network bytes.

use crate::error::{AppError, AppResult};

/// Maximum bytes held while waiting for a line or event to complete.
#[allow(dead_code)] // used by the stream client in a later task
const MAX_BUFFER: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseEvent {
    pub event: Option<String>,
    pub data: String,
}

#[allow(dead_code)] // used by the stream client in a later task
#[derive(Debug, Default)]
pub struct SseParser {
    /// Bytes of the current incomplete line (decoded only once complete,
    /// so a UTF-8 sequence split across chunks is safe).
    line: Vec<u8>,
    event: Option<String>,
    data: Vec<String>,
    /// Size of the event being assembled (completed lines + current line).
    pending: usize,
}

#[allow(dead_code)] // used by the stream client in a later task
impl SseParser {
    /// Feeds a network chunk; returns the events it completed.
    pub fn push(&mut self, chunk: &[u8]) -> AppResult<Vec<SseEvent>> {
        let mut out = Vec::new();
        for &b in chunk {
            self.pending += 1;
            if self.pending > MAX_BUFFER {
                return Err(AppError::Validation(
                    "Respuesta del servidor demasiado grande".to_string(),
                ));
            }
            if b == b'\n' {
                let line = std::mem::take(&mut self.line);
                if let Some(e) = self.handle_line(&line) {
                    out.push(e);
                }
            } else {
                self.line.push(b);
            }
        }
        Ok(out)
    }

    fn handle_line(&mut self, raw: &[u8]) -> Option<SseEvent> {
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        if raw.is_empty() {
            self.pending = 0;
            let event = self.event.take();
            if self.data.is_empty() {
                return None;
            }
            let data = std::mem::take(&mut self.data).join("\n");
            return Some(SseEvent { event, data });
        }
        let line = String::from_utf8_lossy(raw);
        if line.starts_with(':') {
            return None;
        }
        let (field, value) = match line.split_once(':') {
            Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
            None => (&*line, ""),
        };
        match field {
            "event" => self.event = Some(value.to_string()),
            "data" => self.data.push(value.to_string()),
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(chunks: &[&[u8]]) -> Vec<SseEvent> {
        let mut p = SseParser::default();
        let mut out = Vec::new();
        for c in chunks {
            out.extend(p.push(c).unwrap());
        }
        out
    }

    fn ev(event: Option<&str>, data: &str) -> SseEvent {
        SseEvent {
            event: event.map(String::from),
            data: data.to_string(),
        }
    }

    #[test]
    fn parses_events_split_anywhere() {
        let fixture = b"event: a\ndata: one\n\nevent: b\ndata:two\n\ndata: [DONE]\n\n";
        let whole = all(&[fixture]);
        assert_eq!(
            whole,
            vec![
                ev(Some("a"), "one"),
                ev(Some("b"), "two"),
                ev(None, "[DONE]")
            ]
        );
        let bytes: Vec<&[u8]> = fixture.chunks(1).collect();
        assert_eq!(all(&bytes), whole);
    }

    #[test]
    fn handles_crlf_and_comments() {
        let got = all(&[b": ping\r\nevent: x\r\ndata: hi\r\n\r\n"]);
        assert_eq!(got, vec![ev(Some("x"), "hi")]);
    }

    #[test]
    fn joins_multiline_data() {
        let got = all(&[b"data: a\ndata: b\ndata:  c\n\n"]);
        assert_eq!(got, vec![ev(None, "a\nb\n c")]);
    }

    #[test]
    fn utf8_split_across_chunks() {
        let s = "data: ni\u{f1}o\n\n".as_bytes();
        let i = s.iter().position(|&b| b == 0xC3).unwrap() + 1;
        let got = all(&[&s[..i], &s[i..]]);
        assert_eq!(got, vec![ev(None, "niño")]);
    }

    #[test]
    fn rejects_oversized_buffer() {
        let mut p = SseParser::default();
        let big = vec![b'a'; 1024 * 1024 + 1];
        let err = p.push(&big).unwrap_err();
        assert_eq!(err.to_string(), "Respuesta del servidor demasiado grande");
    }
}

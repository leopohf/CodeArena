//! Streaming HTTP clients shared by both providers.

use std::future::Future;
use std::time::Duration;

use futures_util::StreamExt;
use serde_json::Value;

use super::anthropic::{self, anthropic_body};
use super::cancel::CancelToken;
use super::openai::openai_body;
use super::settings::{AiConfig, Provider};
use super::sse::{SseEvent, SseParser};
use super::stream::{AnthropicStream, OpenAiStream, StreamItem};
use crate::error::{AppError, AppResult};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Longest silence tolerated before headers, between chunks and on error bodies.
#[cfg(not(test))]
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);
// Above Windows' ~2 s retry of a refused localhost connect, so the connect
// error wins over the idle timeout in tests.
#[cfg(test)]
const IDLE_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_DETAIL: usize = 300;

pub struct Prompt {
    pub system: String,
    pub user: String,
    pub schema: Value,
}

fn fail(msg: &str) -> AppError {
    AppError::Validation(msg.to_string())
}

/// The provider's own `error.message`, if the body has one.
fn provider_detail(provider: Provider, body: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body).ok()?;
    let msg = v["error"]["message"]
        .as_str()
        .or_else(|| v["error"].as_str())
        .or_else(|| match provider {
            Provider::Openai => v["message"].as_str(),
            Provider::Anthropic => None,
        })?
        .trim();
    (!msg.is_empty()).then(|| msg.chars().take(MAX_DETAIL).collect())
}

/// Spanish message for a failed HTTP status. Built only from the status and
/// the response body, never from the request.
pub fn http_error_message(provider: Provider, status: u16, body: &str) -> String {
    let base = match status {
        401 | 403 => "La API key no es válida o no tiene permiso.".to_string(),
        404 => "No se encontró el modelo o la URL base.".to_string(),
        429 => "Has alcanzado el límite de uso del proveedor. Espera un momento.".to_string(),
        500..=599 => "El servicio de IA no está disponible ahora.".to_string(),
        _ => format!("Error del proveedor ({status})"),
    };
    match provider_detail(provider, body) {
        Some(d) => format!("{base} {d}"),
        None => base,
    }
}

/// An error body that echoes the key (some servers print a masked copy) must
/// not reach the user.
pub(super) fn redact(body: &str, key: Option<&str>) -> String {
    match key {
        Some(k) if !k.is_empty() => body.replace(k, "[clave]"),
        _ => body.to_string(),
    }
}

pub(super) fn host_of(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| "el servidor".to_string())
}

pub(super) fn connect_error(c: &AiConfig) -> AppError {
    AppError::Validation(format!("No se pudo conectar con {}.", host_of(&c.base_url)))
}

pub(super) fn client() -> AppResult<reqwest::Client> {
    // reqwest is built without a TLS provider; install ring once (an error
    // only means one is already installed).
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        // A redirect would re-send the custom `x-api-key` header to another host.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| fail("No se pudo preparar la conexión con la IA."))
}

/// Awaits `fut` unless the generation is cancelled first (dropping `fut`
/// closes the request).
pub(super) async fn or_cancelled<T>(
    cancel: &CancelToken,
    fut: impl Future<Output = T>,
) -> AppResult<T> {
    tokio::select! {
        biased;
        _ = cancel.cancelled() => Err(AppError::Cancelled),
        v = fut => Ok(v),
    }
}

/// Like `or_cancelled`, but gives up after `IDLE_TIMEOUT` of silence.
async fn timed<T>(cancel: &CancelToken, fut: impl Future<Output = T>) -> AppResult<T> {
    or_cancelled(cancel, tokio::time::timeout(IDLE_TIMEOUT, fut))
        .await?
        .map_err(|_| fail("La IA dejó de responder."))
}

fn request(
    client: &reqwest::Client,
    c: &AiConfig,
    key: Option<&str>,
    p: &Prompt,
) -> AppResult<reqwest::RequestBuilder> {
    match c.provider {
        Provider::Anthropic => {
            let key = key.ok_or_else(|| fail("Configura tu API key en Ajustes › IA."))?;
            let mut r = client
                .post(format!("{}/v1/messages", c.base_url))
                .header("x-api-key", key)
                .header("anthropic-version", anthropic::VERSION)
                .json(&anthropic_body(c, p));
            if anthropic::is_default_url(c) {
                r = r.header("anthropic-beta", anthropic::BETA);
            }
            Ok(r)
        }
        Provider::Openai => {
            let mut r = client
                .post(format!("{}/chat/completions", c.base_url))
                .json(&openai_body(c, p));
            if let Some(k) = key {
                r = r.bearer_auth(k);
            }
            Ok(r)
        }
    }
}

enum Mapper {
    Anthropic(AnthropicStream),
    OpenAi(OpenAiStream),
}

impl Mapper {
    fn item(&mut self, e: &SseEvent) -> StreamItem {
        match self {
            Mapper::Anthropic(m) => m.item(e),
            Mapper::OpenAi(m) => m.item(e),
        }
    }
}

/// Checks the settings without spending tokens: asks the provider for its
/// model list (or for the one model, on Anthropic).
pub async fn test_connection(c: &AiConfig, key: Option<String>) -> AppResult<String> {
    let client = client()?;
    let req = match c.provider {
        Provider::Anthropic => {
            let key = key
                .as_deref()
                .ok_or_else(|| fail("Configura tu API key en Ajustes › IA."))?;
            client
                .get(format!("{}/v1/models/{}", c.base_url, c.model))
                .header("x-api-key", key)
                .header("anthropic-version", anthropic::VERSION)
        }
        Provider::Openai => {
            if c.model.trim().is_empty() {
                return Err(fail("Indica el modelo."));
            }
            let r = client.get(format!("{}/models", c.base_url));
            match key.as_deref() {
                Some(k) => r.bearer_auth(k),
                None => r,
            }
        }
    };
    // The request timeout covers headers and body.
    let resp = req
        .timeout(CONNECT_TIMEOUT)
        .send()
        .await
        .map_err(|_| connect_error(c))?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    let body = redact(&body, key.as_deref());
    eprintln!("ai: connection test answered {status}");
    if !status.is_success() {
        return Err(AppError::Validation(http_error_message(
            c.provider,
            status.as_u16(),
            &body,
        )));
    }
    if c.provider == Provider::Openai {
        let listed = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| {
                v["data"]
                    .as_array()
                    .map(|a| a.iter().any(|m| m["id"].as_str() == Some(c.model.as_str())))
            })
            .unwrap_or(false);
        if !listed {
            return Ok(format!(
                "Conectado, pero el servidor no lista el modelo «{}».",
                c.model
            ));
        }
    }
    Ok(format!("Conexión correcta. Modelo {} disponible.", c.model))
}

/// Streams the model's answer, calling `on_text` for each piece, and returns
/// the whole text. Cancelling drops the request and returns `Cancelled`.
pub async fn stream(
    c: &AiConfig,
    key: Option<String>,
    p: &Prompt,
    cancel: &CancelToken,
    mut on_text: impl FnMut(&str),
) -> AppResult<String> {
    let client = client()?;
    let req = request(&client, c, key.as_deref(), p)?;
    let resp = timed(cancel, req.send())
        .await?
        .map_err(|_| connect_error(c))?;
    let status = resp.status();
    if !status.is_success() {
        let body = timed(cancel, resp.text()).await?.unwrap_or_default();
        let body = redact(&body, key.as_deref());
        eprintln!("ai: provider answered {status}");
        return Err(AppError::Validation(http_error_message(
            c.provider,
            status.as_u16(),
            &body,
        )));
    }

    let mut mapper = match c.provider {
        Provider::Anthropic => Mapper::Anthropic(AnthropicStream::default()),
        Provider::Openai => Mapper::OpenAi(OpenAiStream::default()),
    };
    let mut parser = SseParser::default();
    let mut bytes = Box::pin(resp.bytes_stream());
    let mut full = String::new();
    loop {
        let chunk = match timed(cancel, bytes.next()).await? {
            None => break,
            Some(Err(_)) => return Err(fail("Se perdió la conexión con la IA.")),
            Some(Ok(b)) => b,
        };
        for event in parser.push(&chunk)? {
            match mapper.item(&event) {
                StreamItem::Text(t) => {
                    full.push_str(&t);
                    on_text(&t);
                }
                StreamItem::Done { truncated: true } => return Err(fail(
                    "La respuesta de la IA está incompleta (límite de longitud). Prueba con una descripción más corta.",
                )),
                StreamItem::Done { truncated: false } => {
                    eprintln!("ai: response complete, {} chars", full.chars().count());
                    return Ok(full);
                }
                StreamItem::Error(m) => {
                    return Err(AppError::Validation(redact(&m, key.as_deref())))
                }
                StreamItem::Ignore => {}
            }
        }
    }
    // Many OpenAI-compatible servers just close the stream without `[DONE]`.
    if matches!(mapper, Mapper::OpenAi(_)) && !full.is_empty() {
        return Ok(full);
    }
    Err(fail("Se perdió la conexión con la IA."))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::error::AppError;
    use serde_json::json;
    use std::time::{Duration, Instant};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn prompt() -> Prompt {
        Prompt {
            system: "sys".into(),
            user: "usr".into(),
            schema: json!({"type":"object"}),
        }
    }

    fn cfg(url: &str) -> AiConfig {
        AiConfig {
            base_url: url.into(),
            ..AiConfig::default()
        }
    }

    /// One-shot HTTP server: reads a request, sends it back through the
    /// receiver, writes `pieces` raw and (unless `hold`) closes.
    pub(crate) async fn serve(
        pieces: Vec<String>,
        hold: bool,
    ) -> (String, tokio::sync::oneshot::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = Vec::new();
            let mut tmp = [0u8; 4096];
            loop {
                let n = sock.read(&mut tmp).await.unwrap();
                buf.extend_from_slice(&tmp[..n]);
                let text = String::from_utf8_lossy(&buf).to_string();
                if let Some(i) = text.find("\r\n\r\n") {
                    let len = text[..i]
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if buf.len() >= i + 4 + len || n == 0 {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&buf).to_string());
            for p in pieces {
                sock.write_all(p.as_bytes()).await.unwrap();
                sock.flush().await.unwrap();
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            if hold {
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
            let _ = sock.shutdown().await;
        });
        (url, rx)
    }

    pub(crate) fn sse_head() -> String {
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n".into()
    }

    pub(crate) fn chunk(s: &str) -> String {
        format!("{:x}\r\n{}\r\n", s.len(), s)
    }

    fn plain(status: &str, body: &str) -> Vec<String> {
        vec![format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )]
    }

    fn anthropic_delta(t: &str) -> String {
        chunk(&format!(
            "event: content_block_delta\ndata: {}\n\n",
            json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}})
        ))
    }

    #[test]
    fn anthropic_body_has_no_sampling_params() {
        let c = AiConfig {
            temperature: Some(0.5),
            ..AiConfig::default()
        };
        let b = anthropic_body(&c, &prompt());
        for k in ["temperature", "top_p", "top_k"] {
            assert!(b.get(k).is_none(), "{k}");
        }
        assert_eq!(b["max_tokens"], 32000);
        assert_eq!(b["stream"], true);
        assert_eq!(b["model"], "claude-opus-5-5");
        assert_eq!(b["output_config"]["effort"], "medium");
        assert_eq!(b["output_config"]["format"]["type"], "json_schema");
        assert_eq!(
            b["output_config"]["format"]["schema"],
            json!({"type":"object"})
        );
        assert_eq!(b["messages"][0]["content"], "usr");
        assert_eq!(b["system"], "sys");
    }

    #[test]
    fn anthropic_body_adds_fallbacks_only_on_default_url() {
        assert_eq!(
            anthropic_body(&AiConfig::default(), &prompt())["fallbacks"],
            "default"
        );
        let b = anthropic_body(&cfg("http://127.0.0.1:9"), &prompt());
        assert!(b.get("fallbacks").is_none());
    }

    #[test]
    fn http_errors_map_to_spanish_messages() {
        let m = |s, b| http_error_message(Provider::Anthropic, s, b);
        assert_eq!(m(401, ""), "La API key no es válida o no tiene permiso.");
        assert_eq!(m(403, ""), "La API key no es válida o no tiene permiso.");
        assert_eq!(m(404, ""), "No se encontró el modelo o la URL base.");
        assert_eq!(
            m(429, ""),
            "Has alcanzado el límite de uso del proveedor. Espera un momento."
        );
        for s in [500, 503, 529] {
            assert_eq!(m(s, ""), "El servicio de IA no está disponible ahora.");
        }
        assert_eq!(m(418, ""), "Error del proveedor (418)");
        let with = m(
            401,
            r#"{"type":"error","error":{"type":"x","message":"invalid x-api-key"}}"#,
        );
        assert!(with.starts_with("La API key no es válida o no tiene permiso."));
        assert!(with.ends_with("invalid x-api-key"));
        let long = format!(r#"{{"error":{{"message":"{}"}}}}"#, "a".repeat(1000));
        assert!(
            http_error_message(Provider::Openai, 400, &long)
                .chars()
                .count()
                < 360
        );
        assert_eq!(m(400, "<html>nope</html>"), "Error del proveedor (400)");
    }

    #[tokio::test]
    async fn provider_streams_text() {
        let mut pieces = vec![
            sse_head(),
            anthropic_delta("Hola"),
            anthropic_delta(", mundo"),
        ];
        pieces.push(chunk(
            "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n",
        ));
        pieces.push("0\r\n\r\n".into());
        let (url, req) = serve(pieces, false).await;
        let mut seen = Vec::new();
        let cancel = CancelToken::default();
        let out = stream(
            &cfg(&url),
            Some("sk-ant-SECRET".into()),
            &prompt(),
            &cancel,
            |t| seen.push(t.to_string()),
        )
        .await
        .unwrap();
        assert_eq!(out, "Hola, mundo");
        assert_eq!(seen, ["Hola", ", mundo"]);
        let req = req.await.unwrap().to_lowercase();
        assert!(req.starts_with("post /v1/messages "));
        assert!(req.contains("x-api-key: sk-ant-secret"));
        assert!(req.contains("anthropic-version: 2026-10-21"));
        assert!(!req.contains("anthropic-beta"));
    }

    #[tokio::test]
    async fn redirects_are_not_followed_and_never_carry_the_key() {
        let hit = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let hit_port = hit.local_addr().unwrap().port();
        let accepted = tokio::spawn(async move {
            tokio::time::timeout(Duration::from_millis(700), hit.accept())
                .await
                .is_ok()
        });
        let (url, _) = serve(
            vec![format!(
                "HTTP/1.1 307 Temporary Redirect\r\nlocation: http://127.0.0.1:{hit_port}/x\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            )],
            false,
        )
        .await;
        let err = stream(
            &cfg(&url),
            Some("sk-ant-SECRET".into()),
            &prompt(),
            &CancelToken::default(),
            |_| {},
        )
        .await
        .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("307"), "{msg}");
        assert!(!msg.contains("SECRET"), "{msg}");
        assert!(
            !accepted.await.unwrap(),
            "the redirect target was contacted"
        );
    }

    #[tokio::test]
    async fn provider_reports_401_without_the_key() {
        let (url, _) = serve(
            plain(
                "401 Unauthorized",
                r#"{"error":{"message":"bad key sk-ant-SECRET"}}"#,
            ),
            false,
        )
        .await;
        let err = stream(
            &cfg(&url),
            Some("sk-ant-SECRET".into()),
            &prompt(),
            &CancelToken::default(),
            |_| {},
        )
        .await
        .unwrap_err();
        let msg = err.to_string();
        assert!(msg.starts_with("La API key no es válida"), "{msg}");
        assert!(!msg.contains("SECRET"), "{msg}");
    }

    #[tokio::test]
    async fn truncated_and_refused_responses_are_errors() {
        let md = chunk(
            "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"max_tokens\"}}\n\nevent: message_stop\ndata: {\"type\":\"message_stop\"}\n\n",
        );
        let (url, _) = serve(vec![sse_head(), md, "0\r\n\r\n".into()], false).await;
        let err = stream(
            &cfg(&url),
            Some("k".into()),
            &prompt(),
            &CancelToken::default(),
            |_| {},
        )
        .await
        .unwrap_err();
        assert!(err
            .to_string()
            .starts_with("La respuesta de la IA está incompleta"));

        let refusal = chunk(
            "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"refusal\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n",
        );
        let (url, _) = serve(vec![sse_head(), refusal, "0\r\n\r\n".into()], false).await;
        let err = stream(
            &cfg(&url),
            Some("k".into()),
            &prompt(),
            &CancelToken::default(),
            |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(err.to_string(), "La IA rechazó la solicitud.");
    }

    #[tokio::test]
    async fn unreachable_host_names_only_the_host() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        drop(l);
        let err = stream(
            &cfg(&url),
            Some("k".into()),
            &prompt(),
            &CancelToken::default(),
            |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(err.to_string(), "No se pudo conectar con 127.0.0.1.");
    }

    #[tokio::test]
    async fn cancel_stops_the_stream() {
        let (url, _) = serve(vec![sse_head(), anthropic_delta("uno")], true).await;
        let cancel = CancelToken::default();
        let c2 = cancel.clone();
        let mut cancelled_at: Option<Instant> = None;
        let err = stream(&cfg(&url), Some("k".into()), &prompt(), &cancel, |_| {
            cancelled_at = Some(Instant::now());
            c2.cancel();
        })
        .await
        .unwrap_err();
        let cancelled_at = cancelled_at.expect("a chunk should have arrived");
        assert!(matches!(err, AppError::Cancelled));
        assert!(cancelled_at.elapsed() < Duration::from_millis(500));
    }

    fn openai_cfg(url: &str) -> AiConfig {
        AiConfig {
            provider: Provider::Openai,
            model: "llama3.1:8b".into(),
            base_url: format!("{url}/v1"),
            temperature: None,
        }
    }

    fn openai_delta(t: &str) -> String {
        chunk(&format!(
            "data: {}\n\n",
            json!({"choices":[{"index":0,"delta":{"content":t},"finish_reason":null}]})
        ))
    }

    #[test]
    fn openai_body_includes_temperature_when_set() {
        let mut c = openai_cfg("http://127.0.0.1:1");
        let b = openai_body(&c, &prompt());
        assert!(b.get("temperature").is_none());
        assert!(b.get("response_format").is_none());
        assert_eq!(b["max_tokens"], 16000);
        assert_eq!(b["stream"], true);
        assert_eq!(b["messages"][0]["role"], "system");
        assert_eq!(b["messages"][1]["role"], "user");
        assert_eq!(b["messages"][1]["content"], "usr");
        let sys = b["messages"][0]["content"].as_str().unwrap();
        assert!(sys.starts_with("sys"));
        assert!(sys.contains(r#"{"type":"object"}"#));
        c.temperature = Some(0.2);
        let t = openai_body(&c, &prompt())["temperature"].as_f64().unwrap();
        assert!((t - 0.2).abs() < 1e-6);
    }

    #[tokio::test]
    async fn openai_streams_text_with_and_without_a_key() {
        for key in [Some("sk-SECRET".to_string()), None] {
            let pieces = vec![
                sse_head(),
                openai_delta("Hola"),
                openai_delta(" mundo"),
                chunk("data: [DONE]\n\n"),
                "0\r\n\r\n".into(),
            ];
            let (url, req) = serve(pieces, false).await;
            let out = stream(
                &openai_cfg(&url),
                key.clone(),
                &prompt(),
                &CancelToken::default(),
                |_| {},
            )
            .await
            .unwrap();
            assert_eq!(out, "Hola mundo");
            let req = req.await.unwrap().to_lowercase();
            assert!(req.starts_with("post /v1/chat/completions "));
            assert_eq!(
                req.contains("authorization: bearer sk-secret"),
                key.is_some()
            );
            assert!(!req.contains("x-api-key"));
        }
    }

    #[tokio::test]
    async fn openai_error_payload_and_length_are_errors() {
        let err_ev = chunk("data: {\"error\":{\"message\":\"modelo caído\"}}\n\n");
        let (url, _) = serve(vec![sse_head(), err_ev, "0\r\n\r\n".into()], false).await;
        let err = stream(
            &openai_cfg(&url),
            None,
            &prompt(),
            &CancelToken::default(),
            |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(err.to_string(), "modelo caído");

        let len = chunk(
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n\ndata: [DONE]\n\n",
        );
        let (url, _) = serve(vec![sse_head(), len, "0\r\n\r\n".into()], false).await;
        let err = stream(
            &openai_cfg(&url),
            None,
            &prompt(),
            &CancelToken::default(),
            |_| {},
        )
        .await
        .unwrap_err();
        assert!(err
            .to_string()
            .starts_with("La respuesta de la IA está incompleta"));
    }

    #[tokio::test]
    async fn openai_stream_without_done_still_returns_the_text() {
        let (url, _) = serve(
            vec![sse_head(), openai_delta("{}"), "0\r\n\r\n".into()],
            false,
        )
        .await;
        let out = stream(
            &openai_cfg(&url),
            None,
            &prompt(),
            &CancelToken::default(),
            |_| {},
        )
        .await
        .unwrap();
        assert_eq!(out, "{}");
    }

    #[tokio::test]
    async fn connection_test_ok_anthropic() {
        let (url, req) = serve(plain("200 OK", r#"{"id":"claude-opus-5-5"}"#), false).await;
        let msg = test_connection(&cfg(&url), Some("sk-ant-SECRET".into()))
            .await
            .unwrap();
        assert_eq!(msg, "Conexión correcta. Modelo claude-opus-5-5 disponible.");
        let req = req.await.unwrap().to_lowercase();
        assert!(req.starts_with("get /v1/models/claude-opus-5-5 "));
        assert!(req.contains("x-api-key: sk-ant-secret"));
        assert!(req.contains("anthropic-version: 2026-10-21"));
        assert!(!req.contains("anthropic-beta"));
    }

    #[tokio::test]
    async fn connection_test_without_key_does_not_call() {
        let err = test_connection(&cfg("http://127.0.0.1:9"), None)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "Configura tu API key en Ajustes › IA.");
        let mut c = openai_cfg("http://127.0.0.1:9");
        c.model.clear();
        let err = test_connection(&c, None).await.unwrap_err();
        assert_eq!(err.to_string(), "Indica el modelo.");
    }

    #[tokio::test]
    async fn connection_test_401_is_spanish_and_keyless() {
        let (url, _) = serve(
            plain(
                "401 Unauthorized",
                r#"{"error":{"message":"bad key sk-ant-SECRET"}}"#,
            ),
            false,
        )
        .await;
        let err = test_connection(&cfg(&url), Some("sk-ant-SECRET".into()))
            .await
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.starts_with("La API key no es válida"), "{msg}");
        assert!(!msg.contains("SECRET"), "{msg}");
    }

    #[tokio::test]
    async fn connection_test_openai_model_listed_and_not_listed() {
        let body = r#"{"data":[{"id":"llama3.1:8b"},{"id":"other"}]}"#;
        let (url, req) = serve(plain("200 OK", body), false).await;
        let msg = test_connection(&openai_cfg(&url), None).await.unwrap();
        assert_eq!(msg, "Conexión correcta. Modelo llama3.1:8b disponible.");
        let req = req.await.unwrap().to_lowercase();
        assert!(req.starts_with("get /v1/models "));
        assert!(!req.contains("authorization"));

        let (url, req) = serve(plain("200 OK", r#"{"data":[{"id":"other"}]}"#), false).await;
        let msg = test_connection(&openai_cfg(&url), Some("k".into()))
            .await
            .unwrap();
        assert_eq!(
            msg,
            "Conectado, pero el servidor no lista el modelo «llama3.1:8b»."
        );
        assert!(req
            .await
            .unwrap()
            .to_lowercase()
            .contains("authorization: bearer k"));
    }

    /// Accepts and never answers.
    async fn silent_server() -> String {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        tokio::spawn(async move {
            let (_s, _) = l.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(30)).await;
        });
        url
    }

    #[tokio::test]
    async fn stalled_server_times_out() {
        // No headers at all.
        let url = silent_server().await;
        let err = stream(
            &cfg(&url),
            Some("k".into()),
            &prompt(),
            &CancelToken::default(),
            |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(err.to_string(), "La IA dejó de responder.");
        // Error status, body never arrives.
        let head =
            "HTTP/1.1 500 Oops\r\ncontent-length: 100\r\nconnection: close\r\n\r\n".to_string();
        let (url, _) = serve(vec![head], true).await;
        let err = stream(
            &cfg(&url),
            Some("k".into()),
            &prompt(),
            &CancelToken::default(),
            |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(err.to_string(), "La IA dejó de responder.");
        // Stream that goes quiet after one chunk.
        let (url, _) = serve(vec![sse_head(), anthropic_delta("x")], true).await;
        let err = stream(
            &cfg(&url),
            Some("k".into()),
            &prompt(),
            &CancelToken::default(),
            |_| {},
        )
        .await
        .unwrap_err();
        assert_eq!(err.to_string(), "La IA dejó de responder.");
    }

    /// Real TLS handshake with the ring provider; run by hand.
    #[tokio::test]
    #[ignore = "needs network"]
    async fn https_smoke_with_ring() {
        let c = AiConfig::default();
        let err = test_connection(&c, Some("sk-ant-invalid".into()))
            .await
            .unwrap_err();
        assert!(
            err.to_string().starts_with("La API key no es válida"),
            "{err}"
        );
    }
}

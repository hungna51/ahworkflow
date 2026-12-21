//! Fake model server for tests (G4 plan.md §15). A local HTTP server on a
//! random port that speaks the `openai` and `anthropic` wire formats and plays
//! a script of steps, one step per request; the last step repeats. No test
//! ever talks to a real provider.
//!
//! Wire formats, read 2026-12-13:
//! - OpenAI chat completion object and error body:
//!   https://developers.openai.com/api/reference/resources/chat
//! - Anthropic Messages response and error body (`{"type":"error","error":{..}}`):
//!   https://platform.claude.com/docs/en/api/messages
//!   https://platform.claude.com/docs/en/api/errors
//!
//! The format follows the request path: `.../chat/completions` is `openai`,
//! `.../v1/messages` is `anthropic`, anything else gets 404.
//!
//! Script (JSON file or value):
//! ```json
//! { "steps": [
//!   { "text": "xin chào", "tokens_in": 12, "tokens_out": 3 },
//!   { "tool": { "name": "read", "input": { "path": "a.txt" } } },
//!   { "status": 429, "retry_after": 2 },
//!   { "status": 500 },
//!   { "delay_ms": 3000, "text": "muộn" }
//! ] }
//! ```
#![allow(dead_code)] // each test binary uses a different part

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Script {
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Step {
    /// Reply text.
    #[serde(default)]
    pub text: Option<String>,
    /// The model asks for this tool.
    #[serde(default)]
    pub tool: Option<ToolUse>,
    /// Answer with this error status (429, 500 ...) instead of a reply.
    #[serde(default)]
    pub status: Option<u16>,
    /// `Retry-After` header in seconds, sent with `status`.
    #[serde(default)]
    pub retry_after: Option<u64>,
    /// Wait this long before answering.
    #[serde(default)]
    pub delay_ms: u64,
    #[serde(default)]
    pub tokens_in: u64,
    #[serde(default)]
    pub tokens_out: u64,
    /// Cache numbers reported in `usage` (G12); zero reports nothing.
    #[serde(default)]
    pub cache_read: u64,
    #[serde(default)]
    pub cache_write: u64,
    /// The part of `cache_write` written for one hour (`anthropic` only).
    #[serde(default)]
    pub cache_write_1h: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ToolUse {
    pub name: String,
    #[serde(default)]
    pub input: Value,
}

/// One request the server received, in arrival order.
#[derive(Debug, Clone)]
pub struct Recorded {
    pub path: String,
    /// Header names lower-cased.
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

impl Recorded {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

pub struct FakeModel {
    /// `http://127.0.0.1:<port>`; use `{url}/v1` as an `openai` endpoint and
    /// `{url}` as an `anthropic` endpoint.
    pub url: String,
    requests: Arc<Mutex<Vec<Recorded>>>,
    /// Requests being answered now, and the most ever at once.
    in_flight: Arc<(AtomicUsize, AtomicUsize)>,
}

impl FakeModel {
    pub fn start(script: Script) -> Self {
        assert!(!script.steps.is_empty(), "a script needs at least one step");
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind fake model");
        let url = format!("http://{}", listener.local_addr().expect("local addr"));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        let steps = Arc::new(script.steps);
        let in_flight = Arc::new((AtomicUsize::new(0), AtomicUsize::new(0)));
        let counts = Arc::clone(&in_flight);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (seen, steps, counts) =
                    (Arc::clone(&seen), Arc::clone(&steps), Arc::clone(&counts));
                // One thread per connection so a slow step never blocks the next.
                std::thread::spawn(move || serve(stream, &seen, &steps, &counts));
            }
        });
        FakeModel {
            url,
            requests,
            in_flight,
        }
    }

    pub fn from_value(script: Value) -> Self {
        Self::start(serde_json::from_value(script).expect("valid fake model script"))
    }

    pub fn from_file(path: &Path) -> Self {
        let text = std::fs::read_to_string(path).expect("read fake model script");
        Self::start(serde_json::from_str(&text).expect("valid fake model script"))
    }

    pub fn requests(&self) -> Vec<Recorded> {
        self.requests.lock().expect("requests lock").clone()
    }

    /// The most requests the server was answering at the same time.
    pub fn peak_in_flight(&self) -> usize {
        self.in_flight.1.load(Ordering::SeqCst)
    }
}

fn serve(
    stream: TcpStream,
    seen: &Mutex<Vec<Recorded>>,
    steps: &[Step],
    counts: &(AtomicUsize, AtomicUsize),
) {
    let Some(request) = read_request(&stream) else {
        return;
    };
    let now = counts.0.fetch_add(1, Ordering::SeqCst) + 1;
    counts.1.fetch_max(now, Ordering::SeqCst);
    answer(stream, seen, steps, request, || {
        // Before the reply goes out: the client may start its next call as soon
        // as it has read it.
        counts.0.fetch_sub(1, Ordering::SeqCst);
    });
}

fn answer(
    stream: TcpStream,
    seen: &Mutex<Vec<Recorded>>,
    steps: &[Step],
    request: Recorded,
    done: impl FnOnce(),
) {
    let (n, step) = {
        let mut seen = seen.lock().expect("requests lock");
        seen.push(request.clone());
        (
            seen.len(),
            steps[(seen.len() - 1).min(steps.len() - 1)].clone(),
        )
    };
    if step.delay_ms > 0 {
        std::thread::sleep(Duration::from_millis(step.delay_ms));
    }
    let (status, extra, body) = respond(&request, &step, n);
    let mut head = format!(
        "HTTP/1.1 {status} {}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n",
        reason(status),
        body.len()
    );
    for (k, v) in extra {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    done();
    let mut stream = stream;
    // The client may have given up (timeout tests); nothing to do then.
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
}

// shortcut: reads `content-length` bodies only (ureq sends a sized body for
// strings and JSON); add chunked decoding if a client ever streams the request.
fn read_request(stream: &TcpStream) -> Option<Recorded> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let path = line.split_whitespace().nth(1)?.to_owned();
    let mut headers = Vec::new();
    loop {
        line.clear();
        reader.read_line(&mut line).ok()?;
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        let (k, v) = l.split_once(':')?;
        headers.push((k.trim().to_ascii_lowercase(), v.trim().to_owned()));
    }
    let len: usize = headers
        .iter()
        .find(|(k, _)| k == "content-length")
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; len];
    reader.read_exact(&mut body).ok()?;
    let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
    Some(Recorded {
        path,
        headers,
        body,
    })
}

fn respond(req: &Recorded, step: &Step, n: usize) -> (u16, Vec<(String, String)>, String) {
    let openai = req.path.ends_with("/chat/completions");
    if !openai && !req.path.ends_with("/v1/messages") {
        return (404, vec![], json!({ "error": "unknown path" }).to_string());
    }
    let model = req.body.get("model").cloned().unwrap_or(Value::Null);
    if let Some(status) = step.status {
        let extra = step
            .retry_after
            .map(|s| vec![("retry-after".to_owned(), s.to_string())])
            .unwrap_or_default();
        // A 401 echoes the key it got, as some providers do (A-09).
        let key = req
            .header("x-api-key")
            .or_else(|| req.header("authorization"))
            .unwrap_or_default()
            .trim_start_matches("Bearer ");
        let (kind, message) = match status {
            401 => (
                "authentication_error",
                format!("Incorrect API key provided: {key}"),
            ),
            429 => ("rate_limit_error", "rate limit reached".to_owned()),
            _ => ("api_error", "internal server error".to_owned()),
        };
        let body = if openai {
            json!({ "error": { "message": message, "type": kind, "param": null, "code": null } })
        } else {
            json!({ "type": "error", "error": { "type": kind, "message": message } })
        };
        return (status, extra, body.to_string());
    }
    let body = if openai {
        let tool_calls: Vec<Value> = step
            .tool
            .iter()
            .map(|t| {
                json!({ "id": format!("call_{n}"), "type": "function",
                        "function": { "name": t.name, "arguments": t.input.to_string() } })
            })
            .collect();
        let mut message = json!({ "role": "assistant", "content": step.text });
        if !tool_calls.is_empty() {
            message["tool_calls"] = Value::Array(tool_calls);
        }
        json!({
            "id": format!("chatcmpl-{n}"), "object": "chat.completion", "created": 0, "model": model,
            "choices": [{ "index": 0, "message": message, "logprobs": null,
                          "finish_reason": if step.tool.is_some() { "tool_calls" } else { "stop" } }],
            "usage": { "prompt_tokens": step.tokens_in, "completion_tokens": step.tokens_out,
                       "total_tokens": step.tokens_in + step.tokens_out }
        })
    } else {
        let mut content: Vec<Value> = step
            .text
            .iter()
            .map(|t| json!({ "type": "text", "text": t }))
            .collect();
        content.extend(step.tool.iter().map(|t| {
            json!({ "type": "tool_use", "id": format!("toolu_{n}"), "name": t.name, "input": t.input })
        }));
        json!({
            "id": format!("msg_{n}"), "type": "message", "role": "assistant", "model": model,
            "content": content,
            "stop_reason": if step.tool.is_some() { "tool_use" } else { "end_turn" },
            "stop_sequence": null,
            "usage": { "input_tokens": step.tokens_in, "output_tokens": step.tokens_out }
        })
    };
    let mut body = body;
    add_cache_usage(&mut body["usage"], openai, step);
    (200, vec![], body.to_string())
}

/// The cache numbers of `step` in `usage`, named as each provider names them; nothing when all
/// are zero, so a step that does not set them answers as it always did.
fn add_cache_usage(usage: &mut Value, openai: bool, step: &Step) {
    if step.cache_read + step.cache_write + step.cache_write_1h == 0 {
        return;
    }
    if openai {
        usage["prompt_tokens_details"] =
            json!({ "cached_tokens": step.cache_read, "cache_write_tokens": step.cache_write });
    } else {
        usage["cache_read_input_tokens"] = json!(step.cache_read);
        usage["cache_creation_input_tokens"] = json!(step.cache_write);
        usage["cache_creation"] = json!({ "ephemeral_1h_input_tokens": step.cache_write_1h });
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        404 => "Not Found",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        _ => "Status",
    }
}

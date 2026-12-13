//! Model providers (G4 plan.md §9): one small trait, [`Provider::complete`], and
//! the `openai` kind, an OpenAI-compatible `chat/completions` endpoint (OpenAI,
//! DeepSeek, Ollama), and the `anthropic` kind (Messages API). `cli` is T5.
//!
//! Field names, errors and `Retry-After`, read 2026-12-13:
//! - OpenAI chat completions (`messages`, roles `system`/`user`/`assistant`/`tool`,
//!   `tool_call_id`, `tools[].function{name,description,parameters}`,
//!   `choices[].message{content,tool_calls[].{id,function{name,arguments}}}` where
//!   `arguments` is a JSON string, `usage{prompt_tokens,completion_tokens}`):
//!   https://developers.openai.com/api/reference/resources/chat
//! - OpenAI errors (`{"error":{"message",..}}`; on 429 "wait at least as long as
//!   [Retry-After] specifies"; 500 and timeouts may be retried):
//!   https://developers.openai.com/api/docs/guides/error-codes
//! - DeepSeek error codes (429 rate limit, 500, 503; same API shape):
//!   https://api-docs.deepseek.com/quick_start/error_codes
//! - Ollama OpenAI compatibility (`http://localhost:11434/v1/`, no key needed
//!   locally, tools supported): https://docs.ollama.com/api/openai-compatibility
//! - Anthropic Messages (`POST /v1/messages`, `x-api-key`, `max_tokens` required,
//!   `system` string, `tools[]{name,description,input_schema}`, assistant
//!   `tool_use{id,name,input}` blocks, user `tool_result{tool_use_id,content}`
//!   blocks, `usage{input_tokens,output_tokens}` plus cache counts in the total):
//!   https://platform.claude.com/docs/en/api/messages
//! - Anthropic errors (`{"type":"error","error":{"type","message"}}`; 429
//!   `rate_limit_error` may carry `retry-after`, a spend-cap 429 has none; 529
//!   `overloaded_error`): https://platform.claude.com/docs/en/api/errors
//! - `anthropic-version` header, current `2026-10-21`; its breaking changes
//!   (sampling params, `document` and `citations` blocks) touch nothing sent here:
//!   https://platform.claude.com/docs/en/api/versioning
//!   https://platform.claude.com/docs/en/api/migration-2026-10-21

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::ai::models::ModelDef;

/// Longest single wait on a `Retry-After` (plan.md §9).
const MAX_RETRY_AFTER: Duration = Duration::from_secs(60);

const ANTHROPIC_VERSION: &str = "2026-10-21";
// shortcut: one fixed reply cap for every Anthropic model; add a per-model field
// to `ModelDef` if a model needs longer replies.
const ANTHROPIC_MAX_TOKENS: u64 = 8192;

/// One call to a model: the whole conversation so far.
#[derive(Debug, Clone)]
pub struct Request {
    pub system: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolSpec>,
    /// Total time for the call, including waits on `Retry-After`.
    pub timeout: Duration,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    User(String),
    /// A reply the model gave earlier, with the tools it asked for.
    Assistant {
        text: String,
        tool_calls: Vec<ToolCall>,
    },
    /// The result of the tool call `id`.
    Tool {
        id: String,
        content: String,
    },
}

/// A tool as the model sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    /// JSON schema of the arguments.
    pub input_schema: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub input: Value,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Response {
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    pub tokens_in: u64,
    pub tokens_out: u64,
}

/// Every variant is a block error (G1 retry); none ever holds the key.
#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("chưa đặt biến môi trường `{0}`")]
    MissingKey(String),
    #[error("model không trả lời kịp (hết giờ)")]
    Timeout,
    #[error("model báo lỗi {status}: {message}")]
    Status { status: u16, message: String },
    #[error("không gọi được model: {0}")]
    Network(String),
    #[error("trả lời của model không đọc được: {0}")]
    Invalid(String),
}

pub trait Provider: Send + Sync {
    fn complete(&self, req: &Request) -> Result<Response, ProviderError>;
}

/// The `openai` kind. No `Debug`: it holds the key.
#[derive(Clone)]
pub struct OpenAi {
    model_id: String,
    url: String,
    key: Option<String>,
}

impl OpenAi {
    /// `env` reads the key variable; an empty `key_env` (a local endpoint) sends none.
    pub fn from_def(
        def: &ModelDef,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ProviderError> {
        let key = if def.key_env.is_empty() {
            None
        } else {
            Some(key(def, env)?)
        };
        Ok(OpenAi {
            model_id: def.model_id.clone(),
            url: format!("{}/chat/completions", def.endpoint.trim_end_matches('/')),
            key,
        })
    }

    fn body(&self, req: &Request) -> Value {
        let mut messages = Vec::with_capacity(req.messages.len() + 1);
        if !req.system.is_empty() {
            messages.push(json!({ "role": "system", "content": req.system }));
        }
        messages.extend(req.messages.iter().map(|m| match m {
            Message::User(text) => json!({ "role": "user", "content": text }),
            Message::Assistant { text, tool_calls } => {
                let mut m = json!({ "role": "assistant", "content": text });
                if !tool_calls.is_empty() {
                    m["tool_calls"] = tool_calls
                        .iter()
                        .map(|c| {
                            json!({ "id": c.id, "type": "function",
                                    "function": { "name": c.name, "arguments": c.input.to_string() } })
                        })
                        .collect();
                }
                m
            }
            Message::Tool { id, content } => {
                json!({ "role": "tool", "tool_call_id": id, "content": content })
            }
        }));
        let mut body = json!({ "model": self.model_id, "messages": messages });
        if !req.tools.is_empty() {
            body["tools"] = req
                .tools
                .iter()
                .map(|t| {
                    json!({ "type": "function", "function": {
                        "name": t.name, "description": t.description, "parameters": t.input_schema } })
                })
                .collect();
        }
        body
    }
}

impl Provider for OpenAi {
    fn complete(&self, req: &Request) -> Result<Response, ProviderError> {
        let auth = self.key.as_ref().map(|k| format!("Bearer {k}"));
        let headers: Vec<(&str, &str)> =
            auth.iter().map(|a| ("authorization", a.as_str())).collect();
        let text = send(&self.url, &headers, &self.body(req), req.timeout)?;
        parse(&text)
    }
}

/// The `anthropic` kind. No `Debug`: it holds the key.
#[derive(Clone)]
pub struct Anthropic {
    model_id: String,
    url: String,
    key: String,
}

impl Anthropic {
    /// `env` reads the key variable; the Messages API always needs one.
    pub fn from_def(
        def: &ModelDef,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ProviderError> {
        Ok(Anthropic {
            model_id: def.model_id.clone(),
            url: format!("{}/v1/messages", def.endpoint.trim_end_matches('/')),
            key: key(def, env)?,
        })
    }

    fn body(&self, req: &Request) -> Value {
        let mut messages: Vec<Value> = Vec::with_capacity(req.messages.len());
        for m in &req.messages {
            match m {
                Message::User(text) => messages.push(json!({ "role": "user", "content": text })),
                Message::Assistant { text, tool_calls } => {
                    let mut content: Vec<Value> = Vec::new();
                    if !text.is_empty() || tool_calls.is_empty() {
                        content.push(json!({ "type": "text", "text": text }));
                    }
                    content.extend(tool_calls.iter().map(|c| {
                        json!({ "type": "tool_use", "id": c.id, "name": c.name, "input": c.input })
                    }));
                    messages.push(json!({ "role": "assistant", "content": content }));
                }
                Message::Tool { id, content } => {
                    let block =
                        json!({ "type": "tool_result", "tool_use_id": id, "content": content });
                    // All results of one turn go in one user message: roles alternate.
                    match messages.last_mut() {
                        Some(last) if last["role"] == "user" && last["content"].is_array() => {
                            last["content"].as_array_mut().expect("checked").push(block);
                        }
                        _ => messages.push(json!({ "role": "user", "content": [block] })),
                    }
                }
            }
        }
        let mut body = json!({ "model": self.model_id, "max_tokens": ANTHROPIC_MAX_TOKENS, "messages": messages });
        if !req.system.is_empty() {
            body["system"] = json!(req.system);
        }
        if !req.tools.is_empty() {
            body["tools"] = req
                .tools
                .iter()
                .map(|t| json!({ "name": t.name, "description": t.description, "input_schema": t.input_schema }))
                .collect();
        }
        body
    }
}

impl Provider for Anthropic {
    fn complete(&self, req: &Request) -> Result<Response, ProviderError> {
        let headers = [
            ("x-api-key", self.key.as_str()),
            ("anthropic-version", ANTHROPIC_VERSION),
        ];
        let text = send(&self.url, &headers, &self.body(req), req.timeout)?;
        parse_anthropic(&text)
    }
}

fn key(def: &ModelDef, env: impl Fn(&str) -> Option<String>) -> Result<String, ProviderError> {
    env(&def.key_env)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| ProviderError::MissingKey(def.key_env.clone()))
}

/// POST `body`, waiting on 429 `Retry-After` inside the same attempt; returns the
/// 2xx body.
fn send(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    timeout: Duration,
) -> Result<String, ProviderError> {
    let body = body.to_string();
    let deadline = Instant::now() + timeout;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(ProviderError::Timeout);
        }
        let (status, retry_after, text) = post(url, headers, &body, left)?;
        match status {
            200..=299 => return Ok(text),
            // A 429 waits inside the same attempt; no Retry-After, or one past the
            // deadline, falls through to the block's retry.
            429 => match retry_after {
                Some(wait) if Instant::now() + wait.min(MAX_RETRY_AFTER) < deadline => {
                    std::thread::sleep(wait.min(MAX_RETRY_AFTER));
                }
                _ => return Err(status_error(status, &text)),
            },
            _ => return Err(status_error(status, &text)),
        }
    }
}

/// Status, `Retry-After` (seconds), body.
fn post(
    url: &str,
    headers: &[(&str, &str)],
    body: &str,
    timeout: Duration,
) -> Result<(u16, Option<Duration>, String), ProviderError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(timeout))
        .build()
        .into();
    let mut call = agent.post(url).header("content-type", "application/json");
    for (k, v) in headers {
        call = call.header(*k, *v);
    }
    let mut resp = call.send(body).map_err(net_error)?;
    let retry_after = resp
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    let text = resp.body_mut().read_to_string().map_err(net_error)?;
    Ok((resp.status().as_u16(), retry_after, text))
}

fn net_error(e: ureq::Error) -> ProviderError {
    match e {
        ureq::Error::Timeout(_) => ProviderError::Timeout,
        e => ProviderError::Network(e.to_string()),
    }
}

fn status_error(status: u16, text: &str) -> ProviderError {
    let message = serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
        .unwrap_or_else(|| text.chars().take(500).collect());
    ProviderError::Status { status, message }
}

fn parse(text: &str) -> Result<Response, ProviderError> {
    let v: Value = serde_json::from_str(text).map_err(|e| ProviderError::Invalid(e.to_string()))?;
    let message = &v["choices"][0]["message"];
    if message.is_null() {
        return Err(ProviderError::Invalid(
            "không có `choices[0].message`".into(),
        ));
    }
    let tool_calls = message["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let args = c["function"]["arguments"].as_str().unwrap_or("{}");
            Ok(ToolCall {
                id: c["id"].as_str().unwrap_or_default().to_owned(),
                name: c["function"]["name"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                input: serde_json::from_str(args).map_err(|e| {
                    ProviderError::Invalid(format!("đối số công cụ không phải JSON: {e}"))
                })?,
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(Response {
        text: message["content"].as_str().unwrap_or_default().to_owned(),
        tool_calls,
        // Ollama may leave `usage` out; count 0 then.
        tokens_in: v["usage"]["prompt_tokens"].as_u64().unwrap_or(0),
        tokens_out: v["usage"]["completion_tokens"].as_u64().unwrap_or(0),
    })
}

fn parse_anthropic(text: &str) -> Result<Response, ProviderError> {
    let v: Value = serde_json::from_str(text).map_err(|e| ProviderError::Invalid(e.to_string()))?;
    let Some(blocks) = v["content"].as_array() else {
        return Err(ProviderError::Invalid("không có `content`".into()));
    };
    let mut r = Response::default();
    for b in blocks {
        match b["type"].as_str() {
            Some("text") => r.text.push_str(b["text"].as_str().unwrap_or_default()),
            Some("tool_use") => r.tool_calls.push(ToolCall {
                id: b["id"].as_str().unwrap_or_default().to_owned(),
                name: b["name"].as_str().unwrap_or_default().to_owned(),
                input: b["input"].clone(),
            }),
            _ => {}
        }
    }
    let u = &v["usage"];
    r.tokens_in = [
        "input_tokens",
        "cache_creation_input_tokens",
        "cache_read_input_tokens",
    ]
    .iter()
    .filter_map(|k| u[*k].as_u64())
    .sum();
    r.tokens_out = u["output_tokens"].as_u64().unwrap_or(0);
    Ok(r)
}

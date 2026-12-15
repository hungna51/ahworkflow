//! Model providers (G4 plan.md §9): one small trait, [`Provider::complete`], and
//! the `openai` kind, an OpenAI-compatible `chat/completions` endpoint (OpenAI,
//! DeepSeek, Ollama), the `anthropic` kind (Messages API) and the `cli` kind.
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
//! - Claude Code headless (`claude -p`; prompt may be piped on stdin, 10 MB cap;
//!   `--output-format json` puts the reply in `result`, plus `usage`):
//!   https://code.claude.com/docs/en/headless

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::ai::models::{ModelDef, ModelKind, ModelOptions, RetryPolicy};
use crate::secrets::{Secret, resolve_key};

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
    #[error("CLI model lỗi: {0}")]
    Cli(String),
    /// The key store could not be read (G5a plan.md §3); there is no fallback.
    #[error("không đọc được kho khóa: {0}")]
    Secrets(String),
}

impl ProviderError {
    /// The same error with every copy of `key` replaced by `***` (plan.md §12).
    pub fn redact(self, key: &str) -> Self {
        use ProviderError::*;
        match self {
            Status { status, message } => Status {
                status,
                message: redact(&message, key),
            },
            Network(m) => Network(redact(&m, key)),
            Invalid(m) => Invalid(redact(&m, key)),
            Cli(m) => Cli(redact(&m, key)),
            e @ (MissingKey(_) | Timeout | Secrets(_)) => e,
        }
    }
}

/// `text` with every copy of `key` replaced by `***`; an empty key changes nothing.
/// Every provider error passes through it, so events, `run.log` and the error a
/// block returns hold only the variable's name, never its value.
pub fn redact(text: &str, key: &str) -> String {
    if key.is_empty() {
        text.to_owned()
    } else {
        text.replace(key, "***")
    }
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
    options: ModelOptions,
}

fn endpoint_url(endpoint: &str, suffix: &str) -> String {
    let base = endpoint.trim().trim_end_matches('/');
    let base = base.strip_suffix(suffix).unwrap_or(base);
    format!("{base}{suffix}")
}

impl OpenAi {
    /// `env` reads the key variable; an empty `key_env` (a local endpoint) sends none.
    pub fn from_def(
        def: &ModelDef,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ProviderError> {
        Ok(Self::with_key(def, resolve_key(def, env, None)?))
    }

    /// With a key already found by [`resolve_key`]; `None` sends none.
    pub fn with_key(def: &ModelDef, key: Option<Secret>) -> Self {
        OpenAi {
            model_id: def.model_id.clone(),
            url: endpoint_url(&def.endpoint, "/chat/completions"),
            key: key.map(|k| k.expose().to_owned()),
            options: ModelOptions::default(),
        }
    }

    /// Applies extended model options (max output tokens, reasoning level, retry policy).
    pub fn with_options(mut self, options: ModelOptions) -> Self {
        self.options = options;
        self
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
        if let Some(max_out) = self.options.max_output_tokens {
            body["max_tokens"] = json!(max_out);
        }
        if self.options.reasoning_enabled
            && let Some(first) = self
                .options
                .reasoning_levels
                .iter()
                .find(|l| !l.api_value.trim().is_empty())
        {
            body["reasoning_effort"] = json!(first.api_value.trim());
        }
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
        let key = self.key.as_deref().unwrap_or_default();
        send_with_policy(
            &self.url,
            &headers,
            &self.body(req),
            req.timeout,
            self.options.retry_policy,
        )
        .and_then(|text| parse(&text))
        .map_err(|e| e.redact(key))
    }
}

/// The `anthropic` kind. No `Debug`: it holds the key.
#[derive(Clone)]
pub struct Anthropic {
    model_id: String,
    url: String,
    key: String,
    options: ModelOptions,
}

impl Anthropic {
    /// `env` reads the key variable; the Messages API always needs one.
    pub fn from_def(
        def: &ModelDef,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ProviderError> {
        Self::with_key(def, resolve_key(def, env, None)?)
    }

    /// With a key already found by [`resolve_key`]; `None` is `MissingKey`.
    pub fn with_key(def: &ModelDef, key: Option<Secret>) -> Result<Self, ProviderError> {
        let key = key.ok_or_else(|| ProviderError::MissingKey(def.key_env.clone()))?;
        Ok(Anthropic {
            model_id: def.model_id.clone(),
            url: endpoint_url(&def.endpoint, "/v1/messages"),
            key: key.expose().to_owned(),
            options: ModelOptions::default(),
        })
    }

    /// Applies extended model options (max output tokens, retry policy).
    pub fn with_options(mut self, options: ModelOptions) -> Self {
        self.options = options;
        self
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
        let max_tokens = self
            .options
            .max_output_tokens
            .unwrap_or(ANTHROPIC_MAX_TOKENS);
        let mut body =
            json!({ "model": self.model_id, "max_tokens": max_tokens, "messages": messages });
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
        send_with_policy(
            &self.url,
            &headers,
            &self.body(req),
            req.timeout,
            self.options.retry_policy,
        )
        .and_then(|text| parse_anthropic(&text))
        .map_err(|e| e.redact(&self.key))
    }
}

/// The `cli` kind: `endpoint` is the command line, run without a shell in the
/// job workspace, so a cancel of that workspace (G3 `kill_under`) kills it.
#[derive(Debug, Clone)]
pub struct Cli {
    command: Vec<String>,
    workspace: PathBuf,
}

impl Cli {
    pub fn from_def(def: &ModelDef, workspace: &Path) -> Result<Self, ProviderError> {
        let command = split_command(&def.endpoint);
        if command.is_empty() {
            return Err(ProviderError::Cli("chưa khai báo dòng lệnh".into()));
        }
        Ok(Cli {
            command,
            workspace: workspace.to_owned(),
        })
    }
}

impl Provider for Cli {
    /// `tools` are ignored: the CLI has its own (spec Q9).
    fn complete(&self, req: &Request) -> Result<Response, ProviderError> {
        let mut prompt: Vec<&str> = vec![&req.system];
        prompt.extend(req.messages.iter().map(|m| match m {
            Message::User(text) | Message::Assistant { text, .. } => text.as_str(),
            Message::Tool { content, .. } => content.as_str(),
        }));
        prompt.retain(|p| !p.is_empty());
        let (program, args) = self.command.split_first().expect("checked non-empty");
        let none: [(&str, &str); 0] = [];
        let (status, stdout, stderr) = crate::plugin::run_child(
            program,
            args,
            none,
            &self.workspace,
            prompt.join("\n\n"),
            req.timeout,
        )
        .map_err(ProviderError::Cli)?;
        let with_stderr = |msg: String| match stderr.trim() {
            "" => ProviderError::Cli(msg),
            err => ProviderError::Cli(format!("{msg}\n{err}")),
        };
        match status {
            Err(m) if m.starts_with("timed out") => return Err(ProviderError::Timeout),
            Err(m) => return Err(with_stderr(m)),
            Ok(s) if !s.success() => return Err(with_stderr(format!("`{program}` thoát với {s}"))),
            Ok(_) => {}
        }
        Ok(parse_cli(&stdout))
    }
}

/// JSON with a string `result` (as `claude -p --output-format json`) gives the
/// text and `usage`; anything else is the reply as is, costing 0.
fn parse_cli(stdout: &str) -> Response {
    let v: Value = serde_json::from_str(stdout).unwrap_or(Value::Null);
    let Some(text) = v["result"].as_str() else {
        return Response {
            text: stdout.trim().to_owned(),
            ..Response::default()
        };
    };
    let u = &v["usage"];
    let n = |k: &str| u[k].as_u64().unwrap_or(0);
    Response {
        text: text.to_owned(),
        tool_calls: vec![],
        tokens_in: n("input_tokens")
            + n("cache_creation_input_tokens")
            + n("cache_read_input_tokens"),
        tokens_out: n("output_tokens"),
    }
}

/// Splits on whitespace; `"..."` keeps spaces (a Windows path). No escapes, no shell.
fn split_command(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    for c in line.chars() {
        match c {
            // `any`: `""` is still one (empty) argument.
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

/// POST `body`, waiting on 429 `Retry-After` (or configured `policy`) inside the same
/// attempt; returns the 2xx body.
fn send_with_policy(
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
    timeout: Duration,
    policy: RetryPolicy,
) -> Result<String, ProviderError> {
    let body = body.to_string();
    let deadline = Instant::now() + timeout;
    let mut attempt: u32 = 0;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(ProviderError::Timeout);
        }
        attempt += 1;
        let retry_backoff = Duration::from_secs(1);
        match post(url, headers, &body, left) {
            Ok((status, retry_after, text)) => match status {
                200..=299 => return Ok(text),
                429 => match retry_after {
                    Some(wait) if Instant::now() + wait.min(MAX_RETRY_AFTER) < deadline => {
                        std::thread::sleep(wait.min(MAX_RETRY_AFTER));
                    }
                    None if policy != RetryPolicy::Default
                        && attempt < 3
                        && Instant::now() + retry_backoff < deadline =>
                    {
                        std::thread::sleep(retry_backoff);
                    }
                    _ => return Err(status_error(status, &text)),
                },
                500 | 502 | 503 | 529
                    if policy != RetryPolicy::Default
                        && attempt < 3
                        && Instant::now() + retry_backoff < deadline =>
                {
                    std::thread::sleep(retry_backoff);
                }
                _ if policy == RetryPolicy::AllErrors
                    && attempt < 3
                    && Instant::now() + retry_backoff < deadline =>
                {
                    std::thread::sleep(retry_backoff);
                }
                _ => return Err(status_error(status, &text)),
            },
            Err(e)
                if policy != RetryPolicy::Default
                    && attempt < 3
                    && Instant::now() + retry_backoff < deadline =>
            {
                let _ = e;
                std::thread::sleep(retry_backoff);
            }
            Err(e) => return Err(e),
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

/// Lists available model ids from an OpenAI-compatible (`/models`) or Anthropic (`/v1/models`)
/// endpoint. Any occurrence of `key` in an error message is redacted.
pub fn fetch_models(
    kind: ModelKind,
    endpoint: &str,
    key: Option<&str>,
    timeout: Duration,
) -> Result<Vec<String>, ProviderError> {
    let base = endpoint.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err(ProviderError::Invalid("chưa có địa chỉ kết nối".into()));
    }
    let key = key.map(str::trim).filter(|k| !k.is_empty());
    let (url, auth_headers): (String, Vec<(&str, String)>) = match kind {
        ModelKind::Cli => {
            return Err(ProviderError::Invalid(
                "loại CLI không hỗ trợ lấy danh sách model".into(),
            ));
        }
        ModelKind::OpenAi => {
            let root = base.strip_suffix("/chat/completions").unwrap_or(base);
            let url = endpoint_url(root, "/models");
            let headers = key
                .map(|k| vec![("authorization", format!("Bearer {k}"))])
                .unwrap_or_default();
            (url, headers)
        }
        ModelKind::Anthropic => {
            let Some(k) = key else {
                return Err(ProviderError::MissingKey("ANTHROPIC_API_KEY".into()));
            };
            let root = base.strip_suffix("/v1/messages").unwrap_or(base);
            let url = endpoint_url(root, "/v1/models");
            let headers = vec![
                ("x-api-key", k.to_owned()),
                ("anthropic-version", ANTHROPIC_VERSION.to_owned()),
            ];
            (url, headers)
        }
    };
    let secret = key.unwrap_or_default();
    let header_refs: Vec<(&str, &str)> =
        auth_headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
    get(&url, &header_refs, timeout)
        .and_then(|text| parse_models_list(&text))
        .map_err(|e| e.redact(secret))
}

fn get(url: &str, headers: &[(&str, &str)], timeout: Duration) -> Result<String, ProviderError> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(timeout))
        .build()
        .into();
    let mut call = agent.get(url);
    for (k, v) in headers {
        call = call.header(*k, *v);
    }
    let mut resp = call.call().map_err(net_error)?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(net_error)?;
    if (200..=299).contains(&status) {
        Ok(text)
    } else {
        Err(status_error(status, &text))
    }
}

/// Extracts unique, sorted model ids from an OpenAI/Anthropic `/models` JSON response.
pub fn parse_models_list(text: &str) -> Result<Vec<String>, ProviderError> {
    let v: Value = serde_json::from_str(text).map_err(|e| ProviderError::Invalid(e.to_string()))?;
    let items = v["data"]
        .as_array()
        .or_else(|| v["models"].as_array())
        .ok_or_else(|| ProviderError::Invalid("không có danh sách `data`".into()))?;
    let mut ids: Vec<String> = items
        .iter()
        .filter_map(|item| {
            item["id"]
                .as_str()
                .or_else(|| item["name"].as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .collect();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_models_list_extracts_sorted_unique_ids() {
        let json = r#"{"data":[{"id":"gpt-4o-mini"},{"id":"gpt-4o"},{"id":"gpt-4o"}]}"#;
        assert_eq!(
            parse_models_list(json).unwrap(),
            vec!["gpt-4o".to_owned(), "gpt-4o-mini".to_owned()]
        );
        assert!(parse_models_list("{}").is_err());
    }

    #[test]
    fn split_command_keeps_quoted_spaces_and_runs_no_shell() {
        let s = |l: &str| split_command(l);
        assert_eq!(
            s("claude -p  --output-format json"),
            ["claude", "-p", "--output-format", "json"]
        );
        assert_eq!(
            s(r#""C:\Program Files\a.exe" -x"#),
            [r"C:\Program Files\a.exe", "-x"]
        );
        assert_eq!(s(r#"a "" b"#), ["a", "", "b"]);
        assert_eq!(s("a;b & c"), ["a;b", "&", "c"]);
        assert!(s("   ").is_empty());
    }
}

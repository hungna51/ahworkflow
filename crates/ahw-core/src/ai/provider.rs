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

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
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

/// An inline base64-encoded image attached to a [`Message::UserParts`] turn.
#[derive(Debug, Clone, PartialEq)]
pub struct ImagePart {
    /// MIME type, e.g. `"image/png"`, `"image/jpeg"`.
    pub media_type: String,
    /// Base64-encoded image bytes without a `data:` prefix.
    pub data: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    User(String),
    /// A user message carrying text together with one or more inline images (vision).
    UserParts {
        text: String,
        images: Vec<ImagePart>,
    },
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
    /// The CLI could not go on in the session (G12 item 41): it failed and printed no answer.
    #[error("CLI không còn phiên cũ: {0}")]
    SessionGone(String),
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
            SessionGone(m) => SessionGone(redact(&m, key)),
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

/// How long the provider keeps what it was asked to cache (G12 item 24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheTtl {
    Minutes5,
    Hour1,
}

/// What a CLI answered in a session.
#[derive(Debug, Clone, PartialEq)]
pub struct CliAnswer {
    pub reply: Response,
    pub usage: CacheUsage,
    /// The session id the CLI reported, if any.
    pub session: Option<String>,
    /// `total_cost_usd`: the money of the whole session so far.
    pub total_usd: Option<f64>,
}

/// The input of one answer by how it is billed (G12 item 26); `input` is the ordinary part.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheUsage {
    pub input: u64,
    pub write: u64,
    /// The part of `write` that is for one hour.
    pub write_1h: u64,
    pub read: u64,
}

pub trait Provider: Send + Sync {
    fn complete(&self, req: &Request) -> Result<Response, ProviderError>;
    /// [`Provider::complete`] with the cache numbers of the answer. A provider that does not
    /// report them has all input as ordinary input.
    fn complete_detailed(&self, req: &Request) -> Result<(Response, CacheUsage), ProviderError> {
        let reply = self.complete(req)?;
        let usage = CacheUsage {
            input: reply.tokens_in,
            ..CacheUsage::default()
        };
        Ok((reply, usage))
    }

    /// Asks the provider to cache the start of the prompt up to `kept` messages (G12 item 24);
    /// `None` asks for nothing. A provider that caches by itself ignores it.
    fn cache(&self, _ttl: Option<CacheTtl>, _kept: usize) {}

    /// A ping of the session of a `cli` model (G12 item 44, K14): the command line of
    /// `Cli::keepwarm_invocation`. Gives the cache numbers and the output tokens.
    fn ping_session(
        &self,
        _session: &str,
        _timeout: Duration,
    ) -> Result<(CacheUsage, u64), ProviderError> {
        Err(ProviderError::Invalid(
            "model này không nhận ping giữ ấm".into(),
        ))
    }

    /// A `cli` model run in a session (G12 items 40 to 43): `resume` is the session to go on in.
    fn complete_session(
        &self,
        _req: &Request,
        _resume: Option<&str>,
    ) -> Result<CliAnswer, ProviderError> {
        Err(ProviderError::Invalid(
            "model này không chạy theo phiên".into(),
        ))
    }

    /// A call that only keeps the cache warm (G12 item 32): the request as it is, with the
    /// shortest answer the provider allows, and no thinking. `one_token` asks for one token where
    /// zero was refused. Gives the cache numbers and the output tokens.
    fn ping(&self, _req: &Request, _one_token: bool) -> Result<(CacheUsage, u64), ProviderError> {
        Err(ProviderError::Invalid(
            "model này không nhận ping giữ ấm".into(),
        ))
    }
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
            Message::UserParts { text, images } => {
                if images.is_empty() {
                    json!({ "role": "user", "content": text })
                } else {
                    let mut parts: Vec<Value> = Vec::with_capacity(images.len() + 1);
                    if !text.is_empty() {
                        parts.push(json!({ "type": "text", "text": text }));
                    }
                    for img in images {
                        parts.push(json!({
                            "type": "image_url",
                            "image_url": {
                                "url": format!("data:{};base64,{}", img.media_type, img.data)
                            }
                        }));
                    }
                    json!({ "role": "user", "content": parts })
                }
            }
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
            let key = if uses_max_completion_tokens(&self.model_id) {
                "max_completion_tokens"
            } else {
                "max_tokens"
            };
            body[key] = json!(max_out);
        }
        if self.options.reasoning_enabled {
            let picked = self
                .options
                .reasoning_level
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .and_then(|lvl| {
                    self.options
                        .reasoning_levels
                        .iter()
                        .find(|r| r.level == lvl && !r.api_value.trim().is_empty())
                })
                .or_else(|| {
                    self.options
                        .reasoning_levels
                        .iter()
                        .find(|r| !r.api_value.trim().is_empty())
                });
            if let Some(level) = picked {
                body["reasoning_effort"] = json!(level.api_value.trim());
            }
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
    fn ping(&self, req: &Request, _one_token: bool) -> Result<(CacheUsage, u64), ProviderError> {
        let mut body = self.body(req);
        if let Some(map) = body.as_object_mut() {
            map.remove("max_tokens");
            map.remove("reasoning_effort");
            map.insert("max_completion_tokens".to_owned(), json!(1));
        }
        let auth = self.key.as_ref().map(|k| format!("Bearer {k}"));
        let headers: Vec<(&str, &str)> =
            auth.iter().map(|a| ("authorization", a.as_str())).collect();
        let key = self.key.as_deref().unwrap_or_default();
        let policy = RetryPolicy::Default;
        send_with_policy(&self.url, &headers, &body, req.timeout, policy)
            .map(|text| {
                let out = serde_json::from_str::<Value>(&text)
                    .map_or(0, |v| v["usage"]["completion_tokens"].as_u64().unwrap_or(0));
                (openai_cache(&text), out)
            })
            .map_err(|e| e.redact(key))
    }

    fn complete(&self, req: &Request) -> Result<Response, ProviderError> {
        self.complete_detailed(req).map(|(reply, _)| reply)
    }

    fn complete_detailed(&self, req: &Request) -> Result<(Response, CacheUsage), ProviderError> {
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
        .and_then(|text| Ok((parse(&text)?, openai_cache(&text))))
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
    mark: Arc<CacheMark>,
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
            mark: Arc::default(),
        })
    }

    /// Asks for the start of the prompt to be cached for `ttl` (G12 K7).
    #[must_use]
    pub fn with_cache(self, ttl: CacheTtl) -> Self {
        self.mark.set(Some(ttl), 0);
        self
    }

    /// Applies extended model options (max output tokens, retry policy).
    pub fn with_options(mut self, options: ModelOptions) -> Self {
        self.options = options;
        self
    }

    fn body(&self, req: &Request) -> Value {
        let mut messages: Vec<Value> = Vec::with_capacity(req.messages.len());
        // `built[i]`: how many messages are built once `req.messages[i]` is.
        let mut built = Vec::with_capacity(req.messages.len());
        for m in &req.messages {
            built.push(messages.len());
            match m {
                Message::User(text) => messages.push(json!({ "role": "user", "content": text })),
                Message::UserParts { text, images } => {
                    if images.is_empty() {
                        messages.push(json!({ "role": "user", "content": text }));
                    } else {
                        let mut content: Vec<Value> = Vec::with_capacity(images.len() + 1);
                        for img in images {
                            content.push(json!({
                                "type": "image",
                                "source": {
                                    "type": "base64",
                                    "media_type": img.media_type,
                                    "data": img.data,
                                }
                            }));
                        }
                        if !text.is_empty() {
                            content.push(json!({ "type": "text", "text": text }));
                        }
                        messages.push(json!({ "role": "user", "content": content }));
                    }
                }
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
        built.push(messages.len());
        built.remove(0);
        let control = self.mark.control();
        let kept = self.mark.kept.load(std::sync::atomic::Ordering::Relaxed);
        let upto = kept.checked_sub(1).and_then(|k| built.get(k)).copied();
        if let (Some(control), Some(upto)) = (&control, upto)
            && let Some(last) = messages.get_mut(upto.saturating_sub(1))
        {
            mark_message(last, control);
        }
        let max_tokens = self
            .options
            .max_output_tokens
            .unwrap_or(ANTHROPIC_MAX_TOKENS);
        let mut body =
            json!({ "model": self.model_id, "max_tokens": max_tokens, "messages": messages });
        if !req.system.is_empty() {
            body["system"] = match &control {
                Some(c) => json!([{ "type": "text", "text": req.system, "cache_control": c }]),
                None => json!(req.system),
            };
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
        self.complete_detailed(req).map(|(reply, _)| reply)
    }

    fn ping(&self, req: &Request, one_token: bool) -> Result<(CacheUsage, u64), ProviderError> {
        let mut body = self.body(req);
        body["max_tokens"] = json!(u64::from(one_token));
        if let Some(map) = body.as_object_mut() {
            for k in ["thinking", "stream", "tool_choice"] {
                map.remove(k);
            }
        }
        let headers = [
            ("x-api-key", self.key.as_str()),
            ("anthropic-version", ANTHROPIC_VERSION),
        ];
        let policy = RetryPolicy::Default;
        send_with_policy(&self.url, &headers, &body, req.timeout, policy)
            .map(|text| (anthropic_cache(&text), anthropic_output(&text)))
            .map_err(|e| e.redact(&self.key))
    }

    fn cache(&self, ttl: Option<CacheTtl>, kept: usize) {
        self.mark.set(ttl, kept);
    }

    fn complete_detailed(&self, req: &Request) -> Result<(Response, CacheUsage), ProviderError> {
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
        .and_then(|text| Ok((parse_anthropic(&text)?, anthropic_cache(&text))))
        .map_err(|e| e.redact(&self.key))
    }
}

/// An AI CLI discovered (or missing) on the user's machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalCliInfo {
    /// Provider preset id in the UI (`claude-cli`, `codex-cli`, `agy-cli`).
    pub provider_id: &'static str,
    /// Bare executable name (`claude`, `codex`, `agy`).
    pub command: &'static str,
    /// Resolved executable path when installed on the machine.
    pub path: Option<PathBuf>,
    /// True when the executable is directly reachable via `PATH`.
    pub on_path: bool,
}

fn cli_stem(program: &str) -> String {
    Path::new(program)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(program)
        .to_ascii_lowercase()
}

fn known_cli_family(program: &str) -> Option<&'static str> {
    match cli_stem(program).as_str() {
        "claude" => Some("claude"),
        "codex" => Some("codex"),
        "agy" => Some("agy"),
        _ => None,
    }
}

fn cli_extensions() -> Vec<String> {
    if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into())
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    } else {
        Vec::new()
    }
}

fn find_in_dir(dir: &Path, program: &str, exts: &[String]) -> Option<PathBuf> {
    let direct = dir.join(program);
    if direct.is_file() {
        return Some(direct);
    }
    for ext in exts {
        let lower = ext.to_ascii_lowercase();
        let with_lower = dir.join(format!("{program}{lower}"));
        if with_lower.is_file() {
            return Some(with_lower);
        }
        if lower != *ext {
            let with_ext = dir.join(format!("{program}{ext}"));
            if with_ext.is_file() {
                return Some(with_ext);
            }
        }
    }
    None
}

/// Looks up `program` on `env_path` first, then in `extra_dirs`.
/// Returns `(resolved_path, found_on_path)`.
pub fn detect_cli_binary(
    program: &str,
    env_path: Option<&OsStr>,
    extra_dirs: &[PathBuf],
) -> Option<(PathBuf, bool)> {
    let exts = cli_extensions();
    if let Some(path) = env_path {
        for dir in std::env::split_paths(path) {
            if let Some(hit) = find_in_dir(&dir, program, &exts) {
                return Some((hit, true));
            }
        }
    }
    for dir in extra_dirs {
        if let Some(hit) = find_in_dir(dir, program, &exts) {
            return Some((hit, false));
        }
    }
    None
}

fn common_cli_dirs(program: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    let local_app = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let app_data = std::env::var_os("APPDATA").map(PathBuf::from);

    match program {
        "claude" => {
            if let Some(h) = &home {
                dirs.push(h.join(".local").join("bin"));
            }
            if let Some(a) = &app_data {
                dirs.push(a.join("npm"));
            }
        }
        "codex" => {
            if let Some(l) = &local_app {
                dirs.push(l.join("Programs").join("OpenAI").join("Codex").join("bin"));
            }
            if let Some(a) = &app_data {
                dirs.push(a.join("npm"));
            }
        }
        "agy" => {
            if let Some(l) = &local_app {
                dirs.push(l.join("agy").join("bin"));
                dirs.push(l.join("Programs").join("Antigravity").join("bin"));
            }
            if let Some(h) = &home {
                dirs.push(h.join(".local").join("bin"));
            }
        }
        _ => {}
    }
    if !cfg!(windows) {
        dirs.push(PathBuf::from("/usr/local/bin"));
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
    }
    dirs
}

/// Scans the machine for supported AI CLIs (`claude`, `codex`, `agy`).
pub fn scan_local_clis() -> Vec<LocalCliInfo> {
    let env_path = std::env::var_os("PATH");
    [
        ("claude-cli", "claude"),
        ("codex-cli", "codex"),
        ("agy-cli", "agy"),
    ]
    .into_iter()
    .map(|(provider_id, command)| {
        let extra = common_cli_dirs(command);
        let found = detect_cli_binary(command, env_path.as_deref(), &extra);
        LocalCliInfo {
            provider_id,
            command,
            path: found.as_ref().map(|(p, _)| p.clone()),
            on_path: found.is_some_and(|(_, on_path)| on_path),
        }
    })
    .collect()
}

/// Replaces the leading program token in `default_cmd` with a quoted full path
/// when the CLI was found only outside `PATH`.
pub fn cli_command_for(default_cmd: &str, path: Option<&Path>, on_path: bool) -> String {
    if on_path || path.is_none() {
        return default_cmd.to_owned();
    }
    let resolved = path.unwrap().display().to_string();
    let mut parts = split_command(default_cmd);
    if parts.is_empty() {
        return format!("\"{resolved}\"");
    }
    parts[0] = if resolved.chars().any(char::is_whitespace) {
        format!("\"{resolved}\"")
    } else {
        resolved
    };
    parts.join(" ")
}

/// The `cli` kind: `endpoint` is the command line, run without a shell in the
/// job workspace, so a cancel of that workspace (G3 `kill_under`) kills it.
#[derive(Debug, Clone)]
pub struct Cli {
    command: Vec<String>,
    model_id: String,
    workspace: PathBuf,
    options: ModelOptions,
}

impl Cli {
    pub fn from_def(def: &ModelDef, workspace: &Path) -> Result<Self, ProviderError> {
        let command = split_command(&def.endpoint);
        if command.is_empty() {
            return Err(ProviderError::Cli("chưa khai báo dòng lệnh".into()));
        }
        Ok(Cli {
            command,
            model_id: def.model_id.trim().to_owned(),
            workspace: workspace.to_owned(),
            options: ModelOptions::default(),
        })
    }

    /// Applies the options of the model: how to go on in a session (G12 item 40).
    #[must_use]
    pub fn with_options(mut self, options: ModelOptions) -> Self {
        self.options = options;
        self
    }

    /// Whether the model says how to go on in a session.
    pub fn can_resume(&self) -> bool {
        !self.options.resume_args.is_empty()
    }

    /// The command line that keeps the cache of session `session` warm (G12 item 44, K14): the
    /// flags of the turn's own command line, the way to go on in a copy of the session that is
    /// not saved, and the shortest prompt. Nothing of any job's prompt.
    pub fn keepwarm_invocation(&self, session: &str) -> (Vec<String>, String) {
        let (mut args, _) = self.build_invocation(String::new());
        args.retain(|a| a != "-p" && a != "--print" && !a.contains("{prompt}"));
        args.extend(self.resume_args(session));
        args.extend(["--no-session-persistence", "-p", "."].map(str::to_owned));
        (args, String::new())
    }

    fn resume_args(&self, session: &str) -> Vec<String> {
        let args = self.options.resume_args.iter();
        args.map(|a| a.replace("{session}", session)).collect()
    }

    /// Runs the CLI once. `resume`: the session to go on in, with only the new prompt.
    fn exec(&self, req: &Request, resume: Option<&str>) -> Result<String, ProviderError> {
        let mut prompt: Vec<&str> = vec![&req.system];
        prompt.extend(req.messages.iter().map(|m| match m {
            Message::User(text)
            | Message::UserParts { text, .. }
            | Message::Assistant { text, .. } => text.as_str(),
            Message::Tool { content, .. } => content.as_str(),
        }));
        prompt.retain(|p| !p.is_empty());
        let (mut args, stdin) = self.build_invocation(prompt.join("\n\n"));
        if let Some(session) = resume {
            args.extend(self.resume_args(session));
        }
        self.run_raw(&args, stdin, req.timeout, resume.is_some())
    }

    /// Runs the command with `args` and `stdin`. `resumed`: a silent failure then means the
    /// session is gone.
    fn run_raw(
        &self,
        args: &[String],
        stdin: String,
        timeout: Duration,
        resumed: bool,
    ) -> Result<String, ProviderError> {
        let program = &self.command[0];
        let none: [(&str, &str); 0] = [];
        let (status, stdout, stderr) =
            crate::plugin::run_child(program, args, none, &self.workspace, stdin, timeout)
                .map_err(ProviderError::Cli)?;
        let with_stderr = |msg: String| match stderr.trim() {
            "" => ProviderError::Cli(msg),
            err => ProviderError::Cli(format!("{msg}\n{err}")),
        };
        let silent_failure = matches!(&status, Ok(s) if !s.success()) && stdout.trim().is_empty();
        if resumed && silent_failure {
            return Err(with_stderr_gone(
                format!("`{program}` thoát với lỗi"),
                &stderr,
            ));
        }
        match status {
            Err(m) if m.starts_with("timed out") => return Err(ProviderError::Timeout),
            Err(m) => return Err(with_stderr(m)),
            Ok(s) if !s.success() => return Err(with_stderr(format!("`{program}` thoát với {s}"))),
            Ok(_) => {}
        }
        Ok(stdout)
    }

    fn build_invocation(&self, prompt_text: String) -> (Vec<String>, String) {
        let (program, raw_args) = self.command.split_first().expect("checked non-empty");
        let family = known_cli_family(program);
        let mut args: Vec<String> = raw_args
            .iter()
            .filter(|a| !a.contains("{prompt}"))
            .cloned()
            .collect();

        if self.options.cli_pass_model
            && family.is_some()
            && !self.model_id.is_empty()
            && self.model_id != "default"
            && !self.model_id.chars().any(char::is_whitespace)
            && !args
                .iter()
                .any(|a| a == "--model" || a.starts_with("--model=") || a == "-m")
        {
            let pos = args
                .iter()
                .position(|a| a == "-" || a == "-p" || a == "--print" || a == "--prompt")
                .unwrap_or(args.len());
            args.splice(pos..pos, ["--model".to_owned(), self.model_id.clone()]);
        }

        if family == Some("agy")
            && !args.iter().any(|a| {
                a == "-p"
                    || a.starts_with("-p=")
                    || a == "--print"
                    || a.starts_with("--print=")
                    || a == "--prompt"
                    || a.starts_with("--prompt=")
                    || a == "--input-format"
            })
        {
            args.push("-p".to_owned());
        }

        (args, prompt_text)
    }
}

fn uses_max_completion_tokens(model_id: &str) -> bool {
    let id = model_id.trim().to_ascii_lowercase();
    let tail = id.rsplit('/').next().unwrap_or(&id);
    tail.starts_with("gpt-5")
        || ["o1", "o3", "o4"]
            .iter()
            .any(|p| tail == *p || tail.starts_with(&format!("{p}-")))
}

impl Provider for Cli {
    /// `tools` are ignored: the CLI has its own (spec Q9).
    fn complete(&self, req: &Request) -> Result<Response, ProviderError> {
        parse_cli(&self.exec(req, None)?)
    }

    fn ping_session(
        &self,
        session: &str,
        timeout: Duration,
    ) -> Result<(CacheUsage, u64), ProviderError> {
        let (args, stdin) = self.keepwarm_invocation(session);
        let stdout = self.run_raw(&args, stdin, timeout, false)?;
        let v: Value = serde_json::from_str(&stdout).unwrap_or(Value::Null);
        let n = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
        let usage = CacheUsage {
            input: n("input_tokens"),
            write: n("cache_creation_input_tokens"),
            write_1h: 0,
            read: n("cache_read_input_tokens"),
        };
        Ok((usage, n("output_tokens")))
    }

    fn complete_session(
        &self,
        req: &Request,
        resume: Option<&str>,
    ) -> Result<CliAnswer, ProviderError> {
        let stdout = self.exec(req, resume)?;
        let reply = parse_cli(&stdout)?;
        let v: Value = serde_json::from_str(&stdout).unwrap_or(Value::Null);
        let n = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
        let field = self
            .options
            .session_field
            .as_deref()
            .unwrap_or("session_id");
        Ok(CliAnswer {
            usage: CacheUsage {
                input: n("input_tokens"),
                write: n("cache_creation_input_tokens"),
                write_1h: 0,
                read: n("cache_read_input_tokens"),
            },
            session: v[field]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            total_usd: v["total_cost_usd"].as_f64(),
            reply,
        })
    }
}

/// The error of a CLI that could not go on in its session, with what it said on stderr.
fn with_stderr_gone(msg: String, stderr: &str) -> ProviderError {
    match stderr.trim() {
        "" => ProviderError::SessionGone(msg),
        err => ProviderError::SessionGone(format!("{msg}\n{err}")),
    }
}

/// Parses JSON from Claude Code (`result`), Antigravity (`response`), Codex JSONL
/// (`item.completed` + `turn.completed`), or falls back to plain text stdout.
fn parse_cli(stdout: &str) -> Result<Response, ProviderError> {
    if let Ok(v) = serde_json::from_str::<Value>(stdout) {
        if let Some(text) = v["result"].as_str() {
            let u = &v["usage"];
            let n = |k: &str| u[k].as_u64().unwrap_or(0);
            return Ok(Response {
                text: text.to_owned(),
                tool_calls: vec![],
                tokens_in: n("input_tokens")
                    + n("cache_creation_input_tokens")
                    + n("cache_read_input_tokens"),
                tokens_out: n("output_tokens"),
            });
        }
        if v["status"].as_str() == Some("ERROR")
            && let Some(err) = v["error"].as_str()
        {
            return Err(ProviderError::Cli(err.to_owned()));
        }
        if let Some(text) = v["response"].as_str() {
            let u = &v["usage"];
            let n = |k: &str| u[k].as_u64().unwrap_or(0);
            return Ok(Response {
                text: text.to_owned(),
                tool_calls: vec![],
                tokens_in: n("input_tokens") + n("cache_read_tokens"),
                tokens_out: n("output_tokens"),
            });
        }
    }

    let mut messages = Vec::new();
    let mut tokens_in = 0;
    let mut tokens_out = 0;
    let mut failed = None;
    let mut saw_jsonl = false;
    for line in stdout.lines().map(str::trim).filter(|l| l.starts_with('{')) {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let Some(kind) = v["type"].as_str() else {
            continue;
        };
        saw_jsonl = true;
        match kind {
            "item.completed" if v["item"]["type"].as_str() == Some("agent_message") => {
                if let Some(text) = v["item"]["text"].as_str() {
                    messages.push(text.to_owned());
                }
            }
            "turn.completed" => {
                let u = &v["usage"];
                tokens_in += u["input_tokens"].as_u64().unwrap_or(0);
                tokens_out += u["output_tokens"].as_u64().unwrap_or(0);
            }
            "turn.failed" => {
                if let Some(msg) = v["error"]["message"].as_str() {
                    failed = Some(msg.to_owned());
                }
            }
            _ => {}
        }
    }
    if saw_jsonl {
        if let Some(err) = failed
            && messages.is_empty()
        {
            return Err(ProviderError::Cli(err));
        }
        if !messages.is_empty() {
            return Ok(Response {
                text: messages.join("\n"),
                tool_calls: vec![],
                tokens_in,
                tokens_out,
            });
        }
    }

    Ok(Response {
        text: stdout.trim().to_owned(),
        ..Response::default()
    })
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
                400 | 401 | 403 | 404 | 422 => return Err(status_error(status, &text)),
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
            let parts = split_command(base);
            let Some(program) = parts.first() else {
                return Err(ProviderError::Invalid("chưa có dòng lệnh CLI".into()));
            };
            if known_cli_family(program) == Some("agy") {
                let none: [(&str, &str); 0] = [];
                let (status, stdout, stderr) = crate::plugin::run_child(
                    program,
                    &["models".to_owned()],
                    none,
                    &std::env::temp_dir(),
                    String::new(),
                    timeout,
                )
                .map_err(ProviderError::Cli)?;
                match status {
                    Err(m) if m.starts_with("timed out") => return Err(ProviderError::Timeout),
                    Err(m) => return Err(ProviderError::Cli(m)),
                    Ok(s) if !s.success() => {
                        let msg = if stderr.trim().is_empty() {
                            format!("`{program} models` thoát với {s}")
                        } else {
                            format!("`{program} models` thoát với {s}\n{}", stderr.trim())
                        };
                        return Err(ProviderError::Cli(msg));
                    }
                    Ok(_) => {}
                }
                return Ok(parse_agy_models(&stdout));
            }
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

/// Parses `agy models` stdout (`<id>\t<label>` per line) into sorted unique ids.
pub fn parse_agy_models(stdout: &str) -> Vec<String> {
    let mut ids: Vec<String> = stdout
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    ids.sort();
    ids.dedup();
    ids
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

/// The cache numbers of an `openai` answer; none reported is all ordinary input (item 26).
fn openai_cache(text: &str) -> CacheUsage {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let n = |k: &str| v["usage"]["prompt_tokens_details"][k].as_u64().unwrap_or(0);
    let (read, write) = (n("cached_tokens"), n("cache_write_tokens"));
    let prompt = v["usage"]["prompt_tokens"].as_u64().unwrap_or(0);
    CacheUsage {
        input: prompt.saturating_sub(read + write),
        write,
        write_1h: 0,
        read,
    }
}

/// `usage.output_tokens` of an `anthropic` answer.
fn anthropic_output(text: &str) -> u64 {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    v["usage"]["output_tokens"].as_u64().unwrap_or(0)
}

/// The cache numbers of an `anthropic` answer.
fn anthropic_cache(text: &str) -> CacheUsage {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    let u = &v["usage"];
    let n = |k: &str| u[k].as_u64().unwrap_or(0);
    CacheUsage {
        input: n("input_tokens"),
        write: n("cache_creation_input_tokens"),
        write_1h: u["cache_creation"]["ephemeral_1h_input_tokens"]
            .as_u64()
            .unwrap_or(0),
        read: n("cache_read_input_tokens"),
    }
}

/// What the module asked this provider to cache (G12 K7); shared by the clones of a provider.
#[derive(Default)]
struct CacheMark {
    /// 0 none, 1 five minutes, 2 one hour.
    ttl: std::sync::atomic::AtomicU8,
    kept: std::sync::atomic::AtomicUsize,
}

impl CacheMark {
    fn set(&self, ttl: Option<CacheTtl>, kept: usize) {
        use std::sync::atomic::Ordering::Relaxed;
        let code = match ttl {
            None => 0,
            Some(CacheTtl::Minutes5) => 1,
            Some(CacheTtl::Hour1) => 2,
        };
        self.ttl.store(code, Relaxed);
        self.kept.store(kept, Relaxed);
    }

    /// The `cache_control` object to put on the marked parts, if any is asked for.
    fn control(&self) -> Option<Value> {
        use std::sync::atomic::Ordering::Relaxed;
        match self.ttl.load(Relaxed) {
            1 => Some(json!({ "type": "ephemeral", "ttl": "5m" })),
            2 => Some(json!({ "type": "ephemeral", "ttl": "1h" })),
            _ => None,
        }
    }
}

/// Puts `control` on the last block of `message`, a string content becoming one text block.
fn mark_message(message: &mut Value, control: &Value) {
    if let Some(text) = message["content"].as_str().map(str::to_owned) {
        message["content"] = json!([{ "type": "text", "text": text }]);
    }
    if let Some(block) = message["content"].as_array_mut().and_then(|a| a.last_mut()) {
        block["cache_control"] = control.clone();
    }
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

    #[test]
    fn parse_cli_handles_claude_agy_codex_and_plain() {
        let agy_ok = r#"{"status":"SUCCESS","response":"ok","usage":{"input_tokens":10,"cache_read_tokens":2,"output_tokens":5}}"#;
        let r = parse_cli(agy_ok).unwrap();
        assert_eq!(r.text, "ok");
        assert_eq!((r.tokens_in, r.tokens_out), (12, 5));

        let agy_err = r#"{"status":"ERROR","response":"","error":"empty prompt"}"#;
        assert!(matches!(parse_cli(agy_err), Err(ProviderError::Cli(_))));

        let codex_jsonl = concat!(
            r#"{"type":"thread.started","thread_id":"t1"}"#,
            "\n",
            r#"{"type":"item.completed","item":{"id":"i1","type":"agent_message","text":"done"}}"#,
            "\n",
            r#"{"type":"turn.completed","usage":{"input_tokens":20,"output_tokens":6}}"#,
        );
        let r = parse_cli(codex_jsonl).unwrap();
        assert_eq!(r.text, "done");
        assert_eq!((r.tokens_in, r.tokens_out), (20, 6));

        let codex_fail = r#"{"type":"turn.failed","error":{"message":"401 Unauthorized"}}"#;
        let err = parse_cli(codex_fail).unwrap_err().to_string();
        assert!(err.contains("401 Unauthorized"), "{err}");

        assert_eq!(parse_cli("  hello  ").unwrap().text, "hello");
    }

    #[test]
    fn build_invocation_forwards_model_and_prompt_correctly() {
        let mut def = ModelDef {
            id: "a".into(),
            name: "A".into(),
            kind: ModelKind::Cli,
            model_id: "gemini-4-hydrogen-high".into(),
            endpoint: "agy -p --output-format json".into(),
            key_env: String::new(),
            price_in: 0.0,
            price_out: 0.0,
            context_tokens: 1000,
            max_parallel: 1,
        };
        let cli = Cli::from_def(&def, Path::new("."))
            .unwrap()
            .with_options(ModelOptions {
                cli_pass_model: true,
                ..ModelOptions::default()
            });
        let (args, stdin) = cli.build_invocation("hi".into());
        assert_eq!(
            args,
            [
                "--model",
                "gemini-4-hydrogen-high",
                "-p",
                "--output-format",
                "json",
            ]
        );
        assert_eq!(stdin, "hi");

        def.endpoint = "codex exec --skip-git-repo-check --json -".into();
        def.model_id = "gpt-5.4".into();
        let cli = Cli::from_def(&def, Path::new("."))
            .unwrap()
            .with_options(ModelOptions {
                cli_pass_model: true,
                ..ModelOptions::default()
            });
        let (args, stdin) = cli.build_invocation("hi".into());
        assert_eq!(
            args,
            [
                "exec",
                "--skip-git-repo-check",
                "--json",
                "--model",
                "gpt-5.4",
                "-"
            ]
        );
        assert_eq!(stdin, "hi");

        // Unknown / custom binaries keep their arguments untouched.
        def.endpoint = "\"ahw-test-plugin\" cli plain".into();
        def.model_id = "x".into();
        let cli = Cli::from_def(&def, Path::new("."))
            .unwrap()
            .with_options(ModelOptions {
                cli_pass_model: true,
                ..ModelOptions::default()
            });
        let (args, stdin) = cli.build_invocation("hi".into());
        assert_eq!(args, ["cli", "plain"]);
        assert_eq!(stdin, "hi");
    }

    #[test]
    fn openai_reasoning_effort_sends_chosen_level_not_always_first() {
        use crate::ai::models::ReasoningLevel;
        let def = ModelDef {
            id: "o3".into(),
            name: "o3-mini".into(),
            kind: ModelKind::OpenAi,
            model_id: "o3-mini".into(),
            endpoint: "https://api.openai.com/v1".into(),
            key_env: String::new(),
            price_in: 0.0,
            price_out: 0.0,
            context_tokens: 200_000,
            max_parallel: 1,
        };
        let req = Request {
            system: String::new(),
            messages: vec![Message::User("hi".into())],
            tools: vec![],
            timeout: Duration::from_secs(10),
        };
        let oai = OpenAi::with_key(&def, None).with_options(ModelOptions {
            reasoning_enabled: true,
            reasoning_levels: vec![
                ReasoningLevel {
                    level: "low".into(),
                    api_value: "low-val".into(),
                },
                ReasoningLevel {
                    level: "high".into(),
                    api_value: "high-val".into(),
                },
            ],
            reasoning_level: Some("high".into()),
            ..ModelOptions::default()
        });
        let body = oai.body(&req);
        assert_eq!(body["reasoning_effort"], json!("high-val"));
    }

    #[test]
    fn detect_cli_binary_finds_on_path_and_extra_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let on_path_dir = tmp.path().join("bin");
        let extra_dir = tmp.path().join("extra");
        std::fs::create_dir_all(&on_path_dir).unwrap();
        std::fs::create_dir_all(&extra_dir).unwrap();

        let bin_name = if cfg!(windows) { "codex.exe" } else { "codex" };
        let agy_name = if cfg!(windows) { "agy.exe" } else { "agy" };
        std::fs::write(on_path_dir.join(bin_name), b"").unwrap();
        std::fs::write(extra_dir.join(agy_name), b"").unwrap();

        let (p, on_path) = detect_cli_binary("codex", Some(on_path_dir.as_os_str()), &[]).unwrap();
        assert!(on_path);
        assert_eq!(p, on_path_dir.join(bin_name));

        let (p, on_path) = detect_cli_binary(
            "agy",
            Some(on_path_dir.as_os_str()),
            std::slice::from_ref(&extra_dir),
        )
        .unwrap();
        assert!(!on_path);
        assert_eq!(p, extra_dir.join(agy_name));
        assert_eq!(
            cli_command_for("agy --output-format json -p {prompt}", Some(&p), on_path),
            format!("{} --output-format json -p {{prompt}}", p.display())
        );

        assert!(detect_cli_binary("claude", Some(on_path_dir.as_os_str()), &[extra_dir]).is_none());
    }

    #[test]
    fn parse_agy_models_reads_first_column_sorted() {
        let out = "gemini-4-neon-high\tGemini 4 Neon (High)\nclaude-sonnet-5-5-high\tClaude\n";
        assert_eq!(
            parse_agy_models(out),
            vec![
                "claude-sonnet-5-5-high".to_owned(),
                "gemini-4-neon-high".to_owned()
            ]
        );
    }

    #[test]
    fn cli_existing_model_does_not_inject_model_flag_and_always_uses_stdin() {
        // Legacy CLI model whose descriptive `model_id` contains flags/spaces must not get `--model`.
        let legacy = ModelDef {
            id: "claude".into(),
            name: "Claude CLI".into(),
            kind: ModelKind::Cli,
            model_id: "claude -p".into(),
            endpoint: "claude -p --output-format json".into(),
            key_env: String::new(),
            price_in: 0.0,
            price_out: 0.0,
            context_tokens: 200_000,
            max_parallel: 1,
        };
        let cli = Cli::from_def(&legacy, Path::new(".")).unwrap();
        let (args, stdin) = cli.build_invocation("hello stdin".into());
        assert_eq!(args, ["-p", "--output-format", "json"]);
        assert_eq!(stdin, "hello stdin");

        // Even `agy` endpoints must send the prompt via stdin, never via CLI args (32K Windows limit).
        let agy = ModelDef {
            id: "agy".into(),
            name: "Agy".into(),
            kind: ModelKind::Cli,
            model_id: "gemini-4-hydrogen-high".into(),
            endpoint: "agy --output-format json -p {prompt}".into(),
            ..legacy
        };
        let cli = Cli::from_def(&agy, Path::new(".")).unwrap();
        let big_prompt = "x".repeat(40_000);
        let (args, stdin) = cli.build_invocation(big_prompt.clone());
        assert!(
            !args.iter().any(|a| a.contains("xxxx") || a == "{prompt}"),
            "prompt must never be placed on CLI args: {args:?}"
        );
        assert_eq!(stdin, big_prompt);

        let eq_form = ModelDef {
            endpoint: "agy --output-format json --prompt={prompt}".into(),
            ..agy
        };
        let cli = Cli::from_def(&eq_form, Path::new(".")).unwrap();
        let (args, stdin) = cli.build_invocation(big_prompt.clone());
        assert!(
            !args
                .iter()
                .any(|a| a.contains("{prompt}") || a.contains("xxxx")),
            "{args:?}"
        );
        assert_eq!(stdin, big_prompt);
    }

    #[test]
    fn openai_o_series_uses_max_completion_tokens() {
        let def = ModelDef {
            id: "o3".into(),
            name: "o3-mini".into(),
            kind: ModelKind::OpenAi,
            model_id: "o3-mini".into(),
            endpoint: "https://api.openai.com/v1".into(),
            key_env: String::new(),
            price_in: 0.0,
            price_out: 0.0,
            context_tokens: 200_000,
            max_parallel: 1,
        };
        let req = Request {
            system: String::new(),
            messages: vec![Message::User("hi".into())],
            tools: vec![],
            timeout: Duration::from_secs(10),
        };
        let oai = OpenAi::with_key(&def, None).with_options(ModelOptions {
            max_output_tokens: Some(12_345),
            ..ModelOptions::default()
        });
        let body = oai.body(&req);
        assert_eq!(body["max_completion_tokens"], json!(12_345));
        assert!(body.get("max_tokens").is_none());

        let gpt_def = ModelDef {
            model_id: "gpt-4o".into(),
            ..def
        };
        let gpt_body = OpenAi::with_key(&gpt_def, None)
            .with_options(ModelOptions {
                max_output_tokens: Some(4096),
                ..ModelOptions::default()
            })
            .body(&req);
        assert_eq!(gpt_body["max_tokens"], json!(4096));
        assert!(gpt_body.get("max_completion_tokens").is_none());

        let gpt5_def = ModelDef {
            model_id: "gpt-5.4".into(),
            ..gpt_def
        };
        let gpt5_body = OpenAi::with_key(&gpt5_def, None)
            .with_options(ModelOptions {
                max_output_tokens: Some(4096),
                ..ModelOptions::default()
            })
            .body(&req);
        assert_eq!(gpt5_body["max_completion_tokens"], json!(4096));
        assert!(gpt5_body.get("max_tokens").is_none());
    }

    #[test]
    fn send_with_policy_never_retries_400_or_401_even_under_all_errors() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        for status in [400u16, 401u16] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap();
            let hits = Arc::new(AtomicUsize::new(0));
            let stop = Arc::new(AtomicBool::new(false));
            let (hits_srv, stop_srv) = (hits.clone(), stop.clone());
            let handle = std::thread::spawn(move || {
                while !stop_srv.load(Ordering::SeqCst) {
                    let Ok((mut s, _)) = listener.accept() else {
                        std::thread::sleep(Duration::from_millis(10));
                        continue;
                    };
                    let _ = s.set_nonblocking(false);
                    hits_srv.fetch_add(1, Ordering::SeqCst);
                    let mut req_buf = Vec::new();
                    let mut chunk = [0u8; 512];
                    while !req_buf.windows(4).any(|w| w == b"\r\n\r\n") {
                        let Ok(n) = s.read(&mut chunk) else { break };
                        if n == 0 {
                            break;
                        }
                        req_buf.extend_from_slice(&chunk[..n]);
                    }
                    if let Some(hdr_end) = req_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&req_buf[..hdr_end]);
                        let len = headers
                            .lines()
                            .find_map(|l| {
                                let (k, v) = l.split_once(':')?;
                                k.trim()
                                    .eq_ignore_ascii_case("content-length")
                                    .then(|| v.trim().parse::<usize>().ok())
                                    .flatten()
                            })
                            .unwrap_or(0);
                        let have = req_buf.len() - (hdr_end + 4);
                        if have < len {
                            let mut rest = vec![0u8; len - have];
                            let _ = s.read_exact(&mut rest);
                        }
                    }
                    let resp = format!(
                        "HTTP/1.1 {status} Error\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
                    );
                    let _ = s.write_all(resp.as_bytes());
                    let _ = s.flush();
                    let _ = s.shutdown(std::net::Shutdown::Write);
                }
            });

            let url = format!("http://{addr}/v1/chat/completions");
            let err = send_with_policy(
                &url,
                &[],
                &json!({"model":"x"}),
                Duration::from_secs(5),
                RetryPolicy::AllErrors,
            )
            .unwrap_err();
            stop.store(true, Ordering::SeqCst);
            let _ = handle.join();
            assert!(matches!(err, ProviderError::Status { status: s, .. } if s == status));
            assert_eq!(
                hits.load(Ordering::SeqCst),
                1,
                "status {status} must not be retried"
            );
        }
    }

    #[test]
    fn openai_and_anthropic_encode_user_parts_with_images() {
        let def = ModelDef {
            id: "test".into(),
            name: "test".into(),
            kind: ModelKind::OpenAi,
            model_id: "gpt-4o".into(),
            endpoint: "https://example.invalid/v1".into(),
            key_env: "TEST_KEY".into(),
            price_in: 0.0,
            price_out: 0.0,
            context_tokens: 128_000,
            max_parallel: 1,
        };
        let req = Request {
            system: "sys".into(),
            messages: vec![Message::UserParts {
                text: "Read drawing".into(),
                images: vec![ImagePart {
                    media_type: "image/png".into(),
                    data: "QUJD".into(),
                }],
            }],
            tools: vec![],
            timeout: Duration::from_secs(5),
        };
        let oa = OpenAi::with_key(&def, None).body(&req);
        assert_eq!(
            oa["messages"][1]["content"],
            json!([
                { "type": "text", "text": "Read drawing" },
                { "type": "image_url", "image_url": { "url": "data:image/png;base64,QUJD" } }
            ])
        );
        let ant = Anthropic::with_key(&def, Some(Secret::new("k".into())))
            .unwrap()
            .body(&req);
        assert_eq!(
            ant["messages"][0]["content"],
            json!([
                {
                    "type": "image",
                    "source": { "type": "base64", "media_type": "image/png", "data": "QUJD" }
                },
                { "type": "text", "text": "Read drawing" }
            ])
        );
    }

    #[test]
    fn user_parts_without_images_send_plain_string() {
        let def = ModelDef {
            id: "test".into(),
            name: "test".into(),
            kind: ModelKind::OpenAi,
            model_id: "gpt-4o".into(),
            endpoint: "https://example.invalid/v1".into(),
            key_env: "TEST_KEY".into(),
            price_in: 0.0,
            price_out: 0.0,
            context_tokens: 128_000,
            max_parallel: 1,
        };
        let req = Request {
            system: String::new(),
            messages: vec![Message::UserParts {
                text: "only text".into(),
                images: vec![],
            }],
            tools: vec![],
            timeout: Duration::from_secs(5),
        };
        let oa = OpenAi::with_key(&def, None).body(&req);
        assert_eq!(oa["messages"][0]["content"], json!("only text"));
        let ant = Anthropic::with_key(&def, Some(Secret::new("k".into())))
            .unwrap()
            .body(&req);
        assert_eq!(ant["messages"][0]["content"], json!("only text"));
    }
}

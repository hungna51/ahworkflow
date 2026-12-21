//! The app-wide list of models (`models.json`, G4 spec stories 1 to 3).
//!
//! Only the *name* of the environment variable that holds a key is stored,
//! never the key (spec 2). The file is read on each call, so a block that runs
//! after an edit sees the edit, and written atomically like `settings.json`.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::context::{Context, Registration};
use crate::model::Workflow;
use crate::registry::{ConfigField, FieldKind};
use crate::store::write_atomic;

/// Retry policy for HTTP model calls (Advanced settings).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetryPolicy {
    /// Default engine behavior (429 Retry-After in-call; other errors use block retry).
    #[default]
    Default,
    /// Retries transient HTTP/network failures (429, 500, 502, 503, 529) inside the call.
    Transient,
    /// Retries any non-2xx HTTP/network failure inside the call until deadline.
    AllErrors,
}

/// One selectable reasoning effort level and the API value sent to the provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReasoningLevel {
    pub level: String,
    pub api_value: String,
}

pub fn default_reasoning_levels() -> Vec<ReasoningLevel> {
    ["low", "medium", "high"]
        .into_iter()
        .map(|s| ReasoningLevel {
            level: s.to_owned(),
            api_value: s.to_owned(),
        })
        .collect()
}

fn default_true() -> bool {
    true
}

/// Extended per-model options stored in `models-options.json` next to `models.json`,
/// keeping [`ModelDef`] backward-compatible.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelOptions {
    #[serde(default)]
    pub max_output_tokens: Option<u64>,
    #[serde(default = "default_true")]
    pub input_text: bool,
    #[serde(default)]
    pub input_image: bool,
    #[serde(default)]
    pub reasoning_enabled: bool,
    #[serde(default = "default_reasoning_levels")]
    pub reasoning_levels: Vec<ReasoningLevel>,
    #[serde(default)]
    pub reasoning_level: Option<String>,
    #[serde(default)]
    pub cli_pass_model: bool,
    #[serde(default)]
    pub retry_policy: RetryPolicy,
    /// Cache prices, USD per million tokens (G12 item 27); empty is the input price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_cache_read: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_cache_write_5m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_cache_write_1h: Option<f64>,
    /// How long the provider keeps the cache, in minutes; empty is not known (plan K12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_ttl_min: Option<u64>,
    /// How a `cli` model goes on in a session (G12 item 40): its arguments, with `{session}` for
    /// the id (`["--resume", "{session}", "--fork-session"]`). Empty: no way to go on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resume_args: Vec<String>,
    /// Longest one call to this model may take, in seconds; empty is the app default (120). A `cli`
    /// model runs a whole agent loop per call, so it may need much longer. At most 3600.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_timeout_s: Option<u64>,
    /// The field of the CLI's json answer that holds the session id; empty is `session_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_field: Option<String>,
}

impl Default for ModelOptions {
    fn default() -> Self {
        Self {
            max_output_tokens: None,
            input_text: true,
            input_image: false,
            reasoning_enabled: false,
            reasoning_levels: default_reasoning_levels(),
            reasoning_level: None,
            cli_pass_model: false,
            retry_policy: RetryPolicy::Default,
            price_cache_read: None,
            price_cache_write_5m: None,
            price_cache_write_1h: None,
            cache_ttl_min: None,
            resume_args: Vec::new(),
            call_timeout_s: None,
            session_field: None,
        }
    }
}

/// The three cache prices of a model, filled in (G12 item 27).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CachePrices {
    pub read: f64,
    pub write_5m: f64,
    pub write_1h: f64,
}

impl ModelOptions {
    /// An empty price is `price_in`.
    pub fn cache_prices(&self, price_in: f64) -> CachePrices {
        CachePrices {
            read: self.price_cache_read.unwrap_or(price_in),
            write_5m: self.price_cache_write_5m.unwrap_or(price_in),
            write_1h: self.price_cache_write_1h.unwrap_or(price_in),
        }
    }
}

/// Where a model is reached (spec Q1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelKind {
    /// An OpenAI-compatible `chat/completions` endpoint (OpenAI, DeepSeek, Ollama).
    OpenAi,
    Anthropic,
    /// A command line that takes the prompt on stdin.
    Cli,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelDef {
    /// Stable key blocks store in their `model` config: `[a-z0-9._-]+`.
    pub id: String,
    /// Display name.
    pub name: String,
    pub kind: ModelKind,
    /// The provider's own model id, such as `gpt-4o`.
    pub model_id: String,
    /// Base URL; empty where the kind needs none.
    #[serde(default)]
    pub endpoint: String,
    /// Name of the environment variable holding the key; empty for none.
    #[serde(default)]
    pub key_env: String,
    /// USD per million input tokens.
    pub price_in: f64,
    /// USD per million output tokens.
    pub price_out: f64,
    pub context_tokens: u64,
    /// Most calls to this model at once.
    pub max_parallel: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum ModelsError {
    #[error("model `{0}` already exists")]
    Duplicate(String),
    #[error("model `{0}` does not exist")]
    Unknown(String),
    #[error("model `{id}`: {reason}")]
    Invalid { id: String, reason: String },
    /// A block runs with no model, or one that was removed.
    #[error("khối `{block}`: chưa chọn model")]
    NoModel { block: String },
    #[error("cannot read {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path} is not valid: {source}")]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
}

/// One change to the list, small enough to invert exactly.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelEdit {
    /// Puts `def` at `index`, so a removed model returns where it was.
    Insert {
        index: usize,
        def: ModelDef,
    },
    Remove {
        id: String,
    },
    Replace(ModelDef),
}

/// An applied edit and the edit that undoes it.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelChange {
    pub forward: ModelEdit,
    pub inverse: ModelEdit,
}

/// A block that uses a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Affected {
    /// Folder name of the workflow.
    pub workflow: String,
    pub block: String,
}

/// The model list in one `models.json`; the `ai.models` service.
#[derive(Debug, Clone)]
pub struct Models {
    path: PathBuf,
}

/// Provides the list under `ai.models`, so blocks need not know where the file is.
pub fn provide(ctx: &Context, path: &Path) -> Registration {
    ctx.provide("ai.models", Models::open(path))
}

impl Models {
    pub fn open(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the file; a missing file is an empty list.
    pub fn list(&self) -> Result<Vec<ModelDef>, ModelsError> {
        match fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|source| ModelsError::Parse {
                path: self.path.clone(),
                source,
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(source) => Err(ModelsError::Io {
                path: self.path.clone(),
                source,
            }),
        }
    }

    /// The model `id` that block `block` chose; `NoModel` when it chose none
    /// or the model is gone (never another model in its place).
    pub fn resolve(&self, block: &str, id: Option<&str>) -> Result<ModelDef, ModelsError> {
        let no_model = || ModelsError::NoModel {
            block: block.to_owned(),
        };
        let id = id.filter(|s| !s.is_empty()).ok_or_else(no_model)?;
        self.list()?
            .into_iter()
            .find(|m| m.id == id)
            .ok_or_else(no_model)
    }

    /// Checks and applies `edit`, writes the file, returns the change. On
    /// error the file is as it was.
    pub fn apply(&self, edit: ModelEdit) -> Result<ModelChange, ModelsError> {
        let mut list = self.list()?;
        let inverse = match &edit {
            ModelEdit::Insert { index, def } => {
                check(def)?;
                if list.iter().any(|m| m.id == def.id) {
                    return Err(ModelsError::Duplicate(def.id.clone()));
                }
                list.insert((*index).min(list.len()), def.clone());
                ModelEdit::Remove { id: def.id.clone() }
            }
            ModelEdit::Remove { id } => {
                let index = position(&list, id)?;
                let def = list.remove(index);
                ModelEdit::Insert { index, def }
            }
            ModelEdit::Replace(def) => {
                check(def)?;
                let index = position(&list, &def.id)?;
                ModelEdit::Replace(std::mem::replace(&mut list[index], def.clone()))
            }
        };
        self.save(&list)?;
        Ok(ModelChange {
            forward: edit,
            inverse,
        })
    }

    fn save(&self, list: &[ModelDef]) -> Result<(), ModelsError> {
        let io = |source| ModelsError::Io {
            path: self.path.clone(),
            source,
        };
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(io)?;
        }
        let bytes = serde_json::to_vec_pretty(list).map_err(|e| io(e.into()))?;
        write_atomic(&self.path, &bytes).map_err(io)
    }

    pub fn options_path(&self) -> PathBuf {
        self.path.with_file_name("models-options.json")
    }

    /// Reads `models-options.json`; missing or unreadable file falls back to empty defaults.
    pub fn load_options(&self) -> BTreeMap<String, ModelOptions> {
        let p = self.options_path();
        fs::read(&p)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Writes `models-options.json` atomically next to `models.json`.
    pub fn save_options(&self, map: &BTreeMap<String, ModelOptions>) -> Result<(), ModelsError> {
        let p = self.options_path();
        let io = |source| ModelsError::Io {
            path: p.clone(),
            source,
        };
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir).map_err(io)?;
        }
        let bytes = serde_json::to_vec_pretty(map).map_err(|e| io(e.into()))?;
        write_atomic(&p, &bytes).map_err(io)
    }
}

fn position(list: &[ModelDef], id: &str) -> Result<usize, ModelsError> {
    list.iter()
        .position(|m| m.id == id)
        .ok_or_else(|| ModelsError::Unknown(id.to_owned()))
}

fn check(def: &ModelDef) -> Result<(), ModelsError> {
    let bad = |reason: &str| ModelsError::Invalid {
        id: def.id.clone(),
        reason: reason.to_owned(),
    };
    let id_ok = !def.id.is_empty()
        && (def.id.chars())
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c));
    if !id_ok {
        return Err(bad("id must be 1 or more of a-z 0-9 . _ -"));
    }
    if def.name.trim().is_empty() {
        return Err(bad("name is empty"));
    }
    for (price, what) in [(def.price_in, "price_in"), (def.price_out, "price_out")] {
        if !price.is_finite() || price < 0.0 {
            return Err(bad(&format!("{what} must be 0 or more")));
        }
    }
    if def.context_tokens == 0 || def.max_parallel == 0 {
        return Err(bad("context_tokens and max_parallel must be at least 1"));
    }
    Ok(())
}

/// The `ai` blocks of the workflows in `dirs` whose `model` is `id`.
/// `shortcut:` a workflow that cannot be read is skipped, not an error, so a
/// broken folder never blocks removing a model; list its blocks by hand then.
pub fn blocks_using(id: &str, dirs: &[&Path]) -> Vec<Affected> {
    let mut hit = Vec::new();
    for dir in dirs {
        let Ok(wf) = Workflow::load(dir) else {
            continue;
        };
        let workflow = dir
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        for b in wf.blocks.iter().filter(|b| b.kind == "ai") {
            if b.config.get("model").and_then(|m| m.as_str()) == Some(id) {
                hit.push(Affected {
                    workflow: workflow.clone(),
                    block: b.id.clone(),
                });
            }
        }
    }
    hit
}

/// A new model's starting values, as the Add form shows them.
pub fn blank() -> ModelDef {
    ModelDef {
        id: String::new(),
        name: String::new(),
        kind: ModelKind::OpenAi,
        model_id: String::new(),
        endpoint: String::new(),
        key_env: String::new(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 128_000,
        max_parallel: 4,
    }
}

/// The model as the json a config form edits.
pub fn to_value(def: &ModelDef) -> serde_json::Value {
    serde_json::to_value(def).unwrap_or_default()
}

/// A model from a form's json; the error says which part does not fit.
pub fn from_value(value: &serde_json::Value) -> Result<ModelDef, String> {
    serde_json::from_value(value.clone()).map_err(|e| e.to_string())
}

/// What a model's form asks for, one `ConfigField` per key, in form order.
/// `null` as default marks a required field (as in block config).
pub fn fields() -> Vec<ConfigField> {
    use serde_json::json;
    let f = |key: &str, label: &str, help: &str, kind: FieldKind, default: serde_json::Value| {
        ConfigField {
            key: key.to_owned(),
            label: label.to_owned(),
            help: help.to_owned(),
            kind,
            required: default.is_null(),
            default,
        }
    };
    let kinds = ["openai", "anthropic", "cli"].map(String::from).to_vec();
    vec![
        f(
            "id",
            "Mã model",
            "Khối lưu mã này; chỉ gồm a-z, 0-9, dấu chấm, gạch dưới và gạch nối",
            FieldKind::Text,
            json!(null),
        ),
        f(
            "name",
            "Tên hiển thị",
            "Tên hiện trong danh sách và trên khối",
            FieldKind::Text,
            json!(null),
        ),
        f(
            "kind",
            "Loại nguồn",
            "openai: dịch vụ tương thích OpenAI (gồm DeepSeek, Ollama); anthropic; cli: một dòng lệnh nhận prompt qua stdin",
            FieldKind::Choice(kinds),
            json!("openai"),
        ),
        f(
            "model_id",
            "Model id",
            "Tên model theo nhà cung cấp, ví dụ gpt-4o",
            FieldKind::Text,
            json!(null),
        ),
        f(
            "endpoint",
            "Địa chỉ (endpoint)",
            "Địa chỉ gốc, app tự nối /chat/completions (openai) hoặc /v1/messages (anthropic), ví dụ https://api.openai.com/v1; với loại cli là dòng lệnh",
            FieldKind::Text,
            json!(""),
        ),
        f(
            "key_env",
            "Biến môi trường chứa khóa",
            "Chỉ ghi TÊN biến; khóa không bao giờ được lưu hay hiện ra",
            FieldKind::Text,
            json!(""),
        ),
        f(
            "price_in",
            "Giá nhập (USD / 1 triệu token)",
            "Dùng để tính chi phí",
            FieldKind::Number,
            json!(0.0),
        ),
        f(
            "price_out",
            "Giá xuất (USD / 1 triệu token)",
            "Dùng để tính chi phí",
            FieldKind::Number,
            json!(0.0),
        ),
        f(
            "context_tokens",
            "Cửa sổ ngữ cảnh (token)",
            "Vượt 95% thì khối báo lỗi thay vì gọi tiếp",
            FieldKind::Number,
            json!(128_000),
        ),
        f(
            "max_parallel",
            "Số cuộc gọi song song tối đa",
            "Giới hạn số cuộc gọi cùng lúc tới model này",
            FieldKind::Number,
            json!(4),
        ),
    ]
}

/// The outcome of "Thử kết nối" (spec 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectResult {
    Connected,
    /// The provider refused or could not be reached; the reason never holds the key.
    Failed(String),
    /// The environment variable that should hold the key is not set (its name).
    MissingEnv(String),
}

/// Sends a short request to the model; the `ai.ping` service, provided by
/// [`crate::ai::provide_ping`].
pub type Ping = Arc<dyn Fn(&ModelDef) -> Result<(), String> + Send + Sync>;

/// [`test_connection_store`] with the real environment and the `secrets` and `ai.ping`
/// services.
pub fn test_connection(ctx: &Context, def: &ModelDef) -> ConnectResult {
    let ping = ctx.service::<Ping>("ai.ping");
    let store = crate::secrets::store(ctx);
    test_connection_store(
        def,
        |name| std::env::var(name).ok(),
        store.as_deref(),
        ping.as_deref(),
    )
}

/// [`test_connection_store`] with no key store: the key is the variable only (G4).
pub fn test_connection_with(
    def: &ModelDef,
    env: impl Fn(&str) -> Option<String>,
    ping: Option<&Ping>,
) -> ConnectResult {
    test_connection_store(def, env, None, ping)
}

/// Finds the key first (nothing is sent without it): the variable, else `store`; then
/// pings.
pub fn test_connection_store(
    def: &ModelDef,
    env: impl Fn(&str) -> Option<String>,
    store: Option<&dyn crate::secrets::SecretStore>,
    ping: Option<&Ping>,
) -> ConnectResult {
    use crate::ai::provider::ProviderError;
    let key = match crate::secrets::resolve_key(def, env, store) {
        Ok(key) => key,
        Err(ProviderError::MissingKey(var)) => return ConnectResult::MissingEnv(var),
        Err(e) => return ConnectResult::Failed(e.to_string()),
    };
    let Some(ping) = ping else {
        return ConnectResult::Failed("chưa có nguồn cho loại model này".to_owned());
    };
    match ping(def) {
        Ok(()) => ConnectResult::Connected,
        // Whatever the provider says, the key never leaves this function.
        Err(e) => ConnectResult::Failed(crate::ai::provider::redact(
            &e,
            key.as_ref().map(|k| k.expose()).unwrap_or_default(),
        )),
    }
}

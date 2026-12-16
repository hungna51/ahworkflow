//! The Settings page "Model và API": provider catalog, shared provider API key,
//! model list (fetchable from provider or added from suggestions / custom id),
//! per-model options (context window, max output tokens, input types, reasoning levels),
//! collapsible advanced settings (Base URL, retry policy), and Cancel / Apply actions.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ahw_core::actions::Actor;
use ahw_core::ai::models::{
    Affected, ConnectResult, ModelChange, ModelDef, ModelKind, ModelOptions, Models, Ping,
    ReasoningLevel, RetryPolicy, blocks_using, from_value, test_connection_store, to_value,
};
use ahw_core::ai::provider::{LocalCliInfo, cli_command_for, fetch_models, scan_local_clis};
use ahw_core::catalog;
use ahw_core::command::{
    KeySource, KeyStatus, add_model_as, delete_key_as, key_status, remove_model_and_key_as,
    remove_model_as, reveal_key_as, set_key_as, update_model_as,
};
use ahw_core::context::Context;
use ahw_core::secrets::{self, Secret, SecretStore};
use dioxus::prelude::*;
use serde_json::Value;

use crate::strings::t;

type Env = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
type Fetcher =
    Arc<dyn Fn(ModelKind, &str, Option<&str>) -> Result<Vec<String>, String> + Send + Sync>;
type CliScanner = Arc<dyn Fn() -> Vec<LocalCliInfo> + Send + Sync>;

/// How long "Hiện" shows a key before it is covered again.
pub const REVEAL: Duration = Duration::from_secs(5);
const FETCH_TIMEOUT: Duration = Duration::from_secs(15);
const REASONING_LEVELS: [&str; 5] = ["minimal", "low", "medium", "high", "xhigh"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CatalogModel {
    pub model_id: &'static str,
    pub display_name: &'static str,
    pub price_in: f64,
    pub price_out: f64,
    pub context_tokens: u64,
    pub max_output_tokens: u64,
    pub input_image: bool,
    pub reasoning_enabled: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ProviderPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: ModelKind,
    pub default_endpoint: &'static str,
    pub default_key_env: &'static str,
    pub catalog: &'static [CatalogModel],
}

pub const PROVIDERS: &[ProviderPreset] = &[
    ProviderPreset {
        id: "openai",
        label: "OpenAI",
        kind: ModelKind::OpenAi,
        default_endpoint: "https://api.openai.com/v1",
        default_key_env: "OPENAI_API_KEY",
        catalog: &[
            CatalogModel {
                model_id: "gpt-4o",
                display_name: "GPT-4o",
                price_in: 2.5,
                price_out: 10.0,
                context_tokens: 128_000,
                max_output_tokens: 16_384,
                input_image: true,
                reasoning_enabled: false,
            },
            CatalogModel {
                model_id: "gpt-4o-mini",
                display_name: "GPT-4o mini",
                price_in: 0.15,
                price_out: 0.6,
                context_tokens: 128_000,
                max_output_tokens: 16_384,
                input_image: true,
                reasoning_enabled: false,
            },
            CatalogModel {
                model_id: "gpt-4.1",
                display_name: "GPT-4.1",
                price_in: 2.0,
                price_out: 8.0,
                context_tokens: 1_000_000,
                max_output_tokens: 32_768,
                input_image: true,
                reasoning_enabled: false,
            },
            CatalogModel {
                model_id: "gpt-4.1-mini",
                display_name: "GPT-4.1 mini",
                price_in: 0.4,
                price_out: 1.6,
                context_tokens: 1_000_000,
                max_output_tokens: 32_768,
                input_image: true,
                reasoning_enabled: false,
            },
            CatalogModel {
                model_id: "o3-mini",
                display_name: "o3-mini",
                price_in: 1.1,
                price_out: 4.4,
                context_tokens: 200_000,
                max_output_tokens: 100_000,
                input_image: false,
                reasoning_enabled: true,
            },
        ],
    },
    ProviderPreset {
        id: "anthropic",
        label: "Anthropic (Claude)",
        kind: ModelKind::Anthropic,
        default_endpoint: "https://api.anthropic.com",
        default_key_env: "ANTHROPIC_API_KEY",
        catalog: &[
            CatalogModel {
                model_id: "claude-sonnet-4-20250514",
                display_name: "Claude Sonnet 4",
                price_in: 3.0,
                price_out: 15.0,
                context_tokens: 200_000,
                max_output_tokens: 16_384,
                input_image: true,
                reasoning_enabled: true,
            },
            CatalogModel {
                model_id: "claude-opus-4-20250514",
                display_name: "Claude Opus 4",
                price_in: 15.0,
                price_out: 75.0,
                context_tokens: 200_000,
                max_output_tokens: 32_000,
                input_image: true,
                reasoning_enabled: true,
            },
            CatalogModel {
                model_id: "claude-3-5-haiku-20241022",
                display_name: "Claude 3.5 Haiku",
                price_in: 0.8,
                price_out: 4.0,
                context_tokens: 200_000,
                max_output_tokens: 8_192,
                input_image: true,
                reasoning_enabled: false,
            },
        ],
    },
    ProviderPreset {
        id: "deepseek",
        label: "DeepSeek",
        kind: ModelKind::OpenAi,
        default_endpoint: "https://api.deepseek.com/v1",
        default_key_env: "DEEPSEEK_API_KEY",
        catalog: &[
            CatalogModel {
                model_id: "deepseek-chat",
                display_name: "DeepSeek Chat",
                price_in: 0.27,
                price_out: 1.1,
                context_tokens: 64_000,
                max_output_tokens: 8_192,
                input_image: false,
                reasoning_enabled: false,
            },
            CatalogModel {
                model_id: "deepseek-reasoner",
                display_name: "DeepSeek Reasoner",
                price_in: 0.55,
                price_out: 2.19,
                context_tokens: 64_000,
                max_output_tokens: 8_192,
                input_image: false,
                reasoning_enabled: true,
            },
        ],
    },
    ProviderPreset {
        id: "gemini",
        label: "Google Gemini (OpenAI API)",
        kind: ModelKind::OpenAi,
        default_endpoint: "https://generativelanguage.googleapis.com/v1beta/openai",
        default_key_env: "GEMINI_API_KEY",
        catalog: &[
            CatalogModel {
                model_id: "gemini-2.5-pro",
                display_name: "Gemini 2.5 Pro",
                price_in: 1.25,
                price_out: 10.0,
                context_tokens: 1_000_000,
                max_output_tokens: 65_536,
                input_image: true,
                reasoning_enabled: true,
            },
            CatalogModel {
                model_id: "gemini-2.5-flash",
                display_name: "Gemini 2.5 Flash",
                price_in: 0.15,
                price_out: 0.6,
                context_tokens: 1_000_000,
                max_output_tokens: 65_536,
                input_image: true,
                reasoning_enabled: true,
            },
        ],
    },
    ProviderPreset {
        id: "kimi",
        label: "Kimi (Moonshot)",
        kind: ModelKind::OpenAi,
        default_endpoint: "https://api.moonshot.ai/v1",
        default_key_env: "MOONSHOT_API_KEY",
        catalog: &[
            CatalogModel {
                model_id: "kimi-k2-0711-preview",
                display_name: "Kimi K2",
                price_in: 0.6,
                price_out: 2.5,
                context_tokens: 128_000,
                max_output_tokens: 16_384,
                input_image: false,
                reasoning_enabled: false,
            },
            CatalogModel {
                model_id: "moonshot-v1-8k",
                display_name: "Moonshot v1 8K",
                price_in: 0.2,
                price_out: 0.8,
                context_tokens: 8_192,
                max_output_tokens: 4_096,
                input_image: false,
                reasoning_enabled: false,
            },
        ],
    },
    ProviderPreset {
        id: "openrouter",
        label: "OpenRouter",
        kind: ModelKind::OpenAi,
        default_endpoint: "https://openrouter.ai/api/v1",
        default_key_env: "OPENROUTER_API_KEY",
        catalog: &[
            CatalogModel {
                model_id: "openai/gpt-4o",
                display_name: "GPT-4o (OpenRouter)",
                price_in: 2.5,
                price_out: 10.0,
                context_tokens: 128_000,
                max_output_tokens: 16_384,
                input_image: true,
                reasoning_enabled: false,
            },
            CatalogModel {
                model_id: "anthropic/claude-sonnet-4",
                display_name: "Claude Sonnet 4 (OpenRouter)",
                price_in: 3.0,
                price_out: 15.0,
                context_tokens: 200_000,
                max_output_tokens: 16_384,
                input_image: true,
                reasoning_enabled: true,
            },
        ],
    },
    ProviderPreset {
        id: "ollama",
        label: "Ollama (cục bộ)",
        kind: ModelKind::OpenAi,
        default_endpoint: "http://localhost:11434/v1",
        default_key_env: "",
        catalog: &[
            CatalogModel {
                model_id: "llama3.2",
                display_name: "Llama 3.2",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 128_000,
                max_output_tokens: 8_192,
                input_image: false,
                reasoning_enabled: false,
            },
            CatalogModel {
                model_id: "qwen2.5-coder",
                display_name: "Qwen 2.5 Coder",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 32_768,
                max_output_tokens: 8_192,
                input_image: false,
                reasoning_enabled: false,
            },
        ],
    },
    ProviderPreset {
        id: "claude-cli",
        label: "Claude Code (CLI)",
        kind: ModelKind::Cli,
        default_endpoint: "claude -p --output-format json",
        default_key_env: "",
        catalog: &[
            CatalogModel {
                model_id: "default",
                display_name: "Claude Code CLI (mặc định)",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 200_000,
                max_output_tokens: 16_384,
                input_image: true,
                reasoning_enabled: false,
            },
            CatalogModel {
                model_id: "sonnet",
                display_name: "Claude Sonnet (CLI)",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 200_000,
                max_output_tokens: 16_384,
                input_image: true,
                reasoning_enabled: true,
            },
            CatalogModel {
                model_id: "opus",
                display_name: "Claude Opus (CLI)",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 200_000,
                max_output_tokens: 32_000,
                input_image: true,
                reasoning_enabled: true,
            },
            CatalogModel {
                model_id: "haiku",
                display_name: "Claude Haiku (CLI)",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 200_000,
                max_output_tokens: 8_192,
                input_image: true,
                reasoning_enabled: false,
            },
        ],
    },
    ProviderPreset {
        id: "codex-cli",
        label: "Codex (CLI)",
        kind: ModelKind::Cli,
        default_endpoint: "codex exec --skip-git-repo-check --ephemeral --json -",
        default_key_env: "",
        catalog: &[
            CatalogModel {
                model_id: "default",
                display_name: "Codex CLI (mặc định)",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 200_000,
                max_output_tokens: 32_768,
                input_image: true,
                reasoning_enabled: true,
            },
            CatalogModel {
                model_id: "gpt-5.4",
                display_name: "GPT-5.4 (Codex CLI)",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 272_000,
                max_output_tokens: 32_768,
                input_image: true,
                reasoning_enabled: true,
            },
            CatalogModel {
                model_id: "o3",
                display_name: "o3 (Codex CLI)",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 200_000,
                max_output_tokens: 100_000,
                input_image: false,
                reasoning_enabled: true,
            },
        ],
    },
    ProviderPreset {
        id: "agy-cli",
        label: "Antigravity (CLI)",
        kind: ModelKind::Cli,
        default_endpoint: "agy -p --output-format json",
        default_key_env: "",
        catalog: &[
            CatalogModel {
                model_id: "gemini-4-hydrogen-high",
                display_name: "Gemini 4 Hydrogen (High)",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 1_000_000,
                max_output_tokens: 65_536,
                input_image: true,
                reasoning_enabled: true,
            },
            CatalogModel {
                model_id: "gemini-4-neon-high",
                display_name: "Gemini 4 Neon (High)",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 1_000_000,
                max_output_tokens: 65_536,
                input_image: true,
                reasoning_enabled: true,
            },
            CatalogModel {
                model_id: "claude-sonnet-5-5-high",
                display_name: "Claude Sonnet 5.5 (High)",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 200_000,
                max_output_tokens: 32_000,
                input_image: true,
                reasoning_enabled: true,
            },
            CatalogModel {
                model_id: "claude-opus-5-5-high",
                display_name: "Claude Opus 5.5 (High)",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 200_000,
                max_output_tokens: 32_000,
                input_image: true,
                reasoning_enabled: true,
            },
        ],
    },
    ProviderPreset {
        id: "custom-openai",
        label: "Tùy chỉnh (OpenAI-compatible)",
        kind: ModelKind::OpenAi,
        default_endpoint: "",
        default_key_env: "",
        catalog: &[],
    },
    ProviderPreset {
        id: "custom-anthropic",
        label: "Tùy chỉnh (Anthropic)",
        kind: ModelKind::Anthropic,
        default_endpoint: "",
        default_key_env: "",
        catalog: &[],
    },
    ProviderPreset {
        id: "custom-cli",
        label: "Tùy chỉnh (CLI)",
        kind: ModelKind::Cli,
        default_endpoint: "",
        default_key_env: "",
        catalog: &[],
    },
];

pub fn preset(id: &str) -> &'static ProviderPreset {
    PROVIDERS
        .iter()
        .find(|p| p.id == id)
        .unwrap_or(&PROVIDERS[0])
}

fn cli_program_stem(endpoint: &str) -> String {
    let trimmed = endpoint.trim();
    let head = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else {
        trimmed.split_whitespace().next().unwrap_or("")
    };
    std::path::Path::new(head)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(head)
        .to_ascii_lowercase()
}

fn cli_supports_fetch(endpoint: &str) -> bool {
    cli_program_stem(endpoint) == "agy"
}

/// Groups custom models only when they share a non-empty endpoint, kind, and key env var.
fn same_custom_group(m: &ModelDef, kind: ModelKind, ep: &str, key_env: &str) -> bool {
    let ep = ep.trim();
    !ep.is_empty()
        && m.kind == kind
        && m.endpoint.trim() == ep
        && m.key_env.trim() == key_env.trim()
}

/// Maps an existing `ModelDef` to its matching provider preset id.
pub fn provider_of(def: &ModelDef) -> &'static str {
    let ep = def.endpoint.trim().to_ascii_lowercase();
    if ep.contains("api.openai.com") {
        return "openai";
    }
    if ep.contains("api.anthropic.com") {
        return "anthropic";
    }
    if ep.contains("api.deepseek.com") {
        return "deepseek";
    }
    if ep.contains("generativelanguage.googleapis.com") {
        return "gemini";
    }
    if ep.contains("moonshot.ai") || ep.contains("moonshot.cn") {
        return "kimi";
    }
    if ep.contains("openrouter.ai") {
        return "openrouter";
    }
    if ep.contains("11434") {
        return "ollama";
    }
    if def.kind == ModelKind::Cli {
        match cli_program_stem(&def.endpoint).as_str() {
            "claude" => return "claude-cli",
            "codex" => return "codex-cli",
            "agy" => return "agy-cli",
            _ => {}
        }
    }
    if ep.is_empty() {
        match def.key_env.trim() {
            "OPENAI_API_KEY" => return "openai",
            "ANTHROPIC_API_KEY" => return "anthropic",
            "DEEPSEEK_API_KEY" => return "deepseek",
            "GEMINI_API_KEY" => return "gemini",
            "MOONSHOT_API_KEY" => return "kimi",
            "OPENROUTER_API_KEY" => return "openrouter",
            _ => {}
        }
    }
    match def.kind {
        ModelKind::OpenAi => "custom-openai",
        ModelKind::Anthropic => "custom-anthropic",
        ModelKind::Cli => "custom-cli",
    }
}

/// Normalizes a provider's model id (e.g. `openai/gpt-4o`) into a unique `ModelDef::id`.
pub fn unique_model_id(raw: &str, existing: &[ModelDef]) -> String {
    let mut slug: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-');
    let base = if slug.is_empty() { "model" } else { slug };
    if !existing.iter().any(|m| m.id == base) {
        return base.to_owned();
    }
    for n in 2.. {
        let candidate = format!("{base}-{n}");
        if !existing.iter().any(|m| m.id == candidate) {
            return candidate;
        }
    }
    unreachable!()
}

/// Formats token count cleanly like `1M`, `128K`, or `8192`.
pub fn format_tokens(n: u64) -> String {
    if n >= 1_000_000 && n.is_multiple_of(1_000_000) {
        format!("{}M", n / 1_000_000)
    } else if n >= 1_000 && n.is_multiple_of(1_000) {
        format!("{}K", n / 1_000)
    } else {
        n.to_string()
    }
}

/// Parses `1M`, `1.5M`, `128K`, `128k`, or plain integers like `128000` (commas/spaces ignored).
pub fn parse_tokens(text: &str) -> Option<u64> {
    let clean: String = text
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect();
    if clean.is_empty() {
        return None;
    }
    let upper = clean.to_ascii_uppercase();
    let (num, mult) = if let Some(s) = upper.strip_suffix('M') {
        (s, 1_000_000.0)
    } else if let Some(s) = upper.strip_suffix('K') {
        (s, 1_000.0)
    } else {
        (upper.as_str(), 1.0)
    };
    let val = num.parse::<f64>().ok()?;
    if !val.is_finite() || val < 1.0 {
        return None;
    }
    let total = (val * mult).round();
    (total >= 1.0 && total <= u64::MAX as f64).then_some(total as u64)
}

/// Asked before a used model is removed.
#[derive(Clone, PartialEq, Debug)]
pub struct Confirm {
    pub id: String,
    pub name: String,
    pub affected: Vec<Affected>,
    /// A key is saved for it, and goes with the model.
    pub has_key: bool,
}

/// What the page shows.
#[derive(Clone, PartialEq, Debug)]
pub struct ModelsView {
    /// Working list of models (includes unsaved additions/edits until Apply or Cancel).
    pub models: Vec<ModelDef>,
    /// Snapshot of `models.json` on disk.
    pub saved_models: Vec<ModelDef>,
    /// Working extended options per model id.
    pub options: BTreeMap<String, ModelOptions>,
    /// Snapshot of `models-options.json` on disk.
    pub saved_options: BTreeMap<String, ModelOptions>,
    /// Currently selected provider preset id.
    pub provider: String,
    /// Provider-level connection settings (also editable in Advanced settings).
    pub kind: ModelKind,
    pub endpoint: String,
    pub key_env: String,
    pub default_context: u64,
    pub default_parallel: u32,
    pub retry_policy: RetryPolicy,
    pub env_present: bool,
    pub has_pending_key: bool,
    /// Incremented to reset the password input box on Apply, Cancel, or provider switch.
    pub key_epoch: u64,
    pub show_key_tip: bool,
    pub show_reasoning_tip: bool,
    pub models_open: bool,
    pub add_open: bool,
    pub advanced_open: bool,
    pub fetched_models: Vec<String>,
    pub fetching: bool,
    /// Local AI CLIs scanned on the machine (`claude`, `codex`, `agy`).
    pub local_clis: Vec<LocalCliInfo>,
    /// The model whose inline detail panel is expanded.
    pub editing: Option<String>,
    pub confirm: Option<Confirm>,
    /// Last result of "Thử kết nối", by model id.
    pub results: Vec<(String, ConnectResult)>,
    /// The model being tested now.
    pub testing: Option<String>,
    pub error: Option<String>,
    pub notice: Option<String>,
    /// Where each saved model's key comes from, by model id.
    pub keys: Vec<(String, Result<KeyStatus, String>)>,
    /// Asked before a stored key is revealed (`Hiện`) or deleted (`Xóa khóa`).
    pub ask_reveal: Option<String>,
    pub ask_delete_key: Option<String>,
    /// The key on screen: a `Secret` prints as `***` even in `{:?}`.
    pub revealed: Option<(String, Secret)>,
}

impl Default for ModelsView {
    fn default() -> Self {
        let p = &PROVIDERS[0];
        Self {
            models: Vec::new(),
            saved_models: Vec::new(),
            options: BTreeMap::new(),
            saved_options: BTreeMap::new(),
            provider: p.id.to_owned(),
            kind: p.kind,
            endpoint: p.default_endpoint.to_owned(),
            key_env: p.default_key_env.to_owned(),
            default_context: 128_000,
            default_parallel: 4,
            retry_policy: RetryPolicy::Default,
            env_present: false,
            has_pending_key: false,
            key_epoch: 0,
            show_key_tip: false,
            show_reasoning_tip: false,
            models_open: true,
            add_open: false,
            advanced_open: false,
            fetched_models: Vec::new(),
            fetching: false,
            local_clis: default_cli_slots(),
            editing: None,
            confirm: None,
            results: Vec::new(),
            testing: None,
            error: None,
            notice: None,
            keys: Vec::new(),
            ask_reveal: None,
            ask_delete_key: None,
            revealed: None,
        }
    }
}

fn default_cli_slots() -> Vec<LocalCliInfo> {
    [
        ("claude-cli", "claude"),
        ("codex-cli", "codex"),
        ("agy-cli", "agy"),
    ]
    .into_iter()
    .map(|(provider_id, command)| LocalCliInfo {
        provider_id,
        command,
        path: None,
        on_path: false,
    })
    .collect()
}

impl ModelsView {
    pub fn dirty(&self) -> bool {
        self.models != self.saved_models
            || self.options != self.saved_options
            || self.has_pending_key
    }

    pub fn provider_models(&self) -> Vec<&ModelDef> {
        self.models
            .iter()
            .filter(|m| provider_of(m) == self.provider)
            .collect()
    }

    /// First saved model id in the current provider that has a stored key.
    /// A `custom-*` provider holds unrelated servers, so only models of the same group
    /// (kind, endpoint, key env as shown now) count: never another model's key.
    pub fn first_stored_key_model(&self) -> Option<String> {
        let custom = self.provider.starts_with("custom-");
        self.provider_models()
            .into_iter()
            .filter(|m| !custom || same_custom_group(m, self.kind, &self.endpoint, &self.key_env))
            .find(|m| {
                self.keys
                    .iter()
                    .find(|(id, _)| id == &m.id)
                    .is_some_and(|(_, s)| s.as_ref().is_ok_and(|k| k.stored))
            })
            .map(|m| m.id.clone())
    }

    pub fn options_of(&self, id: &str) -> ModelOptions {
        self.options.get(id).cloned().unwrap_or_default()
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum ModelAction {
    SelectProvider(String),
    ScanLocalClis,
    UseLocalCli(String),
    ToggleKeyTip,
    ToggleReasoningTip,
    SetProviderKey(Secret),
    SetKind(ModelKind),
    SetEndpoint(String),
    SetKeyEnv(String),
    SetDefaultContext(u64),
    SetDefaultParallel(u32),
    SetRetryPolicy(RetryPolicy),
    ToggleModels,
    ToggleAdd,
    ToggleAdvanced,
    FetchModels,
    AddCatalogModel(CatalogModel),
    AddCustomModel(String),
    Edit(String),
    Update(Value),
    SetModelOptions(String, ModelOptions),
    Test(String),
    AskRemove(String),
    ConfirmRemove,
    CancelRemove,
    AskReveal(String),
    ConfirmReveal,
    CancelReveal,
    HideKey,
    AskDeleteKey(String),
    ConfirmDeleteKey,
    CancelDeleteKey,
    Cancel,
    Apply,
}

/// Everything a test connection needs, so it can run off the UI thread.
pub struct TestJob {
    pub id: String,
    def: ModelDef,
    ctx: Context,
    env: Env,
}

impl TestJob {
    pub fn run(&self) -> ConnectResult {
        let ping = self.ctx.service::<Ping>("ai.ping");
        let store = ahw_core::secrets::store(&self.ctx);
        test_connection_store(
            &self.def,
            |n| (self.env)(n),
            store.as_deref(),
            ping.as_deref(),
        )
    }
}

/// Everything `Fetch available models` needs, so it can run off the UI thread.
pub struct FetchJob {
    kind: ModelKind,
    endpoint: String,
    key: Option<Secret>,
    fetcher: Fetcher,
}

impl FetchJob {
    pub fn run(&self) -> Result<Vec<String>, String> {
        let key = self.key.as_ref().map(|k| k.expose());
        (self.fetcher)(self.kind, &self.endpoint, key)
    }
}

/// The model list of one data folder plus draft/apply state for the UI.
pub struct ModelsController {
    models: Models,
    /// Folder of the workflows, searched for blocks that use a model.
    root: PathBuf,
    ctx: Context,
    env: Env,
    fetcher: Fetcher,
    scanner: CliScanner,
    pending_key: Option<Secret>,
    undo: Vec<ModelChange>,
    /// When the shown key was revealed.
    revealed_at: Option<Instant>,
    pub view: ModelsView,
}

impl ModelsController {
    pub fn new(models: Models, root: PathBuf, ctx: Context) -> Self {
        let env: Env = Arc::new(|name| std::env::var(name).ok());
        let fetcher: Fetcher = Arc::new(|kind, endpoint, key| {
            fetch_models(kind, endpoint, key, FETCH_TIMEOUT).map_err(|e| e.to_string())
        });
        let scanner: CliScanner = Arc::new(scan_local_clis);
        let mut c = Self {
            models,
            root,
            ctx,
            env,
            fetcher,
            scanner,
            pending_key: None,
            undo: Vec::new(),
            revealed_at: None,
            view: ModelsView::default(),
        };
        c.refresh();
        if let Some(first) = c.view.saved_models.first() {
            let p = provider_of(first).to_owned();
            c.select_provider(&p);
        } else {
            c.sync_env_status();
        }
        c
    }

    /// Reads the environment through `env` instead of the process's (tests).
    #[cfg(test)]
    pub fn with_env(
        mut self,
        env: impl Fn(&str) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.env = Arc::new(env);
        self.refresh();
        self.sync_env_status();
        self
    }

    /// Replaces the HTTP model fetcher (tests).
    #[cfg(test)]
    pub fn with_fetcher(
        mut self,
        fetcher: impl Fn(ModelKind, &str, Option<&str>) -> Result<Vec<String>, String>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.fetcher = Arc::new(fetcher);
        self
    }

    /// Replaces the local CLI scanner (tests).
    #[cfg(test)]
    pub fn with_cli_scanner(
        mut self,
        scanner: impl Fn() -> Vec<LocalCliInfo> + Send + Sync + 'static,
    ) -> Self {
        self.scanner = Arc::new(scanner);
        self.scan_clis();
        self
    }

    #[cfg(test)]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Re-reads `models.json` and `models-options.json`, plus where each key comes from.
    pub fn refresh(&mut self) {
        let keep_draft = self.view.models != self.view.saved_models;
        let keep_opts = self.view.options != self.view.saved_options;
        match self.models.list() {
            Ok(list) => {
                self.view.saved_models = list.clone();
                if !keep_draft {
                    self.view.models = list;
                }
            }
            Err(e) => self.view.error = Some(format!("{}: {e}", t("models.save_error"))),
        }
        let opts = self.models.load_options();
        self.view.saved_options = opts.clone();
        if !keep_opts {
            self.view.options = opts;
        }
        let store = secrets::store(&self.ctx);
        self.view.keys = (self.view.saved_models.iter())
            .map(|m| {
                let status = match &store {
                    Some(s) => {
                        key_status(m, |n| (self.env)(n), s.as_ref()).map_err(|e| e.to_string())
                    }
                    None => Err(t("models.no_store").to_owned()),
                };
                (m.id.clone(), status)
            })
            .collect();
        self.sync_env_status();
    }

    /// Replaces the scanned local AI CLI list after an off-thread scan finishes.
    pub fn finish_cli_scan(&mut self, clis: Vec<LocalCliInfo>) {
        self.view.local_clis = clis;
    }

    fn scan_clis(&mut self) {
        self.view.local_clis = (self.scanner)();
    }

    fn resolved_cli_endpoint(&self, p: &ProviderPreset) -> String {
        if let Some(info) = self.view.local_clis.iter().find(|c| c.provider_id == p.id) {
            return cli_command_for(p.default_endpoint, info.path.as_deref(), info.on_path);
        }
        p.default_endpoint.to_owned()
    }

    fn sync_env_status(&mut self) {
        let var = self.view.key_env.trim();
        self.view.env_present = !var.is_empty() && (self.env)(var).is_some_and(|v| !v.is_empty());
    }

    fn select_provider(&mut self, id: &str) {
        let p = preset(id);
        self.view.provider = p.id.to_owned();
        self.view.fetched_models.clear();
        self.view.add_open = false;
        self.view.editing = None;
        self.view.notice = None;
        self.view.error = None;
        self.clear_pending_key();

        if let Some(existing) = self
            .view
            .models
            .iter()
            .find(|m| provider_of(m) == p.id)
            .cloned()
        {
            self.view.kind = existing.kind;
            self.view.endpoint = existing.endpoint;
            self.view.key_env = existing.key_env;
            self.view.default_context = existing.context_tokens;
            self.view.default_parallel = existing.max_parallel;
            self.view.retry_policy = self.view.options_of(&existing.id).retry_policy;
        } else {
            self.view.kind = p.kind;
            self.view.endpoint = if p.kind == ModelKind::Cli {
                self.resolved_cli_endpoint(p)
            } else {
                p.default_endpoint.to_owned()
            };
            self.view.key_env = p.default_key_env.to_owned();
            self.view.default_context = 128_000;
            self.view.default_parallel = 4;
            self.view.retry_policy = RetryPolicy::Default;
        }
        self.sync_env_status();
    }

    fn clear_pending_key(&mut self) {
        self.pending_key = None;
        self.view.has_pending_key = false;
        self.view.key_epoch += 1;
    }

    /// Syncs provider-level endpoint / key_env / kind / retry_policy onto working models of this provider.
    /// For `custom-*` providers, only the currently expanded model (if any) is updated so unrelated
    /// custom endpoints never bleed into one another.
    fn sync_provider_models(&mut self) {
        let provider_id = self.view.provider.clone();
        let kind = self.view.kind;
        let endpoint = self.view.endpoint.clone();
        let key_env = self.view.key_env.clone();
        let policy = self.view.retry_policy;
        let is_custom = provider_id.starts_with("custom-");
        let editing_id = self.view.editing.clone();
        let mut updated_ids = Vec::new();
        for m in &mut self.view.models {
            let matches = if is_custom {
                editing_id.as_deref() == Some(m.id.as_str())
            } else {
                provider_of(m) == provider_id
            };
            if matches {
                m.kind = kind;
                m.endpoint.clone_from(&endpoint);
                m.key_env.clone_from(&key_env);
                updated_ids.push(m.id.clone());
            }
        }
        for id in updated_ids {
            let mut opts = self.view.options_of(&id);
            opts.retry_policy = policy;
            self.view.options.insert(id, opts);
        }
        if !is_custom
            && let Some(first) = self
                .view
                .models
                .iter()
                .find(|m| m.endpoint == endpoint && m.key_env == key_env)
        {
            let next_p = provider_of(first);
            if next_p != self.view.provider {
                self.view.provider = next_p.to_owned();
            }
        }
    }

    fn store(&self) -> Result<Arc<dyn SecretStore>, String> {
        secrets::store(&self.ctx).ok_or_else(|| t("models.no_store").to_owned())
    }

    /// Covers a shown key once [`REVEAL`] has passed at `now`.
    pub fn tick(&mut self, now: Instant) {
        if self
            .revealed_at
            .is_some_and(|at| now.duration_since(at) >= REVEAL)
        {
            self.hide_key();
        }
    }

    fn hide_key(&mut self) {
        self.view.revealed = None;
        self.revealed_at = None;
    }

    fn add_model_def(&mut self, model_id: &str, preset_model: Option<&CatalogModel>) {
        let model_id = model_id.trim();
        if model_id.is_empty() {
            self.view.error = Some(t("models.custom_placeholder").to_owned());
            return;
        }
        let id = unique_model_id(model_id, &self.view.models);
        let cli_pass_model = self.view.kind == ModelKind::Cli
            && matches!(
                self.view.provider.as_str(),
                "claude-cli" | "codex-cli" | "agy-cli"
            )
            && model_id != "default"
            && !model_id.chars().any(char::is_whitespace);
        let (name, price_in, price_out, context_tokens, opts) = match preset_model {
            Some(cm) => (
                cm.display_name.to_owned(),
                cm.price_in,
                cm.price_out,
                cm.context_tokens.max(1),
                ModelOptions {
                    max_output_tokens: Some(cm.max_output_tokens),
                    input_text: true,
                    input_image: cm.input_image,
                    reasoning_enabled: cm.reasoning_enabled,
                    cli_pass_model,
                    retry_policy: self.view.retry_policy,
                    ..ModelOptions::default()
                },
            ),
            None => (
                model_id.to_owned(),
                0.0,
                0.0,
                self.view.default_context.max(1),
                ModelOptions {
                    cli_pass_model,
                    retry_policy: self.view.retry_policy,
                    ..ModelOptions::default()
                },
            ),
        };
        let mut opts = opts;
        cache_defaults(self.view.kind, model_id, price_in, &mut opts);
        if self.view.kind == ModelKind::Cli {
            cli_defaults(&self.view.endpoint, &mut opts);
        }
        self.view.models.push(ModelDef {
            id: id.clone(),
            name,
            kind: self.view.kind,
            model_id: model_id.to_owned(),
            endpoint: self.view.endpoint.clone(),
            key_env: self.view.key_env.clone(),
            price_in,
            price_out,
            context_tokens,
            max_parallel: self.view.default_parallel.max(1),
        });
        self.view.options.insert(id.clone(), opts);
        self.view.models_open = true;
        self.view.editing = Some(id);
    }

    fn apply(&mut self) -> Result<(), String> {
        let current = self.view.models.clone();
        let saved = self.view.saved_models.clone();

        // Checked first: a blank key must not leave `models.json` half written.
        if self
            .pending_key
            .as_ref()
            .is_some_and(|k| k.expose().trim().is_empty())
        {
            return Err(t("models.key_empty").to_owned());
        }

        for def in &current {
            if let Some(prev) = saved.iter().find(|s| s.id == def.id) {
                if prev != def {
                    let change = update_model_as(&self.ctx, Actor::User, &self.models, def.clone())
                        .map_err(|e| format!("{}: {e}", t("models.save_error")))?;
                    self.undo.push(change);
                }
            } else {
                let change = add_model_as(&self.ctx, Actor::User, &self.models, def.clone())
                    .map_err(|e| format!("{}: {e}", t("models.save_error")))?;
                self.undo.push(change);
            }
        }

        if self.view.options != self.view.saved_options {
            let mut to_save = BTreeMap::new();
            for (k, v) in &self.view.options {
                if current.iter().any(|m| &m.id == k) && *v != ModelOptions::default() {
                    to_save.insert(k.clone(), v.clone());
                }
            }
            self.models
                .save_options(&to_save)
                .map_err(|e| format!("{}: {e}", t("models.save_error")))?;
            self.view.saved_options = to_save.clone();
            self.view.options = to_save;
        }

        if let Some(secret) = self.pending_key.clone() {
            let store = self.store()?;
            let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", t("models.key_error"));
            let targets = self.key_save_targets(&current, &saved);
            if targets.is_empty() {
                return Err(t("models.empty_provider").to_owned());
            }
            for id in targets {
                set_key_as(&self.ctx, Actor::User, store.as_ref(), &id, secret.expose())
                    .map_err(|e| fail(&e))?;
            }
        }

        self.clear_pending_key();
        self.view.saved_models = self
            .models
            .list()
            .map_err(|e| format!("{}: {e}", t("models.save_error")))?;
        self.view.models = self.view.saved_models.clone();
        self.view.editing = None;
        self.view.add_open = false;
        self.refresh();
        self.view.notice = Some(t("models.applied").to_owned());
        Ok(())
    }

    fn key_save_targets(&self, current: &[ModelDef], saved: &[ModelDef]) -> Vec<String> {
        if !self.view.provider.starts_with("custom-") {
            return current
                .iter()
                .filter(|m| provider_of(m) == self.view.provider)
                .map(|m| m.id.clone())
                .collect();
        }
        let added: Vec<String> = current
            .iter()
            .filter(|m| provider_of(m) == self.view.provider && !saved.iter().any(|s| s.id == m.id))
            .map(|m| m.id.clone())
            .collect();
        if !added.is_empty() {
            return added;
        }
        if let Some(edit_id) = self.view.editing.as_deref()
            && current
                .iter()
                .any(|m| m.id == edit_id && provider_of(m) == self.view.provider)
        {
            return vec![edit_id.to_owned()];
        }
        let has_conn =
            !self.view.endpoint.trim().is_empty() || !self.view.key_env.trim().is_empty();
        if has_conn {
            let matching: Vec<String> = current
                .iter()
                .filter(|m| {
                    provider_of(m) == self.view.provider
                        && m.kind == self.view.kind
                        && m.endpoint == self.view.endpoint
                        && m.key_env == self.view.key_env
                })
                .map(|m| m.id.clone())
                .collect();
            if !matching.is_empty() {
                return matching;
            }
        }
        let custom_models: Vec<String> = current
            .iter()
            .filter(|m| provider_of(m) == self.view.provider)
            .map(|m| m.id.clone())
            .collect();
        if custom_models.len() == 1 {
            return custom_models;
        }
        Vec::new()
    }

    fn cancel(&mut self) {
        self.view.models = self.view.saved_models.clone();
        self.view.options = self.view.saved_options.clone();
        self.clear_pending_key();
        self.view.editing = None;
        self.view.add_open = false;
        self.view.notice = None;
        self.view.error = None;
        let p = self.view.provider.clone();
        self.select_provider(&p);
    }

    fn key_action(&mut self, action: ModelAction) -> Result<(), String> {
        let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", t("models.key_error"));
        match action {
            ModelAction::AskReveal(id) => self.view.ask_reveal = Some(id),
            ModelAction::CancelReveal => self.view.ask_reveal = None,
            ModelAction::ConfirmReveal => {
                let Some(id) = self.view.ask_reveal.take() else {
                    return Ok(());
                };
                let store = self.store()?;
                let key = reveal_key_as(&self.ctx, Actor::User, store.as_ref(), &id)
                    .map_err(|e| fail(&e))?;
                let key = key.ok_or_else(|| t("models.key_none_saved").to_owned())?;
                self.view.revealed = Some((id, key));
                self.revealed_at = Some(Instant::now());
            }
            ModelAction::HideKey => self.hide_key(),
            ModelAction::AskDeleteKey(id) => self.view.ask_delete_key = Some(id),
            ModelAction::CancelDeleteKey => self.view.ask_delete_key = None,
            ModelAction::ConfirmDeleteKey => {
                let Some(id) = self.view.ask_delete_key.take() else {
                    return Ok(());
                };
                let store = self.store()?;
                let ids: Vec<String> = if self.view.provider.starts_with("custom-") {
                    vec![id]
                } else {
                    self.view
                        .saved_models
                        .iter()
                        .filter(|m| m.id == id || provider_of(m) == self.view.provider)
                        .map(|m| m.id.clone())
                        .collect()
                };
                for target in ids {
                    delete_key_as(&self.ctx, Actor::User, store.as_ref(), &target)
                        .map_err(|e| fail(&e))?;
                    if self
                        .view
                        .revealed
                        .as_ref()
                        .is_some_and(|(r, _)| *r == target)
                    {
                        self.hide_key();
                    }
                }
                self.refresh();
            }
            _ => {}
        }
        Ok(())
    }

    pub fn test_job(&self, id: &str) -> Option<TestJob> {
        let def = self.view.models.iter().find(|m| m.id == id)?.clone();
        Some(TestJob {
            id: id.to_owned(),
            def,
            ctx: self.ctx.clone(),
            env: self.env.clone(),
        })
    }

    pub fn finish_test(&mut self, id: &str, result: ConnectResult) {
        self.view.results.retain(|(i, _)| i != id);
        self.view.results.push((id.to_owned(), result));
        self.view.testing = None;
    }

    pub fn fetch_job(&self) -> Option<FetchJob> {
        let pending = self
            .pending_key
            .as_ref()
            .filter(|k| !k.expose().trim().is_empty())
            .cloned();
        let from_env = (!self.view.key_env.trim().is_empty())
            .then(|| (self.env)(self.view.key_env.trim()))
            .flatten()
            .filter(|v| !v.trim().is_empty())
            .map(Secret::new);
        let from_store = self.view.first_stored_key_model().and_then(|id| {
            secrets::store(&self.ctx)
                .and_then(|s| s.get(&secrets::key_name(&id)).ok().flatten())
                .map(Secret::new)
        });
        let key = pending.or(from_env).or(from_store);
        Some(FetchJob {
            kind: self.view.kind,
            endpoint: self.view.endpoint.clone(),
            key,
            fetcher: self.fetcher.clone(),
        })
    }

    pub fn finish_fetch(&mut self, result: Result<Vec<String>, String>) {
        self.view.fetching = false;
        match result {
            Ok(ids) => {
                if ids.is_empty() {
                    self.view.notice = Some(t("models.fetch_empty").to_owned());
                } else {
                    self.view.notice = None;
                }
                self.view.fetched_models = ids;
                self.view.models_open = true;
                self.view.add_open = true;
            }
            Err(e) => {
                self.view.error = Some(format!("{}: {e}", t("models.fetch_error")));
            }
        }
    }

    /// Does one action. `Test` and `FetchModels` run here in tests; the app spawns them.
    pub fn act(&mut self, action: ModelAction) {
        self.view.error = None;
        self.view.notice = None;
        match action {
            key @ (ModelAction::AskReveal(_)
            | ModelAction::ConfirmReveal
            | ModelAction::CancelReveal
            | ModelAction::HideKey
            | ModelAction::AskDeleteKey(_)
            | ModelAction::ConfirmDeleteKey
            | ModelAction::CancelDeleteKey) => {
                if let Err(e) = self.key_action(key) {
                    self.view.error = Some(e);
                }
            }
            ModelAction::SelectProvider(id) => self.select_provider(&id),
            ModelAction::ScanLocalClis => self.scan_clis(),
            ModelAction::UseLocalCli(id) => {
                self.select_provider(&id);
                if self.view.provider_models().is_empty() {
                    self.view.models_open = true;
                    self.view.add_open = true;
                }
            }
            ModelAction::ToggleKeyTip => self.view.show_key_tip = !self.view.show_key_tip,
            ModelAction::ToggleReasoningTip => {
                self.view.show_reasoning_tip = !self.view.show_reasoning_tip
            }
            ModelAction::SetProviderKey(secret) => {
                self.view.has_pending_key = !secret.expose().is_empty();
                self.pending_key = self.view.has_pending_key.then_some(secret);
            }
            ModelAction::SetKind(k) => {
                self.view.kind = k;
                self.sync_provider_models();
            }
            ModelAction::SetEndpoint(ep) => {
                self.view.endpoint = ep;
                self.sync_provider_models();
            }
            ModelAction::SetKeyEnv(env_name) => {
                self.view.key_env = env_name;
                self.sync_env_status();
                self.sync_provider_models();
            }
            ModelAction::SetDefaultContext(n) => self.view.default_context = n.max(1),
            ModelAction::SetDefaultParallel(n) => self.view.default_parallel = n.max(1),
            ModelAction::SetRetryPolicy(policy) => {
                self.view.retry_policy = policy;
                self.sync_provider_models();
            }
            ModelAction::ToggleModels => self.view.models_open = !self.view.models_open,
            ModelAction::ToggleAdd => self.view.add_open = !self.view.add_open,
            ModelAction::ToggleAdvanced => self.view.advanced_open = !self.view.advanced_open,
            ModelAction::FetchModels => {
                if let Some(job) = self.fetch_job() {
                    let r = job.run();
                    self.finish_fetch(r);
                }
            }
            ModelAction::AddCatalogModel(cm) => {
                self.add_model_def(cm.model_id, Some(&cm));
            }
            ModelAction::AddCustomModel(model_id) => {
                self.add_model_def(&model_id, None);
            }
            ModelAction::Edit(id) => {
                self.view.editing = (self.view.editing.as_deref() != Some(&id)).then_some(id);
                // A custom model keeps its own endpoint, key env and kind: show and sync those,
                // not the ones of the first custom model that `SelectProvider` loaded.
                if let Some(ed) = self.view.editing.clone()
                    && self.view.provider.starts_with("custom-")
                    && let Some(m) = self.view.models.iter().find(|m| m.id == ed).cloned()
                {
                    self.view.kind = m.kind;
                    self.view.endpoint = m.endpoint;
                    self.view.key_env = m.key_env;
                    self.view.default_context = m.context_tokens;
                    self.view.default_parallel = m.max_parallel;
                    self.view.retry_policy = self.view.options_of(&ed).retry_policy;
                    self.sync_env_status();
                }
            }
            ModelAction::Update(v) => match from_value(&v) {
                Ok(def) => {
                    if let Some(slot) = self.view.models.iter_mut().find(|m| m.id == def.id) {
                        *slot = def;
                    }
                }
                Err(e) => self.view.error = Some(format!("{}: {e}", t("models.save_error"))),
            },
            ModelAction::SetModelOptions(id, opts) => {
                if opts == ModelOptions::default() {
                    self.view.options.remove(&id);
                } else {
                    self.view.options.insert(id, opts);
                }
            }
            ModelAction::Test(id) => {
                if let Some(job) = self.test_job(&id) {
                    let r = job.run();
                    self.finish_test(&id, r);
                }
            }
            ModelAction::AskRemove(id) => {
                let Some(m) = self.view.models.iter().find(|m| m.id == id) else {
                    return;
                };
                let dirs: Vec<PathBuf> = (catalog::list(&self.root).into_iter().flatten())
                    .map(|e| e.dir)
                    .collect();
                let refs: Vec<&std::path::Path> = dirs.iter().map(PathBuf::as_path).collect();
                let has_key = (self.view.keys.iter())
                    .any(|(k, s)| *k == id && s.as_ref().is_ok_and(|s| s.stored));
                self.view.confirm = Some(Confirm {
                    name: m.name.clone(),
                    affected: blocks_using(&id, &refs),
                    id,
                    has_key,
                });
            }
            ModelAction::ConfirmRemove => {
                if let Some(c) = self.view.confirm.take() {
                    let on_disk = self.view.saved_models.iter().any(|m| m.id == c.id);
                    if on_disk {
                        let removed = match secrets::store(&self.ctx) {
                            Some(s) => remove_model_and_key_as(
                                &self.ctx,
                                Actor::User,
                                &self.models,
                                s.as_ref(),
                                &c.id,
                                &[],
                            )
                            .map(|r| {
                                if let Some(e) = r.key_error {
                                    self.view.error =
                                        Some(format!("{}: {e}", t("models.key_error")));
                                }
                                r.change
                            }),
                            None => {
                                remove_model_as(&self.ctx, Actor::User, &self.models, &c.id, &[])
                                    .map(|r| r.change)
                            }
                        };
                        match removed {
                            Ok(change) => {
                                self.undo.push(change);
                                self.view.models.retain(|m| m.id != c.id);
                                self.view.options.remove(&c.id);
                                if self.view.saved_options.remove(&c.id).is_some() {
                                    let _ = self.models.save_options(&self.view.saved_options);
                                }
                                self.refresh();
                            }
                            Err(e) => {
                                self.view.error = Some(format!("{}: {e}", t("models.save_error")));
                            }
                        }
                    } else {
                        self.view.models.retain(|m| m.id != c.id);
                        self.view.options.remove(&c.id);
                    }
                    if self.view.revealed.as_ref().is_some_and(|(r, _)| *r == c.id) {
                        self.hide_key();
                    }
                    if self.view.editing.as_deref() == Some(&c.id) {
                        self.view.editing = None;
                    }
                }
            }
            ModelAction::CancelRemove => self.view.confirm = None,
            ModelAction::Cancel => self.cancel(),
            ModelAction::Apply => {
                if let Err(e) = self.apply() {
                    self.view.error = Some(e);
                }
            }
        }
    }

    /// Takes back the last change on disk (tests).
    #[cfg(test)]
    pub fn undo(&mut self) {
        if let Some(change) = self.undo.pop() {
            if let Err(e) =
                ahw_core::command::undo_model_as(&self.ctx, Actor::User, &self.models, &change)
            {
                self.view.error = Some(format!("{}: {e}", t("models.save_error")));
                self.undo.push(change);
            } else {
                self.view.saved_models = self.models.list().unwrap_or_default();
                self.view.models = self.view.saved_models.clone();
            }
            self.refresh();
        }
    }
}

fn result_text(r: &ConnectResult) -> String {
    match r {
        ConnectResult::Connected => t("models.ok").to_owned(),
        ConnectResult::Failed(why) => format!("{}: {why}", t("models.failed")),
        ConnectResult::MissingEnv(name) => format!("{} {name}", t("models.missing_env")),
    }
}

const BUTTON: &str = "rounded-lg border border-[var(--border-c)] px-3 py-1.5 text-sm hover:bg-[var(--hover-bg)] disabled:opacity-50";
const ICON_BUTTON: &str = "inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]";
const FIELD: &str = "w-full rounded-lg border border-[var(--border-c)] bg-[var(--surface-2)] px-3 py-2 text-sm text-[var(--text)] placeholder:text-[var(--text-muted)]";

fn chevron(down: bool) -> Element {
    rsx! {
        svg {
            class: "shrink-0",
            width: "14",
            height: "14",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            if down {
                path { d: "m6 9 6 6 6-6" }
            } else {
                path { d: "m9 18 6-6-6-6" }
            }
        }
    }
}

fn trash_icon() -> Element {
    rsx! {
        svg {
            class: "shrink-0",
            width: "14",
            height: "14",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d: "M3 6h18" }
            path { d: "M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6" }
            path { d: "M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2" }
        }
    }
}

/// The page. It only draws `view`; `on_action` reports what the user did.
#[component]
pub fn ModelsPage(view: ModelsView, on_action: EventHandler<ModelAction>) -> Element {
    let current_preset = preset(&view.provider);
    let provider_models: Vec<ModelDef> = view.provider_models().into_iter().cloned().collect();
    let stored_model_id = view.first_stored_key_model();
    let has_stored_key = stored_model_id.is_some();
    let mut typed_key = use_signal(String::new);
    let mut custom_id = use_signal(String::new);
    let epoch = view.key_epoch;
    let mut last_epoch = use_signal(|| epoch);
    if *last_epoch.peek() != epoch {
        last_epoch.set(epoch);
        typed_key.set(String::new());
    }

    let key_placeholder = if view.key_env.trim().is_empty() {
        t("models.api_key_placeholder").to_owned()
    } else {
        format!(
            "{} ({})",
            t("models.api_key_placeholder_env"),
            view.key_env.trim()
        )
    };
    let dirty = view.dirty();
    let selected_cli = view
        .local_clis
        .iter()
        .find(|c| c.provider_id == view.provider);
    let can_fetch = view.kind != ModelKind::Cli || cli_supports_fetch(&view.endpoint);

    rsx! {
        div { class: "flex flex-col gap-5", "data-role": "models",
            p { class: "text-xs text-[var(--text-muted)]", {t("models.subtitle")} }

            // Local AI CLI scan card
            div {
                class: "flex flex-col gap-2.5 rounded-xl border border-[var(--border-c)] bg-[var(--surface-2)] p-3",
                "data-role": "cli-scan",
                div { class: "flex items-center justify-between gap-2",
                    span { class: "text-xs font-semibold text-[var(--text)]", {t("models.cli_scan_title")} }
                    button {
                        class: "rounded border border-[var(--border-c)] bg-[var(--surface)] px-2 py-0.5 text-xs text-[var(--text)] hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "cli-rescan",
                        onclick: move |_| on_action.call(ModelAction::ScanLocalClis),
                        {t("models.cli_rescan")}
                    }
                }
                div { class: "grid gap-2 sm:grid-cols-3",
                    for cli in view.local_clis.iter() {
                        {
                            let p = preset(cli.provider_id);
                            let installed = cli.path.is_some();
                            let active = view.provider == cli.provider_id;
                            let pid = cli.provider_id.to_owned();
                            let path_text = cli
                                .path
                                .as_ref()
                                .map(|path| path.display().to_string())
                                .unwrap_or_default();
                            rsx! {
                                div {
                                    key: "{cli.provider_id}",
                                    class: "flex items-center justify-between gap-2 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-2",
                                    "data-role": "cli-scan-item",
                                    "data-cli": "{cli.provider_id}",
                                    title: "{path_text}",
                                    div { class: "min-w-0 flex-1",
                                        div { class: "truncate text-xs font-medium text-[var(--text)]", {p.label} }
                                        div {
                                            class: if installed {
                                                "truncate text-[11px] text-[var(--ok)]"
                                            } else {
                                                "truncate text-[11px] text-[var(--text-muted)]"
                                            },
                                            if installed {
                                                "{t(\"models.cli_installed\")} · {cli.command}"
                                            } else {
                                                "{t(\"models.cli_missing\")} · {cli.command}"
                                            }
                                        }
                                    }
                                    button {
                                        class: if active {
                                            "shrink-0 rounded border border-[var(--accent-c)] px-2 py-1 text-[11px] font-medium text-[var(--accent-c)]"
                                        } else {
                                            "shrink-0 rounded border border-[var(--border-c)] px-2 py-1 text-[11px] hover:bg-[var(--hover-bg)] disabled:opacity-50"
                                        },
                                        r#type: "button",
                                        disabled: active,
                                        "aria-label": format!("{} {}", t("models.cli_use"), p.label),
                                        "data-role": "cli-use",
                                        onclick: move |_| on_action.call(ModelAction::UseLocalCli(pid.clone())),
                                        if active {
                                            {t("models.cli_using")}
                                        } else {
                                            {t("models.cli_use")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Provider dropdown
            div { class: "flex flex-col gap-1.5",
                label {
                    class: "text-sm font-medium text-[var(--text)]",
                    r#for: "provider-select",
                    {t("models.provider")}
                }
                select {
                    id: "provider-select",
                    class: "w-full max-w-xs rounded-lg border border-[var(--border-c)] bg-[var(--surface-2)] px-3 py-2 text-sm text-[var(--text)]",
                    "data-role": "provider-select",
                    onchange: move |e| on_action.call(ModelAction::SelectProvider(e.value())),
                    for p in PROVIDERS {
                        {
                            let n = view.models.iter().filter(|m| provider_of(m) == p.id).count();
                            let label = if n > 0 {
                                format!("{} ({n})", p.label)
                            } else {
                                p.label.to_owned()
                            };
                            rsx! {
                                option {
                                    key: "{p.id}",
                                    value: "{p.id}",
                                    selected: view.provider == p.id,
                                    {label}
                                }
                            }
                        }
                    }
                }
            }

            // API Key row
            div { class: "flex flex-col gap-1.5",
                div { class: "flex items-center gap-2",
                    label {
                        class: "text-sm font-medium text-[var(--text)]",
                        r#for: "provider-key-input",
                        {t("models.api_key")}
                    }
                    button {
                        class: "inline-flex h-4 w-4 items-center justify-center rounded-full border border-[var(--border-c)] text-[10px] text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]",
                        r#type: "button",
                        "aria-label": t("models.api_key_help"),
                        "aria-expanded": "{view.show_key_tip}",
                        title: t("models.api_key_tip"),
                        "data-role": "key-help",
                        onclick: move |_| on_action.call(ModelAction::ToggleKeyTip),
                        "?"
                    }
                }
                if view.show_key_tip {
                    p { class: "text-xs text-[var(--text-muted)]", "data-role": "key-tip", {t("models.api_key_tip")} }
                }
                input {
                    id: "provider-key-input",
                    class: FIELD,
                    r#type: "password",
                    autocomplete: "off",
                    spellcheck: "false",
                    placeholder: key_placeholder,
                    "data-role": "provider-key-input",
                    value: "{typed_key}",
                    oninput: move |e| {
                        let v = e.value();
                        typed_key.set(v.clone());
                        on_action.call(ModelAction::SetProviderKey(Secret::new(v)));
                    },
                }
                div { class: "flex flex-wrap items-center justify-between gap-2",
                    if view.kind == ModelKind::Cli {
                        if let Some(cli) = selected_cli {
                            if let Some(ref p) = cli.path {
                                p { class: "text-xs text-[var(--ok)]", "data-role": "key-env-status",
                                    "{t(\"models.cli_installed\")}: {p.display()} · {t(\"models.cli_key_note\")}"
                                }
                            } else {
                                p { class: "text-xs text-[var(--warn)]", "data-role": "key-env-status",
                                    {t("models.cli_not_installed_hint")}
                                }
                            }
                        } else {
                            p { class: "text-xs text-[var(--text-muted)]", "data-role": "key-env-status",
                                {t("models.cli_key_note")}
                            }
                        }
                    } else if view.env_present {
                        p { class: "text-xs text-[var(--ok)]", "data-role": "key-env-status",
                            "{t(\"models.env_detected\")} {view.key_env}"
                        }
                    } else if has_stored_key {
                        p { class: "text-xs text-[var(--ok)]", "data-role": "key-env-status",
                            {t("models.key_stored")}
                        }
                    } else if !view.key_env.trim().is_empty() {
                        p { class: "text-xs text-[var(--warn)]", "data-role": "key-env-status",
                            "{t(\"models.env_missing\")} {view.key_env} {t(\"models.env_in_system\")}"
                        }
                    } else {
                        p { class: "text-xs text-[var(--text-muted)]", "data-role": "key-env-status",
                            {t("models.key_optional")}
                        }
                    }

                    if let Some(ref key_id) = stored_model_id {
                        div { class: "flex items-center gap-2",
                            button {
                                class: "rounded border border-[var(--border-c)] px-2 py-1 text-xs hover:bg-[var(--hover-bg)]",
                                r#type: "button",
                                "data-role": "key-reveal",
                                onclick: {
                                    let id = key_id.clone();
                                    move |_| on_action.call(ModelAction::AskReveal(id.clone()))
                                },
                                {t("models.key_reveal")}
                            }
                            button {
                                class: "rounded border border-[var(--border-c)] px-2 py-1 text-xs hover:bg-[var(--hover-bg)]",
                                r#type: "button",
                                "data-role": "key-delete",
                                onclick: {
                                    let id = key_id.clone();
                                    move |_| on_action.call(ModelAction::AskDeleteKey(id.clone()))
                                },
                                {t("models.key_delete")}
                            }
                        }
                    }
                }

                if view.ask_reveal.is_some() {
                    div { class: "mt-1 rounded-lg border border-[var(--err)] bg-[var(--surface-2)] p-3", role: "alertdialog",
                        "aria-label": t("models.key_reveal_ask"), "data-role": "key-reveal-confirm",
                        p { class: "text-xs", {t("models.key_reveal_ask")} }
                        div { class: "mt-2 flex gap-2",
                            button { class: BUTTON, r#type: "button", "data-role": "key-reveal-ok",
                                onclick: move |_| on_action.call(ModelAction::ConfirmReveal), {t("models.key_reveal")} }
                            button { class: BUTTON, r#type: "button", "data-role": "key-reveal-cancel",
                                onclick: move |_| on_action.call(ModelAction::CancelReveal), {t("models.cancel")} }
                        }
                    }
                }
                if view.ask_delete_key.is_some() {
                    div { class: "mt-1 rounded-lg border border-[var(--err)] bg-[var(--surface-2)] p-3", role: "alertdialog",
                        "aria-label": t("models.key_delete_ask"), "data-role": "key-delete-confirm",
                        p { class: "text-xs", {t("models.key_delete_ask")} }
                        div { class: "mt-2 flex gap-2",
                            button { class: BUTTON, r#type: "button", "data-role": "key-delete-ok",
                                onclick: move |_| on_action.call(ModelAction::ConfirmDeleteKey), {t("models.key_delete")} }
                            button { class: BUTTON, r#type: "button", "data-role": "key-delete-cancel",
                                onclick: move |_| on_action.call(ModelAction::CancelDeleteKey), {t("models.cancel")} }
                        }
                    }
                }
                if let Some((_, k)) = view.revealed.as_ref() {
                    p { class: "mt-1 text-xs", role: "status", "data-role": "key-revealed",
                        span { class: "font-mono break-all", "data-role": "key-value", {k.expose().to_owned()} }
                        " · "
                        {t("models.key_hides")}
                    }
                }
            }

            if let Some(msg) = view.error.clone() {
                p { class: "text-xs text-[var(--err)]", role: "alert", "data-role": "models-error", {msg} }
            }
            if let Some(msg) = view.notice.clone() {
                p { class: "text-xs text-[var(--ok)]", role: "status", "data-role": "models-notice", {msg} }
            }

            // Models section
            div { class: "flex flex-col gap-3 border-t border-[var(--border-c)] pt-4",
                div { class: "flex items-center justify-between gap-2",
                    button {
                        class: "flex items-center gap-1.5 text-sm font-semibold text-[var(--text)]",
                        r#type: "button",
                        "aria-expanded": "{view.models_open}",
                        "data-role": "models-toggle",
                        onclick: move |_| on_action.call(ModelAction::ToggleModels),
                        if provider_models.is_empty() {
                            {t("models.list_heading")}
                        } else {
                            "{t(\"models.list_heading\")} ({provider_models.len()})"
                        }
                        {chevron(view.models_open)}
                    }
                    if can_fetch {
                        button {
                            class: BUTTON,
                            r#type: "button",
                            disabled: view.fetching,
                            "data-role": "fetch-models",
                            onclick: move |_| on_action.call(ModelAction::FetchModels),
                            if view.fetching { {t("models.fetching")} } else { {t("models.fetch")} }
                        }
                    }
                }

                if view.models_open {
                    if let Some(c) = view.confirm.clone() {
                        div { class: "rounded-lg border border-[var(--err)] bg-[var(--surface-2)] p-3", role: "alertdialog",
                            "aria-label": t("models.confirm_title"), "data-role": "model-confirm",
                            h2 { class: "text-sm font-semibold", {format!("{} {}", t("models.confirm_title"), c.name)} }
                            if c.affected.is_empty() {
                                p { class: "mt-1 text-xs text-[var(--text-muted)]", {t("models.confirm_none")} }
                            } else {
                                p { class: "mt-1 text-xs", {t("models.confirm_affected")} }
                                ul { class: "mt-1 list-disc pl-5 font-mono text-xs", "data-role": "model-affected",
                                    for a in c.affected.iter() {
                                        li { key: "{a.workflow}/{a.block}", {format!("{} / {}", a.workflow, a.block)} }
                                    }
                                }
                            }
                            if c.has_key {
                                p { class: "mt-1 text-xs", "data-role": "model-confirm-key", {t("models.confirm_key")} }
                            }
                            div { class: "mt-3 flex gap-2",
                                button { class: BUTTON, r#type: "button", "data-role": "model-confirm-ok",
                                    onclick: move |_| on_action.call(ModelAction::ConfirmRemove), {t("models.confirm_ok")} }
                                button { class: BUTTON, r#type: "button", "data-role": "model-confirm-cancel",
                                    onclick: move |_| on_action.call(ModelAction::CancelRemove), {t("models.cancel")} }
                            }
                        }
                    }

                    if provider_models.is_empty() {
                        div {
                            class: "rounded-xl border border-dashed border-[var(--border-c)] bg-[var(--surface-2)] p-4 text-xs text-[var(--text-muted)]",
                            "data-role": "models-empty",
                            {t("models.empty_provider")}
                        }
                    } else {
                        ul { class: "flex flex-col gap-3", "aria-label": t("settings.models"),
                            for m in provider_models.iter().cloned() {
                                {
                                    let is_saved = view.saved_models.iter().any(|s| s.id == m.id);
                                    let opts = view.options_of(&m.id);
                                    let key_status = view.keys.iter().find(|(i, _)| *i == m.id).map(|(_, s)| s.clone());
                                    let result = view.results.iter().find(|(i, _)| *i == m.id).map(|(_, r)| r.clone());
                                    let editing = view.editing.as_deref() == Some(&m.id);
                                    let testing = view.testing.as_deref() == Some(&m.id);
                                    rsx! {
                                        ModelRow {
                                            key: "{m.id}",
                                            model: m,
                                            options: opts,
                                            is_saved,
                                            editing,
                                            testing,
                                            show_reasoning_tip: view.show_reasoning_tip,
                                            result,
                                            key_status,
                                            on_action,
                                        }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "flex flex-wrap items-center gap-2",
                        button {
                            class: BUTTON,
                            r#type: "button",
                            "data-role": "model-new",
                            "aria-expanded": "{view.add_open}",
                            onclick: move |_| on_action.call(ModelAction::ToggleAdd),
                            "+ {t(\"models.add\")}"
                        }
                    }

                    if view.add_open {
                        div { class: "flex flex-col gap-3 rounded-xl border border-[var(--border-c)] bg-[var(--surface-2)] p-3", "data-role": "model-picker",
                            if !current_preset.catalog.is_empty() {
                                div { class: "flex flex-col gap-1.5",
                                    span { class: "text-xs font-medium text-[var(--text-muted)]", {t("models.suggestions")} }
                                    div { class: "flex flex-wrap gap-1.5",
                                        for cm in current_preset.catalog {
                                            {
                                                let added = provider_models.iter().any(|m| m.model_id == cm.model_id);
                                                rsx! {
                                                    button {
                                                        key: "{cm.model_id}",
                                                        class: "rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-1 text-xs hover:bg-[var(--hover-bg)] disabled:opacity-50",
                                                        r#type: "button",
                                                        disabled: added,
                                                        "data-role": "catalog-pick",
                                                        onclick: move |_| on_action.call(ModelAction::AddCatalogModel(*cm)),
                                                        if added {
                                                            "{cm.display_name} ({t(\"models.added_mark\")})"
                                                        } else {
                                                            "+ {cm.display_name}"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            if !view.fetched_models.is_empty() {
                                div { class: "flex flex-col gap-1.5",
                                    span { class: "text-xs font-medium text-[var(--text-muted)]", {t("models.fetched_list")} }
                                    div { class: "flex max-h-40 flex-wrap gap-1.5 overflow-y-auto",
                                        for mid in view.fetched_models.iter() {
                                            {
                                                let added = provider_models.iter().any(|m| m.model_id == *mid);
                                                let id_val = mid.clone();
                                                rsx! {
                                                    button {
                                                        key: "{mid}",
                                                        class: "rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-1 font-mono text-xs hover:bg-[var(--hover-bg)] disabled:opacity-50",
                                                        r#type: "button",
                                                        disabled: added,
                                                        "data-role": "fetched-pick",
                                                        onclick: move |_| on_action.call(ModelAction::AddCustomModel(id_val.clone())),
                                                        if added {
                                                            "{mid} ({t(\"models.added_mark\")})"
                                                        } else {
                                                            "+ {mid}"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            div { class: "flex flex-wrap items-center gap-2",
                                input {
                                    class: "min-w-0 flex-1 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-1.5 text-sm text-[var(--text)] placeholder:text-[var(--text-muted)]",
                                    r#type: "text",
                                    "aria-label": t("models.custom_label"),
                                    placeholder: t("models.custom_placeholder"),
                                    "data-role": "custom-model-input",
                                    value: "{custom_id}",
                                    oninput: move |e| custom_id.set(e.value()),
                                    onkeydown: move |e| {
                                        if e.key() == Key::Enter {
                                            let val = std::mem::take(&mut *custom_id.write());
                                            on_action.call(ModelAction::AddCustomModel(val));
                                        }
                                    },
                                }
                                button {
                                    class: BUTTON,
                                    r#type: "button",
                                    "data-role": "model-add",
                                    onclick: move |_| {
                                        let val = std::mem::take(&mut *custom_id.write());
                                        on_action.call(ModelAction::AddCustomModel(val));
                                    },
                                    {t("models.save_new")}
                                }
                            }
                        }
                    }
                }
            }

            // Collapsible Advanced settings (Base URL, Retry policy, key env, defaults)
            div { class: "flex flex-col gap-3 border-t border-[var(--border-c)] pt-4",
                button {
                    class: "flex items-center gap-1.5 self-start text-sm font-semibold text-[var(--text)]",
                    r#type: "button",
                    "aria-expanded": "{view.advanced_open}",
                    "data-role": "advanced-toggle",
                    onclick: move |_| on_action.call(ModelAction::ToggleAdvanced),
                    {t("models.advanced")}
                    {chevron(view.advanced_open)}
                }
                if view.advanced_open {
                    div { class: "grid gap-3 rounded-xl border border-[var(--border-c)] bg-[var(--surface-2)] p-3 sm:grid-cols-2", "data-role": "advanced-panel",
                        if view.provider.starts_with("custom-") {
                            label { class: "flex flex-col gap-1 text-xs sm:col-span-2",
                                span { class: "text-[var(--text-muted)]", {t("models.kind")} }
                                select {
                                    class: FIELD,
                                    "data-role": "adv-kind",
                                    onchange: move |e| {
                                        let k = match e.value().as_str() {
                                            "anthropic" => ModelKind::Anthropic,
                                            "cli" => ModelKind::Cli,
                                            _ => ModelKind::OpenAi,
                                        };
                                        on_action.call(ModelAction::SetKind(k));
                                    },
                                    option { value: "openai", selected: view.kind == ModelKind::OpenAi, "openai" }
                                    option { value: "anthropic", selected: view.kind == ModelKind::Anthropic, "anthropic" }
                                    option { value: "cli", selected: view.kind == ModelKind::Cli, "cli" }
                                }
                            }
                        }
                        label { class: "flex flex-col gap-1 text-xs sm:col-span-2",
                            span { class: "text-[var(--text-muted)]",
                                if view.kind == ModelKind::Cli { {t("models.cli_command")} } else { {t("models.base_url")} }
                            }
                            input {
                                class: FIELD,
                                r#type: "text",
                                placeholder: current_preset.default_endpoint,
                                "data-role": "adv-endpoint",
                                value: "{view.endpoint}",
                                oninput: move |e| on_action.call(ModelAction::SetEndpoint(e.value())),
                            }
                        }
                        label { class: "flex flex-col gap-1 text-xs",
                            span { class: "text-[var(--text-muted)]", {t("models.retry_policy")} }
                            select {
                                class: FIELD,
                                "data-role": "adv-retry-policy",
                                onchange: move |e| {
                                    let p = match e.value().as_str() {
                                        "transient" => RetryPolicy::Transient,
                                        "all_errors" => RetryPolicy::AllErrors,
                                        _ => RetryPolicy::Default,
                                    };
                                    on_action.call(ModelAction::SetRetryPolicy(p));
                                },
                                option { value: "default", selected: view.retry_policy == RetryPolicy::Default, {t("models.retry_default")} }
                                option { value: "transient", selected: view.retry_policy == RetryPolicy::Transient, {t("models.retry_transient")} }
                                option { value: "all_errors", selected: view.retry_policy == RetryPolicy::AllErrors, {t("models.retry_all")} }
                            }
                        }
                        label { class: "flex flex-col gap-1 text-xs",
                            span { class: "text-[var(--text-muted)]", {t("models.key_env_field")} }
                            input {
                                class: FIELD,
                                r#type: "text",
                                "data-role": "adv-key-env",
                                value: "{view.key_env}",
                                oninput: move |e| on_action.call(ModelAction::SetKeyEnv(e.value())),
                            }
                        }
                        label { class: "flex flex-col gap-1 text-xs",
                            span { class: "text-[var(--text-muted)]", {t("models.context_tokens")} }
                            input {
                                class: FIELD,
                                r#type: "number",
                                min: "1",
                                "data-role": "adv-context",
                                value: "{view.default_context}",
                                oninput: move |e| {
                                    if let Ok(n) = e.value().trim().parse::<u64>() {
                                        on_action.call(ModelAction::SetDefaultContext(n));
                                    }
                                },
                            }
                        }
                        label { class: "flex flex-col gap-1 text-xs",
                            span { class: "text-[var(--text-muted)]", {t("models.max_parallel")} }
                            input {
                                class: FIELD,
                                r#type: "number",
                                min: "1",
                                "data-role": "adv-parallel",
                                value: "{view.default_parallel}",
                                oninput: move |e| {
                                    if let Ok(n) = e.value().trim().parse::<u32>() {
                                        on_action.call(ModelAction::SetDefaultParallel(n));
                                    }
                                },
                            }
                        }
                    }
                }
            }

            // Footer Cancel / Apply
            div { class: "flex items-center justify-end gap-2 border-t border-[var(--border-c)] pt-4",
                button {
                    class: BUTTON,
                    r#type: "button",
                    disabled: !dirty,
                    "data-role": "models-cancel",
                    onclick: move |_| on_action.call(ModelAction::Cancel),
                    {t("models.cancel")}
                }
                button {
                    class: "rounded-lg bg-[var(--accent-c)] px-4 py-1.5 text-sm font-medium text-[var(--accent-fg)] hover:opacity-90 disabled:opacity-50",
                    r#type: "button",
                    disabled: !dirty,
                    "data-role": "models-apply",
                    onclick: move |_| on_action.call(ModelAction::Apply),
                    {t("models.apply")}
                }
            }
        }
    }
}

/// One box of the cache prices and lifetime of a model; an empty box sends an empty text.
#[component]
pub(crate) fn CacheCell(
    label: &'static str,
    role: &'static str,
    value: String,
    on_change: EventHandler<String>,
) -> Element {
    rsx! {
        label { class: "flex flex-col gap-1 text-xs",
            span { class: "text-[var(--text-muted)]", {label} }
            input {
                class: "w-full rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-1.5 text-sm text-[var(--text)]",
                r#type: "number",
                step: "any",
                min: "0",
                "data-role": role,
                value: "{value}",
                onchange: move |e| on_change.call(e.value()),
            }
        }
    }
}

/// How a new Claude Code model goes on in a session (G12 item 40): the arguments and the field of
/// the session id. Another command is left empty: its way is not known.
pub fn cli_defaults(endpoint: &str, opts: &mut ModelOptions) {
    if cli_program_stem(endpoint) == "claude" {
        opts.resume_args = ["--resume", "{session}", "--fork-session"]
            .map(str::to_owned)
            .to_vec();
        opts.session_field = Some("session_id".to_owned());
    }
}

/// What to fill in the cache boxes of a new model from the provider's own price list (G12 item
/// 27, K10, K12): `anthropic` 0.1 / 1.25 / 2 times the input price, 0.05 read for the 5.5 models
/// of Opus and Sonnet; `openai` GPT-5.6 and later keep a cache 30 minutes. Else nothing.
pub fn cache_defaults(kind: ModelKind, model_id: &str, price_in: f64, opts: &mut ModelOptions) {
    let round = |v: f64| (v * 1e6).round() / 1e6;
    match kind {
        ModelKind::Anthropic => {
            let cheap = ["opus-5-5", "sonnet-5-5"]
                .iter()
                .any(|m| model_id.contains(m));
            let read = if cheap { 0.05 } else { 0.1 };
            opts.price_cache_read = Some(round(price_in * read));
            opts.price_cache_write_5m = Some(round(price_in * 1.25));
            opts.price_cache_write_1h = Some(round(price_in * 2.0));
        }
        ModelKind::OpenAi => {
            let version = model_id.strip_prefix("gpt-").and_then(|v| {
                let mut parts = v.splitn(2, '.');
                let major: u32 = parts.next()?.parse().ok()?;
                let minor: String = parts
                    .next()?
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .collect();
                Some((major, minor.parse::<u32>().ok()?))
            });
            if version.is_some_and(|v| v >= (5, 6)) {
                opts.cache_ttl_min = Some(30);
            }
        }
        ModelKind::Cli => {}
    }
}
#[component]
fn ModelRow(
    model: ModelDef,
    options: ModelOptions,
    is_saved: bool,
    editing: bool,
    testing: bool,
    show_reasoning_tip: bool,
    result: Option<ConnectResult>,
    key_status: Option<Result<KeyStatus, String>>,
    on_action: EventHandler<ModelAction>,
) -> Element {
    let (id_edit, id_test, id_remove) = (model.id.clone(), model.id.clone(), model.id.clone());
    let name = model.name.clone();
    let key_label = match key_status.as_ref() {
        Some(Ok(s)) => match &s.source {
            KeySource::Env(var) if s.stored => {
                format!(
                    "{} {var} ({})",
                    t("models.key_env"),
                    t("models.key_also_stored")
                )
            }
            KeySource::Env(var) => format!("{} {var}", t("models.key_env")),
            KeySource::Stored => t("models.key_stored").to_owned(),
            KeySource::Missing if model.key_env.is_empty() => t("models.key_none").to_owned(),
            KeySource::Missing => t("models.key_missing").to_owned(),
        },
        Some(Err(why)) => format!("{}: {why}", t("models.key_error")),
        None => t("models.apply").to_owned(),
    };
    let ctx_text = format_tokens(model.context_tokens);
    let max_out_text = options
        .max_output_tokens
        .map(format_tokens)
        .unwrap_or_else(|| "8192".to_owned());

    fn update_def(on_action: EventHandler<ModelAction>, next: ModelDef) {
        on_action.call(ModelAction::Update(to_value(&next)));
    }
    fn update_opts(on_action: EventHandler<ModelAction>, id: &str, next: ModelOptions) {
        on_action.call(ModelAction::SetModelOptions(id.to_owned(), next));
    }

    rsx! {
        li { class: "rounded-xl border border-[var(--border-c)] bg-[var(--surface-2)] p-3", "data-role": "model-card", "data-id": "{model.id}",
            if editing {
                // Expanded layout matching screenshot 1: [Model ID] [Display name] v Trash
                div { class: "flex flex-col gap-3", "data-role": "model-edit-form",
                    div { class: "flex flex-wrap items-center gap-2",
                        input {
                            class: "min-w-0 flex-1 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-1.5 font-mono text-sm text-[var(--text)]",
                            r#type: "text",
                            "aria-label": t("models.model_id_label"),
                            placeholder: "Model ID",
                            "data-role": "model-id-input",
                            value: "{model.model_id}",
                            oninput: {
                                let m = model.clone();
                                move |e| {
                                    let mut next = m.clone();
                                    next.model_id = e.value();
                                    update_def(on_action, next);
                                }
                            },
                        }
                        input {
                            class: "min-w-0 flex-1 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-1.5 text-sm text-[var(--text)]",
                            r#type: "text",
                            "aria-label": t("models.display_name_label"),
                            placeholder: "Display name",
                            "data-role": "model-name-input",
                            value: "{model.name}",
                            oninput: {
                                let m = model.clone();
                                move |e| {
                                    let mut next = m.clone();
                                    next.name = e.value();
                                    update_def(on_action, next);
                                }
                            },
                        }
                        if is_saved {
                            button { class: BUTTON, r#type: "button", disabled: testing, "data-role": "model-test",
                                "aria-label": format!("{} {name}", t("models.test")),
                                onclick: move |_| on_action.call(ModelAction::Test(id_test.clone())), {t("models.test")} }
                        }
                        button {
                            class: ICON_BUTTON,
                            r#type: "button",
                            "data-role": "model-edit",
                            "aria-expanded": "true",
                            "aria-label": format!("{} {name}", t("models.done")),
                            title: t("models.done"),
                            onclick: move |_| on_action.call(ModelAction::Edit(id_edit.clone())),
                            {chevron(true)}
                        }
                        button {
                            class: ICON_BUTTON,
                            r#type: "button",
                            "data-role": "model-remove",
                            "aria-label": format!("{} {name}", t("models.remove")),
                            title: t("models.remove"),
                            onclick: move |_| on_action.call(ModelAction::AskRemove(id_remove.clone())),
                            {trash_icon()}
                        }
                    }

                    // Context window & Max output tokens
                    div { class: "grid gap-3 sm:grid-cols-2",
                        label { class: "flex flex-col gap-1 text-xs",
                            span { class: "text-[var(--text-muted)]", {t("models.context_window")} }
                            input {
                                class: "w-full rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-1.5 text-sm text-[var(--text)]",
                                r#type: "text",
                                "data-role": "model-context",
                                value: "{ctx_text}",
                                onchange: {
                                    let m = model.clone();
                                    move |e| {
                                        if let Some(n) = parse_tokens(&e.value()) {
                                            let mut next = m.clone();
                                            next.context_tokens = n;
                                            update_def(on_action, next);
                                        }
                                    }
                                },
                            }
                        }
                        label { class: "flex flex-col gap-1 text-xs",
                            span { class: "text-[var(--text-muted)]", {t("models.max_output_tokens")} }
                            input {
                                class: "w-full rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-1.5 text-sm text-[var(--text)]",
                                r#type: "text",
                                placeholder: "8192",
                                "data-role": "model-max-output",
                                value: "{max_out_text}",
                                onchange: {
                                    let id = model.id.clone();
                                    let opts = options.clone();
                                    move |e| {
                                        let raw = e.value();
                                        let mut next = opts.clone();
                                        next.max_output_tokens = if raw.trim().is_empty() {
                                            None
                                        } else {
                                            parse_tokens(&raw).or(next.max_output_tokens)
                                        };
                                        update_opts(on_action, &id, next);
                                    }
                                },
                            }
                        }
                    }

                    // Input types: [x] Text [ ] Image
                    div { class: "flex flex-col gap-1.5",
                        span { class: "text-xs text-[var(--text-muted)]", {t("models.input_types")} }
                        div { class: "flex flex-wrap items-center gap-4 text-sm",
                            label { class: "inline-flex items-center gap-2",
                                input {
                                    r#type: "checkbox",
                                    "data-role": "model-input-text",
                                    checked: options.input_text,
                                    onchange: {
                                        let id = model.id.clone();
                                        let opts = options.clone();
                                        move |_| {
                                            let mut next = opts.clone();
                                            next.input_text = !next.input_text;
                                            update_opts(on_action, &id, next);
                                        }
                                    },
                                }
                                {t("models.input_text")}
                            }
                            label { class: "inline-flex items-center gap-2",
                                input {
                                    r#type: "checkbox",
                                    "data-role": "model-input-image",
                                    checked: options.input_image,
                                    onchange: {
                                        let id = model.id.clone();
                                        let opts = options.clone();
                                        move |_| {
                                            let mut next = opts.clone();
                                            next.input_image = !next.input_image;
                                            update_opts(on_action, &id, next);
                                        }
                                    },
                                }
                                {t("models.input_image")}
                            }
                        }
                    }

                    // Reasoning levels: label + ? + switch, and level table when ON
                    div { class: "flex flex-col gap-2",
                        div { class: "flex items-center justify-between gap-2",
                            div { class: "flex items-center gap-2",
                                span { class: "text-xs font-medium text-[var(--text-muted)]", {t("models.reasoning_levels")} }
                                button {
                                    class: "inline-flex h-4 w-4 items-center justify-center rounded-full border border-[var(--border-c)] text-[10px] text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]",
                                    r#type: "button",
                                    "aria-label": t("models.reasoning_help"),
                                    "aria-expanded": "{show_reasoning_tip}",
                                    title: t("models.reasoning_tip"),
                                    "data-role": "reasoning-help",
                                    onclick: move |_| on_action.call(ModelAction::ToggleReasoningTip),
                                    "?"
                                }
                            }
                            button {
                                class: if options.reasoning_enabled {
                                    "relative inline-flex h-5 w-10 items-center rounded-full bg-[var(--accent-c)] p-0.5 transition-colors"
                                } else {
                                    "relative inline-flex h-5 w-10 items-center rounded-full border border-[var(--border-c)] bg-[var(--surface)] p-0.5 transition-colors"
                                },
                                r#type: "button",
                                role: "switch",
                                "aria-checked": "{options.reasoning_enabled}",
                                "aria-label": t("models.reasoning_levels"),
                                "data-role": "reasoning-toggle",
                                onclick: {
                                    let id = model.id.clone();
                                    let opts = options.clone();
                                    move |_| {
                                        let mut next = opts.clone();
                                        next.reasoning_enabled = !next.reasoning_enabled;
                                        update_opts(on_action, &id, next);
                                    }
                                },
                                span {
                                    class: if options.reasoning_enabled {
                                        "ml-auto block h-4 w-4 rounded-full bg-[var(--accent-fg)]"
                                    } else {
                                        "block h-4 w-4 rounded-full bg-[var(--text-muted)]"
                                    },
                                }
                            }
                        }
                        if show_reasoning_tip {
                            p { class: "text-xs text-[var(--text-muted)]", "data-role": "reasoning-tip", {t("models.reasoning_tip")} }
                        }
                        if options.reasoning_enabled {
                            div { class: "flex flex-col gap-2", "data-role": "reasoning-table",
                                label { class: "flex items-center justify-between gap-2 text-xs",
                                    span { class: "text-[var(--text-muted)]", {t("models.reasoning_active")} }
                                    select {
                                        class: "rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-1 text-xs text-[var(--text)]",
                                        "data-role": "reasoning-default",
                                        onchange: {
                                            let id = model.id.clone();
                                            let opts = options.clone();
                                            move |e| {
                                                let mut next = opts.clone();
                                                let v = e.value();
                                                next.reasoning_level = (!v.is_empty()).then_some(v);
                                                update_opts(on_action, &id, next);
                                            }
                                        },
                                        {
                                            let active_level = options
                                                .reasoning_level
                                                .as_deref()
                                                .or_else(|| options.reasoning_levels.first().map(|r| r.level.as_str()))
                                                .unwrap_or("");
                                            rsx! {
                                                for row in options.reasoning_levels.iter() {
                                                    option {
                                                        key: "{row.level}",
                                                        value: "{row.level}",
                                                        selected: active_level == row.level,
                                                        "{row.level}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                div { class: "grid grid-cols-2 gap-2 text-xs text-[var(--text-muted)]",
                                    span { {t("models.reasoning_level")} }
                                    span { {t("models.reasoning_api_value")} }
                                }
                                for (idx, row) in options.reasoning_levels.iter().enumerate() {
                                    div { key: "{idx}", class: "flex items-center gap-2", "data-role": "reasoning-row",
                                        select {
                                            class: "min-w-0 flex-1 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-1.5 text-sm text-[var(--text)]",
                                            "aria-label": format!("{} {}", t("models.reasoning_level"), idx + 1),
                                            "data-role": "reasoning-level-select",
                                            onchange: {
                                                let id = model.id.clone();
                                                let opts = options.clone();
                                                move |e| {
                                                    let mut next = opts.clone();
                                                    if let Some(item) = next.reasoning_levels.get_mut(idx) {
                                                        item.level = e.value();
                                                    }
                                                    update_opts(on_action, &id, next);
                                                }
                                            },
                                            for lv in REASONING_LEVELS {
                                                option { key: "{lv}", value: "{lv}", selected: row.level == lv, "{lv}" }
                                            }
                                        }
                                        input {
                                            class: "min-w-0 flex-1 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-1.5 text-sm text-[var(--text)]",
                                            r#type: "text",
                                            "aria-label": format!("{} {}", t("models.reasoning_api_value"), idx + 1),
                                            "data-role": "reasoning-api-input",
                                            value: "{row.api_value}",
                                            oninput: {
                                                let id = model.id.clone();
                                                let opts = options.clone();
                                                move |e| {
                                                    let mut next = opts.clone();
                                                    if let Some(item) = next.reasoning_levels.get_mut(idx) {
                                                        item.api_value = e.value();
                                                    }
                                                    update_opts(on_action, &id, next);
                                                }
                                            },
                                        }
                                        button {
                                            class: ICON_BUTTON,
                                            r#type: "button",
                                            "aria-label": format!("{} {}", t("models.remove_level"), idx + 1),
                                            title: t("models.remove_level"),
                                            "data-role": "reasoning-remove",
                                            onclick: {
                                                let id = model.id.clone();
                                                let opts = options.clone();
                                                move |_| {
                                                    let mut next = opts.clone();
                                                    if idx < next.reasoning_levels.len() {
                                                        next.reasoning_levels.remove(idx);
                                                        update_opts(on_action, &id, next);
                                                    }
                                                }
                                            },
                                            {trash_icon()}
                                        }
                                    }
                                }
                                button {
                                    class: "self-start rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-1 text-xs hover:bg-[var(--hover-bg)]",
                                    r#type: "button",
                                    "data-role": "reasoning-add",
                                    onclick: {
                                        let id = model.id.clone();
                                        let opts = options.clone();
                                        move |_| {
                                            let mut next = opts.clone();
                                            let pick = REASONING_LEVELS
                                                .iter()
                                                .find(|l| !next.reasoning_levels.iter().any(|r| r.level == **l))
                                                .copied()
                                                .unwrap_or("medium");
                                            next.reasoning_levels.push(ReasoningLevel {
                                                level: pick.to_owned(),
                                                api_value: pick.to_owned(),
                                            });
                                            update_opts(on_action, &id, next);
                                        }
                                    },
                                    "+ {t(\"models.add_level\")}"
                                }
                            }
                        }
                    }

                    // Cache prices and lifetime (G12 items 27); empty price is the input price.
                    div { class: "grid gap-3 border-t border-[var(--border-c)] pt-2 sm:grid-cols-4",
                        CacheCell {
                            label: t("models.price_cache_read"),
                            role: "model-price-cache-read",
                            value: options.price_cache_read.map(|v| v.to_string()).unwrap_or_default(),
                            on_change: {
                                let (o, id) = (options.clone(), model.id.clone());
                                move |s: String| {
                                    let mut next = o.clone();
                                    next.price_cache_read = s.trim().parse().ok();
                                    update_opts(on_action, &id, next);
                                }
                            },
                        }
                        CacheCell {
                            label: t("models.price_cache_write_5m"),
                            role: "model-price-cache-write-5m",
                            value: options.price_cache_write_5m.map(|v| v.to_string()).unwrap_or_default(),
                            on_change: {
                                let (o, id) = (options.clone(), model.id.clone());
                                move |s: String| {
                                    let mut next = o.clone();
                                    next.price_cache_write_5m = s.trim().parse().ok();
                                    update_opts(on_action, &id, next);
                                }
                            },
                        }
                        CacheCell {
                            label: t("models.price_cache_write_1h"),
                            role: "model-price-cache-write-1h",
                            value: options.price_cache_write_1h.map(|v| v.to_string()).unwrap_or_default(),
                            on_change: {
                                let (o, id) = (options.clone(), model.id.clone());
                                move |s: String| {
                                    let mut next = o.clone();
                                    next.price_cache_write_1h = s.trim().parse().ok();
                                    update_opts(on_action, &id, next);
                                }
                            },
                        }
                        CacheCell {
                            label: t("models.cache_ttl_min"),
                            role: "model-cache-ttl",
                            value: options.cache_ttl_min.map(|v| v.to_string()).unwrap_or_default(),
                            on_change: {
                                let (o, id) = (options.clone(), model.id.clone());
                                move |s: String| {
                                    let mut next = o.clone();
                                    next.cache_ttl_min = s.trim().parse().ok();
                                    update_opts(on_action, &id, next);
                                }
                            },
                        }
                    }

                    // Pricing & parallelism
                    div { class: "grid gap-3 border-t border-[var(--border-c)] pt-2 sm:grid-cols-3",
                        label { class: "flex flex-col gap-1 text-xs",
                            span { class: "text-[var(--text-muted)]", {t("models.price_in")} }
                            input {
                                class: "w-full rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-1.5 text-sm text-[var(--text)]",
                                r#type: "number",
                                step: "any",
                                min: "0",
                                "data-role": "model-price-in",
                                value: "{model.price_in}",
                                onchange: {
                                    let m = model.clone();
                                    move |e| {
                                        if let Ok(v) = e.value().trim().parse::<f64>() {
                                            let mut next = m.clone();
                                            next.price_in = v;
                                            update_def(on_action, next);
                                        }
                                    }
                                },
                            }
                        }
                        label { class: "flex flex-col gap-1 text-xs",
                            span { class: "text-[var(--text-muted)]", {t("models.price_out")} }
                            input {
                                class: "w-full rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-1.5 text-sm text-[var(--text)]",
                                r#type: "number",
                                step: "any",
                                min: "0",
                                "data-role": "model-price-out",
                                value: "{model.price_out}",
                                onchange: {
                                    let m = model.clone();
                                    move |e| {
                                        if let Ok(v) = e.value().trim().parse::<f64>() {
                                            let mut next = m.clone();
                                            next.price_out = v;
                                            update_def(on_action, next);
                                        }
                                    }
                                },
                            }
                        }
                        label { class: "flex flex-col gap-1 text-xs",
                            span { class: "text-[var(--text-muted)]", {t("models.max_parallel")} }
                            input {
                                class: "w-full rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-1.5 text-sm text-[var(--text)]",
                                r#type: "number",
                                min: "1",
                                "data-role": "model-parallel",
                                value: "{model.max_parallel}",
                                onchange: {
                                    let m = model.clone();
                                    move |e| {
                                        if let Ok(v) = e.value().trim().parse::<u32>() {
                                            let mut next = m.clone();
                                            next.max_parallel = v.max(1);
                                            update_def(on_action, next);
                                        }
                                    }
                                },
                            }
                        }
                    }
                }
            } else {
                // Collapsed summary row
                div { class: "flex flex-wrap items-center justify-between gap-2",
                    div { class: "min-w-0",
                        div { class: "flex flex-wrap items-center gap-2",
                            span { class: "font-semibold text-[var(--text)]", "data-role": "model-name", {model.name.as_str()} }
                            span { class: "rounded border border-[var(--border-c)] px-1.5 py-0.5 font-mono text-xs text-[var(--text-muted)]", {model.model_id.as_str()} }
                            if options.input_image {
                                span { class: "rounded border border-[var(--border-c)] px-1.5 py-0.5 text-xs text-[var(--text-muted)]", {t("models.input_image")} }
                            }
                            if options.reasoning_enabled {
                                span { class: "rounded border border-[var(--border-c)] px-1.5 py-0.5 text-xs text-[var(--text-muted)]", {t("models.reasoning_levels")} }
                            }
                        }
                        p { class: "mt-1 text-xs text-[var(--text-muted)]",
                            {format!("{ctx_text} · ${} / ${} · {} · {} {}", model.price_in, model.price_out, key_label, model.max_parallel, t("models.parallel"))}
                        }
                    }
                    div { class: "flex flex-wrap items-center gap-1.5",
                        if is_saved {
                            button { class: BUTTON, r#type: "button", disabled: testing, "data-role": "model-test",
                                "aria-label": format!("{} {name}", t("models.test")),
                                onclick: move |_| on_action.call(ModelAction::Test(id_test.clone())), {t("models.test")} }
                        }
                        button {
                            class: ICON_BUTTON,
                            r#type: "button",
                            "data-role": "model-edit",
                            "aria-expanded": "false",
                            "aria-label": format!("{} {name}", t("models.edit")),
                            title: t("models.edit"),
                            onclick: move |_| on_action.call(ModelAction::Edit(id_edit.clone())),
                            {chevron(false)}
                        }
                        button {
                            class: ICON_BUTTON,
                            r#type: "button",
                            "data-role": "model-remove",
                            "aria-label": format!("{} {name}", t("models.remove")),
                            title: t("models.remove"),
                            onclick: move |_| on_action.call(ModelAction::AskRemove(id_remove.clone())),
                            {trash_icon()}
                        }
                    }
                }
            }
            if testing {
                p { class: "mt-2 text-xs", role: "status", "data-role": "model-result", {t("models.testing")} }
            } else if let Some(r) = result {
                p { class: "mt-2 text-xs", role: "status", "data-role": "model-result", "data-result": result_kind(&r), {result_text(&r)} }
            }
        }
    }
}

fn result_kind(r: &ConnectResult) -> &'static str {
    match r {
        ConnectResult::Connected => "connected",
        ConnectResult::Failed(_) => "failed",
        ConnectResult::MissingEnv(_) => "missing-env",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::command::add_model;
    use ahw_core::secrets::{MemStore, SecretError, key_name};

    const KEY: &str = "sk-e27-never-on-screen";

    fn def(id: &str, key_env: &str) -> ModelDef {
        ModelDef {
            id: id.to_owned(),
            name: format!("Model {id}"),
            kind: ModelKind::OpenAi,
            model_id: "gpt-x".to_owned(),
            endpoint: "https://api.openai.com/v1".to_owned(),
            key_env: key_env.to_owned(),
            price_in: 1.0,
            price_out: 2.0,
            context_tokens: 128_000,
            max_parallel: 1,
        }
    }

    #[component]
    fn Frame(view: ModelsView) -> Element {
        rsx! { ModelsPage { view, on_action: |_| {} } }
    }

    fn html(view: &ModelsView) -> String {
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { view: view.clone() });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    struct Refusing;

    impl SecretStore for Refusing {
        fn get(&self, _: &str) -> Result<Option<String>, SecretError> {
            Ok(None)
        }
        fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
            Err(SecretError("bị chính sách chặn".into()))
        }
        fn delete(&self, _: &str) -> Result<bool, SecretError> {
            Ok(false)
        }
    }

    struct Fixture {
        _dir: tempfile::TempDir,
        ctl: ModelsController,
        store: Arc<dyn SecretStore>,
        _reg: ahw_core::context::Registration,
    }

    fn fixture_with(store: Arc<dyn SecretStore>) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let models = Models::open(dir.path().join("models.json"));
        for (id, var) in [("m1", "E27_VAR"), ("m2", "E27_SET"), ("m3", "")] {
            add_model(&models, def(id, var)).unwrap();
        }
        let ctx = Context::new();
        let _reg = secrets::provide(&ctx, store.clone());
        let ctl = ModelsController::new(models, dir.path().join("workflows"), ctx)
            .with_env(|n| (n == "E27_SET").then(|| "from-env".to_owned()));
        Fixture {
            _dir: dir,
            ctl,
            store,
            _reg,
        }
    }

    fn fixture() -> Fixture {
        fixture_with(Arc::new(MemStore::default()))
    }

    fn card(h: &str, id: &str) -> String {
        let from = &h[h.find(&format!("data-id=\"{id}\"")).unwrap()..];
        let end = from.find("</li>").unwrap();
        from[..end].to_owned()
    }

    #[test]
    fn token_formatting_and_parsing_round_trips() {
        assert_eq!(format_tokens(1_000_000), "1M");
        assert_eq!(format_tokens(128_000), "128K");
        assert_eq!(format_tokens(8_192), "8192");
        assert_eq!(parse_tokens("1M"), Some(1_000_000));
        assert_eq!(parse_tokens("128k"), Some(128_000));
        assert_eq!(parse_tokens("8,192"), Some(8_192));
        assert_eq!(parse_tokens("0"), None);
    }

    #[test]
    fn provider_catalog_fills_defaults_and_detects_env() {
        let mut f = fixture();
        f.ctl
            .act(ModelAction::SelectProvider("deepseek".to_owned()));
        assert_eq!(f.ctl.view.endpoint, "https://api.deepseek.com/v1");
        assert_eq!(f.ctl.view.key_env, "DEEPSEEK_API_KEY");
        assert!(!f.ctl.view.env_present);

        f.ctl
            .act(ModelAction::SelectProvider("anthropic".to_owned()));
        assert_eq!(f.ctl.view.kind, ModelKind::Anthropic);
        assert_eq!(f.ctl.view.key_env, "ANTHROPIC_API_KEY");
    }

    #[test]
    fn fetch_models_populates_picker_and_passes_key() {
        let dir = tempfile::tempdir().unwrap();
        let models = Models::open(dir.path().join("models.json"));
        let ctx = Context::new();
        let mut ctl = ModelsController::new(models, dir.path().join("workflows"), ctx)
            .with_fetcher(|kind, ep, key| {
                assert_eq!(kind, ModelKind::OpenAi);
                assert_eq!(ep, "https://api.openai.com/v1");
                assert_eq!(key, Some(KEY));
                Ok(vec!["gpt-4o".into(), "gpt-4.1".into()])
            });
        ctl.act(ModelAction::SetProviderKey(Secret::new(KEY.into())));
        ctl.act(ModelAction::FetchModels);
        assert_eq!(ctl.view.fetched_models, ["gpt-4o", "gpt-4.1"]);
        assert!(ctl.view.add_open);
        let h = html(&ctl.view);
        assert!(h.contains("data-role=\"fetched-pick\""));
        assert!(!h.contains(KEY));
    }

    #[test]
    fn expanded_model_saves_output_tokens_input_types_reasoning_and_retry_policy() {
        let mut f = fixture();
        f.ctl.act(ModelAction::Edit("m1".to_owned()));
        let mut opts = f.ctl.view.options_of("m1");
        opts.max_output_tokens = Some(64_000);
        opts.input_image = true;
        opts.reasoning_enabled = true;
        opts.reasoning_level = Some("high".into());
        f.ctl
            .act(ModelAction::SetModelOptions("m1".to_owned(), opts));
        f.ctl
            .act(ModelAction::SetRetryPolicy(RetryPolicy::AllErrors));
        assert!(f.ctl.view.dirty());
        let h = html(&f.ctl.view);
        for role in [
            "model-id-input",
            "model-name-input",
            "model-context",
            "model-max-output",
            "model-input-text",
            "model-input-image",
            "reasoning-toggle",
            "reasoning-table",
            "reasoning-default",
            "reasoning-add",
        ] {
            assert!(h.contains(&format!("data-role=\"{role}\"")), "{role}");
        }
        f.ctl.act(ModelAction::Apply);
        assert!(f.ctl.view.error.is_none());
        let saved = f.ctl.models.load_options();
        let m1 = saved.get("m1").unwrap();
        assert_eq!(m1.max_output_tokens, Some(64_000));
        assert!(m1.input_image);
        assert!(m1.reasoning_enabled);
        assert_eq!(m1.reasoning_level.as_deref(), Some("high"));
        assert_eq!(m1.retry_policy, RetryPolicy::AllErrors);
    }

    #[test]
    fn add_catalog_and_apply_saves_model_and_key_cancel_discards() {
        let mut f = fixture();
        f.ctl
            .act(ModelAction::SelectProvider("deepseek".to_owned()));
        f.ctl
            .act(ModelAction::AddCatalogModel(PROVIDERS[2].catalog[0]));
        f.ctl
            .act(ModelAction::SetProviderKey(Secret::new(KEY.into())));
        assert!(f.ctl.view.dirty());

        // Cancel discards pending model and typed key.
        f.ctl.act(ModelAction::Cancel);
        assert!(!f.ctl.view.dirty());
        assert_eq!(f.ctl.view.saved_models.len(), 3);

        // Add again and Apply persists both model and key.
        f.ctl
            .act(ModelAction::AddCatalogModel(PROVIDERS[2].catalog[0]));
        f.ctl
            .act(ModelAction::SetProviderKey(Secret::new(KEY.into())));
        f.ctl.act(ModelAction::Apply);
        assert!(f.ctl.view.error.is_none(), "{:?}", f.ctl.view.error);
        assert!(!f.ctl.view.dirty());
        assert_eq!(f.ctl.view.saved_models.len(), 4);
        assert_eq!(
            f.store.get(&key_name("deepseek-chat")).unwrap().as_deref(),
            Some(KEY)
        );
        let h = html(&f.ctl.view);
        assert!(!h.contains(KEY), "saved key never renders");
        assert!(!format!("{:?}", f.ctl.view).contains(KEY));
    }

    #[test]
    fn refusing_store_surfaces_error_and_redacts_key() {
        let mut f = fixture_with(Arc::new(Refusing));
        f.ctl
            .act(ModelAction::SetProviderKey(Secret::new(KEY.into())));
        f.ctl.act(ModelAction::Apply);
        let why = f.ctl.view.error.clone().unwrap();
        assert!(
            why.contains("bị chính sách chặn") && !why.contains(KEY),
            "{why}"
        );
    }

    #[test]
    fn show_and_delete_saved_key_ask_first_and_auto_hide() {
        let mut f = fixture();
        f.store.set(&key_name("m1"), KEY).unwrap();
        f.ctl.refresh();

        f.ctl.act(ModelAction::AskReveal("m1".to_owned()));
        let h = html(&f.ctl.view);
        assert!(h.contains("data-role=\"key-reveal-confirm\"") && !h.contains(KEY));
        f.ctl.act(ModelAction::ConfirmReveal);
        let h = html(&f.ctl.view);
        assert!(h.contains(KEY) && h.contains(t("models.key_hides")));

        f.ctl.tick(Instant::now() + REVEAL);
        assert!(f.ctl.view.revealed.is_none());

        f.ctl.act(ModelAction::AskDeleteKey("m1".to_owned()));
        assert!(html(&f.ctl.view).contains("data-role=\"key-delete-confirm\""));
        f.ctl.act(ModelAction::ConfirmDeleteKey);
        assert_eq!(f.store.get(&key_name("m1")).unwrap(), None);
    }

    #[test]
    fn e27_01_the_card_says_where_the_key_comes_from() {
        let mut f = fixture();
        // No saved key: nothing to show or delete (the buttons are in the shared API-key area).
        let h = html(&f.ctl.view);
        assert!(!h.contains("data-role=\"key-reveal\"") && !h.contains("data-role=\"key-delete\""));

        f.store.set(&key_name("m3"), KEY).unwrap();
        f.ctl.refresh();
        let h = html(&f.ctl.view);
        assert!(card(&h, "m1").contains(t("models.key_missing")));
        assert!(card(&h, "m2").contains(&format!("{} E27_SET", t("models.key_env"))));
        assert!(card(&h, "m3").contains(t("models.key_stored")));

        // A saved key under a set variable: the variable wins, and the card says both.
        f.store.set(&key_name("m2"), KEY).unwrap();
        f.ctl.refresh();
        assert!(card(&html(&f.ctl.view), "m2").contains(t("models.key_also_stored")));
    }

    #[test]
    fn e27_02_a_key_is_typed_in_a_box_that_hides_it_and_is_saved_in_the_store() {
        let mut f = fixture();
        let h = html(&f.ctl.view);
        let open = &h[h.find("data-role=\"provider-key-input\"").unwrap()..];
        let input = &h[h[..h.len() - open.len()].rfind("<input").unwrap()..];
        let input = &input[..input.find('>').unwrap()];
        assert!(input.contains("type=\"password\""), "{input}");
        crate::a11y::assert_controls_named(&h);

        f.ctl.act(ModelAction::SetProviderKey(Secret::new(format!(
            " {KEY}\n"
        ))));
        f.ctl.act(ModelAction::Apply);
        assert!(f.ctl.view.error.is_none(), "{:?}", f.ctl.view.error);
        assert!(!f.ctl.view.has_pending_key);
        assert_eq!(f.store.get(&key_name("m1")).unwrap().as_deref(), Some(KEY));
        let h = html(&f.ctl.view);
        assert!(card(&h, "m1").contains(t("models.key_stored")));
        assert!(!h.contains(KEY), "a saved key is not on the page");
        assert!(!format!("{:?}", f.ctl.view).contains(KEY));
        assert!(
            !format!("{:?}", ModelAction::SetProviderKey(Secret::new(KEY.into()))).contains(KEY)
        );
    }

    #[test]
    fn e27_03_an_empty_key_or_a_failing_store_shows_the_reason_and_saves_nothing() {
        let mut f = fixture();
        f.ctl
            .act(ModelAction::SetProviderKey(Secret::new("   ".into())));
        f.ctl.act(ModelAction::Apply);
        assert!(
            f.ctl
                .view
                .error
                .as_deref()
                .is_some_and(|e| e.contains("trống")),
            "{:?}",
            f.ctl.view.error
        );
        assert_eq!(f.store.get(&key_name("m1")).unwrap(), None);

        let mut f = fixture_with(Arc::new(Refusing));
        f.ctl
            .act(ModelAction::SetProviderKey(Secret::new(KEY.into())));
        f.ctl.act(ModelAction::Apply);
        let why = f.ctl.view.error.clone().unwrap();
        assert!(
            why.contains("bị chính sách chặn") && !why.contains(KEY),
            "{why}"
        );
        assert!(
            f.ctl.view.has_pending_key,
            "the typed key stays pending to try again"
        );
    }

    #[test]
    fn e27_04_show_asks_first_then_shows_for_five_seconds_and_covers_again() {
        let mut f = fixture();
        f.store.set(&key_name("m1"), KEY).unwrap();
        f.ctl.refresh();

        f.ctl.act(ModelAction::AskReveal("m1".to_owned()));
        let h = html(&f.ctl.view);
        assert!(h.contains("data-role=\"key-reveal-confirm\"") && !h.contains(KEY));
        assert!(f.ctl.view.revealed.is_none());
        crate::a11y::assert_controls_named(&h);

        f.ctl.act(ModelAction::CancelReveal);
        assert!(f.ctl.view.ask_reveal.is_none() && f.ctl.view.revealed.is_none());

        f.ctl.act(ModelAction::AskReveal("m1".to_owned()));
        f.ctl.act(ModelAction::ConfirmReveal);
        let h = html(&f.ctl.view);
        assert!(h.contains(KEY) && h.contains(t("models.key_hides")));
        assert!(!card(&h, "m3").contains(KEY));
        assert!(
            !format!("{:?}", f.ctl.view).contains(KEY),
            "Debug never prints a key"
        );

        f.ctl.tick(Instant::now());
        assert!(
            f.ctl.view.revealed.is_some(),
            "not covered before 5 seconds"
        );
        f.ctl.tick(Instant::now() + REVEAL);
        assert!(f.ctl.view.revealed.is_none());
        assert!(!html(&f.ctl.view).contains(KEY));
        assert_eq!(REVEAL, Duration::from_secs(5));
    }

    #[test]
    fn e27_05_a_shown_key_is_covered_at_once_by_hide_and_by_deleting_it() {
        let mut f = fixture();
        f.store.set(&key_name("m1"), KEY).unwrap();
        f.ctl.refresh();
        for cover in [
            ModelAction::HideKey,
            ModelAction::AskDeleteKey("m1".to_owned()),
        ] {
            f.ctl.act(ModelAction::AskReveal("m1".to_owned()));
            f.ctl.act(ModelAction::ConfirmReveal);
            assert!(f.ctl.view.revealed.is_some());
            f.ctl.act(cover);
            if f.ctl.view.ask_delete_key.is_some() {
                f.ctl.act(ModelAction::ConfirmDeleteKey);
            }
            assert!(f.ctl.view.revealed.is_none());
        }
        assert_eq!(f.store.get(&key_name("m1")).unwrap(), None);
    }

    #[test]
    fn e27_06_delete_key_asks_first_and_cancel_keeps_the_key() {
        let mut f = fixture();
        f.store.set(&key_name("m1"), KEY).unwrap();
        f.ctl.refresh();
        f.ctl.act(ModelAction::AskDeleteKey("m1".to_owned()));
        let h = html(&f.ctl.view);
        assert!(h.contains("data-role=\"key-delete-confirm\""));
        crate::a11y::assert_controls_named(&h);
        assert!(
            f.store.get(&key_name("m1")).unwrap().is_some(),
            "nothing deleted yet"
        );

        f.ctl.act(ModelAction::CancelDeleteKey);
        assert!(f.store.get(&key_name("m1")).unwrap().is_some());

        f.ctl.act(ModelAction::AskDeleteKey("m1".to_owned()));
        f.ctl.act(ModelAction::ConfirmDeleteKey);
        assert_eq!(f.store.get(&key_name("m1")).unwrap(), None);
        assert!(card(&html(&f.ctl.view), "m1").contains(t("models.key_missing")));
    }

    #[test]
    fn e27_07_removing_a_model_says_its_saved_key_goes_too_and_deletes_it() {
        let mut f = fixture();
        f.store.set(&key_name("m1"), KEY).unwrap();
        f.store.set(&key_name("m3"), "other-key").unwrap();
        f.ctl.refresh();

        f.ctl.act(ModelAction::AskRemove("m1".to_owned()));
        assert!(html(&f.ctl.view).contains(t("models.confirm_key")));
        f.ctl.act(ModelAction::CancelRemove);
        assert!(
            f.store.get(&key_name("m1")).unwrap().is_some(),
            "asking deletes nothing"
        );

        // A model with no saved key does not claim one is deleted.
        f.ctl.act(ModelAction::AskRemove("m2".to_owned()));
        assert!(!html(&f.ctl.view).contains(t("models.confirm_key")));
        f.ctl.act(ModelAction::CancelRemove);

        f.ctl.act(ModelAction::AskRemove("m1".to_owned()));
        f.ctl.act(ModelAction::ConfirmRemove);
        assert_eq!(f.store.get(&key_name("m1")).unwrap(), None);
        assert!(f.store.get(&key_name("m3")).unwrap().is_some());
        assert_eq!(f.ctl.view.models.len(), 2);

        // Undo brings the model back and says it has no key.
        f.ctl.undo();
        assert_eq!(f.ctl.view.models.len(), 3);
        assert!(card(&html(&f.ctl.view), "m1").contains(t("models.key_missing")));
    }

    #[test]
    fn e27_08_every_key_control_has_a_name() {
        let mut f = fixture();
        f.store.set(&key_name("m1"), KEY).unwrap();
        f.ctl.refresh();
        f.ctl.act(ModelAction::AskReveal("m1".to_owned()));
        f.ctl.act(ModelAction::AskDeleteKey("m1".to_owned()));
        let h = html(&f.ctl.view);
        crate::a11y::assert_controls_named(&h);
        let at = |role: &str| h.find(&format!("data-role=\"{role}\"")).unwrap();
        assert!(at("provider-key-input") < at("key-reveal"));
        assert!(at("key-reveal") < at("key-delete"));
        assert!(at("key-delete") < at("key-reveal-confirm"));
        assert!(at("key-reveal-confirm") < at("key-delete-confirm"));
        assert!(at("key-delete-confirm") < at("model-remove"));
    }

    #[test]
    fn custom_models_do_not_bleed_endpoint_key_env_or_stored_keys() {
        let dir = tempfile::tempdir().unwrap();
        let models = Models::open(dir.path().join("models.json"));
        let mut c1 = def("c1", "KEY_A");
        c1.endpoint = "https://server-a.example/v1".into();
        let mut c2 = def("c2", "KEY_B");
        c2.endpoint = "https://server-b.example/v1".into();
        let mut c3 = def("c3", "");
        c3.endpoint = String::new();
        for m in [c1, c2, c3] {
            add_model(&models, m).unwrap();
        }
        let ctx = Context::new();
        let store = Arc::new(MemStore::default());
        let _reg = secrets::provide(&ctx, store.clone());
        store.set(&key_name("c1"), "secret-a").unwrap();
        store.set(&key_name("c2"), "secret-b").unwrap();
        store.set(&key_name("c3"), "secret-c").unwrap();

        let mut ctl = ModelsController::new(models, dir.path().join("workflows"), ctx);
        ctl.act(ModelAction::SelectProvider("custom-openai".into()));

        // Changing endpoint/key_env in Advanced for custom-openai must NOT overwrite other custom models.
        ctl.act(ModelAction::SetEndpoint(
            "https://server-new.example/v1".into(),
        ));
        ctl.act(ModelAction::SetKeyEnv("KEY_NEW".into()));
        ctl.act(ModelAction::AddCustomModel("m-new".into()));
        ctl.act(ModelAction::SetProviderKey(Secret::new(
            "secret-new".into(),
        )));
        ctl.act(ModelAction::Apply);
        assert!(ctl.view.error.is_none(), "{:?}", ctl.view.error);

        let saved = ctl.models.list().unwrap();
        let by_id = |id: &str| saved.iter().find(|m| m.id == id).unwrap().clone();
        assert_eq!(by_id("c1").endpoint, "https://server-a.example/v1");
        assert_eq!(by_id("c1").key_env, "KEY_A");
        assert_eq!(by_id("c2").endpoint, "https://server-b.example/v1");
        assert_eq!(by_id("c2").key_env, "KEY_B");
        assert_eq!(by_id("c3").endpoint, "");
        assert_eq!(by_id("c3").key_env, "");

        // Saving key for the new model must NOT overwrite c1/c2/c3 keys.
        assert_eq!(
            store.get(&key_name("c1")).unwrap().as_deref(),
            Some("secret-a")
        );
        assert_eq!(
            store.get(&key_name("c2")).unwrap().as_deref(),
            Some("secret-b")
        );
        assert_eq!(
            store.get(&key_name("c3")).unwrap().as_deref(),
            Some("secret-c")
        );
        assert_eq!(
            store.get(&key_name("m-new")).unwrap().as_deref(),
            Some("secret-new")
        );

        // Deleting key for one custom model must NOT delete keys of other custom models.
        ctl.act(ModelAction::AskDeleteKey("c1".into()));
        ctl.act(ModelAction::ConfirmDeleteKey);
        assert_eq!(store.get(&key_name("c1")).unwrap(), None);
        assert_eq!(
            store.get(&key_name("c2")).unwrap().as_deref(),
            Some("secret-b")
        );
        assert_eq!(
            store.get(&key_name("c3")).unwrap().as_deref(),
            Some("secret-c")
        );
        assert_eq!(
            store.get(&key_name("m-new")).unwrap().as_deref(),
            Some("secret-new")
        );
    }

    #[test]
    fn custom_edit_loads_that_models_settings_and_apply_changes_only_it() {
        let dir = tempfile::tempdir().unwrap();
        let models = Models::open(dir.path().join("models.json"));
        let mut c1 = def("c1", "KEY_A");
        c1.endpoint = "https://server-a.example/v1".into();
        let mut c2 = def("c2", "KEY_B");
        c2.endpoint = "https://server-b.example/v1".into();
        for m in [c1, c2] {
            add_model(&models, m).unwrap();
        }
        let ctx = Context::new();
        let store = Arc::new(MemStore::default());
        let _reg = secrets::provide(&ctx, store.clone());
        store.set(&key_name("c1"), "secret-a").unwrap();
        let mut ctl = ModelsController::new(models, dir.path().join("workflows"), ctx);
        ctl.act(ModelAction::SelectProvider("custom-openai".into()));

        // Edit c2: the form shows c2's own settings, and c1's key is not offered for it.
        ctl.act(ModelAction::Edit("c2".into()));
        assert_eq!(ctl.view.endpoint, "https://server-b.example/v1");
        assert_eq!(ctl.view.key_env, "KEY_B");
        assert_eq!(ctl.view.first_stored_key_model(), None);
        assert!(ctl.fetch_job().unwrap().key.is_none());

        ctl.act(ModelAction::SetRetryPolicy(RetryPolicy::Default));
        ctl.act(ModelAction::SetKeyEnv("KEY_B2".into()));
        ctl.act(ModelAction::Apply);
        assert!(ctl.view.error.is_none(), "{:?}", ctl.view.error);

        let saved = ctl.models.list().unwrap();
        let by_id = |id: &str| saved.iter().find(|m| m.id == id).unwrap().clone();
        assert_eq!(by_id("c2").endpoint, "https://server-b.example/v1");
        assert_eq!(by_id("c2").key_env, "KEY_B2");
        assert_eq!(by_id("c1").endpoint, "https://server-a.example/v1");
        assert_eq!(by_id("c1").key_env, "KEY_A");
    }

    #[test]
    fn custom_proxy_with_standard_key_env_stays_custom_not_openai() {
        let mut m = def("proxy", "OPENAI_API_KEY");
        m.endpoint = "https://my-proxy.example/v1".into();
        assert_eq!(provider_of(&m), "custom-openai");
    }

    #[test]
    fn refresh_does_not_run_cli_scanner_on_ui_thread() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_c = calls.clone();
        let dir = tempfile::tempdir().unwrap();
        let models = Models::open(dir.path().join("models.json"));
        let ctx = Context::new();
        let mut ctl = ModelsController::new(models, dir.path().join("workflows"), ctx)
            .with_cli_scanner(move || {
                calls_c.fetch_add(1, Ordering::SeqCst);
                default_cli_slots()
            });
        let after_hook = calls.load(Ordering::SeqCst);
        ctl.refresh();
        assert_eq!(
            calls.load(Ordering::SeqCst),
            after_hook,
            "refresh() must not invoke CLI filesystem scan synchronously on the UI thread"
        );
    }

    #[test]
    fn a20_04_every_control_of_the_models_page_has_a_name() {
        let mut f = fixture();
        f.store.set(&key_name("m1"), KEY).unwrap();
        f.ctl.refresh();
        f.ctl.act(ModelAction::ToggleAdd);
        f.ctl.act(ModelAction::ToggleAdvanced);
        f.ctl.act(ModelAction::Edit("m1".to_owned()));
        let mut opts = f.ctl.view.options_of("m1");
        opts.reasoning_enabled = true;
        f.ctl
            .act(ModelAction::SetModelOptions("m1".to_owned(), opts));
        f.ctl.act(ModelAction::AskRemove("m1".to_owned()));
        f.ctl.act(ModelAction::AskReveal("m1".to_owned()));
        f.ctl.act(ModelAction::AskDeleteKey("m1".to_owned()));
        crate::a11y::assert_controls_named(&html(&f.ctl.view));
    }

    #[test]
    fn cli_scan_detects_installed_tools_and_use_action_configures_provider() {
        let dir = tempfile::tempdir().unwrap();
        let models = Models::open(dir.path().join("models.json"));
        let ctx = Context::new();
        let mut ctl = ModelsController::new(models, dir.path().join("workflows"), ctx)
            .with_cli_scanner(|| {
                vec![
                    LocalCliInfo {
                        provider_id: "claude-cli",
                        command: "claude",
                        path: Some(PathBuf::from(r"C:\bin\claude.exe")),
                        on_path: true,
                    },
                    LocalCliInfo {
                        provider_id: "codex-cli",
                        command: "codex",
                        path: None,
                        on_path: false,
                    },
                    LocalCliInfo {
                        provider_id: "agy-cli",
                        command: "agy",
                        path: Some(PathBuf::from(r"C:\Program Files\Antigravity\agy.exe")),
                        on_path: false,
                    },
                ]
            });

        let h = html(&ctl.view);
        assert!(h.contains("data-role=\"cli-scan\""));
        assert!(h.contains(t("models.cli_installed")));
        assert!(h.contains(t("models.cli_missing")));

        ctl.act(ModelAction::UseLocalCli("agy-cli".to_owned()));
        assert_eq!(ctl.view.provider, "agy-cli");
        assert_eq!(ctl.view.kind, ModelKind::Cli);
        assert_eq!(
            ctl.view.endpoint,
            r#""C:\Program Files\Antigravity\agy.exe" -p --output-format json"#
        );
        assert!(ctl.view.add_open);
        assert!(html(&ctl.view).contains("data-role=\"fetch-models\""));

        ctl.act(ModelAction::AddCatalogModel(preset("agy-cli").catalog[0]));
        let added = ctl.view.models.last().unwrap();
        assert_eq!(provider_of(added), "agy-cli");

        let mut codex_def = def("c", "");
        codex_def.kind = ModelKind::Cli;
        codex_def.endpoint = "codex exec --skip-git-repo-check --json -".into();
        assert_eq!(provider_of(&codex_def), "codex-cli");
    }
}

#[cfg(test)]
mod g12_tests {
    use super::*;

    const CATALOG: CatalogModel = CatalogModel {
        model_id: "claude-x",
        display_name: "Claude X",
        price_in: 3.0,
        price_out: 15.0,
        context_tokens: 200_000,
        max_output_tokens: 8192,
        input_image: false,
        reasoning_enabled: false,
    };

    fn controller() -> (tempfile::TempDir, ModelsController) {
        let dir = tempfile::tempdir().unwrap();
        let models = Models::open(dir.path().join("models.json"));
        let ctl = ModelsController::new(models, dir.path().join("workflows"), Context::new());
        (dir, ctl)
    }

    #[component]
    fn Frame(view: ModelsView) -> Element {
        rsx! { ModelsPage { view, on_action: |_| {} } }
    }

    fn html(view: &ModelsView) -> String {
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { view: view.clone() });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// KH-33: a new `anthropic` model has the cache prices of the provider's list.
    #[test]
    fn kh33_a_new_anthropic_model_has_the_cache_prices_filled_in() {
        let (_dir, mut ctl) = controller();
        ctl.view.kind = ModelKind::Anthropic;
        ctl.add_model_def("claude-x", Some(&CATALOG));
        let o = ctl.view.options_of("claude-x");
        assert_eq!(
            (
                o.price_cache_read,
                o.price_cache_write_5m,
                o.price_cache_write_1h
            ),
            (Some(0.3), Some(3.75), Some(6.0))
        );
        let h = html(&ctl.view);
        for label in [
            "Giá đọc đệm",
            "Giá ghi đệm 5 phút",
            "Giá ghi đệm 1 giờ",
            "Thời hạn đệm (phút)",
        ] {
            assert!(h.contains(label), "{label}");
        }
        assert!(h.contains("value=\"3.75\""));
    }

    #[test]
    fn kh33_opus_5_5_reads_at_five_hundredths_and_other_kinds_are_empty() {
        let mut o = ModelOptions::default();
        cache_defaults(ModelKind::Anthropic, "claude-opus-5-5", 5.0, &mut o);
        assert_eq!(o.price_cache_read, Some(0.25));
        for kind in [ModelKind::OpenAi, ModelKind::Cli] {
            let mut o = ModelOptions::default();
            cache_defaults(kind, "other", 5.0, &mut o);
            assert_eq!(o, ModelOptions::default());
        }
        let ttl = |id: &str| {
            let mut o = ModelOptions::default();
            cache_defaults(ModelKind::OpenAi, id, 1.0, &mut o);
            o.cache_ttl_min
        };
        assert_eq!(
            (
                ttl("gpt-5.6"),
                ttl("gpt-5.7-mini"),
                ttl("gpt-5.5"),
                ttl("gpt-4o")
            ),
            (Some(30), Some(30), None, None)
        );
    }

    #[test]
    fn kh33_an_edited_cache_price_is_saved_to_models_options() {
        let (_dir, mut ctl) = controller();
        ctl.view.kind = ModelKind::Anthropic;
        ctl.add_model_def("claude-x", Some(&CATALOG));
        let mut o = ctl.view.options_of("claude-x");
        o.price_cache_read = Some(0.2);
        ctl.act(ModelAction::SetModelOptions("claude-x".to_owned(), o));
        ctl.act(ModelAction::Apply);
        assert!(ctl.view.error.is_none(), "{:?}", ctl.view.error);
        let saved = ctl.models.load_options();
        assert_eq!(saved["claude-x"].price_cache_read, Some(0.2));
    }

    /// KH-68: a new Claude Code model knows how to go on in a session; another CLI does not.
    #[test]
    fn kh68_claude_code_has_the_resume_arguments_filled_in() {
        let (_dir, mut ctl) = controller();
        ctl.view.kind = ModelKind::Cli;
        ctl.view.endpoint = "claude -p --output-format json".to_owned();
        ctl.add_model_def("sonnet", None);
        let o = ctl.view.options_of("sonnet");
        assert_eq!(o.resume_args, ["--resume", "{session}", "--fork-session"]);
        assert_eq!(o.session_field.as_deref(), Some("session_id"));

        ctl.view.endpoint = "codex exec --json".to_owned();
        ctl.add_model_def("gpt", None);
        let o = ctl.view.options_of("gpt");
        assert!(o.resume_args.is_empty() && o.session_field.is_none());
    }
}

//! The Settings page "Model và API": provider catalog, shared provider API key,
//! model list (fetchable from provider or added from suggestions / custom id),
//! collapsible advanced settings, and Cancel / Apply actions.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ahw_core::actions::Actor;
use ahw_core::ai::models::{
    Affected, ConnectResult, ModelChange, ModelDef, ModelKind, Models, Ping, blocks_using, fields,
    from_value, test_connection_store, to_value,
};
use ahw_core::ai::provider::fetch_models;
use ahw_core::catalog;
use ahw_core::command::{
    KeySource, KeyStatus, add_model_as, delete_key_as, key_status, remove_model_and_key_as,
    remove_model_as, reveal_key_as, set_key_as, update_model_as,
};
use ahw_core::context::Context;
use ahw_core::secrets::{self, Secret, SecretStore};
use dioxus::prelude::*;
use serde_json::Value;

use crate::config_form::ConfigForm;
use crate::strings::t;

type Env = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
type Fetcher =
    Arc<dyn Fn(ModelKind, &str, Option<&str>) -> Result<Vec<String>, String> + Send + Sync>;

/// How long "Hiện" shows a key before it is covered again.
pub const REVEAL: Duration = Duration::from_secs(5);
const FETCH_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CatalogModel {
    pub model_id: &'static str,
    pub display_name: &'static str,
    pub price_in: f64,
    pub price_out: f64,
    pub context_tokens: u64,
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
            },
            CatalogModel {
                model_id: "gpt-4o-mini",
                display_name: "GPT-4o mini",
                price_in: 0.15,
                price_out: 0.6,
                context_tokens: 128_000,
            },
            CatalogModel {
                model_id: "gpt-4.1",
                display_name: "GPT-4.1",
                price_in: 2.0,
                price_out: 8.0,
                context_tokens: 1_000_000,
            },
            CatalogModel {
                model_id: "gpt-4.1-mini",
                display_name: "GPT-4.1 mini",
                price_in: 0.4,
                price_out: 1.6,
                context_tokens: 1_000_000,
            },
            CatalogModel {
                model_id: "o3-mini",
                display_name: "o3-mini",
                price_in: 1.1,
                price_out: 4.4,
                context_tokens: 200_000,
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
            },
            CatalogModel {
                model_id: "claude-opus-4-20250514",
                display_name: "Claude Opus 4",
                price_in: 15.0,
                price_out: 75.0,
                context_tokens: 200_000,
            },
            CatalogModel {
                model_id: "claude-3-5-haiku-20241022",
                display_name: "Claude 3.5 Haiku",
                price_in: 0.8,
                price_out: 4.0,
                context_tokens: 200_000,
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
            },
            CatalogModel {
                model_id: "deepseek-reasoner",
                display_name: "DeepSeek Reasoner",
                price_in: 0.55,
                price_out: 2.19,
                context_tokens: 64_000,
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
            },
            CatalogModel {
                model_id: "gemini-2.5-flash",
                display_name: "Gemini 2.5 Flash",
                price_in: 0.15,
                price_out: 0.6,
                context_tokens: 1_000_000,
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
            },
            CatalogModel {
                model_id: "moonshot-v1-8k",
                display_name: "Moonshot v1 8K",
                price_in: 0.2,
                price_out: 0.8,
                context_tokens: 8_192,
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
            },
            CatalogModel {
                model_id: "anthropic/claude-sonnet-4",
                display_name: "Claude Sonnet 4 (OpenRouter)",
                price_in: 3.0,
                price_out: 15.0,
                context_tokens: 200_000,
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
            },
            CatalogModel {
                model_id: "qwen2.5-coder",
                display_name: "Qwen 2.5 Coder",
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 32_768,
            },
        ],
    },
    ProviderPreset {
        id: "claude-cli",
        label: "Claude CLI",
        kind: ModelKind::Cli,
        default_endpoint: "claude -p --output-format json",
        default_key_env: "",
        catalog: &[CatalogModel {
            model_id: "default",
            display_name: "Claude Code CLI",
            price_in: 0.0,
            price_out: 0.0,
            context_tokens: 200_000,
        }],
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
    if def.kind == ModelKind::Cli && ep.starts_with("claude") {
        return "claude-cli";
    }
    match def.key_env.trim() {
        "OPENAI_API_KEY" => return "openai",
        "ANTHROPIC_API_KEY" => return "anthropic",
        "DEEPSEEK_API_KEY" => return "deepseek",
        "GEMINI_API_KEY" => return "gemini",
        "MOONSHOT_API_KEY" => return "kimi",
        "OPENROUTER_API_KEY" => return "openrouter",
        _ => {}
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
    /// Currently selected provider preset id.
    pub provider: String,
    /// Provider-level connection settings (also editable in Advanced settings).
    pub kind: ModelKind,
    pub endpoint: String,
    pub key_env: String,
    pub default_context: u64,
    pub default_parallel: u32,
    pub env_present: bool,
    pub has_pending_key: bool,
    /// Incremented to reset the password input box on Apply, Cancel, or provider switch.
    pub key_epoch: u64,
    pub show_key_tip: bool,
    pub models_open: bool,
    pub add_open: bool,
    pub advanced_open: bool,
    pub fetched_models: Vec<String>,
    pub fetching: bool,
    /// The model whose inline Edit form is open.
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
            provider: p.id.to_owned(),
            kind: p.kind,
            endpoint: p.default_endpoint.to_owned(),
            key_env: p.default_key_env.to_owned(),
            default_context: 128_000,
            default_parallel: 4,
            env_present: false,
            has_pending_key: false,
            key_epoch: 0,
            show_key_tip: false,
            models_open: true,
            add_open: false,
            advanced_open: false,
            fetched_models: Vec::new(),
            fetching: false,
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

impl ModelsView {
    pub fn dirty(&self) -> bool {
        self.models != self.saved_models || self.has_pending_key
    }

    pub fn provider_models(&self) -> Vec<&ModelDef> {
        self.models
            .iter()
            .filter(|m| provider_of(m) == self.provider)
            .collect()
    }

    /// First saved model id in the current provider that has a stored key.
    pub fn first_stored_key_model(&self) -> Option<String> {
        self.provider_models()
            .into_iter()
            .find(|m| {
                self.keys
                    .iter()
                    .find(|(id, _)| id == &m.id)
                    .is_some_and(|(_, s)| s.as_ref().is_ok_and(|k| k.stored))
            })
            .map(|m| m.id.clone())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum ModelAction {
    SelectProvider(String),
    ToggleKeyTip,
    SetProviderKey(Secret),
    SetKind(ModelKind),
    SetEndpoint(String),
    SetKeyEnv(String),
    SetDefaultContext(u64),
    SetDefaultParallel(u32),
    ToggleModels,
    ToggleAdd,
    ToggleAdvanced,
    FetchModels,
    AddCatalogModel(CatalogModel),
    AddCustomModel(String),
    Edit(String),
    Update(Value),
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
        let mut c = Self {
            models,
            root,
            ctx,
            env,
            fetcher,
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

    #[cfg(test)]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Re-reads `models.json` and where each key comes from.
    pub fn refresh(&mut self) {
        match self.models.list() {
            Ok(list) => {
                let keep_draft = self.view.models != self.view.saved_models;
                self.view.saved_models = list.clone();
                if !keep_draft {
                    self.view.models = list;
                }
            }
            Err(e) => self.view.error = Some(format!("{}: {e}", t("models.save_error"))),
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
        } else {
            self.view.kind = p.kind;
            self.view.endpoint = p.default_endpoint.to_owned();
            self.view.key_env = p.default_key_env.to_owned();
            self.view.default_context = 128_000;
            self.view.default_parallel = 4;
        }
        self.sync_env_status();
    }

    fn clear_pending_key(&mut self) {
        self.pending_key = None;
        self.view.has_pending_key = false;
        self.view.key_epoch += 1;
    }

    /// Syncs provider-level endpoint / key_env / kind changes onto working models of this provider.
    fn sync_provider_models(&mut self) {
        let provider_id = self.view.provider.clone();
        let kind = self.view.kind;
        let endpoint = self.view.endpoint.clone();
        let key_env = self.view.key_env.clone();
        for m in &mut self.view.models {
            if provider_of(m) == provider_id {
                m.kind = kind;
                m.endpoint.clone_from(&endpoint);
                m.key_env.clone_from(&key_env);
            }
        }
        // Keep `provider` pointing at the matching preset if endpoint changed to a custom one.
        if let Some(first) = self
            .view
            .models
            .iter()
            .find(|m| m.endpoint == endpoint && m.key_env == key_env)
        {
            let next_p = provider_of(first);
            if next_p != self.view.provider && provider_id.starts_with("custom-") {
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

    fn add_model_def(
        &mut self,
        model_id: &str,
        display_name: &str,
        price_in: f64,
        price_out: f64,
        context_tokens: u64,
    ) {
        let model_id = model_id.trim();
        if model_id.is_empty() {
            self.view.error = Some(t("models.custom_placeholder").to_owned());
            return;
        }
        let id = unique_model_id(model_id, &self.view.models);
        let name = if display_name.trim().is_empty() {
            model_id.to_owned()
        } else {
            display_name.trim().to_owned()
        };
        self.view.models.push(ModelDef {
            id,
            name,
            kind: self.view.kind,
            model_id: model_id.to_owned(),
            endpoint: self.view.endpoint.clone(),
            key_env: self.view.key_env.clone(),
            price_in,
            price_out,
            context_tokens: context_tokens.max(1),
            max_parallel: self.view.default_parallel.max(1),
        });
        self.view.models_open = true;
    }

    fn apply(&mut self) -> Result<(), String> {
        let current = self.view.models.clone();
        let saved = self.view.saved_models.clone();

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

        if let Some(secret) = self
            .pending_key
            .as_ref()
            .filter(|k| !k.expose().trim().is_empty())
            .cloned()
        {
            let store = self.store()?;
            let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", t("models.key_error"));
            let targets: Vec<String> = current
                .iter()
                .filter(|m| provider_of(m) == self.view.provider)
                .map(|m| m.id.clone())
                .collect();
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

    fn cancel(&mut self) {
        self.view.models = self.view.saved_models.clone();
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
                // Delete stored key for all models of the current provider if invoked from provider bar,
                // or for that specific model id.
                let ids: Vec<String> = self
                    .view
                    .saved_models
                    .iter()
                    .filter(|m| m.id == id || provider_of(m) == self.view.provider)
                    .map(|m| m.id.clone())
                    .collect();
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
            ModelAction::ToggleKeyTip => self.view.show_key_tip = !self.view.show_key_tip,
            ModelAction::SetProviderKey(secret) => {
                self.view.has_pending_key = !secret.expose().trim().is_empty();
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
                self.add_model_def(
                    cm.model_id,
                    cm.display_name,
                    cm.price_in,
                    cm.price_out,
                    cm.context_tokens,
                );
            }
            ModelAction::AddCustomModel(model_id) => {
                let ctx = self.view.default_context;
                self.add_model_def(&model_id, "", 0.0, 0.0, ctx);
            }
            ModelAction::Edit(id) => {
                self.view.editing = (self.view.editing.as_deref() != Some(&id)).then_some(id);
            }
            ModelAction::Update(v) => match from_value(&v) {
                Ok(def) => {
                    if let Some(slot) = self.view.models.iter_mut().find(|m| m.id == def.id) {
                        *slot = def;
                    }
                }
                Err(e) => self.view.error = Some(format!("{}: {e}", t("models.save_error"))),
            },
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
                                self.refresh();
                            }
                            Err(e) => {
                                self.view.error = Some(format!("{}: {e}", t("models.save_error")));
                            }
                        }
                    } else {
                        self.view.models.retain(|m| m.id != c.id);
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

    rsx! {
        div { class: "flex flex-col gap-5", "data-role": "models",
            p { class: "text-xs text-[var(--text-muted)]", {t("models.subtitle")} }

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
                    if view.env_present {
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
                    if view.kind != ModelKind::Cli {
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
                        ul { class: "flex flex-col gap-2", "aria-label": t("settings.models"),
                            for m in provider_models.iter().cloned() {
                                {
                                    let is_saved = view.saved_models.iter().any(|s| s.id == m.id);
                                    let key_status = view.keys.iter().find(|(i, _)| *i == m.id).map(|(_, s)| s.clone());
                                    let result = view.results.iter().find(|(i, _)| *i == m.id).map(|(_, r)| r.clone());
                                    rsx! {
                                        ModelRow {
                                            key: "{m.id}",
                                            model: m.clone(),
                                            is_saved,
                                            editing: view.editing.as_deref() == Some(&m.id),
                                            testing: view.testing.as_deref() == Some(&m.id),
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

            // Collapsible Advanced settings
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
                            label { class: "flex flex-col gap-1 text-xs",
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
                                if view.kind == ModelKind::Cli { {t("models.cli_command")} } else { {t("models.endpoint")} }
                            }
                            input {
                                class: FIELD,
                                r#type: "text",
                                "data-role": "adv-endpoint",
                                value: "{view.endpoint}",
                                oninput: move |e| on_action.call(ModelAction::SetEndpoint(e.value())),
                            }
                        }
                        label { class: "flex flex-col gap-1 text-xs sm:col-span-2",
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

#[component]
fn ModelRow(
    model: ModelDef,
    is_saved: bool,
    editing: bool,
    testing: bool,
    result: Option<ConnectResult>,
    key_status: Option<Result<KeyStatus, String>>,
    on_action: EventHandler<ModelAction>,
) -> Element {
    let (id_edit, id_test, id_remove) = (model.id.clone(), model.id.clone(), model.id.clone());
    let form_fields: Vec<_> = fields().into_iter().filter(|f| f.key != "id").collect();
    let name = model.name.clone();
    let key_label = match key_status.as_ref() {
        Some(Ok(s)) => match &s.source {
            KeySource::Env(var) => format!("{} {var}", t("models.key_env")),
            KeySource::Stored => t("models.key_stored").to_owned(),
            KeySource::Missing if model.key_env.is_empty() => t("models.key_none").to_owned(),
            KeySource::Missing => t("models.key_missing").to_owned(),
        },
        Some(Err(why)) => format!("{}: {why}", t("models.key_error")),
        None => t("models.apply").to_owned(),
    };

    rsx! {
        li { class: "rounded-xl border border-[var(--border-c)] bg-[var(--surface-2)] p-3", "data-role": "model-card", "data-id": "{model.id}",
            div { class: "flex flex-wrap items-center justify-between gap-2",
                div { class: "min-w-0",
                    div { class: "flex flex-wrap items-center gap-2",
                        span { class: "font-semibold text-[var(--text)]", "data-role": "model-name", {model.name.as_str()} }
                        span { class: "rounded border border-[var(--border-c)] px-1.5 py-0.5 font-mono text-xs text-[var(--text-muted)]", {model.model_id.as_str()} }
                    }
                    p { class: "mt-1 text-xs text-[var(--text-muted)]",
                        {format!("${} / ${} · {} · {} {}", model.price_in, model.price_out, key_label, model.max_parallel, t("models.parallel"))}
                    }
                }
                div { class: "flex flex-wrap gap-2",
                    if is_saved {
                        button { class: BUTTON, r#type: "button", disabled: testing, "data-role": "model-test",
                            "aria-label": format!("{} {name}", t("models.test")),
                            onclick: move |_| on_action.call(ModelAction::Test(id_test.clone())), {t("models.test")} }
                    }
                    button { class: BUTTON, r#type: "button", "data-role": "model-edit",
                        "aria-expanded": "{editing}",
                        "aria-label": format!("{} {name}", t("models.edit")),
                        onclick: move |_| on_action.call(ModelAction::Edit(id_edit.clone())),
                        if editing { {t("models.done")} } else { {t("models.edit")} } }
                    button { class: BUTTON, r#type: "button", "data-role": "model-remove",
                        "aria-label": format!("{} {name}", t("models.remove")),
                        onclick: move |_| on_action.call(ModelAction::AskRemove(id_remove.clone())), {t("models.remove")} }
                }
            }
            if testing {
                p { class: "mt-2 text-xs", role: "status", "data-role": "model-result", {t("models.testing")} }
            } else if let Some(r) = result {
                p { class: "mt-2 text-xs", role: "status", "data-role": "model-result", "data-result": result_kind(&r), {result_text(&r)} }
            }
            if editing {
                div { class: "mt-3 border-t border-[var(--border-c)] pt-3", "data-role": "model-edit-form",
                    ConfigForm {
                        block_id: model.id.clone(),
                        fields: form_fields,
                        config: to_value(&model),
                        on_config: move |(_, v): (String, Value)| on_action.call(ModelAction::Update(v)),
                    }
                }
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
            context_tokens: 1000,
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
        f.store.set(&key_name("m3"), KEY).unwrap();
        f.ctl.refresh();
        let h = html(&f.ctl.view);
        assert!(card(&h, "m1").contains(t("models.key_missing")));
        assert!(card(&h, "m2").contains(&format!("{} E27_SET", t("models.key_env"))));
        assert!(card(&h, "m3").contains(t("models.key_stored")));
    }

    #[test]
    fn a20_04_every_control_of_the_models_page_has_a_name() {
        let mut f = fixture();
        f.store.set(&key_name("m1"), KEY).unwrap();
        f.ctl.refresh();
        f.ctl.act(ModelAction::ToggleAdd);
        f.ctl.act(ModelAction::ToggleAdvanced);
        f.ctl.act(ModelAction::Edit("m1".to_owned()));
        f.ctl.act(ModelAction::AskRemove("m1".to_owned()));
        f.ctl.act(ModelAction::AskReveal("m1".to_owned()));
        f.ctl.act(ModelAction::AskDeleteKey("m1".to_owned()));
        crate::a11y::assert_controls_named(&html(&f.ctl.view));
    }
}

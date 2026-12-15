//! The Settings page "Model và API" (G4 T14): the model list, an Add form, an Edit form per
//! model (both built from `ConfigField`s, like a block's config form), "Thử kết nối" and Remove
//! with a confirmation that names the blocks it affects. All changes go through the command
//! layer of `ahw-core` and each is one undo step.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ahw_core::actions::Actor;
use ahw_core::ai::models::{
    Affected, ConnectResult, ModelChange, ModelDef, Models, Ping, blank, blocks_using, fields,
    from_value, test_connection_store, to_value,
};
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

/// How long "Hiện" shows a key before it is covered again.
pub const REVEAL: Duration = Duration::from_secs(5);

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
#[derive(Clone, PartialEq, Default, Debug)]
pub struct ModelsView {
    pub models: Vec<ModelDef>,
    /// The model whose Edit form is open.
    pub editing: Option<String>,
    /// The new model being typed, as the form's json.
    pub draft: Option<Value>,
    pub confirm: Option<Confirm>,
    /// Last result of "Thử kết nối", by model id.
    pub results: Vec<(String, ConnectResult)>,
    /// The model being tested now.
    pub testing: Option<String>,
    pub error: Option<String>,
    /// Where each model's key comes from, by model id; `Err` is why the store could not say.
    pub keys: Vec<(String, Result<KeyStatus, String>)>,
    /// The model whose key box (Nhập khóa) is open.
    pub key_box: Option<String>,
    /// Asked before a key is shown (`Hiện`) or deleted (`Xóa khóa`).
    pub ask_reveal: Option<String>,
    pub ask_delete_key: Option<String>,
    /// The key on screen: a `Secret` prints as `***` even in `{:?}`.
    pub revealed: Option<(String, Secret)>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum ModelAction {
    OpenKeyBox(String),
    CloseKeyBox,
    /// Saves the typed key; `Secret` keeps it out of `{:?}`.
    SaveKey(String, Secret),
    AskReveal(String),
    ConfirmReveal,
    CancelReveal,
    /// Covers a shown key again.
    HideKey,
    AskDeleteKey(String),
    ConfirmDeleteKey,
    CancelDeleteKey,
    New,
    Draft(Value),
    AddDraft,
    CancelNew,
    Edit(String),
    Update(Value),
    Test(String),
    AskRemove(String),
    ConfirmRemove,
    CancelRemove,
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

/// The model list of one data folder plus the undo steps of this page.
pub struct ModelsController {
    models: Models,
    /// Folder of the workflows, searched for blocks that use a model.
    root: PathBuf,
    ctx: Context,
    env: Env,
    undo: Vec<ModelChange>,
    /// When the shown key was revealed.
    revealed_at: Option<Instant>,
    pub view: ModelsView,
}

impl ModelsController {
    pub fn new(models: Models, root: PathBuf, ctx: Context) -> Self {
        let env: Env = Arc::new(|name| std::env::var(name).ok());
        let mut c = Self {
            models,
            root,
            ctx,
            env,
            undo: Vec::new(),
            revealed_at: None,
            view: ModelsView::default(),
        };
        c.refresh();
        c
    }

    /// Reads the environment through `env` instead of the process's (tests).
    #[cfg(test)]
    pub fn with_env(
        mut self,
        env: impl Fn(&str) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.env = Arc::new(env);
        self
    }

    #[cfg(test)]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Re-reads `models.json` and where each key comes from.
    pub fn refresh(&mut self) {
        match self.models.list() {
            Ok(list) => self.view.models = list,
            Err(e) => self.view.error = Some(format!("{}: {e}", t("models.save_error"))),
        }
        let store = secrets::store(&self.ctx);
        self.view.keys = (self.view.models.iter())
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
    }

    /// The key store, or the reason there is none (shown on the page).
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

    /// One key action; the reason it failed goes to `view.error`.
    fn key_action(&mut self, action: ModelAction) -> Result<(), String> {
        let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", t("models.key_error"));
        match action {
            ModelAction::OpenKeyBox(id) => self.view.key_box = Some(id),
            ModelAction::CloseKeyBox => self.view.key_box = None,
            ModelAction::SaveKey(id, key) => {
                let store = self.store()?;
                set_key_as(&self.ctx, Actor::User, store.as_ref(), &id, key.expose())
                    .map_err(|e| fail(&e))?;
                self.view.key_box = None;
                self.refresh();
            }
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
                delete_key_as(&self.ctx, Actor::User, store.as_ref(), &id).map_err(|e| fail(&e))?;
                if self.view.revealed.as_ref().is_some_and(|(r, _)| *r == id) {
                    self.hide_key();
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

    /// Does one action. A `Test` runs here and now; the app runs a [`TestJob`] on a thread instead.
    pub fn act(&mut self, action: ModelAction) {
        self.view.error = None;
        match action {
            key @ (ModelAction::OpenKeyBox(_)
            | ModelAction::CloseKeyBox
            | ModelAction::SaveKey(..)
            | ModelAction::AskReveal(_)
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
            ModelAction::New => self.view.draft = Some(to_value(&blank())),
            ModelAction::Draft(v) => self.view.draft = Some(v),
            ModelAction::CancelNew => self.view.draft = None,
            ModelAction::AddDraft => {
                let def = self.view.draft.as_ref().map(from_value);
                match def {
                    Some(Ok(def)) => {
                        if self.change(add_model_as(&self.ctx, Actor::User, &self.models, def)) {
                            self.view.draft = None;
                        }
                    }
                    Some(Err(e)) => {
                        self.view.error = Some(format!("{}: {e}", t("models.save_error")))
                    }
                    None => {}
                }
            }
            ModelAction::Edit(id) => {
                self.view.editing = (self.view.editing.as_deref() != Some(&id)).then_some(id);
            }
            ModelAction::Update(v) => match from_value(&v) {
                Ok(def) => {
                    self.change(update_model_as(&self.ctx, Actor::User, &self.models, def));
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
                                self.view.error = Some(format!("{}: {e}", t("models.key_error")));
                            }
                            r.change
                        }),
                        None => remove_model_as(&self.ctx, Actor::User, &self.models, &c.id, &[])
                            .map(|r| r.change),
                    };
                    if self.view.revealed.as_ref().is_some_and(|(r, _)| *r == c.id) {
                        self.hide_key();
                    }
                    if self.change(removed) && self.view.editing == Some(c.id) {
                        self.view.editing = None;
                    }
                }
            }
            ModelAction::CancelRemove => self.view.confirm = None,
        }
    }

    /// Takes back the last change.
    #[cfg(test)]
    pub fn undo(&mut self) {
        if let Some(change) = self.undo.pop() {
            if let Err(e) =
                ahw_core::command::undo_model_as(&self.ctx, Actor::User, &self.models, &change)
            {
                self.view.error = Some(format!("{}: {e}", t("models.save_error")));
                self.undo.push(change);
            }
            self.refresh();
        }
    }

    /// Records a finished change; `false` (with the reason shown) if it failed.
    fn change(&mut self, result: Result<ModelChange, ahw_core::ai::models::ModelsError>) -> bool {
        match result {
            Ok(change) => {
                self.undo.push(change);
                self.refresh();
                true
            }
            Err(e) => {
                self.view.error = Some(format!("{}: {e}", t("models.save_error")));
                false
            }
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

const BUTTON: &str = "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)] disabled:opacity-50";

/// The page. It only draws `view`; `on_action` reports what the user did.
#[component]
pub fn ModelsPage(view: ModelsView, on_action: EventHandler<ModelAction>) -> Element {
    let drafting = view.draft.is_some();
    rsx! {
        div { class: "flex flex-col gap-4", "data-role": "models",
            div { class: "flex items-center justify-between gap-2",
                p { class: "text-[var(--text-muted)]", {t("models.price")} }
                button {
                    class: BUTTON,
                    r#type: "button",
                    disabled: drafting,
                    "data-role": "model-new",
                    onclick: move |_| on_action.call(ModelAction::New),
                    {t("models.add")}
                }
            }
            if let Some(msg) = view.error.clone() {
                p { class: "text-xs text-[var(--err)]", role: "alert", "data-role": "models-error", {msg} }
            }
            if let Some(draft) = view.draft.clone() {
                div { class: "rounded-lg border border-[var(--border-c)] bg-[var(--surface-2)] p-3", "data-role": "model-draft",
                    h2 { class: "mb-2 text-sm font-semibold", {t("models.new_title")} }
                    ConfigForm {
                        block_id: "new-model".to_owned(),
                        fields: fields(),
                        config: draft,
                        on_config: move |(_, v): (String, Value)| on_action.call(ModelAction::Draft(v)),
                    }
                    div { class: "mt-3 flex gap-2",
                        button { class: BUTTON, r#type: "button", "data-role": "model-add",
                            onclick: move |_| on_action.call(ModelAction::AddDraft), {t("models.save_new")} }
                        button { class: BUTTON, r#type: "button", "data-role": "model-cancel",
                            onclick: move |_| on_action.call(ModelAction::CancelNew), {t("models.cancel")} }
                    }
                }
            }
            if let Some(c) = view.confirm.clone() {
                div { class: "rounded-lg border border-[var(--err)] bg-[var(--surface-2)] p-3", role: "alertdialog",
                    "aria-label": t("models.confirm_title"), "data-role": "model-confirm",
                    h2 { class: "text-sm font-semibold", {format!("{} {}", t("models.confirm_title"), c.name)} }
                    if c.affected.is_empty() {
                        p { class: "mt-1 text-[var(--text-muted)]", {t("models.confirm_none")} }
                    } else {
                        p { class: "mt-1", {t("models.confirm_affected")} }
                        ul { class: "mt-1 list-disc pl-5 font-mono text-xs", "data-role": "model-affected",
                            for a in c.affected.iter() {
                                li { key: "{a.workflow}/{a.block}", {format!("{} / {}", a.workflow, a.block)} }
                            }
                        }
                    }
                    if c.has_key {
                        p { class: "mt-1", "data-role": "model-confirm-key", {t("models.confirm_key")} }
                    }
                    div { class: "mt-3 flex gap-2",
                        button { class: BUTTON, r#type: "button", "data-role": "model-confirm-ok",
                            onclick: move |_| on_action.call(ModelAction::ConfirmRemove), {t("models.confirm_ok")} }
                        button { class: BUTTON, r#type: "button", "data-role": "model-confirm-cancel",
                            onclick: move |_| on_action.call(ModelAction::CancelRemove), {t("models.cancel")} }
                    }
                }
            }
            if view.models.is_empty() && !drafting {
                p { class: "text-[var(--text-muted)]", "data-role": "models-empty", {t("models.empty")} }
            }
            ul { class: "flex flex-col gap-3", "aria-label": t("settings.models"),
                for m in view.models.iter().cloned() {
                    ModelCard {
                        key: "{m.id}",
                        editing: view.editing.as_deref() == Some(&m.id),
                        testing: view.testing.as_deref() == Some(&m.id),
                        result: view.results.iter().find(|(i, _)| *i == m.id).map(|(_, r)| r.clone()),
                        secret: KeyView {
                            status: view.keys.iter().find(|(i, _)| *i == m.id).map(|(_, s)| s.clone()),
                            typing: view.key_box.as_deref() == Some(&m.id),
                            ask_reveal: view.ask_reveal.as_deref() == Some(&m.id),
                            ask_delete: view.ask_delete_key.as_deref() == Some(&m.id),
                            revealed: view.revealed.iter().find(|(i, _)| *i == m.id).map(|(_, k)| k.clone()),
                        },
                        model: m,
                        on_action,
                    }
                }
            }
        }
    }
}

/// What one card shows about its key.
#[derive(Clone, PartialEq, Debug)]
struct KeyView {
    status: Option<Result<KeyStatus, String>>,
    typing: bool,
    ask_reveal: bool,
    ask_delete: bool,
    revealed: Option<Secret>,
}

fn key_text(s: &Result<KeyStatus, String>) -> String {
    match s {
        Err(why) => format!("{}: {why}", t("models.key_error")),
        Ok(s) => {
            let base = match &s.source {
                KeySource::Env(var) => format!("{} {var}", t("models.key_env")),
                KeySource::Stored => t("models.key_stored").to_owned(),
                KeySource::Missing => t("models.key_missing").to_owned(),
            };
            match s.source {
                KeySource::Env(_) if s.stored => {
                    format!("{base} · {}", t("models.key_also_stored"))
                }
                _ => base,
            }
        }
    }
}

/// The box where a key is typed. The text lives here only, hidden, and goes out on Lưu.
#[component]
fn KeyBox(id: String, name: String, on_action: EventHandler<ModelAction>) -> Element {
    let mut typed = use_signal(String::new);
    let label = format!("{} {name}", t("models.key_input"));
    let mut save = {
        let id = id.clone();
        move || {
            let key = Secret::new(std::mem::take(&mut *typed.write()));
            on_action.call(ModelAction::SaveKey(id.clone(), key));
        }
    };
    let mut on_enter = save.clone();
    rsx! {
        div { class: "mt-2 flex flex-wrap items-center gap-2", "data-role": "key-box",
            input {
                class: "min-w-0 flex-1 rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1",
                r#type: "password",
                autocomplete: "off",
                spellcheck: "false",
                "aria-label": label,
                "data-role": "key-input",
                value: "{typed}",
                oninput: move |e| typed.set(e.value()),
                onkeydown: move |e| {
                    if e.key() == Key::Enter {
                        on_enter();
                    }
                },
            }
            button { class: BUTTON, r#type: "button", "data-role": "key-save",
                "aria-label": format!("{} {name}", t("models.key_save")),
                onclick: move |_| save(), {t("models.key_save")} }
            button { class: BUTTON, r#type: "button", "data-role": "key-cancel",
                "aria-label": format!("{} {name}", t("models.cancel")),
                onclick: move |_| on_action.call(ModelAction::CloseKeyBox), {t("models.cancel")} }
        }
    }
}

#[component]
fn ModelCard(
    model: ModelDef,
    editing: bool,
    testing: bool,
    result: Option<ConnectResult>,
    secret: KeyView,
    on_action: EventHandler<ModelAction>,
) -> Element {
    let stored = secret
        .status
        .as_ref()
        .is_some_and(|s| s.as_ref().is_ok_and(|s| s.stored));
    let (id_key, id_reveal, id_delete) = (model.id.clone(), model.id.clone(), model.id.clone());
    let (id_edit, id_test, id_remove) = (model.id.clone(), model.id.clone(), model.id.clone());
    let key = if model.key_env.is_empty() {
        t("models.key_none").to_owned()
    } else {
        model.key_env.clone()
    };
    let kind = serde_json::to_value(model.kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    let form_fields: Vec<_> = fields().into_iter().filter(|f| f.key != "id").collect();
    let name = model.name.clone();
    rsx! {
        li { class: "rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-3", "data-role": "model-card", "data-id": "{model.id}",
            div { class: "flex flex-wrap items-center justify-between gap-2",
                div {
                    span { class: "font-semibold", "data-role": "model-name", {model.name.as_str()} }
                    span { class: "ml-2 rounded border border-[var(--border-c)] px-1.5 py-0.5 font-mono text-xs text-[var(--text-muted)]", {kind} }
                }
                div { class: "flex flex-wrap gap-2",
                    button { class: BUTTON, r#type: "button", disabled: testing, "data-role": "model-test",
                        "aria-label": format!("{} {name}", t("models.test")),
                        onclick: move |_| on_action.call(ModelAction::Test(id_test.clone())), {t("models.test")} }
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
            p { class: "mt-1 font-mono text-xs text-[var(--text-muted)]", {model.model_id.as_str()} }
            p { class: "mt-1 text-xs text-[var(--text-muted)]",
                {format!("${} / ${} · {}: {} · {} {}", model.price_in, model.price_out, t("models.key"), key, model.max_parallel, t("models.parallel"))} }
            div { class: "mt-2 flex flex-wrap items-center gap-2", "data-role": "key-row",
                if let Some(s) = secret.status.as_ref() {
                    span { class: "text-xs", "data-role": "key-status", {key_text(s)} }
                }
                button { class: BUTTON, r#type: "button", "data-role": "key-set",
                    "aria-expanded": "{secret.typing}",
                    "aria-label": format!("{} {name}", t("models.key_input")),
                    onclick: move |_| on_action.call(ModelAction::OpenKeyBox(id_key.clone())), {t("models.key_input")} }
                if stored {
                    button { class: BUTTON, r#type: "button", "data-role": "key-reveal",
                        "aria-label": format!("{} {name}", t("models.key_reveal")),
                        onclick: move |_| on_action.call(ModelAction::AskReveal(id_reveal.clone())), {t("models.key_reveal")} }
                    button { class: BUTTON, r#type: "button", "data-role": "key-delete",
                        "aria-label": format!("{} {name}", t("models.key_delete")),
                        onclick: move |_| on_action.call(ModelAction::AskDeleteKey(id_delete.clone())), {t("models.key_delete")} }
                }
            }
            if secret.typing {
                KeyBox { id: model.id.clone(), name: name.clone(), on_action }
            }
            if secret.ask_reveal {
                div { class: "mt-2 rounded border border-[var(--err)] p-2", role: "alertdialog",
                    "aria-label": t("models.key_reveal_ask"), "data-role": "key-reveal-confirm",
                    p { {t("models.key_reveal_ask")} }
                    div { class: "mt-2 flex gap-2",
                        button { class: BUTTON, r#type: "button", "data-role": "key-reveal-ok",
                            onclick: move |_| on_action.call(ModelAction::ConfirmReveal), {t("models.key_reveal")} }
                        button { class: BUTTON, r#type: "button", "data-role": "key-reveal-cancel",
                            onclick: move |_| on_action.call(ModelAction::CancelReveal), {t("models.cancel")} }
                    }
                }
            }
            if secret.ask_delete {
                div { class: "mt-2 rounded border border-[var(--err)] p-2", role: "alertdialog",
                    "aria-label": t("models.key_delete_ask"), "data-role": "key-delete-confirm",
                    p { {t("models.key_delete_ask")} }
                    div { class: "mt-2 flex gap-2",
                        button { class: BUTTON, r#type: "button", "data-role": "key-delete-ok",
                            onclick: move |_| on_action.call(ModelAction::ConfirmDeleteKey), {t("models.key_delete")} }
                        button { class: BUTTON, r#type: "button", "data-role": "key-delete-cancel",
                            onclick: move |_| on_action.call(ModelAction::CancelDeleteKey), {t("models.cancel")} }
                    }
                }
            }
            if let Some(k) = secret.revealed.as_ref() {
                p { class: "mt-2 text-xs", role: "status", "data-role": "key-revealed",
                    span { class: "font-mono break-all", "data-role": "key-value", {k.expose().to_owned()} }
                    " · "
                    {t("models.key_hides")}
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
    //! E-27 (docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md): the key controls of a model card.

    use super::*;
    use ahw_core::ai::models::ModelKind;
    use ahw_core::command::add_model;
    use ahw_core::secrets::{MemStore, SecretError, key_name};

    const KEY: &str = "sk-e27-never-on-screen";

    fn def(id: &str, key_env: &str) -> ModelDef {
        ModelDef {
            id: id.to_owned(),
            name: format!("Model {id}"),
            kind: ModelKind::OpenAi,
            model_id: "gpt-x".to_owned(),
            endpoint: String::new(),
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

    /// A refusing store: every call fails with a reason.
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

    /// `m1` names variable `E27_VAR` (unset), `m2` names `E27_SET` (set), `m3` names none.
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

    fn save(f: &mut Fixture, id: &str, key: &str) {
        f.ctl.act(ModelAction::SaveKey(
            id.to_owned(),
            Secret::new(key.to_owned()),
        ));
    }

    #[test]
    fn e27_01_the_card_says_where_the_key_comes_from() {
        let mut f = fixture();
        save(&mut f, "m3", KEY);
        let h = html(&f.ctl.view);
        assert!(card(&h, "m1").contains(t("models.key_missing")));
        assert!(card(&h, "m2").contains(&format!("{} E27_SET", t("models.key_env"))));
        assert!(card(&h, "m3").contains(t("models.key_stored")));
        // Only a saved key can be shown or deleted; every card can take a new one.
        for (id, has) in [("m1", false), ("m2", false), ("m3", true)] {
            let c = card(&h, id);
            assert!(c.contains("data-role=\"key-set\""), "{id}");
            assert_eq!(c.contains("data-role=\"key-reveal\""), has, "{id}");
            assert_eq!(c.contains("data-role=\"key-delete\""), has, "{id}");
        }
        // A saved key under a set variable: the variable wins, and the card says both.
        save(&mut f, "m2", KEY);
        assert!(card(&html(&f.ctl.view), "m2").contains(t("models.key_also_stored")));
    }

    #[test]
    fn e27_02_a_key_is_typed_in_a_box_that_hides_it_and_is_saved_in_the_store() {
        let mut f = fixture();
        f.ctl.act(ModelAction::OpenKeyBox("m1".to_owned()));
        let h = html(&f.ctl.view);
        let open = &h[h.find("data-role=\"key-input\"").unwrap()..];
        let input = &h[h[..h.len() - open.len()].rfind("<input").unwrap()..];
        let input = &input[..input.find('>').unwrap()];
        assert!(input.contains("type=\"password\""), "{input}");
        crate::a11y::assert_controls_named(&h);

        save(&mut f, "m1", &format!(" {KEY}\n"));
        assert!(f.ctl.view.error.is_none() && f.ctl.view.key_box.is_none());
        assert_eq!(f.store.get(&key_name("m1")).unwrap().as_deref(), Some(KEY));
        let h = html(&f.ctl.view);
        assert!(card(&h, "m1").contains(t("models.key_stored")));
        assert!(!h.contains(KEY), "a saved key is not on the page");
        assert!(!format!("{:?}", f.ctl.view).contains(KEY));
        assert!(
            !format!(
                "{:?}",
                ModelAction::SaveKey("m1".into(), Secret::new(KEY.into()))
            )
            .contains(KEY)
        );
    }

    #[test]
    fn e27_03_an_empty_key_or_a_failing_store_shows_the_reason_and_saves_nothing() {
        let mut f = fixture();
        save(&mut f, "m1", "   ");
        assert!(f.ctl.view.error.as_deref().unwrap().contains("trống"));
        assert_eq!(f.store.get(&key_name("m1")).unwrap(), None);

        let mut f = fixture_with(Arc::new(Refusing));
        f.ctl.act(ModelAction::OpenKeyBox("m1".to_owned()));
        save(&mut f, "m1", KEY);
        let why = f.ctl.view.error.clone().unwrap();
        assert!(
            why.contains("bị chính sách chặn") && !why.contains(KEY),
            "{why}"
        );
        assert!(
            f.ctl.view.key_box.is_some(),
            "the box stays open to try again"
        );
    }

    #[test]
    fn e27_04_show_asks_first_then_shows_for_five_seconds_and_covers_again() {
        let mut f = fixture();
        save(&mut f, "m1", KEY);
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
        assert!(card(&h, "m1").contains(KEY) && card(&h, "m1").contains(t("models.key_hides")));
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
        save(&mut f, "m1", KEY);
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
        save(&mut f, "m1", KEY);
        f.ctl.act(ModelAction::AskDeleteKey("m1".to_owned()));
        let h = html(&f.ctl.view);
        assert!(card(&h, "m1").contains("data-role=\"key-delete-confirm\""));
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
        save(&mut f, "m1", KEY);
        save(&mut f, "m3", "other-key");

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
        save(&mut f, "m1", KEY);
        f.ctl.act(ModelAction::OpenKeyBox("m2".to_owned()));
        f.ctl.act(ModelAction::AskReveal("m1".to_owned()));
        f.ctl.act(ModelAction::AskDeleteKey("m1".to_owned()));
        let h = html(&f.ctl.view);
        crate::a11y::assert_controls_named(&h);
        // Tab order inside a card: its buttons, then the key row, then what the key row opens.
        let c = card(&h, "m1");
        let at = |role: &str| c.find(&format!("data-role=\"{role}\"")).unwrap();
        assert!(at("model-remove") < at("key-set"));
        assert!(at("key-set") < at("key-reveal") && at("key-reveal") < at("key-delete"));
        assert!(
            at("key-delete") < at("key-reveal-confirm")
                && at("key-reveal-confirm") < at("key-delete-confirm")
        );
    }
}

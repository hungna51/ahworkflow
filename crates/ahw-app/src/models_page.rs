//! The Settings page "Model và API" (G4 T14): the model list, an Add form, an Edit form per
//! model (both built from `ConfigField`s, like a block's config form), "Thử kết nối" and Remove
//! with a confirmation that names the blocks it affects. All changes go through the command
//! layer of `ahw-core` and each is one undo step.

use std::path::PathBuf;
use std::sync::Arc;

use ahw_core::ai::models::{
    Affected, ConnectResult, ModelChange, ModelDef, Models, Ping, blank, blocks_using, fields,
    from_value, test_connection_store, to_value,
};
use ahw_core::catalog;
use ahw_core::command::{add_model, remove_model, undo_model, update_model};
use ahw_core::context::Context;
use dioxus::prelude::*;
use serde_json::Value;

use crate::config_form::ConfigForm;
use crate::strings::t;

type Env = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Asked before a used model is removed.
#[derive(Clone, PartialEq, Debug)]
pub struct Confirm {
    pub id: String,
    pub name: String,
    pub affected: Vec<Affected>,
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
}

#[derive(Clone, PartialEq, Debug)]
pub enum ModelAction {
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

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Re-reads `models.json`.
    pub fn refresh(&mut self) {
        match self.models.list() {
            Ok(list) => self.view.models = list,
            Err(e) => self.view.error = Some(format!("{}: {e}", t("models.save_error"))),
        }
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
            ModelAction::New => self.view.draft = Some(to_value(&blank())),
            ModelAction::Draft(v) => self.view.draft = Some(v),
            ModelAction::CancelNew => self.view.draft = None,
            ModelAction::AddDraft => {
                let def = self.view.draft.as_ref().map(from_value);
                match def {
                    Some(Ok(def)) => {
                        if self.change(add_model(&self.models, def)) {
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
                    self.change(update_model(&self.models, def));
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
                self.view.confirm = Some(Confirm {
                    name: m.name.clone(),
                    affected: blocks_using(&id, &refs),
                    id,
                });
            }
            ModelAction::ConfirmRemove => {
                if let Some(c) = self.view.confirm.take() {
                    let removed = remove_model(&self.models, &c.id, &[]);
                    if self.change(removed.map(|r| r.change)) && self.view.editing == Some(c.id) {
                        self.view.editing = None;
                    }
                }
            }
            ModelAction::CancelRemove => self.view.confirm = None,
        }
    }

    /// Takes back the last change.
    pub fn undo(&mut self) {
        if let Some(change) = self.undo.pop() {
            if let Err(e) = undo_model(&self.models, &change) {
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
                        model: m,
                        on_action,
                    }
                }
            }
        }
    }
}

#[component]
fn ModelCard(
    model: ModelDef,
    editing: bool,
    testing: bool,
    result: Option<ConnectResult>,
    on_action: EventHandler<ModelAction>,
) -> Element {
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

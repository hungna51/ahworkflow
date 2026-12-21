//! The "Plugin" page of Settings (G5b P6): the installed plugins with a switch each, install from a
//! folder or `.zip` and remove, both after a confirmation card; and a "Plugin: tên" page for every
//! plugin that declares `[[setting]]`, drawn from those declarations. See
//! `docs/specs/G5-khung-plugin-tro-ly/g5b-plan.md` sections 3 and 4.

#[cfg(test)]
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use ahw_core::command::{
    install_plugin_as, remove_plugin_as, replace_plugin_as, set_plugin_enabled_as,
    set_plugin_setting_as,
};
use ahw_core::context::Context;
use ahw_core::engine::Actor;
use ahw_core::plugin::{PluginCommand, PluginInfo, SettingDecl, SettingKind};
use ahw_core::plugin_limits::PluginLimits;
use ahw_core::plugin_settings;
use ahw_core::plugins::{
    InstallError, PluginManager, ReplacePreview, Row, Status, StoreKeys, Usage,
};
use ahw_core::retention::Remover;
use ahw_core::secrets::{self, SecretStore};
use dioxus::prelude::*;
use serde_json::{Map, Value, json};

use crate::dialogs::ConfirmCard;
use crate::storage_page::Remove;
use crate::strings::t;

/// Bumped when the plugins or their settings change, so every page that shows them draws again.
#[derive(Clone, Copy)]
pub struct Rev(pub Signal<u32>);

impl Rev {
    pub fn bump(mut self) {
        *self.0.write() += 1;
    }
}

/// What the page shows under the list.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Step {
    #[default]
    Idle,
    /// The plugin an install would add, waiting for the user to confirm or cancel.
    Install { from: PathBuf, info: PluginInfo },
    /// The preview of replacing an already-installed plugin, waiting for confirmation.
    Replace {
        from: PathBuf,
        preview: ReplacePreview,
    },
    /// The plugin a removal would take away and what the workflows use of it.
    Remove {
        id: String,
        title: String,
        usage: Usage,
    },
}

/// The state of the Plugin page and what its buttons do.
pub struct Plugins {
    manager: Option<Arc<PluginManager>>,
    remover: Option<Arc<dyn Remover + Send + Sync>>,
    store: Option<Arc<dyn SecretStore>>,
    /// Where the commands write the action log; a bare context logs nothing.
    ctx: Context,
    pub path: String,
    pub step: Step,
    pub notice: Option<String>,
    pub error: Option<String>,
}

impl Plugins {
    pub fn new(
        manager: Option<Arc<PluginManager>>,
        remover: Option<Arc<dyn Remover + Send + Sync>>,
        store: Option<Arc<dyn SecretStore>>,
    ) -> Self {
        Self {
            manager,
            remover,
            store,
            ctx: Context::new(),
            path: String::new(),
            step: Step::Idle,
            notice: None,
            error: None,
        }
    }

    /// Runs the buttons as the user and writes each to the action log of `ctx`.
    pub fn audited(mut self, ctx: Context) -> Self {
        self.ctx = ctx;
        self
    }

    pub fn rows(&self) -> Vec<Row> {
        self.manager.as_ref().map_or_else(Vec::new, |m| m.list())
    }

    fn fail(&mut self, text: impl Into<String>) {
        self.error = Some(text.into());
    }

    /// "Cài": looks at what is at the path and asks before installing it.
    pub fn begin_install(&mut self) {
        (self.step, self.notice, self.error) = (Step::Idle, None, None);
        let text = self.path.trim().trim_matches('"').to_owned();
        if text.is_empty() {
            return self.fail(t("plugins.no_path"));
        }
        let Some(m) = self.manager.clone() else {
            return self.fail(t("plugins.no_manager"));
        };
        let from = PathBuf::from(&text);
        let preview = if is_zip(&from) {
            m.preview_zip(&from)
        } else if from.is_dir() {
            m.preview_dir(&from)
        } else {
            return self.fail(t("plugins.not_found"));
        };
        match preview {
            Ok(info) => self.step = Step::Install { from, info },
            Err(InstallError::Exists(_)) => {
                let replace = if is_zip(&from) {
                    m.preview_replace_zip(&from)
                } else {
                    m.preview_replace_dir(&from)
                };
                match replace {
                    Ok(preview) => self.step = Step::Replace { from, preview },
                    Err(e) => self.fail(format!("{} {e}", t("plugins.cannot_replace"))),
                }
            }
            Err(e) => self.fail(format!("{} {e}", t("plugins.cannot_install"))),
        }
    }

    /// "Gỡ": counts what the workflows use of the plugin and asks before removing it.
    pub fn begin_remove(&mut self, id: &str) {
        (self.step, self.notice, self.error) = (Step::Idle, None, None);
        let Some(m) = self.manager.clone() else {
            return self.fail(t("plugins.no_manager"));
        };
        let title = m.info(id).map_or_else(|| id.to_owned(), |i| i.title);
        self.step = Step::Remove {
            id: id.to_owned(),
            title,
            usage: m.usage(id),
        };
    }

    /// The answer to the confirmation card. Cancel changes nothing. Returns whether the
    /// plugins changed.
    pub fn answer(&mut self, ok: bool) -> bool {
        let step = std::mem::take(&mut self.step);
        if !ok {
            return false;
        }
        let Some(m) = self.manager.clone() else {
            self.fail(t("plugins.no_manager"));
            return false;
        };
        match step {
            Step::Idle => false,
            Step::Install { from, .. } => {
                match install_plugin_as(&self.ctx, Actor::User, &m, &from) {
                    Ok(id) => {
                        self.path.clear();
                        self.notice = Some(format!("{} {id}", t("plugins.installed")));
                        true
                    }
                    Err(e) => {
                        self.fail(format!("{} {e}", t("plugins.cannot_install")));
                        false
                    }
                }
            }
            Step::Replace { from, .. } => {
                let Some(remover) = self.remover.clone() else {
                    self.fail(t("storage.no_bin"));
                    return false;
                };
                let keys = StoreKeys(self.store.clone());
                match replace_plugin_as(&self.ctx, Actor::User, &m, &*remover, &keys, &from) {
                    Ok(report) => {
                        self.path.clear();
                        let mut msg = format!("{} {}", t("plugins.replaced"), report.info.id);
                        if !report.warnings.is_empty() {
                            msg.push_str(&format!(" ({})", report.warnings.join("; ")));
                        }
                        self.notice = Some(msg);
                        true
                    }
                    Err(e) => {
                        self.fail(format!("{} {e}", t("plugins.cannot_replace")));
                        false
                    }
                }
            }
            Step::Remove { id, .. } => {
                let Some(remover) = self.remover.clone() else {
                    self.fail(t("storage.no_bin"));
                    return false;
                };
                let keys = StoreKeys(self.store.clone());
                match remove_plugin_as(&self.ctx, Actor::User, &m, &*remover, &keys, &id) {
                    Ok(_) => {
                        self.notice = Some(format!("{} {id}", t("plugins.removed")));
                        true
                    }
                    Err(e) => {
                        self.fail(format!("{} {e}", t("plugins.cannot_remove")));
                        true
                    }
                }
            }
        }
    }

    pub fn toggle(&mut self, id: &str, on: bool) {
        (self.notice, self.error) = (None, None);
        let done = match &self.manager {
            Some(m) => {
                set_plugin_enabled_as(&self.ctx, Actor::User, m, id, on).map_err(|e| e.to_string())
            }
            None => Err(t("plugins.no_manager").to_owned()),
        };
        if let Err(e) = done {
            self.fail(e);
        }
    }
}

fn is_zip(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

/// The page, with the contexts of the app (all optional, so a bare render works).
#[component]
pub fn PluginsPage() -> Element {
    let ctx = try_use_context::<Context>().unwrap_or_default();
    let rev = try_use_context::<Rev>();
    let manager = try_use_context::<Arc<PluginManager>>();
    let remover = try_use_context::<Remove>().map(|r| r.0);
    let mut state =
        use_signal(|| Plugins::new(manager, remover, secrets::store(&ctx)).audited(ctx.clone()));
    // Another page changed the plugins: draw the list again.
    let _ = rev.map(|r| (r.0)());
    let changed = move |yes: bool| {
        if yes && let Some(r) = rev {
            r.bump();
        }
    };
    let s = state.read();
    rsx! {
        PluginsView {
            rows: s.rows(),
            path: s.path.clone(),
            step: s.step.clone(),
            notice: s.notice.clone(),
            error: s.error.clone(),
            on_path: move |p: String| state.write().path = p,
            on_install: move |()| state.write().begin_install(),
            on_toggle: move |(id, on): (String, bool)| {
                state.write().toggle(&id, on);
                changed(true);
            },
            on_remove: move |id: String| state.write().begin_remove(&id),
            on_answer: move |ok: bool| {
                let yes = state.write().answer(ok);
                changed(yes);
            },
        }
    }
}

#[component]
pub fn PluginsView(
    rows: Vec<Row>,
    path: String,
    step: Step,
    notice: Option<String>,
    error: Option<String>,
    on_path: EventHandler<String>,
    on_install: EventHandler<()>,
    on_toggle: EventHandler<(String, bool)>,
    on_remove: EventHandler<String>,
    on_answer: EventHandler<bool>,
) -> Element {
    let field = "mt-1 block w-full max-w-xl rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1.5";
    rsx! {
        div { class: "space-y-6",
            if rows.is_empty() {
                p { class: "text-[var(--text-muted)]", "data-role": "plugins-empty", {t("plugins.empty")} }
            } else {
                ul { class: "space-y-3", "data-role": "plugins-list",
                    for row in rows {
                        PluginRow { key: "{row.id}", row, on_toggle, on_remove }
                    }
                }
            }
            form {
                "data-role": "plugins-install",
                onsubmit: move |e| {
                    e.prevent_default();
                    on_install.call(());
                },
                label { class: "block",
                    {t("plugins.install_label")}
                    input {
                        class: field,
                        r#type: "text",
                        value: path,
                        placeholder: t("plugins.path_hint"),
                        "data-role": "plugin-path",
                        oninput: move |e| on_path.call(e.value()),
                    }
                }
                button { class: "mt-3 rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]", r#type: "submit", "data-role": "plugin-install", {t("plugins.install")} }
            }
            if let Some(e) = &error {
                p { class: "text-[var(--err)]", role: "alert", "data-role": "plugins-error", {e.as_str()} }
            }
            if let Some(n) = &notice {
                p { role: "status", "data-role": "plugins-notice", {n.as_str()} }
            }
            match &step {
                Step::Idle => rsx! {},
                Step::Install { info, .. } => rsx! { InstallCard { info: info.clone(), on_answer } },
                Step::Replace { preview, .. } => {
                    rsx! { ReplaceCard { preview: preview.clone(), on_answer } }
                }
                Step::Remove { title, usage, .. } => rsx! { RemoveCard { title: title.clone(), usage: usage.clone(), on_answer } },
            }
        }
    }
}

#[component]
fn PluginRow(
    row: Row,
    on_toggle: EventHandler<(String, bool)>,
    on_remove: EventHandler<String>,
) -> Element {
    let btn = "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]";
    let on = row.status == Status::Enabled;
    let broken = matches!(row.status, Status::Error(_));
    let (id, id2) = (row.id.clone(), row.id.clone());
    rsx! {
        li {
            class: "rounded border border-[var(--border-c)] bg-[var(--surface)] p-3",
            "data-role": "plugin-row",
            "data-plugin": "{row.id}",
            div { class: "flex flex-wrap items-start justify-between gap-2",
                div { class: "min-w-0",
                    p { class: "break-words font-semibold", "data-role": "plugin-title",
                        {row.title.as_str()}
                        if !row.version.is_empty() {
                            span { class: "ml-2 font-normal text-[var(--text-muted)]", "data-role": "plugin-version", "v{row.version}" }
                        }
                    }
                    if !row.description.is_empty() {
                        p { class: "break-words text-[var(--text-muted)]", "data-role": "plugin-description", {row.description.as_str()} }
                    }
                    if !broken {
                        p { class: "text-[var(--text-muted)]", "data-role": "plugin-counts",
                            "{row.blocks} {t(\"plugins.blocks\")} · {row.tools} {t(\"plugins.tools\")} · {row.tabs} {t(\"plugins.tabs\")}"
                        }
                    }
                    match &row.status {
                        Status::Enabled => rsx! { p { "data-role": "plugin-status", {t("plugins.on")} } },
                        Status::Disabled => rsx! { p { class: "text-[var(--text-muted)]", "data-role": "plugin-status", {t("plugins.off")} } },
                        Status::Error(why) => rsx! {
                            p { class: "break-words text-[var(--err)]", "data-role": "plugin-error",
                                "{t(\"plugins.error\")} {why}"
                            }
                        },
                    }
                }
                div { class: "flex shrink-0 items-center gap-2",
                    if !broken {
                        button {
                            class: "rounded-full border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)] aria-checked:bg-[var(--accent-c)] aria-checked:text-[var(--accent-fg)]",
                            r#type: "button",
                            role: "switch",
                            "aria-checked": if on { "true" } else { "false" },
                            "aria-label": "{t(\"plugins.switch\")} {row.title}",
                            "data-role": "plugin-switch",
                            onclick: move |_| on_toggle.call((id.clone(), !on)),
                            if on { {t("plugins.switch_on")} } else { {t("plugins.switch_off")} }
                        }
                        button {
                            class: btn,
                            r#type: "button",
                            "aria-label": "{t(\"plugins.remove_title\")} {row.title}",
                            "data-role": "plugin-remove",
                            onclick: move |_| on_remove.call(id2.clone()),
                            {t("plugins.remove")}
                        }
                    }
                }
            }
        }
    }
}

fn command_kind_label(of: &str) -> &'static str {
    match of {
        "block" => t("plugins.blocks"),
        "tool" => t("plugins.tools"),
        "listen" => t("plugins.listen"),
        _ => t("plugins.tabs"),
    }
}

fn version_badge(version: &str) -> String {
    if version.is_empty() {
        t("plugins.replace_old_empty").to_owned()
    } else {
        format!("v{version}")
    }
}

#[component]
fn CommandList(
    commands: Vec<PluginCommand>,
    role: &'static str,
    listen_role: &'static str,
) -> Element {
    rsx! {
        p { class: "mt-2", {t("plugins.commands")} }
        if commands.is_empty() {
            p { class: "text-[var(--text-muted)]", "data-role": "{role}", {t("plugins.no_commands")} }
        } else {
            ul { class: "mt-1 space-y-1", "data-role": "{role}",
                for (i, c) in commands.iter().enumerate() {
                    li { key: "{i}", class: "break-all",
                        span { class: "text-[var(--text-muted)]", "{command_kind_label(c.of)} {c.name}: " }
                        code { class: "font-mono", {c.line.as_str()} }
                        if c.of == "listen" {
                            span { class: "text-[var(--text-muted)]", "data-role": "{listen_role}", " {t(\"plugins.listen_note\")}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn InstallCard(info: PluginInfo, on_answer: EventHandler<bool>) -> Element {
    rsx! {
        ConfirmCard { prefix: "plugin-install", title: t("plugins.install_title").to_owned(), ok: t("plugins.install"), on_answer,
            p { class: "break-words", "data-role": "plugin-install-name",
                {info.title.as_str()}
                if !info.version.is_empty() {
                    " v{info.version}"
                }
            }
            p { class: "mt-1 text-[var(--text-muted)]", "data-role": "plugin-install-counts",
                "{t(\"plugins.will_add\")} {info.blocks.len()} {t(\"plugins.blocks\")} · {info.tools.len()} {t(\"plugins.tools\")} · {info.tabs.len()} {t(\"plugins.tabs\")}"
            }
            CommandList {
                commands: info.commands.clone(),
                role: "plugin-install-commands",
                listen_role: "plugin-install-listen",
            }
            p { class: "mt-2 text-[var(--text-muted)]", {t("plugins.trust")} }
        }
    }
}

#[component]
fn ReplaceCard(preview: ReplacePreview, on_answer: EventHandler<bool>) -> Element {
    let info = &preview.info;
    let old_label = preview.old_version.as_deref().map_or_else(
        || t("plugins.replace_old_unknown").to_owned(),
        version_badge,
    );
    let new_label = version_badge(&info.version);
    let has_warnings = !preview.removed_blocks.is_empty()
        || !preview.removed_tools.is_empty()
        || preview.removed_usage.blocks > 0
        || !preview.settings.reset_settings.is_empty()
        || !preview.settings.removed_secrets.is_empty();
    rsx! {
        ConfirmCard { prefix: "plugin-replace", title: t("plugins.replace_title").to_owned(), ok: t("plugins.replace"), on_answer,
            p { class: "break-words", "data-role": "plugin-replace-name",
                "{info.title} · {t(\"plugins.replace_version\")}: {old_label} → {new_label}"
            }
            p { class: "mt-1 text-[var(--text-muted)]", "data-role": "plugin-replace-counts",
                "{t(\"plugins.replace_counts\")} {info.blocks.len()} {t(\"plugins.blocks\")} · {info.tools.len()} {t(\"plugins.tools\")} · {info.tabs.len()} {t(\"plugins.tabs\")}"
            }
            CommandList {
                commands: info.commands.clone(),
                role: "plugin-replace-commands",
                listen_role: "plugin-replace-listen",
            }
            p { class: "mt-2 text-[var(--text-muted)]", "data-role": "plugin-replace-keep", {t("plugins.replace_keep")} }
            if has_warnings {
                div { class: "mt-2 space-y-1 rounded border border-[var(--border-c)] p-2", "data-role": "plugin-replace-warn",
                    if !preview.removed_blocks.is_empty() {
                        p { class: "break-words", "data-role": "plugin-replace-removed-blocks",
                            "{t(\"plugins.replace_removed_blocks\")} {preview.removed_blocks.join(\", \")}"
                        }
                    }
                    if preview.removed_usage.blocks > 0 {
                        p { class: "break-words", "data-role": "plugin-replace-used",
                            "{preview.removed_usage.blocks} {t(\"plugins.used_blocks\")} {preview.removed_usage.workflows.len()} workflow: {preview.removed_usage.workflows.join(\", \")}"
                        }
                    }
                    if !preview.removed_tools.is_empty() {
                        p { class: "break-words", "data-role": "plugin-replace-removed-tools",
                            "{t(\"plugins.replace_removed_tools\")} {preview.removed_tools.join(\", \")}"
                        }
                    }
                    if !preview.settings.reset_settings.is_empty() {
                        p { class: "break-words text-[var(--text-muted)]", "data-role": "plugin-replace-reset-settings",
                            "{t(\"plugins.replace_reset_settings\")} {preview.settings.reset_settings.join(\", \")}"
                        }
                    }
                    if !preview.settings.removed_secrets.is_empty() {
                        p { class: "break-words text-[var(--text-muted)]", "data-role": "plugin-replace-removed-secrets",
                            "{t(\"plugins.replace_removed_secrets\")} {preview.settings.removed_secrets.join(\", \")}"
                        }
                    }
                }
            }
            p { class: "mt-2 text-[var(--text-muted)]", {t("plugins.trust")} }
        }
    }
}

#[component]
fn RemoveCard(title: String, usage: Usage, on_answer: EventHandler<bool>) -> Element {
    rsx! {
        ConfirmCard { prefix: "plugin-remove", title: format!("{} {title}", t("plugins.remove_title")), ok: t("plugins.remove"), on_answer,
            if usage.blocks == 0 {
                p { "data-role": "plugin-remove-usage", {t("plugins.unused")} }
            } else {
                p { "data-role": "plugin-remove-usage",
                    "{usage.blocks} {t(\"plugins.used_blocks\")} {usage.workflows.len()} workflow: {usage.workflows.join(\", \")}"
                }
                p { class: "mt-1 text-[var(--text-muted)]", {t("plugins.used_note")} }
            }
            p { class: "mt-2 text-[var(--text-muted)]", "data-role": "plugin-remove-note", {t("plugins.remove_note")} }
        }
    }
}

// ---- The "Plugin: tên" page ------------------------------------------------------------

/// What the user typed or ticked in one control.
#[derive(Debug, Clone, PartialEq)]
pub enum Raw {
    Text(String),
    Bool(bool),
}

/// The value a setting had before a change, so Undo can put it back. Never a secret.
#[derive(Debug, Clone, PartialEq)]
pub struct Prev {
    pub plugin: String,
    pub key: String,
    pub value: Value,
}

/// The changes of the plugin pages that Undo can take back, newest last.
#[derive(Clone, Copy)]
pub struct UndoStack(pub Signal<Vec<Prev>>);

/// What a control gives, as the JSON value of the setting. A wrong number is refused here.
pub fn parse(decl: &SettingDecl, raw: Raw) -> Result<Value, String> {
    match raw {
        Raw::Bool(b) => Ok(Value::Bool(b)),
        Raw::Text(s) if decl.kind == SettingKind::Number => {
            let n: f64 = s
                .trim()
                .parse()
                .map_err(|_| format!("`{}` phải là số", decl.key))?;
            if n.fract() == 0.0 && n.abs() < 1e15 {
                Ok(json!(n as i64))
            } else {
                serde_json::Number::from_f64(n)
                    .map(Value::Number)
                    .ok_or_else(|| format!("`{}` phải là số", decl.key))
            }
        }
        Raw::Text(s) => Ok(Value::String(s)),
    }
}

/// The value the page shows for `decl`: the saved one, else its default, else an empty one.
fn shown(decl: &SettingDecl, values: &Map<String, Value>) -> Option<Value> {
    values.get(&decl.key).cloned().or(match decl.kind {
        SettingKind::Text | SettingKind::Dir => Some(json!("")),
        SettingKind::Bool => Some(json!(false)),
        _ => None,
    })
}

/// Saves one setting of plugin `id`. On success returns what to put back on Undo (none for a secret
/// or a value there was none of).
#[cfg(test)]
pub fn save(
    manager: &PluginManager,
    store: Option<&dyn SecretStore>,
    id: &str,
    key: &str,
    raw: Raw,
) -> Result<Option<Prev>, String> {
    save_as(&Context::new(), manager, store, id, key, raw)
}

/// [`save`], written to the action log of `ctx` as the user.
pub fn save_as(
    ctx: &Context,
    manager: &PluginManager,
    store: Option<&dyn SecretStore>,
    id: &str,
    key: &str,
    raw: Raw,
) -> Result<Option<Prev>, String> {
    let info = manager
        .info(id)
        .ok_or_else(|| t("plugins.gone").to_owned())?;
    let decl = info
        .settings
        .iter()
        .find(|d| d.key == key)
        .ok_or_else(|| format!("plugin không khai báo cài đặt `{key}`"))?;
    let value = parse(decl, raw)?;
    let dir = manager.plugin_dir(id);
    let before = (decl.kind != SettingKind::Secret)
        .then(|| shown(decl, &plugin_settings::load_values(&dir, &info.settings)))
        .flatten();
    set_plugin_setting_as(ctx, Actor::User, manager, store, id, key, &value)?;
    Ok(before.map(|value| Prev {
        plugin: id.to_owned(),
        key: key.to_owned(),
        value,
    }))
}

/// Puts back what `prev` holds.
#[cfg(test)]
pub fn undo(
    manager: &PluginManager,
    store: Option<&dyn SecretStore>,
    prev: Prev,
) -> Result<(), String> {
    save(
        manager,
        store,
        &prev.plugin,
        &prev.key,
        match prev.value {
            Value::Bool(b) => Raw::Bool(b),
            Value::String(s) => Raw::Text(s),
            other => Raw::Text(other.to_string()),
        },
    )
    .map(drop)
}

/// `(id, title)` of every plugin that declares `[[setting]]`: only those get a page.
pub fn settings_pages(manager: &PluginManager) -> Vec<(String, String)> {
    let with = manager
        .infos()
        .into_iter()
        // A listening plugin has a page even with no setting of its own: its ceiling (G7).
        .filter(|i| !i.settings.is_empty() || i.listen.is_some());
    with.map(|i| (i.id, i.title)).collect()
}

/// The `[[setting]]` page of plugin `id`.
#[component]
pub fn PluginSettingsPage(id: String) -> Element {
    let ctx = try_use_context::<Context>().unwrap_or_default();
    let manager = try_use_context::<Arc<PluginManager>>();
    let rev = try_use_context::<Rev>();
    let stack = try_use_context::<UndoStack>();
    let store = secrets::store(&ctx);
    let mut error = use_signal(|| None::<String>);
    let epoch = rev.map_or(0, |r| (r.0)());
    let Some((m, info)) = manager.and_then(|m| Some((m.clone(), m.info(&id)?))) else {
        return rsx! { p { class: "text-[var(--text-muted)]", {t("plugins.gone")} } };
    };
    let values = plugin_settings::load_values(&m.plugin_dir(&id), &info.settings);
    let saved: Vec<String> = info
        .settings
        .iter()
        .filter(|d| d.kind == SettingKind::Secret)
        .filter(|d| {
            store.as_ref().is_some_and(|s| {
                s.get(&plugin_settings::secret_name(&id, &d.key))
                    .ok()
                    .flatten()
                    .is_some()
            })
        })
        .map(|d| d.key.clone())
        .collect();
    let dir = m.plugin_dir(&id);
    let running: Vec<String> = (ctx.service::<PluginLimits>("plugin.limits").into_iter())
        .flat_map(|l| l.listening(&id))
        .map(|wf| {
            wf.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let ceiling = plugin_settings::ceiling(&dir);
    let listens = info.listen.is_some();
    // Tabs the plugin places in its settings page, drawn below the settings.
    let settings_tabs: Vec<String> = (info.tabs.iter())
        .filter(|d| d.place == ahw_core::plugin::TabPlace::Settings)
        .map(|d| d.name.clone())
        .collect();
    let tab_plugin = id.clone();
    rsx! {
        if listens {
            PluginListenView {
                running,
                ceiling,
                on_ceiling: move |text: String| {
                    let saved = match text.trim().parse::<usize>() {
                        Ok(n) if n >= 1 => plugin_settings::set_ceiling(&dir, n),
                        _ => Err(t("plugins.ceiling_bad").to_owned()),
                    };
                    error.set(saved.err());
                    if let Some(r) = rev {
                        r.bump();
                    }
                },
            }
        }
        PluginSettingsView {
            decls: info.settings.clone(),
            values,
            saved,
            epoch,
            error: error(),
            on_input: move |(key, raw): (String, Raw)| {
                match save_as(&ctx, &m, store.as_deref(), &id, &key, raw) {
                    Ok(prev) => {
                        error.set(None);
                        if let (Some(prev), Some(mut s)) = (prev, stack) {
                            s.0.write().push(prev);
                        }
                    }
                    Err(e) => error.set(Some(e)),
                }
                if let Some(r) = rev {
                    r.bump();
                }
            },
        }
        for tab in settings_tabs {
            div { key: "{tab}", class: "mt-6", "data-role": "plugin-settings-tab", "data-tab": "{tab}",
                crate::plugin_tab::PluginTab { plugin: tab_plugin.clone(), tab: tab.clone() }
            }
        }
    }
}

/// What the page of a listening plugin says about its listener (G7 items 25, 32): whether it
/// runs and for which workflows, and the box of the plugin's ceiling.
#[component]
pub fn PluginListenView(
    /// The workflows whose engine runs the listener now.
    running: Vec<String>,
    ceiling: usize,
    on_ceiling: EventHandler<String>,
) -> Element {
    rsx! {
        section { class: "mb-5 space-y-2", "data-role": "plugin-listen",
            p { "data-role": "plugin-listen-state",
                "{t(\"plugins.listen_line\")} "
                if running.is_empty() {
                    {t("plugins.listen_idle")}
                } else {
                    "{t(\"plugins.listen_running\")} {running.join(\", \")}"
                }
            }
            label { class: "block",
                {t("plugins.ceiling")}
                input {
                    class: "mt-1 block w-32 rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1.5",
                    r#type: "number",
                    min: "1",
                    step: "1",
                    value: "{ceiling}",
                    "data-role": "plugin-ceiling",
                    onchange: move |e| on_ceiling.call(e.value()),
                }
            }
            p { class: "text-[var(--text-muted)]", {t("plugins.ceiling_help")} }
        }
    }
}

/// The controls of a plugin's `[[setting]]` tables. A secret is never drawn: only whether one is saved.
#[component]
pub fn PluginSettingsView(
    decls: Vec<SettingDecl>,
    values: Map<String, Value>,
    /// Keys of the `secret` settings that have a value in the key store.
    saved: Vec<String>,
    /// Changes on every save, so a secret box that was typed in starts empty again.
    epoch: u32,
    error: Option<String>,
    on_input: EventHandler<(String, Raw)>,
) -> Element {
    let field = "mt-1 block w-full max-w-xl rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1.5";
    rsx! {
        div { class: "space-y-5", "data-role": "plugin-settings",
            if let Some(e) = &error {
                p { class: "text-[var(--err)]", role: "alert", "data-role": "plugin-settings-error", {e.as_str()} }
            }
            for d in decls {
                {
                    let key = d.key.clone();
                    let clear_key = d.key.clone();
                    let pick_key = d.key.clone();
                    let text = match values.get(&d.key) {
                        Some(Value::String(s)) => s.clone(),
                        Some(Value::Number(n)) => n.to_string(),
                        _ => String::new(),
                    };
                    let on = values.get(&d.key).and_then(Value::as_bool).unwrap_or(false);
                    let has_secret = saved.contains(&d.key);
                    rsx! {
                        div { key: "{d.key}", "data-role": "plugin-setting", "data-key": "{d.key}",
                            match d.kind {
                                SettingKind::Bool => rsx! {
                                    label { class: "flex items-center gap-2",
                                        input {
                                            r#type: "checkbox",
                                            checked: on,
                                            "data-role": "setting-bool",
                                            onchange: move |e| on_input.call((key.clone(), Raw::Bool(e.checked()))),
                                        }
                                        "{d.label}"
                                    }
                                },
                                SettingKind::Choice => rsx! {
                                    label { class: "block",
                                        "{d.label}"
                                        select {
                                            class: field,
                                            "data-role": "setting-choice",
                                            onchange: move |e| on_input.call((key.clone(), Raw::Text(e.value()))),
                                            for c in d.choices.iter() {
                                                option { key: "{c}", value: "{c}", selected: *c == text, "{c}" }
                                            }
                                        }
                                    }
                                },
                                kind => rsx! {
                                    label { class: "block",
                                        "{d.label}"
                                        input {
                                            key: "{d.key}-{epoch}",
                                            class: field,
                                            r#type: match kind {
                                                SettingKind::Number => "number",
                                                SettingKind::Secret => "password",
                                                _ => "text",
                                            },
                                            autocomplete: "off",
                                            step: (kind == SettingKind::Number).then_some("any"),
                                            min: d.min.map(|m| m.to_string()),
                                            max: d.max.map(|m| m.to_string()),
                                            // A secret has no value here: only whether one is saved.
                                            value: text.clone(),
                                            placeholder: (kind == SettingKind::Secret).then(|| if has_secret { t("plugins.secret_saved") } else { t("plugins.secret_empty") }),
                                            "data-role": match kind {
                                                SettingKind::Number => "setting-number",
                                                SettingKind::Secret => "setting-secret",
                                                SettingKind::Dir => "setting-dir",
                                                _ => "setting-text",
                                            },
                                            onchange: move |e| {
                                                if kind != SettingKind::Secret || !e.value().is_empty() {
                                                    on_input.call((key.clone(), Raw::Text(e.value())));
                                                }
                                            },
                                        }
                                    }
                                    if kind == SettingKind::Dir {
                                        button {
                                            class: "mt-2 rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                                            r#type: "button",
                                            "aria-label": "{t(\"config.pick_dir\")} {d.label}",
                                            "data-role": "setting-dir-pick",
                                            onclick: move |_| {
                                                if let Some(p) = crate::dialogs::pick_path(ahw_core::registry::PathKind::Dir) {
                                                    on_input.call((pick_key.clone(), Raw::Text(p.to_string_lossy().into_owned())));
                                                }
                                            },
                                            {t("config.pick_dir")}
                                        }
                                    }
                                    if kind == SettingKind::Secret && has_secret {
                                        button {
                                            class: "mt-2 rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                                            r#type: "button",
                                            "aria-label": "{t(\"plugins.secret_clear\")} {d.label}",
                                            "data-role": "setting-secret-clear",
                                            onclick: move |_| on_input.call((clear_key.clone(), Raw::Text(String::new()))),
                                            {t("plugins.secret_clear")}
                                        }
                                    }
                                },
                            }
                            if !d.description.is_empty() {
                                p { class: "mt-1 text-[var(--text-muted)]", {d.description.as_str()} }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;
    use std::path::Path;
    use std::sync::Mutex;

    use ahw_core::registry;
    use ahw_core::secrets::MemStore;

    const ALPHA: &str = r#"
setting = [
  { key = "ten", label = "Tên hiện", kind = "text", default = "a" },
  { key = "so_dong", label = "Số dòng", kind = "number", default = 10, min = 1, max = 100 },
  { key = "bat", label = "Bật thêm", kind = "bool", default = true },
  { key = "che_do", label = "Chế độ", kind = "choice", choices = ["nhanh", "day-du"], default = "nhanh" },
  { key = "thu_muc", label = "Thư mục đơn", kind = "dir" },
  { key = "khoa", label = "Khóa API", kind = "secret" },
]
[plugin]
title = "Alpha"
version = "1.2.3"
description = "Làm thử một plugin"
[[block]]
kind = "k_alpha"
command = ["python", "run.py", "--khoi"]
[[tool]]
name = "t_alpha"
description = "d"
command = ["python", "run.py", "--tool"]
[[tab]]
name = "tab_alpha"
title = "Tab"
command = ["python", "run.py", "--tab"]
"#;

    /// A Recycle Bin that deletes the folder and remembers it.
    #[derive(Default)]
    struct Bin(Mutex<Vec<PathBuf>>);

    impl Remover for Bin {
        fn remove(&self, path: &Path) -> io::Result<()> {
            self.0.lock().unwrap().push(path.to_owned());
            fs::remove_dir_all(path)
        }
    }

    struct Rig {
        data: tempfile::TempDir,
        src: tempfile::TempDir,
        ctx: Context,
        manager: Arc<PluginManager>,
        bin: Arc<Bin>,
        store: Arc<MemStore>,
    }

    fn rig() -> Rig {
        let data = tempfile::tempdir().unwrap();
        let ctx = Context::new();
        let manager = Arc::new(PluginManager::new(ctx.clone(), data.path()));
        Rig {
            data,
            src: tempfile::tempdir().unwrap(),
            ctx,
            manager,
            bin: Arc::default(),
            store: Arc::default(),
        }
    }

    impl Rig {
        fn page(&self) -> Plugins {
            Plugins::new(
                Some(self.manager.clone()),
                Some(self.bin.clone() as Arc<dyn Remover + Send + Sync>),
                Some(self.store.clone() as Arc<dyn SecretStore>),
            )
        }

        /// A plugin folder outside the data folder, to install from.
        fn source(&self, name: &str, toml: &str) -> PathBuf {
            let d = self.src.path().join(name);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("plugin.toml"), toml).unwrap();
            d
        }

        /// A plugin that is already installed.
        fn install(&self, name: &str, toml: &str) {
            self.manager.install_dir(&self.source(name, toml)).unwrap();
        }
    }

    /// Renders what `app` builds, inside a runtime (event handlers need one).
    fn ssr(app: impl Fn() -> Element + 'static) -> String {
        #[derive(Clone)]
        struct App(std::rc::Rc<dyn Fn() -> Element>);
        impl PartialEq for App {
            fn eq(&self, other: &Self) -> bool {
                std::rc::Rc::ptr_eq(&self.0, &other.0)
            }
        }
        #[allow(non_snake_case)]
        fn Root(app: App) -> Element {
            (app.0)()
        }
        let mut dom = VirtualDom::new_with_props(Root, App(std::rc::Rc::new(app)));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn view(p: &Plugins) -> String {
        let (rows, step, notice, error) =
            (p.rows(), p.step.clone(), p.notice.clone(), p.error.clone());
        ssr(move || {
            rsx! {
                PluginsView {
                    rows: rows.clone(),
                    path: String::new(),
                    step: step.clone(),
                    notice: notice.clone(),
                    error: error.clone(),
                    on_path: |_| {},
                    on_install: |_| {},
                    on_toggle: |_| {},
                    on_remove: |_| {},
                    on_answer: |_| {},
                }
            }
        })
    }

    /// The settings page of plugin `id` as the app draws it.
    fn form(r: &Rig, id: &str) -> String {
        let info = r.manager.info(id).unwrap();
        let values = plugin_settings::load_values(&r.manager.plugin_dir(id), &info.settings);
        let saved: Vec<String> = (info.settings.iter())
            .filter(|d| {
                r.store
                    .get(&plugin_settings::secret_name(id, &d.key))
                    .unwrap()
                    .is_some()
            })
            .map(|d| d.key.clone())
            .collect();
        ssr(move || {
            rsx! {
                PluginSettingsView {
                    decls: info.settings.clone(),
                    values: values.clone(),
                    saved: saved.clone(),
                    epoch: 0u32,
                    error: None,
                    on_input: |_| {},
                }
            }
        })
    }

    fn has_all(h: &str, parts: &str) {
        for p in parts.split('|') {
            assert!(h.contains(p), "{p} missing in {h}");
        }
    }

    fn save_text(r: &Rig, key: &str, text: &str) -> Result<Option<Prev>, String> {
        save(
            &r.manager,
            Some(&*r.store),
            "alpha",
            key,
            Raw::Text(text.into()),
        )
    }

    #[test]
    fn pl18_the_list_shows_every_plugin_with_its_facts_a_named_switch_and_the_reason_of_a_failure()
    {
        let r = rig();
        r.install("alpha", ALPHA);
        r.install("beta", "[[block]]\nkind = \"k_beta\"\ncommand = [\"x\"]\n");
        r.manager.set_enabled("beta", false).unwrap();
        let plugins = r.data.path().join("plugins");
        fs::create_dir_all(plugins.join("broken")).unwrap();
        fs::write(plugins.join("broken/plugin.toml"), "[[block]\nkind = 1\n").unwrap();
        r.manager.reload();

        let h = view(&r.page());
        has_all(
            &h,
            "Alpha|v1.2.3|Làm thử một plugin|1 module · 1 công cụ · 1 tab|Đang bật|Đã tắt|beta|1 module · 0 công cụ · 0 tab",
        );
        assert_eq!(h.matches("data-role=\"plugin-row\"").count(), 3);
        assert!(h.contains("aria-label=\"Bật plugin Alpha\""), "{h}");
        assert!(h.contains("aria-label=\"Bật plugin beta\""), "{h}");
        assert!(h.contains("aria-label=\"Gỡ plugin Alpha\""), "{h}");
        // Only the two that loaded can be switched or removed; the broken one says why.
        assert_eq!(h.matches("role=\"switch\"").count(), 2);
        assert_eq!(h.matches("aria-checked=\"true\"").count(), 1);
        assert_eq!(h.matches("aria-checked=\"false\"").count(), 1);
        let why = &h[h.find("data-role=\"plugin-error\"").expect("a reason")..];
        assert!(why.contains("plugin.toml"), "{why}");
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn pl18_with_no_plugin_it_says_so_and_offers_a_path_box_and_an_install_button() {
        let h = view(&rig().page());
        has_all(
            &h,
            "plugins-empty|Chưa cài plugin nào.|data-role=\"plugin-path\"|>Cài</button>",
        );
        // The path is typed: no system dialog, no file input.
        assert!(!h.contains("type=\"file\""));
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn pl19_the_install_card_lists_every_command_and_cancel_installs_nothing() {
        let r = rig();
        let src = r.source("alpha", ALPHA);
        let mut page = r.page();
        page.path = format!("\"{}\"", src.display());
        page.begin_install();
        let h = view(&page);
        assert!(h.contains("data-role=\"plugin-install-confirm\""), "{h}");
        has_all(
            &h,
            "Alpha v1.2.3|1 module · 1 công cụ · 1 tab|module k_alpha: |python run.py --khoi|công cụ t_alpha: |python run.py --tool|tab tab_alpha: |python run.py --tab",
        );
        assert!(h.contains(">Hủy</button>") && h.contains("data-role=\"plugin-install-ok\""));
        crate::a11y::assert_controls_named(&h);
        // Nothing is installed until the user says yes.
        assert!(r.manager.list().is_empty());
        assert!(!registry::kinds(&r.ctx).contains(&"k_alpha".to_owned()));

        assert!(!page.answer(false));
        assert_eq!(page.step, Step::Idle);
        assert!(r.manager.list().is_empty());
        assert!(!r.data.path().join("plugins/alpha").exists());

        // Confirming installs it, and the list shows it.
        page.begin_install();
        assert!(page.answer(true));
        assert!(page.path.is_empty());
        let h = view(&page);
        assert!(
            h.contains("Đã cài plugin alpha") && h.contains("data-plugin=\"alpha\""),
            "{h}"
        );
        assert!(registry::kinds(&r.ctx).contains(&"k_alpha".to_owned()));
    }

    #[test]
    fn pl19_a_clash_a_missing_path_and_a_missing_zip_show_an_error_and_install_nothing() {
        let r = rig();
        r.install("alpha", ALPHA);
        let mut page = r.page();
        page.path = r
            .source(
                "other",
                "[[block]]\nkind = \"k_alpha\"\ncommand = [\"x\"]\n",
            )
            .display()
            .to_string();
        page.begin_install();
        assert_eq!(page.step, Step::Idle);
        let e = page.error.clone().expect("an error");
        assert!(
            e.contains("Không cài được:") && e.contains("k_alpha"),
            "{e}"
        );
        assert!(view(&page).contains("role=\"alert\""));

        for (path, says) in [
            (
                r.src.path().join("nope"),
                "Không thấy thư mục hoặc file .zip này.",
            ),
            (r.src.path().join("nope.ZIP"), "Không cài được:"),
            (
                PathBuf::from("  "),
                "Nhập đường dẫn thư mục hoặc file .zip.",
            ),
        ] {
            page.path = path.display().to_string();
            page.begin_install();
            assert!(
                page.error.as_deref().unwrap().starts_with(says),
                "{:?}",
                page.error
            );
        }
        assert_eq!(r.manager.list().len(), 1);
    }

    #[test]
    fn pl20_the_remove_card_counts_the_blocks_in_use_and_cancel_changes_nothing() {
        let r = rig();
        r.install("alpha", ALPHA);
        let wf = r.data.path().join("workflows/wf1");
        fs::create_dir_all(&wf).unwrap();
        fs::write(
            wf.join("workflow.json"),
            r#"{"blocks":[{"kind":"k_alpha"},{"kind":"k_alpha"},{"kind":"input"}]}"#,
        )
        .unwrap();
        let mut page = r.page();
        page.begin_remove("alpha");
        let h = view(&page);
        assert!(h.contains("data-role=\"plugin-remove-confirm\""), "{h}");
        assert!(
            h.contains("2 module đang dùng trong 1 workflow: wf1"),
            "{h}"
        );
        assert!(
            h.contains("Cài đặt và khóa bí mật của plugin cũng bị xóa"),
            "{h}"
        );
        crate::a11y::assert_controls_named(&h);

        assert!(!page.answer(false));
        assert_eq!(r.manager.list().len(), 1);
        assert!(r.bin.0.lock().unwrap().is_empty());
        assert!(registry::kinds(&r.ctx).contains(&"k_alpha".to_owned()));
    }

    #[test]
    fn pl20_confirming_removes_the_plugin_its_folder_and_its_keys() {
        let r = rig();
        r.install("alpha", ALPHA);
        save_text(&r, "khoa", "SECRET-VALUE").unwrap();
        let mut page = r.page();
        page.begin_remove("alpha");
        assert!(view(&page).contains("Chưa workflow nào dùng module của plugin này."));
        assert!(page.answer(true));
        assert!(r.manager.list().is_empty());
        assert!(!registry::kinds(&r.ctx).contains(&"k_alpha".to_owned()));
        assert_eq!(
            r.bin.0.lock().unwrap().len(),
            1,
            "the folder went to the bin"
        );
        assert!(!r.data.path().join("plugins/alpha").exists());
        assert_eq!(r.store.get("plugin:alpha:khoa").unwrap(), None);
        let h = view(&page);
        assert!(
            h.contains("Đã gỡ plugin alpha") && !h.contains("data-plugin=\"alpha\""),
            "{h}"
        );
    }

    #[test]
    fn pl21_the_settings_page_draws_all_six_kinds_and_never_the_secret() {
        let r = rig();
        r.install("alpha", ALPHA);
        assert_eq!(save_text(&r, "khoa", "SEKRET-123").unwrap(), None);
        assert_eq!(
            r.store.get("plugin:alpha:khoa").unwrap().as_deref(),
            Some("SEKRET-123")
        );
        assert!(!r.data.path().join("plugins/alpha/settings.json").exists());
        let h = form(&r, "alpha");
        has_all(
            &h,
            "data-role=\"setting-text\"|data-role=\"setting-number\"|data-role=\"setting-bool\"|data-role=\"setting-choice\"|data-role=\"setting-dir\"|data-role=\"setting-secret\"",
        );
        has_all(&h, "Tên hiện|Số dòng|Bật thêm|Chế độ|Thư mục đơn|Khóa API");
        has_all(
            &h,
            "min=\"1\"|max=\"100\"|value=\"10\"|type=\"password\"|Đã lưu (không hiện lại)",
        );
        assert!(!h.contains("SEKRET-123"), "the key is drawn");
        assert!(h.contains("data-role=\"setting-secret-clear\""));
        crate::a11y::assert_controls_named(&h);
    }

    /// A folder setting has a button that opens the folder picker; a text setting has none.
    #[test]
    fn a_dir_setting_has_a_folder_picker_button() {
        let r = rig();
        r.install("alpha", ALPHA);
        let h = form(&r, "alpha");
        assert_eq!(
            h.matches("data-role=\"setting-dir-pick\"").count(),
            1,
            "{h}"
        );
        assert!(h.contains("aria-label=\"Chọn thư mục Thư mục đơn\""), "{h}");
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn pl21_a_wrong_entry_reports_the_key_and_saves_nothing_and_undo_puts_a_value_back() {
        let r = rig();
        r.install("alpha", ALPHA);
        let file = r.data.path().join("plugins/alpha/settings.json");
        for (key, text) in [
            ("so_dong", "500"),
            ("so_dong", "abc"),
            ("che_do", "la"),
            ("nope", "x"),
        ] {
            let e = save_text(&r, key, text).unwrap_err();
            assert!(e.contains(key), "{e}");
        }
        assert!(!file.exists(), "nothing was saved");

        let prev = save_text(&r, "ten", "b")
            .unwrap()
            .expect("a value to put back");
        assert_eq!(prev.value, json!("a"));
        let prev2 = save_text(&r, "so_dong", "20").unwrap().unwrap();
        assert_eq!(prev2.value, json!(10));
        assert!(
            fs::read_to_string(&file)
                .unwrap()
                .contains("\"so_dong\": 20")
        );
        save(&r.manager, None, "alpha", "bat", Raw::Bool(false)).unwrap();

        undo(&r.manager, Some(&*r.store), prev2).unwrap();
        undo(&r.manager, Some(&*r.store), prev).unwrap();
        let info = r.manager.info("alpha").unwrap();
        let now = plugin_settings::load_values(&r.manager.plugin_dir("alpha"), &info.settings);
        assert_eq!(
            (now["ten"].clone(), now["so_dong"].clone()),
            (json!("a"), json!(10))
        );
        assert_eq!(
            now["bat"],
            json!(false),
            "the change that was not undone stays"
        );
    }

    #[test]
    fn pl21_the_page_bar_lists_a_page_per_plugin_after_the_plugin_page() {
        let r = rig();
        r.install("alpha", ALPHA);
        r.install("beta", "[[block]]\nkind = \"k_beta\"\ncommand = [\"x\"]\n");
        assert_eq!(
            settings_pages(&r.manager),
            [("alpha".to_owned(), "Alpha".to_owned())]
        );
        use crate::settings::{Page, SettingsFrame};
        use ahw_core::settings::Settings;
        let render = |plugin: Option<String>| {
            ssr(move || {
                rsx! {
                    SettingsFrame {
                        settings: Settings::default(),
                        page: Page::Plugins,
                        plugin_pages: vec![("alpha".to_owned(), "Alpha".to_owned())],
                        plugin: plugin.clone(),
                        on_plugin: |_| {},
                        on_select: |_| {},
                        on_change: |_| {},
                        on_close: |_| {},
                    }
                }
            })
        };
        let h = render(None);
        // The seven fixed pages keep their data-role; the plugin pages follow them.
        assert_eq!(h.matches("data-role=\"settings-nav\"").count(), 7);
        assert!(h.find("settings-nav-plugins").unwrap() < h.find("settings-nav-plugin\"").unwrap());
        assert!(h.contains(">Plugin: Alpha</span>"), "{h}");
        let h = render(Some("alpha".into()));
        let heading = &h[h.find("<h1").unwrap()..h.find("</h1>").unwrap()];
        assert!(heading.contains("Plugin: Alpha"), "{heading}");
        assert_eq!(h.matches("aria-current=\"page\"").count(), 1);
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn install_and_remove_cards_register_modal_and_close_on_esc() {
        use crate::state::{ModalEscape, OpenModals};
        let r = rig();
        r.install("alpha", ALPHA);
        let src = r.source("beta", "[[block]]\nkind = \"k_beta\"\ncommand = [\"x\"]\n");
        let info = r.manager.preview_dir(&src).unwrap();

        for (name, initial_step, role) in [
            (
                "install",
                Step::Install { from: src, info },
                "plugin-install-confirm",
            ),
            (
                "remove",
                Step::Remove {
                    id: "alpha".into(),
                    title: "Alpha".into(),
                    usage: r.manager.usage("alpha"),
                },
                "plugin-remove-confirm",
            ),
        ] {
            #[component]
            fn Host(initial: Step) -> Element {
                let mut step = use_signal(|| initial);
                use_context_provider(OpenModals::default);
                use_context_provider(|| ModalEscape(Signal::new(0)));
                rsx! {
                    PluginsView {
                        rows: Vec::new(),
                        path: String::new(),
                        step: step(),
                        notice: None,
                        error: None,
                        on_path: |_| {},
                        on_install: |_| {},
                        on_toggle: |_| {},
                        on_remove: |_| {},
                        on_answer: move |ok: bool| {
                            if !ok {
                                step.set(Step::Idle);
                            }
                        },
                    }
                }
            }

            let mut dom = VirtualDom::new_with_props(
                Host,
                HostProps {
                    initial: initial_step,
                },
            );
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            assert!(html.contains(role), "{name}: card rendered");
            let open = dom.in_scope(ScopeId::APP, || consume_context::<OpenModals>().is_open());
            assert!(open, "{name}: OpenModals must report open");

            dom.in_scope(ScopeId::APP, || consume_context::<ModalEscape>().press());
            dom.render_immediate(&mut dioxus_core::NoOpMutations);
            let html = dioxus_ssr::render(&dom);
            assert!(!html.contains(role), "{name}: Esc closed the card");
            let still_open =
                dom.in_scope(ScopeId::APP, || consume_context::<OpenModals>().is_open());
            assert!(!still_open, "{name}: OpenModals cleared after close");
        }
    }
}

/// G7 L5, LN-36 and LN-37 (docs/specs/G7-tien-trinh-nghe-cua-plugin/tests.md).
#[cfg(test)]
mod g7_tests {
    use super::*;
    use ahw_core::plugin_limits;
    use std::fs;

    const G7_PLUGIN: &str = r#"
    [listen]
    command = ["nghe.exe", "listen"]
    
    [[block]]
    kind = "ln-nguon"
    source = true
    outputs = [{ name = "don", type = "json" }]
    config = { nguon = "N1", so = 5, bat = true }
    
    [[block]]
    kind = "ln-cho"
    wait = true
    inputs = [{ name = "in", type = "json" }]
    outputs = [{ name = "out", type = "json" }]
    
    [[block]]
    kind = "ln-thuong"
    command = ["x"]
    inputs = [{ name = "in", type = "json" }]
    "#;
    const PLAIN: &str = "[[block]]\nkind = \"k_plain\"\ncommand = [\"x\"]\n";

    /// Renders what `app` builds, inside a runtime.
    fn ssr(app: impl Fn() -> Element + 'static) -> String {
        #[derive(Clone)]
        struct App(std::rc::Rc<dyn Fn() -> Element>);
        impl PartialEq for App {
            fn eq(&self, other: &Self) -> bool {
                std::rc::Rc::ptr_eq(&self.0, &other.0)
            }
        }
        #[allow(non_snake_case)]
        fn Root(app: App) -> Element {
            (app.0)()
        }
        let mut dom = VirtualDom::new_with_props(Root, App(std::rc::Rc::new(app)));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// A data folder with the listening plugin `nghe` and the plain plugin `thuong` installed.
    fn installed() -> (tempfile::TempDir, Context, Arc<PluginManager>) {
        let data = tempfile::tempdir().unwrap();
        let src = data.path().join("nguon");
        for (name, toml) in [("nghe", G7_PLUGIN), ("thuong", PLAIN)] {
            fs::create_dir_all(src.join(name)).unwrap();
            fs::write(src.join(name).join("plugin.toml"), toml).unwrap();
        }
        let ctx = Context::new();
        let manager = Arc::new(PluginManager::new(ctx.clone(), data.path()));
        manager.install_dir(&src.join("nghe")).unwrap();
        manager.install_dir(&src.join("thuong")).unwrap();
        (data, ctx, manager)
    }

    fn page(ctx: &Context, manager: &Arc<PluginManager>, id: &'static str) -> String {
        let (ctx, manager) = (ctx.clone(), manager.clone());
        ssr(move || {
            use_context_provider(|| ctx.clone());
            use_context_provider(|| manager.clone());
            rsx! { PluginSettingsPage { id } }
        })
    }

    /// A tab placed in the settings page is drawn below the settings of its plugin.
    #[test]
    fn a_tab_placed_in_settings_is_drawn_in_the_plugin_page() {
        let data = tempfile::tempdir().unwrap();
        let src = data.path().join("nguon").join("teams");
        fs::create_dir_all(&src).unwrap();
        let toml = "[[tab]]\nname = \"don\"\ntitle = \"Đơn\"\ncommand = [\"p\"]\n\n[[tab]]\nname = \"tk\"\ntitle = \"Tài khoản\"\ncommand = [\"p\"]\nplace = \"settings\"\n";
        fs::write(src.join("plugin.toml"), toml).unwrap();
        let ctx = Context::new();
        let manager = Arc::new(PluginManager::new(ctx.clone(), data.path()));
        manager.install_dir(&src).unwrap();
        let h = page(&ctx, &manager, "teams");
        assert_eq!(
            h.matches("data-role=\"plugin-settings-tab\"").count(),
            1,
            "{h}"
        );
        assert!(
            h.contains("data-tab=\"tk\"") && !h.contains("data-tab=\"don\""),
            "{h}"
        );
        assert!(h.contains("Tài khoản"), "{h}");
    }

    #[test]
    fn ln_36_the_page_of_a_listening_plugin_has_the_listener_line_and_the_ceiling_box() {
        let (_data, ctx, manager) = installed();
        let limits = plugin_limits::provide(&ctx);
        let h = page(&ctx, &manager, "nghe");
        let state = &h[h
            .find("data-role=\"plugin-listen-state\"")
            .expect("the listener line")..];
        assert!(
            state.contains(t("plugins.listen_line")) && state.contains(t("plugins.listen_idle")),
            "{state}"
        );
        let at = h
            .find("data-role=\"plugin-ceiling\"")
            .expect("the ceiling box");
        let input = &h[h[..at].rfind("<input").unwrap()..];
        let input = &input[..input.find('>').unwrap()];
        assert!(
            input.contains("type=\"number\"") && input.contains("value=\"3\""),
            "{input}"
        );
        assert!(h.contains("Số job chạy cùng lúc tối đa"));

        // Saved under the reserved key, and shown again.
        let dir = manager.plugin_dir("nghe");
        plugin_settings::set_ceiling(&dir, 5).unwrap();
        let saved: Value =
            serde_json::from_str(&fs::read_to_string(dir.join(plugin_settings::FILE)).unwrap())
                .unwrap();
        assert_eq!(saved["ahw.max_in_flight"], 5);
        assert!(page(&ctx, &manager, "nghe").contains("value=\"5\""));

        // The workflows whose engine runs the listener now.
        let service = ctx
            .service::<plugin_limits::PluginLimits>("plugin.limits")
            .unwrap();
        service.set_listening(
            std::path::Path::new("C:/du-lieu/workflows/don-hang"),
            "nghe",
            true,
        );
        let h = page(&ctx, &manager, "nghe");
        assert!(
            h.contains(t("plugins.listen_running")) && h.contains("don-hang"),
            "{h}"
        );
        assert!(!h.contains(t("plugins.listen_idle")));
        drop(limits);
    }

    #[test]
    fn ln_36_a_plugin_without_listen_has_neither() {
        let (_data, ctx, manager) = installed();
        let h = page(&ctx, &manager, "thuong");
        assert!(
            !h.contains("plugin-listen") && !h.contains("plugin-ceiling"),
            "{h}"
        );
        let pages: Vec<String> = settings_pages(&manager).into_iter().map(|p| p.0).collect();
        assert_eq!(
            pages,
            ["nghe"],
            "a listening plugin has a page even with no setting"
        );
    }

    #[test]
    fn ln_37_the_install_card_names_the_listen_command_as_kept_running() {
        let (_data, _ctx, manager) = installed();
        let info = manager.info("nghe").unwrap();
        let h = ssr(move || rsx! { InstallCard { info: info.clone(), on_answer: |_| {} } });
        let list = &h[h.find("data-role=\"plugin-install-commands\"").unwrap()..];
        let at = list.find("nghe.exe listen").expect("the listen command");
        let item = &list[list[..at].rfind("<li").unwrap()..];
        let item = &item[..item.find("</li>").unwrap()];
        assert!(
            item.contains(t("plugins.listen")) && item.contains(t("plugins.listen_note")),
            "{item}"
        );
        assert_eq!(
            h.matches(t("plugins.listen_note")).count(),
            1,
            "only the listener is kept running"
        );
    }
}

#[cfg(test)]
mod g9_tests {
    use super::*;

    use std::fs;
    use std::path::Path;
    use std::sync::Mutex;

    use ahw_core::plugin_limits;
    use ahw_core::registry;
    use ahw_core::secrets::MemStore;
    use ahw_core::store::EngineLock;

    const V1: &str = r#"
[plugin]
title = "Alpha"
version = "1.2.3"
description = "Plugin cũ"

[[block]]
kind = "k_alpha"
command = ["python", "run.py", "--v1"]

[[tool]]
name = "t_alpha"
description = "d"
command = ["python", "run.py", "--tool"]

[[tab]]
name = "tab_alpha"
title = "Tab"
command = ["python", "run.py", "--tab"]

[[setting]]
key = "ten"
label = "Tên"
kind = "text"
default = "mac-dinh"

[[setting]]
key = "so_dong"
label = "Số dòng"
kind = "number"
default = 10

[[setting]]
key = "khoa"
label = "Khóa bí mật"
kind = "secret"
"#;

    const V2: &str = r#"
[plugin]
title = "Alpha"
version = "2.0.0"
description = "Plugin mới"

[[block]]
kind = "k_alpha"
command = ["python", "run.py", "--v2"]

[[block]]
kind = "k_alpha_2"
command = ["python", "run.py", "--v2-extra"]

[[tool]]
name = "t_alpha"
description = "d2"
command = ["python", "run.py", "--tool-v2"]

[[tab]]
name = "tab_alpha"
title = "Tab Mới"
command = ["python", "run.py", "--tab-v2"]

[[setting]]
key = "ten"
label = "Tên mới"
kind = "text"
default = "mac-dinh"

[[setting]]
key = "che_do_moi"
label = "Chế độ mới"
kind = "text"
default = "tu-dong"

[[setting]]
key = "khoa"
label = "Khóa bí mật"
kind = "secret"
"#;

    #[derive(Default)]
    struct Bin(Mutex<Vec<PathBuf>>);

    impl Remover for Bin {
        fn remove(&self, path: &Path) -> io::Result<()> {
            self.0.lock().unwrap().push(path.to_owned());
            fs::remove_dir_all(path)
        }
    }

    struct FailingBin;

    impl Remover for FailingBin {
        fn remove(&self, _path: &Path) -> io::Result<()> {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "thu muc dang bi khoa",
            ))
        }
    }

    struct Rig {
        data: tempfile::TempDir,
        src: tempfile::TempDir,
        ctx: Context,
        manager: Arc<PluginManager>,
        bin: Arc<Bin>,
        store: Arc<MemStore>,
    }

    fn rig() -> Rig {
        let data = tempfile::tempdir().unwrap();
        let ctx = Context::new();
        let manager = Arc::new(PluginManager::new(ctx.clone(), data.path()));
        Rig {
            data,
            src: tempfile::tempdir().unwrap(),
            ctx,
            manager,
            bin: Arc::default(),
            store: Arc::default(),
        }
    }

    impl Rig {
        fn page(&self) -> Plugins {
            Plugins::new(
                Some(self.manager.clone()),
                Some(self.bin.clone() as Arc<dyn Remover + Send + Sync>),
                Some(self.store.clone() as Arc<dyn SecretStore>),
            )
            .audited(self.ctx.clone())
        }

        fn source(&self, name: &str, toml: &str) -> PathBuf {
            let d = self.src.path().join(name);
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("plugin.toml"), toml).unwrap();
            d
        }

        fn install(&self, name: &str, toml: &str) {
            self.manager.install_dir(&self.source(name, toml)).unwrap();
        }
    }

    fn ssr(app: impl Fn() -> Element + 'static) -> String {
        #[derive(Clone)]
        struct App(std::rc::Rc<dyn Fn() -> Element>);
        impl PartialEq for App {
            fn eq(&self, other: &Self) -> bool {
                std::rc::Rc::ptr_eq(&self.0, &other.0)
            }
        }
        #[allow(non_snake_case)]
        fn Root(app: App) -> Element {
            (app.0)()
        }
        let mut dom = VirtualDom::new_with_props(Root, App(std::rc::Rc::new(app)));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn view(p: &Plugins) -> String {
        let (rows, step, notice, error) =
            (p.rows(), p.step.clone(), p.notice.clone(), p.error.clone());
        ssr(move || {
            rsx! {
                PluginsView {
                    rows: rows.clone(),
                    path: String::new(),
                    step: step.clone(),
                    notice: notice.clone(),
                    error: error.clone(),
                    on_path: |_| {},
                    on_install: |_| {},
                    on_toggle: |_| {},
                    on_remove: |_| {},
                    on_answer: |_| {},
                }
            }
        })
    }

    #[test]
    fn pl28_29_same_name_source_opens_replace_card_before_touching_disk() {
        let r = rig();
        r.install("alpha", V1);
        let new_src = r.source("alpha", V2);
        let mut page = r.page();
        page.path = new_src.display().to_string();
        page.begin_install();

        assert!(page.error.is_none(), "{:?}", page.error);
        assert!(matches!(page.step, Step::Replace { .. }), "{:?}", page.step);
        let h = view(&page);
        assert!(h.contains("data-role=\"plugin-replace-confirm\""), "{h}");
        for want in [
            "Alpha",
            "1.2.3",
            "2.0.0",
            "→",
            "2 module · 1 công cụ · 1 tab",
            "python run.py --v2",
            "giữ",
        ] {
            assert!(h.contains(want), "{want} missing in {h}");
        }
        crate::a11y::assert_controls_named(&h);
        assert_eq!(r.manager.info("alpha").unwrap().version, "1.2.3");
        assert!(r.bin.0.lock().unwrap().is_empty());
    }

    #[test]
    fn pl28_30_replace_card_shows_removed_usage_reset_settings_and_removed_secret_names_without_values()
     {
        let r = rig();
        r.install("alpha", V1);
        save(
            &r.manager,
            Some(&*r.store),
            "alpha",
            "so_dong",
            Raw::Text("50".into()),
        )
        .unwrap();
        r.store
            .set(
                &plugin_settings::secret_name("alpha", "khoa"),
                "TOP_SECRET_VALUE_999",
            )
            .unwrap();
        let wf = r.data.path().join("workflows/wf_su_dung");
        fs::create_dir_all(&wf).unwrap();
        fs::write(
            wf.join("workflow.json"),
            r#"{"blocks":[{"kind":"k_alpha"},{"kind":"k_alpha"}]}"#,
        )
        .unwrap();

        let new_src = r.source(
            "alpha",
            r#"
[plugin]
title = "Alpha"
version = "2.0.0"

[[block]]
kind = "k_alpha_moi"
command = ["python", "run.py"]

[[setting]]
key = "so_dong"
label = "Số dòng"
kind = "choice"
choices = ["low", "high"]
default = "low"
"#,
        );
        let mut page = r.page();
        page.path = new_src.display().to_string();
        page.begin_install();
        let h = view(&page);

        for want in [
            "Bản mới bỏ loại module: k_alpha",
            "2 module đang dùng trong 1 workflow: wf_su_dung",
            "Bản mới bỏ công cụ: t_alpha",
            "Cài đặt sẽ đặt lại: so_dong",
            "Khóa bí mật sẽ xóa: khoa",
        ] {
            assert!(h.contains(want), "{want} missing in {h}");
        }
        assert!(!h.contains("TOP_SECRET_VALUE_999"), "secret leaked: {h}");
        assert!(!h.to_lowercase().contains("khối"), "{h}");
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn pl28_31_cancel_on_replace_card_leaves_old_plugin_untouched() {
        let r = rig();
        r.install("alpha", V1);
        let new_src = r.source("alpha", V2);
        let mut page = r.page();
        page.path = new_src.display().to_string();
        page.begin_install();
        assert!(matches!(page.step, Step::Replace { .. }));

        assert!(!page.answer(false));
        assert_eq!(page.step, Step::Idle);
        assert_eq!(r.manager.info("alpha").unwrap().version, "1.2.3");
        assert!(r.bin.0.lock().unwrap().is_empty());
    }

    #[test]
    fn pl28_32_running_workflow_or_listener_shows_error_and_stays_idle() {
        let r = rig();
        r.install("alpha", V1);
        let wf = r.data.path().join("workflows/wf_dang_chay");
        fs::create_dir_all(&wf).unwrap();
        fs::write(
            wf.join("workflow.json"),
            r#"{"blocks":[{"kind":"k_alpha"}]}"#,
        )
        .unwrap();
        let _lock = EngineLock::acquire(&wf).unwrap();

        let new_src = r.source("alpha", V2);
        let mut page = r.page();
        page.path = new_src.display().to_string();
        page.begin_install();

        assert_eq!(page.step, Step::Idle);
        let err = page.error.clone().expect("busy error");
        assert!(err.contains("wf_dang_chay"), "{err}");
        let h = view(&page);
        assert!(
            h.contains("data-role=\"plugins-error\"") && h.contains("wf_dang_chay"),
            "{h}"
        );
        assert!(!h.contains("data-role=\"plugin-replace-confirm\""), "{h}");

        let _limits = plugin_limits::provide(&r.ctx);
        r.install(
            "nghe",
            "[plugin]\nversion = \"1.0\"\n[listen]\ncommand = [\"x\"]\n",
        );
        r.ctx
            .service::<plugin_limits::PluginLimits>("plugin.limits")
            .unwrap()
            .set_listening(
                std::path::Path::new("C:/du-lieu/workflows/wf_nghe"),
                "nghe",
                true,
            );
        let new_nghe = r.source(
            "nghe",
            "[plugin]\nversion = \"2.0\"\n[listen]\ncommand = [\"x\"]\n",
        );
        page.path = new_nghe.display().to_string();
        page.begin_install();
        assert_eq!(page.step, Step::Idle);
        assert!(page.error.as_deref().unwrap_or("").contains("wf_nghe"));
    }

    #[test]
    fn pl28_33_confirm_replace_updates_list_bumps_rev_and_preserves_settings() {
        let r = rig();
        r.install("alpha", V1);
        save(
            &r.manager,
            Some(&*r.store),
            "alpha",
            "ten",
            Raw::Text("cu".into()),
        )
        .unwrap();
        r.store
            .set(&plugin_settings::secret_name("alpha", "khoa"), "sec-1")
            .unwrap();
        let (ctx_b, man_b) = (r.ctx.clone(), r.manager.clone());
        let before_settings = ssr(move || {
            use_context_provider(|| ctx_b.clone());
            use_context_provider(|| man_b.clone());
            rsx! { PluginSettingsPage { id: "alpha".to_owned() } }
        });
        assert!(
            before_settings.contains("data-key=\"so_dong\""),
            "{before_settings}"
        );
        let new_src = r.source("alpha", V2);

        let mut page = r.page();
        page.path = new_src.display().to_string();
        page.begin_install();
        assert!(page.answer(true));
        assert!(page.path.is_empty());
        assert!(page.error.is_none(), "{:?}", page.error);
        let notice = page.notice.clone().expect("replace notice");
        assert!(
            notice.contains("alpha") && notice.contains(t("plugins.replaced")),
            "{notice}"
        );

        let h = view(&page);
        assert!(
            h.contains("v2.0.0") && h.contains("2 module · 1 công cụ · 1 tab"),
            "{h}"
        );
        assert!(registry::kinds(&r.ctx).contains(&"k_alpha_2".to_owned()));
        let vals = plugin_settings::load_values(
            &r.manager.plugin_dir("alpha"),
            &r.manager.info("alpha").unwrap().settings,
        );
        assert_eq!(vals.get("ten"), Some(&Value::from("cu")));
        assert_eq!(
            r.store
                .get(&plugin_settings::secret_name("alpha", "khoa"))
                .unwrap()
                .as_deref(),
            Some("sec-1")
        );

        let (ctx_a, man_a) = (r.ctx.clone(), r.manager.clone());
        let after_settings = ssr(move || {
            use_context_provider(|| ctx_a.clone());
            use_context_provider(|| man_a.clone());
            rsx! { PluginSettingsPage { id: "alpha".to_owned() } }
        });
        assert!(
            after_settings.contains("data-key=\"che_do_moi\"")
                && after_settings.contains("value=\"cu\""),
            "{after_settings}"
        );
        assert!(
            !after_settings.contains("data-key=\"so_dong\""),
            "{after_settings}"
        );
    }

    #[test]
    fn pl28_34_preview_or_remover_failure_shows_error_and_keeps_old_plugin() {
        let r = rig();
        r.install("alpha", V1);

        // Broken replacement fails during preview.
        let bad_src = r.source("alpha", "[[block]\nbad\n");
        let mut page = r.page();
        page.path = bad_src.display().to_string();
        page.begin_install();
        assert_eq!(page.step, Step::Idle);
        assert!(page.error.is_some());
        assert!(view(&page).contains("data-role=\"plugins-error\""));
        assert_eq!(r.manager.info("alpha").unwrap().version, "1.2.3");

        // Remover error during confirm rolls back cleanly.
        let good_src = r.source("alpha", V2);
        let mut page2 = Plugins::new(
            Some(r.manager.clone()),
            Some(Arc::new(FailingBin)),
            Some(r.store.clone()),
        )
        .audited(r.ctx.clone());
        page2.path = good_src.display().to_string();
        page2.begin_install();
        assert!(matches!(page2.step, Step::Replace { .. }));
        assert!(!page2.answer(true));
        assert_eq!(page2.step, Step::Idle);
        assert!(page2.error.is_some());
        assert_eq!(r.manager.info("alpha").unwrap().version, "1.2.3");
        assert!(view(&page2).contains("v1.2.3"));
    }

    #[test]
    fn pl28_36_replacing_broken_plugin_via_ui_recovers_without_old_version() {
        let r = rig();
        let dir = r.data.path().join("plugins/alpha");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("plugin.toml"), "[[block]\nbroken\n").unwrap();
        fs::write(dir.join(plugin_settings::FILE), r#"{"ten":"giu-lai"}"#).unwrap();
        r.manager.reload();
        assert!(matches!(
            r.manager.list()[0].status,
            ahw_core::plugins::Status::Error(_)
        ));

        let new_src = r.source("alpha", V2);
        let mut page = r.page();
        page.path = new_src.display().to_string();
        page.begin_install();
        assert!(matches!(page.step, Step::Replace { .. }));
        let h = view(&page);
        assert!(
            h.contains("data-role=\"plugin-replace-confirm\"") && h.contains("không đọc được"),
            "{h}"
        );
        assert!(page.answer(true));
        let rows = r.manager.list();
        assert_eq!(rows[0].status, ahw_core::plugins::Status::Enabled);
        assert_eq!(rows[0].version, "2.0.0");
        let vals = plugin_settings::load_values(&dir, &r.manager.info("alpha").unwrap().settings);
        assert_eq!(vals.get("ten"), Some(&Value::from("giu-lai")));
    }

    #[test]
    fn b5_failed_begin_install_clears_open_replace_card() {
        let r = rig();
        r.install("alpha", V1);
        let good_src = r.source("alpha", V2);
        let mut page = r.page();
        page.path = good_src.display().to_string();
        page.begin_install();
        assert!(matches!(page.step, Step::Replace { .. }));

        // User replaces path with a broken source and clicks Install again:
        // stale ReplaceCard for `alpha` must be cleared so clicking OK cannot install old path.
        let bad_src = r.source("alpha", "[[block]\nbad\n");
        page.path = bad_src.display().to_string();
        page.begin_install();
        assert_eq!(page.step, Step::Idle);
        assert!(page.error.is_some());
        assert!(!view(&page).contains("data-role=\"plugin-replace-confirm\""));
    }

    #[test]
    fn pl28_33_plugins_page_click_ok_bumps_rev_and_refreshes_settings_page() {
        use dioxus::html::{
            PlatformEventData, SerializedFormData, SerializedHtmlEventConverter,
            SerializedMouseData, set_event_converter,
        };
        use dioxus_core::{
            AttributeValue, ElementId, Event as DomEvent, Template, TemplateAttribute,
            TemplateNode, WriteMutations,
        };
        use std::collections::HashMap;
        use std::rc::Rc;
        use std::sync::Once;

        static INIT: Once = Once::new();
        INIT.call_once(|| set_event_converter(Box::new(SerializedHtmlEventConverter)));

        #[derive(Default)]
        struct Roles {
            ids: HashMap<String, ElementId>,
            stack: Vec<TemplateNode>,
        }
        impl Roles {
            fn record(&mut self, node: &TemplateNode, id: ElementId) {
                if let TemplateNode::Element { attrs, .. } = node {
                    for attr in *attrs {
                        if let TemplateAttribute::Static {
                            name: "data-role",
                            value,
                            ..
                        } = attr
                            && !value.is_empty()
                        {
                            self.ids.insert((*value).to_owned(), id);
                        }
                    }
                }
            }
        }
        impl WriteMutations for Roles {
            fn append_children(&mut self, _: ElementId, m: usize) {
                let keep = self.stack.len().saturating_sub(m);
                self.stack.truncate(keep);
            }
            fn assign_node_id(&mut self, path: &'static [u8], id: ElementId) {
                if let Some(mut node) = self.stack.last().copied() {
                    for &idx in path {
                        if let TemplateNode::Element { children, .. } = node {
                            node = children[idx as usize];
                        }
                    }
                    self.record(&node, id);
                }
            }
            fn create_placeholder(&mut self, _: ElementId) {
                self.stack.push(TemplateNode::Dynamic { id: 0 });
            }
            fn create_text_node(&mut self, _: &str, _: ElementId) {
                self.stack.push(TemplateNode::Dynamic { id: 0 });
            }
            fn load_template(&mut self, template: Template, index: usize, id: ElementId) {
                let node = template.roots[index];
                self.record(&node, id);
                self.stack.push(node);
            }
            fn replace_node_with(&mut self, _: ElementId, m: usize) {
                let keep = self.stack.len().saturating_sub(m);
                self.stack.truncate(keep);
            }
            fn replace_placeholder_with_nodes(&mut self, _: &'static [u8], m: usize) {
                let keep = self.stack.len().saturating_sub(m);
                self.stack.truncate(keep);
            }
            fn insert_nodes_after(&mut self, _: ElementId, m: usize) {
                let keep = self.stack.len().saturating_sub(m);
                self.stack.truncate(keep);
            }
            fn insert_nodes_before(&mut self, _: ElementId, m: usize) {
                let keep = self.stack.len().saturating_sub(m);
                self.stack.truncate(keep);
            }
            fn set_attribute(
                &mut self,
                name: &'static str,
                _: Option<&'static str>,
                value: &AttributeValue,
                id: ElementId,
            ) {
                if name == "data-role"
                    && let AttributeValue::Text(role) = value
                {
                    self.ids.insert(role.clone(), id);
                }
            }
            fn set_node_text(&mut self, _: &str, _: ElementId) {}
            fn create_event_listener(&mut self, _: &'static str, _: ElementId) {}
            fn remove_event_listener(&mut self, _: &'static str, _: ElementId) {}
            fn remove_node(&mut self, _: ElementId) {}
            fn push_root(&mut self, _: ElementId) {}
        }

        let r = rig();
        let _sec = secrets::provide(&r.ctx, r.store.clone());
        r.install("alpha", V1);
        let new_src = r.source("alpha", V2);
        let ctx = r.ctx.clone();
        let manager = r.manager.clone();
        let bin: Arc<dyn Remover + Send + Sync> = r.bin.clone();

        #[derive(Clone)]
        struct HostProps {
            ctx: Context,
            manager: Arc<PluginManager>,
            bin: Arc<dyn Remover + Send + Sync>,
        }
        impl PartialEq for HostProps {
            fn eq(&self, other: &Self) -> bool {
                Arc::ptr_eq(&self.manager, &other.manager)
            }
        }
        #[allow(non_snake_case)]
        fn Host(props: HostProps) -> Element {
            use_context_provider(|| props.ctx.clone());
            use_context_provider(|| props.manager.clone());
            use_context_provider(|| Remove(props.bin.clone()));
            use_context_provider(|| Rev(Signal::new(0)));
            rsx! {
                PluginsPage {}
                PluginSettingsPage { id: "alpha".to_owned() }
            }
        }

        let mut dom = VirtualDom::new_with_props(Host, HostProps { ctx, manager, bin });
        let mut roles = Roles::default();
        dom.rebuild(&mut roles);
        let rev_before = dom.in_scope(ScopeId::APP, || (consume_context::<Rev>().0)());
        assert_eq!(rev_before, 0);
        let html_before = dioxus_ssr::render(&dom);
        assert!(
            html_before.contains("data-key=\"so_dong\""),
            "{html_before}"
        );

        let path_id = *roles.ids.get("plugin-path").expect("plugin-path input");
        let input_data = SerializedFormData::new(new_src.display().to_string(), Vec::new());
        let input_any: Rc<dyn std::any::Any> =
            Rc::new(PlatformEventData::new(Box::new(input_data)));
        dom.runtime()
            .handle_event("input", DomEvent::new(input_any, true), path_id);
        dom.render_immediate(&mut roles);

        let form_id = *roles
            .ids
            .get("plugins-install")
            .expect("plugins-install form");
        let submit_any: Rc<dyn std::any::Any> = Rc::new(PlatformEventData::new(Box::new(
            SerializedFormData::new(String::new(), Vec::new()),
        )));
        dom.runtime()
            .handle_event("submit", DomEvent::new(submit_any, true), form_id);
        dom.render_immediate(&mut roles);

        let ok_id = *roles
            .ids
            .get("plugin-replace-ok")
            .expect("replace ok button");
        let any: Rc<dyn std::any::Any> = Rc::new(PlatformEventData::new(Box::new(
            SerializedMouseData::default(),
        )));
        dom.runtime()
            .handle_event("click", DomEvent::new(any, true), ok_id);
        dom.render_immediate(&mut roles);

        let rev_after = dom.in_scope(ScopeId::APP, || (consume_context::<Rev>().0)());
        assert_eq!(rev_after, 1);
        let html_after = dioxus_ssr::render(&dom);
        assert!(
            html_after.contains("data-key=\"che_do_moi\""),
            "{html_after}"
        );
        assert!(!html_after.contains("data-key=\"so_dong\""), "{html_after}");
        assert!(html_after.contains("v2.0.0"), "{html_after}");
    }
}

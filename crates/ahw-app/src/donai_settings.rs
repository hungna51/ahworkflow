//! The "Tự nhận đơn" page of Settings (G19 spec 40, 42, 45, 54 to 56 and
//! 65): the switch, who may give the AI work, the quick commands and the rights by difficulty.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ahw_core::claude::guard::Folder;
use ahw_core::donai::intake::QuickCommand;
use ahw_core::donai::settings::{Person, Settings};
use ahw_core::donai::watchdog::MINUTES;
use ahw_core::donai::{Ask, LevelRule};
use ahw_core::plugins::PluginManager;
use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::strings::t;

/// One change made on the page.
#[derive(Debug, Clone, PartialEq)]
pub enum DonaiChange {
    /// Ticked: the question comes first.
    AskOn,
    TurnOn,
    KeepOff,
    TurnOff,
    Find(String),
    AddPerson(Person),
    DropPerson(String),
    AddCommand,
    SetCommand(usize, QuickCommand),
    DropCommand(usize),
    Level(usize, LevelRule),
    Owner(String),
    OwnerNames(String),
    CheckStatus(String),
    DoneStatus(String),
    KeepWarm(bool),
    /// The watchdog of long turns (G32), and its minutes.
    Watch(bool),
    WatchMin(u32),
    /// Opens the folder dialog.
    PickFolder,
    AddFolder(PathBuf),
    FolderMode(PathBuf, bool),
    DropFolder(PathBuf),
}

#[derive(Debug, Clone, PartialEq)]
pub struct DonaiView {
    pub settings: Settings,
    /// The box that confirms the switch is open.
    pub asking: bool,
    /// The people a search found.
    pub found: Vec<Person>,
    pub error: Option<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Saves a change; the ones that only move the page do nothing.
pub fn apply(data_dir: &Path, change: &DonaiChange) -> Result<(), String> {
    use DonaiChange as C;
    match change {
        C::AskOn | C::KeepOff | C::Find(_) | C::PickFolder => return Ok(()),
        C::TurnOn => Settings::turn_on(data_dir, now_ms())?,
        C::TurnOff => Settings::turn_off(data_dir)?,
        C::AddPerson(p) => Settings::allow(data_dir, p.clone())?,
        // A new folder is only read until the PO says more.
        C::AddFolder(path) => Settings::add_folder(
            data_dir,
            Folder {
                path: path.clone(),
                write: false,
            },
        )?,
        C::FolderMode(path, write) => Settings::set_folder(data_dir, path, *write)?,
        C::DropFolder(path) => Settings::drop_folder(data_dir, path)?,
        C::DropPerson(id) => Settings::update(data_dir, |s| {
            s.allowed
                .get_or_insert_with(Vec::new)
                .retain(|p| p.id != *id);
        })?,
        _ => Settings::update(data_dir, |s| match change {
            C::AddCommand => s.commands.push(QuickCommand {
                name: "/".into(),
                skill: String::new(),
                on: true,
            }),
            C::SetCommand(i, c) => {
                if let Some(old) = s.commands.get_mut(*i) {
                    let name = c.name.trim().trim_start_matches('/');
                    *old = QuickCommand {
                        name: format!("/{name}"),
                        skill: c.skill.trim().to_owned(),
                        on: c.on,
                    };
                }
            }
            C::DropCommand(i) => {
                if *i < s.commands.len() {
                    s.commands.remove(*i);
                }
            }
            C::Level(i, rule) => {
                if let Some(old) = s.rules.levels.get_mut(*i) {
                    *old = *rule;
                }
            }
            C::Owner(v) => v.trim().clone_into(&mut s.owner),
            C::OwnerNames(v) => v.trim().clone_into(&mut s.owner_names),
            C::CheckStatus(v) if !v.trim().is_empty() => v.trim().clone_into(&mut s.check_status),
            C::DoneStatus(v) if !v.trim().is_empty() => v.trim().clone_into(&mut s.done_status),
            C::KeepWarm(on) => s.keep_warm = *on,
            C::Watch(on) => s.watch = *on,
            C::WatchMin(n) => s.watch_min = (*n).clamp(*MINUTES.start(), *MINUTES.end()),
            _ => {}
        })?,
    };
    Ok(())
}

const FIELD: &str = "min-w-0 rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1.5";
const BUTTON: &str =
    "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]";
const MUTED: &str = "text-xs text-[var(--text-muted)]";
const LEVELS_HEAD: &str =
    "grid grid-cols-[90px_repeat(3,minmax(0,1fr))] gap-2 py-2 text-xs text-[var(--text-muted)]";
const COMMANDS_HEAD: &str =
    "grid grid-cols-[110px_minmax(0,1fr)_74px_60px] gap-2 py-2 text-xs text-[var(--text-muted)]";
const LEVELS: &str = "grid grid-cols-2 items-center gap-2 border-t border-[var(--border-c)] py-2 sm:grid-cols-[90px_repeat(3,minmax(0,1fr))]";
const COMMANDS: &str = "grid grid-cols-2 items-center gap-2 border-t border-[var(--border-c)] py-2 sm:grid-cols-[110px_minmax(0,1fr)_74px_60px]";

fn ask_value(a: Ask) -> &'static str {
    match a {
        Ask::Decide => "decide",
        Ask::Po => "po",
        Ask::Owner => "owner",
    }
}

fn ask_of(v: &str) -> Ask {
    match v {
        "decide" => Ask::Decide,
        "owner" => Ask::Owner,
        _ => Ask::Po,
    }
}

/// A select of "Tự động" or "PO duyệt".
fn auto_select(label: String, auto: bool, set: impl Fn(bool) + 'static) -> Element {
    rsx! {
        select {
            class: FIELD,
            "aria-label": label,
            onchange: move |e| set(e.value() == "auto"),
            option { value: "auto", selected: auto, {t("donai.auto")} }
            option { value: "po", selected: !auto, {t("donai.approve")} }
        }
    }
}

fn text_row(label: &'static str, value: String, set: impl Fn(String) + 'static) -> Element {
    rsx! {
        label { class: "flex flex-col gap-1",
            {label}
            input {
                class: FIELD,
                r#type: "text",
                value,
                onchange: move |e| set(e.value()),
            }
        }
    }
}

/// The folders an order session may use besides the order's own.
fn folders_section(folders: &[Folder], on: EventHandler<DonaiChange>) -> Element {
    rsx! {
        section { class: "flex flex-col", "data-role": "donai-folders",
            h2 { class: "font-medium", {t("donai.folders")} }
            p { class: "mb-2 text-xs text-[var(--text-muted)]", {t("donai.folders_about")} }
            if folders.is_empty() {
                p { class: "py-1 text-xs text-[var(--text-muted)]", {t("donai.folders_none")} }
            }
            for f in folders.iter().cloned() {
                {
                    let name = f.path.display().to_string();
                    let (mode, gone) = (f.path.clone(), f.path.clone());
                    rsx! {
                        div { key: "{name}", class: "flex flex-wrap items-center gap-2 border-t border-[var(--border-c)] py-2", "data-role": "donai-folder",
                            span { class: "min-w-0 flex-1 break-all", {name.clone()} }
                            select {
                                class: FIELD,
                                "aria-label": t("donai.folder_mode").replace("{name}", &name),
                                onchange: move |e| on.call(DonaiChange::FolderMode(mode.clone(), e.value() == "write")),
                                option { value: "read", selected: !f.write, {t("donai.read_only")} }
                                option { value: "write", selected: f.write, {t("donai.read_write")} }
                            }
                            button {
                                class: BUTTON,
                                r#type: "button",
                                "aria-label": t("donai.drop_person").replace("{name}", &name),
                                onclick: move |_| on.call(DonaiChange::DropFolder(gone.clone())),
                                {t("donai.drop")}
                            }
                        }
                    }
                }
            }
            div { class: "border-t border-[var(--border-c)] py-2",
                button {
                    class: BUTTON,
                    r#type: "button",
                    "data-role": "donai-add-folder",
                    onclick: move |_| on.call(DonaiChange::PickFolder),
                    {t("donai.add_folder")}
                }
            }
        }
    }
}

#[component]
pub fn DonaiForm(view: DonaiView, on: EventHandler<DonaiChange>) -> Element {
    let s = view.settings.clone();
    let mut name = use_signal(String::new);
    let people = s.allowed.clone().unwrap_or_default();
    rsx! {
        div { class: "flex flex-col gap-6", "data-role": "donai-settings",
            if let Some(e) = view.error.clone() {
                p { class: "break-words text-[var(--err)]", role: "alert", "data-role": "donai-error", {e} }
            }
            section { class: "flex flex-col gap-2",
                h2 { class: "font-medium", {t("donai.title")} }
                p { class: MUTED, {t("donai.title_about")} }
                label { class: "flex items-center justify-between gap-2",
                    span {
                        {t("donai.switch")}
                        span { class: "block text-xs text-[var(--text-muted)]", "data-role": "donai-state",
                            if s.auto { {t("donai.on")} } else { {t("donai.off")} }
                        }
                    }
                    input {
                        r#type: "checkbox",
                        "data-role": "donai-switch",
                        checked: s.auto,
                        onchange: move |e| {
                            on.call(if e.checked() { DonaiChange::AskOn } else { DonaiChange::TurnOff });
                        },
                    }
                }
                if view.asking && !s.auto {
                    div { class: "rounded-xl border border-[var(--warn)] p-3", role: "alertdialog", "aria-label": t("donai.one_machine"), "data-role": "donai-confirm",
                        p { class: "font-semibold", {t("donai.one_machine")} }
                        p { class: "mb-2 mt-1 text-xs text-[var(--text-muted)]", {t("donai.one_machine_about")} }
                        div { class: "flex flex-wrap gap-2",
                            button {
                                class: "rounded border border-[var(--accent-c)] bg-[var(--accent-c)] px-3 py-1.5 font-semibold text-[var(--accent-fg)]",
                                r#type: "button",
                                "data-role": "donai-yes",
                                onclick: move |_| on.call(DonaiChange::TurnOn),
                                {t("donai.turn_on")}
                            }
                            button {
                                class: BUTTON,
                                r#type: "button",
                                "data-role": "donai-no",
                                onclick: move |_| on.call(DonaiChange::KeepOff),
                                {t("donai.keep_off")}
                            }
                        }
                    }
                }
                label { class: "flex items-center justify-between gap-2",
                    {t("donai.keep_warm")}
                    input {
                        r#type: "checkbox",
                        "data-role": "donai-keep-warm",
                        checked: s.keep_warm,
                        onchange: move |e| on.call(DonaiChange::KeepWarm(e.checked())),
                    }
                }
                label { class: "flex items-center justify-between gap-2",
                    span {
                        {t("donai.watch")}
                        span { class: "block text-xs text-[var(--text-muted)]", {t("donai.watch_about")} }
                    }
                    input {
                        r#type: "checkbox",
                        "data-role": "donai-watch",
                        checked: s.watch,
                        onchange: move |e| on.call(DonaiChange::Watch(e.checked())),
                    }
                }
                label { class: "flex items-center justify-between gap-2",
                    {t("donai.watch_min")}
                    input {
                        class: "w-20 rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1.5",
                        r#type: "number",
                        min: "{MINUTES.start()}",
                        max: "{MINUTES.end()}",
                        "data-role": "donai-watch-min",
                        value: "{s.watch_min}",
                        onchange: move |e| if let Ok(n) = e.value().trim().parse() {
                            on.call(DonaiChange::WatchMin(n));
                        },
                    }
                }
                {text_row(t("donai.owner"), s.owner.clone(), move |v| on.call(DonaiChange::Owner(v)))}
                {text_row(t("donai.owner_names"), s.owner_names.clone(), move |v| on.call(DonaiChange::OwnerNames(v)))}
                {text_row(t("donai.check_status"), s.check_status.clone(), move |v| on.call(DonaiChange::CheckStatus(v)))}
                {text_row(t("donai.done_status"), s.done_status.clone(), move |v| on.call(DonaiChange::DoneStatus(v)))}
            }
            section { class: "flex flex-col",
                h2 { class: "font-medium", {t("donai.rules")} }
                p { class: "mb-2 text-xs text-[var(--text-muted)]", {t("donai.rules_about")} }
                div { class: "hidden sm:block",
                    div { class: LEVELS_HEAD,
                        span { {t("donai.col_level")} }
                        span { {t("donai.col_question")} }
                        span { {t("donai.col_check")} }
                        span { {t("donai.col_submit")} }
                    }
                }
                for (i, rule) in s.rules.levels.iter().copied().enumerate() {
                    {
                        let level = if i == 4 { t("donai.level_last").to_owned() } else { (i + 1).to_string() };
                        let label = |k: &'static str| format!("{}, {} {level}", t(k), t("donai.col_level"));
                        rsx! {
                            div { key: "{i}", class: LEVELS, "data-role": "donai-level",
                                strong { {level.clone()} }
                                select {
                                    class: FIELD,
                                    "aria-label": label("donai.col_question"),
                                    onchange: move |e| on.call(DonaiChange::Level(i, LevelRule { question: ask_of(&e.value()), ..rule })),
                                    for (ask, words) in [(Ask::Decide, "donai.decide"), (Ask::Po, "donai.ask_po"), (Ask::Owner, "donai.ask_owner")] {
                                        option { key: "{words}", value: ask_value(ask), selected: rule.question == ask, {t(words)} }
                                    }
                                }
                                {auto_select(label("donai.col_check"), rule.check_auto, move |v| on.call(DonaiChange::Level(i, LevelRule { check_auto: v, ..rule })))}
                                {auto_select(label("donai.col_submit"), rule.submit_auto, move |v| on.call(DonaiChange::Level(i, LevelRule { submit_auto: v, ..rule })))}
                            }
                        }
                    }
                }
            }
            section { class: "flex flex-col", "data-role": "donai-people",
                h2 { class: "font-medium", {t("donai.people")} }
                p { class: "mb-2 text-xs text-[var(--text-muted)]", {t("donai.people_about")} }
                if people.is_empty() {
                    p { class: "py-1 text-xs text-[var(--text-muted)]", {t("donai.people_none")} }
                }
                for p in people {
                    div { key: "{p.id}", class: "flex items-center justify-between gap-2 border-t border-[var(--border-c)] py-2", "data-role": "donai-person",
                        span { class: "min-w-0 break-words", {p.name.clone()} }
                        button {
                            class: BUTTON,
                            r#type: "button",
                            "aria-label": t("donai.drop_person").replace("{name}", &p.name),
                            onclick: {
                                let id = p.id.clone();
                                move |_| on.call(DonaiChange::DropPerson(id.clone()))
                            },
                            {t("donai.drop")}
                        }
                    }
                }
                div { class: "flex flex-wrap items-center gap-2 border-t border-[var(--border-c)] py-2",
                    input {
                        class: "min-w-0 flex-1 rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1.5",
                        r#type: "text",
                        "aria-label": t("donai.person_name"),
                        placeholder: t("donai.person_name"),
                        "data-role": "donai-person-name",
                        value: "{name}",
                        oninput: move |e| name.set(e.value()),
                    }
                    button {
                        class: BUTTON,
                        r#type: "button",
                        "data-role": "donai-find",
                        onclick: move |_| on.call(DonaiChange::Find(name.peek().clone())),
                        {t("donai.find")}
                    }
                }
                for p in view.found.clone() {
                    div { key: "found-{p.id}", class: "flex items-center justify-between gap-2 py-1", "data-role": "donai-found",
                        span { class: "min-w-0 break-words", {p.name.clone()} }
                        button {
                            class: BUTTON,
                            r#type: "button",
                            "aria-label": t("donai.add_person").replace("{name}", &p.name),
                            onclick: {
                                let p = p.clone();
                                move |_| on.call(DonaiChange::AddPerson(p.clone()))
                            },
                            {t("donai.add")}
                        }
                    }
                }
            }
            {folders_section(&s.folders, on)}
            section { class: "flex flex-col", "data-role": "donai-commands",
                h2 { class: "font-medium", {t("donai.commands")} }
                p { class: "mb-2 text-xs text-[var(--text-muted)]", {t("donai.commands_about")} }
                div { class: "hidden sm:block",
                    div { class: COMMANDS_HEAD,
                        span { {t("donai.col_command")} }
                        span { {t("donai.col_skill")} }
                        span { {t("donai.col_use")} }
                        span {}
                    }
                }
                for (i, c) in s.commands.iter().cloned().enumerate() {
                    div { key: "{i}-{c.name}", class: COMMANDS, "data-role": "donai-command",
                        input {
                            class: FIELD,
                            r#type: "text",
                            "aria-label": t("donai.col_command"),
                            value: "{c.name}",
                            onchange: {
                                let c = c.clone();
                                move |e: FormEvent| on.call(DonaiChange::SetCommand(i, QuickCommand { name: e.value(), ..c.clone() }))
                            },
                        }
                        input {
                            class: FIELD,
                            r#type: "text",
                            "aria-label": t("donai.skill_of").replace("{name}", &c.name),
                            value: "{c.skill}",
                            onchange: {
                                let c = c.clone();
                                move |e: FormEvent| on.call(DonaiChange::SetCommand(i, QuickCommand { skill: e.value(), ..c.clone() }))
                            },
                        }
                        input {
                            r#type: "checkbox",
                            "aria-label": t("donai.use").replace("{name}", &c.name),
                            checked: c.on,
                            onchange: {
                                let c = c.clone();
                                move |e: FormEvent| on.call(DonaiChange::SetCommand(i, QuickCommand { on: e.checked(), ..c.clone() }))
                            },
                        }
                        button {
                            class: BUTTON,
                            r#type: "button",
                            "aria-label": t("donai.delete_command").replace("{name}", &c.name),
                            onclick: move |_| on.call(DonaiChange::DropCommand(i)),
                            {t("donai.delete")}
                        }
                    }
                }
                div { class: "border-t border-[var(--border-c)] py-2",
                    button {
                        class: BUTTON,
                        r#type: "button",
                        "data-role": "donai-add-command",
                        onclick: move |_| on.call(DonaiChange::AddCommand),
                        {t("donai.add_command")}
                    }
                }
            }
        }
    }
}

/// Runs `tab nhan-viec <args>` of the installed Teams plugin.
fn ask_plugin(manager: &PluginManager, args: &[&str], stdin: &Value) -> Result<Value, String> {
    let (_, run) = crate::order_ai::teams_plugin(manager).ok_or(t("donai.no_plugin"))?;
    let mut all = vec!["tab", "nhan-viec"];
    all.extend_from_slice(args);
    let ran = run
        .run(&all, stdin, Duration::from_secs(150))
        .map_err(|_| t("donai.no_plugin").to_owned())?;
    if ran.code != Some(0) {
        return Err(ran.stderr.trim().to_owned());
    }
    serde_json::from_str(&ran.stdout).map_err(|_| t("donai.old_plugin").to_owned())
}

fn person(v: &Value) -> Option<Person> {
    Some(Person {
        id: v["id"].as_str().filter(|id| !id.is_empty())?.to_owned(),
        name: v["ten"].as_str()?.to_owned(),
    })
}

/// The list starts with the account of the workflow, unless that is the AI itself.
fn seed(data_dir: &Path, manager: &PluginManager) -> Result<(), String> {
    if Settings::load(data_dir).allowed.is_some() {
        return Ok(());
    }
    let got = ask_plugin(manager, &["tai-khoan"], &json!({}))?;
    let Some(chu) = person(&got["chu"]) else {
        return Ok(());
    };
    let same = got["ai"]["id"].as_str() == Some(&chu.id);
    Settings::update(data_dir, |s| {
        if s.allowed.is_none() {
            s.allowed = Some(if same { Vec::new() } else { vec![chu] });
        }
    })?;
    Ok(())
}

/// The section on the page: saves each change at once and reads the file again.
#[component]
pub fn DonaiSettings() -> Element {
    let data_dir: PathBuf = crate::data_dir();
    let manager = try_use_context::<Arc<PluginManager>>();
    let mut asking = use_signal(|| false);
    let mut found = use_signal(Vec::<Person>::new);
    let mut error = use_signal(|| None::<String>);
    let mut rev = use_signal(|| 0u32);
    let app = try_use_context::<crate::plugins_page::Rev>();
    rev();
    use_future({
        let (data_dir, manager) = (data_dir.clone(), manager.clone());
        move || {
            let (data_dir, manager) = (data_dir.clone(), manager.clone());
            async move {
                let Some(manager) = manager else { return };
                // Without the plugin the list stays empty and can be filled later.
                let done = tokio::task::spawn_blocking(move || seed(&data_dir, &manager)).await;
                if matches!(done, Ok(Ok(()))) {
                    *rev.write() += 1;
                }
            }
        }
    });
    let view = DonaiView {
        settings: Settings::load(&data_dir),
        asking: asking(),
        found: found(),
        error: error(),
    };
    rsx! {
        DonaiForm {
            view,
            on: move |change: DonaiChange| {
                match &change {
                    DonaiChange::AskOn => asking.set(true),
                    DonaiChange::KeepOff | DonaiChange::TurnOn | DonaiChange::TurnOff => asking.set(false),
                    DonaiChange::Find(name) => {
                        let (manager, name) = (manager.clone(), name.clone());
                        spawn(async move {
                            let got = tokio::task::spawn_blocking(move || {
                                let manager = manager.ok_or(t("donai.no_plugin"))?;
                                ask_plugin(&manager, &["nguoi"], &json!({ "ten": name }))
                            })
                            .await;
                            match got.map_err(|e| e.to_string()).and_then(|r| r) {
                                Ok(v) => {
                                    let list: Vec<Person> = v["nguoi"].as_array().into_iter().flatten().filter_map(person).collect();
                                    error.set(list.is_empty().then(|| t("donai.nobody").to_owned()));
                                    found.set(list);
                                }
                                Err(e) => error.set(Some(e)),
                            }
                        });
                    }
                    DonaiChange::AddPerson(_) => found.set(Vec::new()),
                    DonaiChange::PickFolder => {
                        let data_dir = data_dir.clone();
                        spawn(async move {
                            let picked = rfd::AsyncFileDialog::new()
                                .set_title(t("donai.add_folder"))
                                .pick_folder()
                                .await;
                            let Some(picked) = picked else { return };
                            let change = DonaiChange::AddFolder(picked.path().to_owned());
                            match apply(&data_dir, &change) {
                                Ok(()) => {
                                    error.set(None);
                                    *rev.write() += 1;
                                }
                                Err(e) => error.set(Some(e)),
                            }
                        });
                    }
                    _ => {}
                }
                match apply(&data_dir, &change) {
                    Ok(()) => {
                        *rev.write() += 1;
                        // The menu says whether it is on.
                        if let Some(r) = app {
                            r.bump();
                        }
                    }
                    Err(e) => error.set(Some(e)),
                }
            },
        }
    }
}

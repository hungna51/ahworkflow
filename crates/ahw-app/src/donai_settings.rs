//! The "Tự nhận đơn" page of Settings (G19 spec 40, 42, 45, 54 to 56 and
//! 65): the switch, who may give the AI work, the quick commands and the rights by difficulty.

use std::path::{Path, PathBuf};
use std::rc::Rc;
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

use crate::dialogs::ConfirmCard;
use crate::settings_ui::{
    BUTTON, DANGER, FIELD, Line, NumberLine, Part, Saved, Switch, Undo, named, say,
};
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

/// A row with a text box; `keys` are its id, name and note.
fn text_row(
    (id, name, note): (&'static str, &'static str, &'static str),
    value: String,
    wide: bool,
    set: impl Fn(String) + 'static,
) -> Element {
    rsx! {
        Line { id, name: t(name), note: if note.is_empty() { "" } else { t(note) }, stack: true, wide,
            input {
                class: FIELD,
                r#type: "text",
                value,
                placeholder: t("settings.blank"),
                "aria-labelledby": named(id),
                "data-role": "donai-{id}",
                onchange: move |e| set(e.value()),
            }
        }
    }
}

/// The folders an order session may use besides the order's own.
fn folders_part(folders: &[Folder], on: EventHandler<DonaiChange>) -> Element {
    rsx! {
        Part {
            title: t("donai.folders"),
            note: t("donai.folders_about"),
            role: "donai-folders",
            action: rsx! {
                button {
                    class: BUTTON,
                    r#type: "button",
                    "data-role": "donai-add-folder",
                    onclick: move |_| on.call(DonaiChange::PickFolder),
                    {t("donai.add_folder")}
                }
            },
            div { id: "cd-r-folders",
                if folders.is_empty() {
                    p { class: "cd-note", {t("donai.folders_none")} }
                }
                for f in folders.iter().cloned() {
                    {
                        let name = f.path.display().to_string();
                        let (mode, gone) = (f.path.clone(), f.path.clone());
                        rsx! {
                            div { key: "{name}", class: "cd-line cd-stack", "data-role": "donai-folder",
                                div { class: "cd-small", {name.clone()} }
                                div { class: "cd-end",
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
                }
            }
        }
    }
}

/// What the AI may do by itself at each difficulty.
fn rules_part(levels: &[LevelRule], on: EventHandler<DonaiChange>) -> Element {
    rsx! {
        Part { title: t("donai.rules"), note: t("donai.rules_about"),
            table { class: "cd-table", id: "cd-r-rules",
                thead {
                    tr {
                        for h in ["donai.col_level", "donai.col_question", "donai.col_check", "donai.col_submit"] {
                            th { key: "{h}", scope: "col", {t(h)} }
                        }
                    }
                }
                tbody {
                    for (i, rule) in levels.iter().copied().enumerate() {
                        {
                            let level = if i == 4 { t("donai.level_last").to_owned() } else { (i + 1).to_string() };
                            let label = |k: &'static str| format!("{}, {} {level}", t(k), t("donai.col_level"));
                            rsx! {
                                tr { key: "{i}", "data-role": "donai-level",
                                    td { "data-l": t("donai.col_level"), strong { {level.clone()} } }
                                    td { "data-l": t("donai.col_question"),
                                        select {
                                            class: FIELD,
                                            "aria-label": label("donai.col_question"),
                                            onchange: move |e| on.call(DonaiChange::Level(i, LevelRule { question: ask_of(&e.value()), ..rule })),
                                            for (ask, words) in [(Ask::Decide, "donai.decide"), (Ask::Po, "donai.ask_po"), (Ask::Owner, "donai.ask_owner")] {
                                                option { key: "{words}", value: ask_value(ask), selected: rule.question == ask, {t(words)} }
                                            }
                                        }
                                    }
                                    td { "data-l": t("donai.col_check"),
                                        {auto_select(label("donai.col_check"), rule.check_auto, move |v| on.call(DonaiChange::Level(i, LevelRule { check_auto: v, ..rule })))}
                                    }
                                    td { "data-l": t("donai.col_submit"),
                                        {auto_select(label("donai.col_submit"), rule.submit_auto, move |v| on.call(DonaiChange::Level(i, LevelRule { submit_auto: v, ..rule })))}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn commands_part(commands: &[QuickCommand], on: EventHandler<DonaiChange>) -> Element {
    rsx! {
        Part {
            title: t("donai.commands"),
            note: t("donai.commands_about"),
            role: "donai-commands",
            action: rsx! {
                button {
                    class: BUTTON,
                    r#type: "button",
                    "data-role": "donai-add-command",
                    onclick: move |_| on.call(DonaiChange::AddCommand),
                    {t("donai.add_command")}
                }
            },
            table { class: "cd-table", id: "cd-r-commands",
                thead {
                    tr {
                        for h in ["donai.col_command", "donai.col_skill", "donai.col_use"] {
                            th { key: "{h}", scope: "col", {t(h)} }
                        }
                        th { scope: "col", span { class: "sr-only", {t("donai.delete")} } }
                    }
                }
                tbody {
                    for (i, c) in commands.iter().cloned().enumerate() {
                        tr { key: "{i}-{c.name}", "data-role": "donai-command",
                            td { "data-l": t("donai.col_command"),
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
                            }
                            td { "data-l": t("donai.col_skill"),
                                input {
                                    class: FIELD,
                                    r#type: "text",
                                    "aria-label": t("donai.skill_of").replace("{name}", &c.name),
                                    placeholder: t("donai.no_skill"),
                                    value: "{c.skill}",
                                    onchange: {
                                        let c = c.clone();
                                        move |e: FormEvent| on.call(DonaiChange::SetCommand(i, QuickCommand { skill: e.value(), ..c.clone() }))
                                    },
                                }
                            }
                            td { "data-l": t("donai.col_use"),
                                Switch { on: c.on, label: t("donai.use").replace("{name}", &c.name), role: "donai-command-on",
                                    on_change: {
                                        let c = c.clone();
                                        move |v| on.call(DonaiChange::SetCommand(i, QuickCommand { on: v, ..c.clone() }))
                                    },
                                }
                            }
                            td { class: "cd-fit",
                                button {
                                    class: DANGER,
                                    r#type: "button",
                                    "aria-label": t("donai.delete_command").replace("{name}", &c.name),
                                    onclick: move |_| on.call(DonaiChange::DropCommand(i)),
                                    {t("donai.delete")}
                                }
                            }
                        }
                    }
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
        if let Some(e) = view.error.clone() {
            p { class: "cd-err", role: "alert", "data-role": "donai-error", {e} }
        }
        Part {
            Line { id: "auto", name: t("donai.switch"), note: t("donai.title_about"),
                Switch { on: s.auto, row: "auto", role: "donai-switch",
                    on_change: move |on_now| on.call(if on_now { DonaiChange::AskOn } else { DonaiChange::TurnOff }),
                }
            }
            if view.asking && !s.auto {
                ConfirmCard { prefix: "donai", title: t("donai.one_machine").to_owned(), ok: t("donai.turn_on"),
                    on_answer: move |yes| on.call(if yes { DonaiChange::TurnOn } else { DonaiChange::KeepOff }),
                    p { class: "cd-note", {t("donai.one_machine_about")} }
                }
            }
            Line { id: "keep-warm", name: t("donai.keep_warm"), note: t("donai.keep_warm_note"),
                Switch { on: s.keep_warm, row: "keep-warm", role: "donai-keep-warm",
                    on_change: move |v| on.call(DonaiChange::KeepWarm(v)),
                }
            }
            Line { id: "watch", name: t("donai.watch"), note: t("donai.watch_about"),
                Switch { on: s.watch, row: "watch", role: "donai-watch",
                    on_change: move |v| on.call(DonaiChange::Watch(v)),
                }
            }
            NumberLine { id: "watch-min", name: t("donai.watch_min"), value: s.watch_min, min: *MINUTES.start(), max: Some(*MINUTES.end()), role: "donai-watch-min",
                on_change: move |n| on.call(DonaiChange::WatchMin(n)),
            }
        }
        {rules_part(&s.rules.levels, on)}
        Part { title: t("donai.people"), note: t("donai.people_about"), role: "donai-people",
            div { id: "cd-r-people",
                if people.is_empty() {
                    p { class: "cd-note", {t("donai.people_none")} }
                }
                for p in people {
                    div { key: "{p.id}", class: "cd-line", "data-role": "donai-person",
                        div { {p.name.clone()} }
                        div { class: "cd-end",
                            button {
                                class: BUTTON,
                                r#type: "button",
                                "aria-label": t("donai.drop_person").replace("{name}", &p.name),
                                onclick: move |_| on.call(DonaiChange::DropPerson(p.id.clone())),
                                {t("donai.drop")}
                            }
                        }
                    }
                }
                form { class: "cd-add",
                    onsubmit: move |e| {
                        e.prevent_default();
                        on.call(DonaiChange::Find(name.peek().clone()));
                    },
                    input {
                        class: FIELD,
                        r#type: "text",
                        "aria-label": t("donai.person_name"),
                        placeholder: t("donai.person_name"),
                        "data-role": "donai-person-name",
                        value: "{name}",
                        oninput: move |e| name.set(e.value()),
                    }
                    button { class: BUTTON, r#type: "submit", "data-role": "donai-find", {t("donai.find")} }
                }
                for p in view.found.clone() {
                    div { key: "found-{p.id}", class: "cd-line", "data-role": "donai-found",
                        div { {p.name.clone()} }
                        div { class: "cd-end",
                            button {
                                class: BUTTON,
                                r#type: "button",
                                "aria-label": t("donai.add_person").replace("{name}", &p.name),
                                onclick: move |_| on.call(DonaiChange::AddPerson(p.clone())),
                                {t("donai.add")}
                            }
                        }
                    }
                }
            }
        }
        Part { title: t("donai.status_part"),
            {text_row(("check-status", "donai.check_status", ""), s.check_status.clone(), false, move |v| on.call(DonaiChange::CheckStatus(v)))}
            {text_row(("done-status", "donai.done_status", ""), s.done_status.clone(), false, move |v| on.call(DonaiChange::DoneStatus(v)))}
            {text_row(("owner", "donai.owner", "donai.owner_note"), s.owner.clone(), false, move |v| on.call(DonaiChange::Owner(v)))}
            {text_row(("owner-names", "donai.owner_names", "donai.owner_names_note"), s.owner_names.clone(), true, move |v| on.call(DonaiChange::OwnerNames(v)))}
        }
        {folders_part(&s.folders, on)}
        {commands_part(&s.commands, on)}
    }
}

/// Puts back the settings from before a change, unless something changed them since.
fn back(data_dir: &Path, before: Settings) -> Undo {
    let (dir, after) = (data_dir.to_owned(), Settings::load(data_dir));
    Rc::new(move || {
        let mut same = true;
        Settings::update(&dir, |s| {
            same = *s == after;
            if same {
                s.clone_from(&before);
            }
        })?;
        (same.then_some(())).ok_or_else(|| t("settings.changed_since").to_owned())
    })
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
    let saved = try_use_context::<Saved>();
    rev();
    // An undo from the bar, or the assistant, changed the file.
    let _ = app.map(|r| (r.0)());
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
                            let before = Settings::load(&data_dir);
                            match apply(&data_dir, &change) {
                                Ok(()) => {
                                    say(saved, t("settings.saved"), Some(back(&data_dir, before)));
                                    error.set(None);
                                    *rev.write() += 1;
                                }
                                Err(e) => error.set(Some(e)),
                            }
                        });
                    }
                    _ => {}
                }
                let before = Settings::load(&data_dir);
                match apply(&data_dir, &change) {
                    Ok(()) => {
                        if Settings::load(&data_dir) != before {
                            let text = match change {
                                DonaiChange::TurnOn => "donai.turned_on",
                                DonaiChange::TurnOff => "donai.turned_off",
                                _ => "settings.saved",
                            };
                            say(saved, t(text), Some(back(&data_dir, before)));
                        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn html(view: DonaiView) -> String {
        #[component]
        fn Frame(view: DonaiView) -> Element {
            rsx! { DonaiForm { view, on: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { view });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// G29 spec 24: every part of the draft, each control with a name.
    #[test]
    fn g29_24_the_page_has_every_part_of_the_draft() {
        let settings = Settings {
            allowed: Some(vec![Person {
                id: "1".into(),
                name: "Người mẫu".into(),
            }]),
            folders: vec![Folder {
                path: PathBuf::from("D:/KhoDon"),
                write: false,
            }],
            ..Settings::default()
        };
        let view = DonaiView {
            settings,
            asking: true,
            found: Vec::new(),
            error: None,
        };
        let h = html(view);
        let mut last = 0;
        for title in [
            "Cho phép máy này tự nhận và gửi đơn",
            "Giữ ấm đơn đang chờ phản hồi",
            "Quyền theo độ khó",
            "Người được giao việc cho AI",
            "Trạng thái và người phụ trách",
            "Thư mục AI được dùng",
            "Lệnh nhanh trên Teams",
        ] {
            let at = h[last..].find(title).unwrap_or_else(|| panic!("{title}"));
            last += at;
        }
        assert_eq!(h.matches("data-role=\"donai-level\"").count(), 5);
        assert!(h.contains("Người mẫu") && h.contains("D:/KhoDon"));
        assert!(h.contains("aria-modal=\"true\"") && h.contains("Chỉ bật ở một máy"));
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn g29_6_undo_puts_the_orders_file_back_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        apply(d, &DonaiChange::TurnOn).unwrap();
        let before = Settings::load(d);
        apply(d, &DonaiChange::TurnOff).unwrap();
        back(d, before.clone())().unwrap();
        assert_eq!(Settings::load(d), before, "with the time it was turned on");

        apply(d, &DonaiChange::KeepWarm(false)).unwrap();
        let undo = back(d, before);
        apply(d, &DonaiChange::Owner("A".into())).unwrap();
        assert_eq!(undo().unwrap_err(), t("settings.changed_since"));
        assert_eq!(Settings::load(d).owner, "A");
    }
}

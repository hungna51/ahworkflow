//! What the panel shows only for Claude Code (G19 batch 2): the folders at its head, the hot or
//! cold mark and its explanation, the permission mode, the effort, the install guidance and the
//! box that asks before a chat changes engine. No disk or process here.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ahw_core::claude::Mode;
use ahw_core::claude::warm::Heat;
use dioxus::prelude::*;

use super::claude::{EFFORTS, Folder, MODES, Mark, Status};
use crate::strings::t;

/// Which list or note of Claude Code is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pop {
    Mode,
    Dirs,
    Heat,
    /// How to install Claude Code.
    Guide,
}

/// A change of engine that waits for a yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switch {
    pub chat: String,
    /// The picker value to go to.
    pub model: String,
    /// The message in the box goes right after.
    pub send: bool,
}

/// One click on something of Claude Code.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Toggle(Pop),
    Mode(Mode),
    Effort(String),
    AddFolder,
    DropFolder(PathBuf),
    Keep(bool),
    Recheck,
    SwitchYes,
    SwitchNo,
}

/// What the head, the composer and the history need to know about the engines.
#[derive(Clone, PartialEq, Default)]
pub struct Extra {
    /// The chosen model is of Claude Code.
    pub claude: bool,
    /// `None` while the check runs.
    pub status: Option<Status>,
    pub mode: Mode,
    pub effort: String,
    pub folders: Vec<Folder>,
    pub pop: Option<Pop>,
    /// The chat on screen; `None` while it has no message.
    pub mark: Option<Mark>,
    /// A chat that is kept warm can be pinged: it had a turn since the app started.
    pub can_ping: bool,
    pub warm_hours: u32,
    /// The chats of the history list, by id.
    pub marks: BTreeMap<String, Mark>,
    pub switching: Option<Switch>,
}

const FIRE: &str = "M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.07-2.14-.22-4.05 2-6 .5 2.5 2 4.9 4 6.5s3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.15.43-2.29 1-3a2.5 2.5 0 0 0 2.5 2.5z";
const ICE: &str = "M12 2v20M3.3 7l17.4 10M20.7 7L3.3 17M9 4l3 3 3-3M9 20l3-3 3 3";
const HEAT_POPUP: &str = "absolute left-2.5 right-2.5 z-20 max-h-80 overflow-y-auto rounded-[10px] border border-[var(--border-c)] bg-[var(--surface)] p-3 shadow-xl top-11";
const DIRS_POPUP: &str = "absolute left-2.5 right-2.5 z-20 max-h-80 overflow-y-auto rounded-[10px] border border-[var(--border-c)] bg-[var(--surface)] p-3 shadow-xl top-9";
const MODE_POPUP: &str = "absolute left-2.5 right-2.5 z-20 max-h-80 overflow-y-auto rounded-[10px] border border-[var(--border-c)] bg-[var(--surface)] p-3 shadow-xl bottom-full";
const SMALL: &str = "shrink-0 rounded-md border border-[var(--border-c)] px-2 py-0.5 text-xs hover:bg-[var(--hover-bg)]";

/// "còn N phút" or "Đã nguội"; `None` when nothing is known.
pub fn heat_words(heat: Heat) -> Option<String> {
    match heat {
        Heat::Hot { left_min } => Some(t("assistant.hot").replace("{n}", &left_min.to_string())),
        Heat::Cold => Some(t("assistant.cold").to_owned()),
        Heat::None => None,
    }
}

/// The words of a chat's mark, with "Giữ ấm, " before while it is kept warm.
pub fn mark_words(mark: Mark) -> Option<String> {
    let words = heat_words(mark.heat)?;
    Some(if mark.keep && mark.heat != Heat::Cold {
        t("assistant.kept").replace("{heat}", &words)
    } else {
        words
    })
}

/// The thin line icon of the heat, always followed by words.
pub fn heat_icon(heat: Heat) -> Element {
    let (path, class) = if heat == Heat::Cold {
        (ICE, "shrink-0 text-[var(--accent-c)]")
    } else {
        (FIRE, "shrink-0 text-[var(--warn)]")
    };
    rsx! {
        svg { class, width: "14", height: "14", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
            path { d: path }
        }
    }
}

/// The mark at the head of the panel; a click explains it.
pub fn heat_button(extra: &Extra, on: EventHandler<Act>) -> Element {
    let Some((mark, words)) = extra.mark.and_then(|m| Some((m, mark_words(m)?))) else {
        return rsx! {};
    };
    let label = t("assistant.heat_label").replace("{heat}", &words);
    rsx! {
        button {
            class: "inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-md px-2 py-1 text-xs hover:bg-[var(--hover-bg)]",
            r#type: "button",
            "data-role": "heat",
            "aria-label": label,
            "aria-expanded": if extra.pop == Some(Pop::Heat) { "true" } else { "false" },
            onclick: move |_| on.call(Act::Toggle(Pop::Heat)),
            {heat_icon(mark.heat)}
            {words}
        }
    }
}

/// The explanation and the "Giữ ấm chat này" switch.
pub fn heat_popup(extra: &Extra, on: EventHandler<Act>) -> Element {
    let Some(mark) = extra.mark.filter(|_| extra.pop == Some(Pop::Heat)) else {
        return rsx! {};
    };
    let Some(words) = heat_words(mark.heat) else {
        return rsx! {};
    };
    let cold = mark.heat == Heat::Cold;
    let title = if cold {
        t("assistant.cold_title").to_owned()
    } else {
        t("assistant.hot_title").replace("{heat}", &words)
    };
    let about = t("assistant.keep_about").replace("{h}", &extra.warm_hours.to_string());
    rsx! {
        section { class: HEAT_POPUP, "aria-label": t("assistant.heat_title"), "data-role": "heat-popup",
            strong { {title} }
            p { class: "mb-2.5 mt-0.5 text-[var(--text-muted)]",
                if cold { {t("assistant.cold_about")} } else { {t("assistant.hot_about")} }
            }
            label { class: "flex items-start gap-2",
                input {
                    class: "mt-1 accent-[var(--accent-c)]",
                    r#type: "checkbox",
                    "data-role": "keep-warm",
                    checked: mark.keep,
                    onchange: move |e| on.call(Act::Keep(e.checked())),
                }
                span {
                    {t("assistant.keep")}
                    br {}
                    span { class: "text-xs text-[var(--text-muted)]", {about} }
                }
            }
            if !extra.can_ping {
                p { class: "mt-2 text-xs text-[var(--text-muted)]", "data-role": "keep-later", {t("assistant.keep_later")} }
            }
        }
    }
}

/// "N thư mục được phép" under the head, and the list with add and remove.
pub fn folder_bar(extra: &Extra, on: EventHandler<Act>) -> Element {
    if !extra.claude {
        return rsx! {};
    }
    let open = extra.pop == Some(Pop::Dirs);
    let label = t("assistant.folders").replace("{n}", &extra.folders.len().to_string());
    rsx! {
        div { class: "relative shrink-0 border-b border-[var(--border-c)] px-2 py-1",
            button {
                class: "rounded-md px-2 py-1 text-xs text-[var(--text-muted)] hover:bg-[var(--hover-bg)]",
                r#type: "button",
                "data-role": "folders",
                "aria-expanded": if open { "true" } else { "false" },
                onclick: move |_| on.call(Act::Toggle(Pop::Dirs)),
                {label}
            }
            if open {
                section { class: DIRS_POPUP, "aria-label": t("assistant.folders_label"), "data-role": "folder-list",
                    for f in extra.folders.clone() {
                        div { key: "{f.path.display()}", class: "flex items-center gap-2 py-1", "data-role": "folder",
                            div { class: "min-w-0 flex-1 break-all",
                                span { class: "font-mono text-xs", "{f.path.display()}" }
                                br {}
                                span { class: "text-xs text-[var(--text-muted)]",
                                    if f.workflow { {t("assistant.folder_workflow")} } else { {t("assistant.folder_yours")} }
                                }
                            }
                            if !f.workflow {
                                button {
                                    class: SMALL,
                                    r#type: "button",
                                    "data-role": "folder-drop",
                                    "aria-label": t("assistant.chip_remove").replace("{name}", &f.path.display().to_string()),
                                    onclick: {
                                        let path = f.path.clone();
                                        move |_| on.call(Act::DropFolder(path.clone()))
                                    },
                                    {t("assistant.queue_drop")}
                                }
                            }
                        }
                    }
                    button {
                        class: "my-2 shrink-0 rounded-md border border-[var(--border-c)] px-2 py-0.5 text-xs hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "folder-add",
                        onclick: move |_| on.call(Act::AddFolder),
                        {t("assistant.folder_add")}
                    }
                    p { class: "text-xs text-[var(--text-muted)]", {t("assistant.folders_hint")} }
                }
            }
        }
    }
}

fn mode_words(mode: Mode) -> &'static str {
    MODES
        .iter()
        .find(|(m, _, _)| *m == mode)
        .map_or("", |(_, name, _)| t(name))
}

pub fn mode_button(extra: &Extra, on: EventHandler<Act>) -> Element {
    if !extra.claude {
        return rsx! {};
    }
    let name = mode_words(extra.mode);
    rsx! {
        button {
            class: "shrink-0 whitespace-nowrap rounded-md px-2 py-1 text-xs hover:bg-[var(--hover-bg)]",
            r#type: "button",
            "data-role": "assistant-mode",
            "aria-label": t("assistant.mode_label").replace("{name}", name),
            "aria-expanded": if extra.pop == Some(Pop::Mode) { "true" } else { "false" },
            onclick: move |_| on.call(Act::Toggle(Pop::Mode)),
            {name}
        }
    }
}

/// The four modes, above the box.
pub fn mode_list(extra: &Extra, on: EventHandler<Act>) -> Element {
    if !extra.claude || extra.pop != Some(Pop::Mode) {
        return rsx! {};
    }
    let now = extra.mode;
    rsx! {
        div { class: MODE_POPUP, role: "group", "aria-label": t("assistant.mode_list"), "data-role": "mode-list",
            for (mode, name, about) in MODES {
                button {
                    key: "{name}",
                    class: "block w-full rounded-md px-2.5 py-1.5 text-left hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "mode-item",
                    "aria-current": if mode == now { "true" } else { "false" },
                    onclick: move |_| on.call(Act::Mode(mode)),
                    strong { {t(name)} }
                    if mode == now {
                        span { class: "text-xs text-[var(--text-muted)]", " " {t("assistant.model_now")} }
                    }
                    br {}
                    span { class: "text-xs text-[var(--text-muted)]", {t(about)} }
                }
            }
        }
    }
}

/// The effort buttons at the end of the model list.
pub fn effort_row(extra: &Extra, on: EventHandler<Act>) -> Element {
    if !extra.claude {
        return rsx! {};
    }
    rsx! {
        div { class: "mt-1 flex flex-wrap items-center gap-1.5 border-t border-[var(--border-c)] px-2.5 pb-1.5 pt-2", "data-role": "effort",
            span { class: "text-xs text-[var(--text-muted)]", {t("assistant.effort")} }
            for (value, name) in EFFORTS {
                button {
                    key: "{name}",
                    class: if extra.effort == value { "rounded-md border border-[var(--accent-c)] bg-[var(--accent-c)] px-2 py-0.5 text-xs font-semibold text-[var(--accent-fg)]" } else { SMALL },
                    r#type: "button",
                    "data-role": "effort-item",
                    "aria-pressed": if extra.effort == value { "true" } else { "false" },
                    onclick: move |_| on.call(Act::Effort(value.to_owned())),
                    {t(name)}
                }
            }
        }
    }
}

/// How to get Claude Code, when it was asked for and is not there.
pub fn guide(extra: &Extra, on: EventHandler<Act>) -> Element {
    let ready = matches!(extra.status, Some(Status::Ready { .. }));
    if ready || !(extra.claude || extra.pop == Some(Pop::Guide)) {
        return rsx! {};
    }
    let about = match &extra.status {
        None => t("assistant.cc_checking").to_owned(),
        Some(Status::Old { version }) => t("assistant.cc_old").replace("{version}", version),
        _ => t("assistant.cc_missing").to_owned(),
    };
    let old = matches!(extra.status, Some(Status::Old { .. }));
    rsx! {
        section { class: "mx-2.5 mb-2 shrink-0 rounded-xl border border-[var(--warn)] bg-[var(--surface)] p-3", role: "note", "data-role": "claude-guide",
            p { class: "font-semibold", {about} }
            if extra.status.is_some() {
                p { class: "mt-1 text-[var(--text-muted)]",
                    if old { {t("assistant.cc_update")} } else { {t("assistant.cc_install")} }
                }
                pre { class: "mt-1 select-all overflow-x-auto whitespace-pre-wrap break-all rounded bg-[var(--bg)] p-2 font-mono text-xs",
                    if old { "claude update" } else { "irm https://claude.ai/install.ps1 | iex" }
                }
                p { class: "mt-1 text-[var(--text-muted)]", {t("assistant.cc_login")} }
                p { class: "mt-1 text-xs text-[var(--text-muted)]", {t("assistant.cc_no_keys")} }
                button {
                    class: "mt-2 shrink-0 rounded-md border border-[var(--border-c)] px-2 py-0.5 text-xs hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "claude-recheck",
                    onclick: move |_| on.call(Act::Recheck),
                    {t("assistant.cc_recheck")}
                }
            }
        }
    }
}

/// The one short line above the box of a cold chat.
pub fn cold_line(extra: &Extra) -> Element {
    if !extra.mark.is_some_and(|m| m.heat == Heat::Cold) {
        return rsx! {};
    }
    rsx! {
        p { class: "shrink-0 px-3.5 pb-1 text-xs text-[var(--text-muted)]", "data-role": "cold-note", {t("assistant.cold_note")} }
    }
}

#[component]
pub fn SwitchBox(to: String, on: EventHandler<Act>) -> Element {
    rsx! {
        div { class: "fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4",
            section { class: "w-full max-w-[400px] rounded-xl border border-[var(--border-c)] bg-[var(--surface)] p-4", role: "alertdialog", "aria-label": t("assistant.switch_label"), "data-role": "switch-box",
                h2 { class: "text-[15px] font-semibold", {t("assistant.switch_title").replace("{name}", &to)} }
                p { class: "mb-3.5 mt-1.5 text-[var(--text-muted)]", {t("assistant.switch_about")} }
                div { class: "flex justify-end gap-2",
                    button {
                        class: "rounded-md border border-[var(--border-c)] px-3 py-1 hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "switch-no",
                        onclick: move |_| on.call(Act::SwitchNo),
                        {t("assistant.switch_no")}
                    }
                    button {
                        class: "rounded-md border border-[var(--accent-c)] bg-[var(--accent-c)] px-3 py-1 font-semibold text-[var(--accent-fg)]",
                        r#type: "button",
                        "data-role": "switch-yes",
                        onclick: move |_| on.call(Act::SwitchYes),
                        {t("assistant.switch_yes")}
                    }
                }
            }
        }
    }
}

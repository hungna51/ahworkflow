//! The bottom of the panel (G19): attachments, the box, "+", "/", the model and send or stop;
//! the lists that "/", "@" and the model button open.

use dioxus::prelude::*;

use super::claude::{self, EFFORTS, MODELS, PREFIX};
use super::claude_ui::{self, Act, Extra, Pop};
use crate::strings::t;

/// What a list above the box is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    Slash,
    At,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    pub kind: MenuKind,
    /// (what goes into the box, what it is)
    pub items: Vec<(String, String)>,
}

/// What the text in the box asks to list, and the words typed after the sign: "/" at the start,
/// "@" at the start of the last word.
pub fn menu_of(input: &str) -> Option<(MenuKind, &str)> {
    if let Some(rest) = input.strip_prefix('/')
        && !rest.contains(char::is_whitespace)
    {
        return Some((MenuKind::Slash, rest));
    }
    let last = input.rsplit(char::is_whitespace).next()?;
    last.strip_prefix('@').map(|q| (MenuKind::At, q))
}

/// The text in the box after `value` was chosen from a list.
pub fn chosen(input: &str, kind: MenuKind, value: &str) -> String {
    match kind {
        MenuKind::Slash => match menu_of(input) {
            Some((MenuKind::Slash, _)) => format!("/{value} "),
            // The button was pressed with text in the box: the skill goes before it.
            _ => format!("/{value} {input}"),
        },
        MenuKind::At => {
            let keep = match menu_of(input) {
                Some((MenuKind::At, q)) => &input[..input.len() - q.len() - 1],
                _ => input,
            };
            format!("{keep}@{value} ")
        }
    }
}

const ICON_BUTTON: &str = "inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-md hover:bg-[var(--hover-bg)]";
const LIST: &str = "absolute bottom-full left-2.5 right-2.5 z-20 max-h-64 overflow-y-auto rounded-[10px] border border-[var(--border-c)] bg-[var(--surface)] p-1.5 shadow-xl";
const ROW: &str =
    "block w-full break-words rounded-md px-2.5 py-1.5 text-left hover:bg-[var(--hover-bg)]";

#[component]
pub fn Composer(
    input: String,
    running: bool,
    #[props(default)] chips: Vec<String>,
    #[props(default)] menu: Option<Menu>,
    /// (id, name) of the models.
    #[props(default)]
    models: Vec<(String, String)>,
    #[props(default)] model: Option<String>,
    #[props(default)] model_open: bool,
    on_input: EventHandler<String>,
    on_send: EventHandler<()>,
    on_stop: EventHandler<()>,
    on_attach: EventHandler<()>,
    on_remove: EventHandler<usize>,
    on_slash: EventHandler<()>,
    on_menu_pick: EventHandler<String>,
    on_model_toggle: EventHandler<()>,
    on_model: EventHandler<String>,
    #[props(default)] extra: Extra,
    #[props(default)] on_claude: EventHandler<Act>,
) -> Element {
    let empty = input.trim().is_empty() && chips.is_empty();
    let model_name = match model.as_deref().and_then(claude::alias_of) {
        Some(alias) => {
            let effort = EFFORTS
                .iter()
                .find(|(v, _)| !v.is_empty() && *v == extra.effort)
                .map(|(_, k)| format!(" · {}", t(k)));
            format!(
                "{}{}",
                claude::alias_name(alias),
                effort.unwrap_or_default()
            )
        }
        None => models
            .iter()
            .find(|(id, _)| Some(id) == model.as_ref())
            .map_or_else(|| t("assistant.model_pick").to_owned(), |(_, n)| n.clone()),
    };
    let open_extra = extra.pop == Some(Pop::Mode);
    rsx! {
        div { class: "relative shrink-0 px-2.5 pb-1",
            if let Some(m) = menu {
                div {
                    class: LIST,
                    role: "group",
                    "aria-label": if m.kind == MenuKind::Slash { t("assistant.slash_list") } else { t("assistant.at_list") },
                    "data-role": if m.kind == MenuKind::Slash { "slash-list" } else { "at-list" },
                    if m.items.is_empty() {
                        p { class: "px-2.5 py-1 text-[var(--text-muted)]",
                            if m.kind == MenuKind::Slash { {t("assistant.slash_none")} } else { {t("assistant.at_none")} }
                        }
                    }
                    for (value, about) in m.items {
                        button {
                            key: "{value}",
                            class: ROW,
                            r#type: "button",
                            "data-role": "menu-item",
                            onclick: {
                                let value = value.clone();
                                move |_| on_menu_pick.call(value.clone())
                            },
                            span { class: "font-mono text-xs",
                                if m.kind == MenuKind::Slash { "/" } else { "@" }
                                {value.clone()}
                            }
                            " "
                            span { class: "text-xs text-[var(--text-muted)]", {about} }
                        }
                    }
                }
            }
            if model_open {
                div { class: LIST, role: "group", "aria-label": t("assistant.model_list"), "data-role": "model-list",
                    p { class: "px-2.5 pt-1 text-xs text-[var(--text-muted)]", "data-role": "model-group", {t("assistant.group_claude")} }
                    for (alias, name) in MODELS {
                        button {
                            key: "claude-{alias}",
                            class: ROW,
                            r#type: "button",
                            "data-role": "claude-model",
                            "aria-current": if model.as_deref().and_then(claude::alias_of) == Some(alias) { "true" } else { "false" },
                            onclick: move |_| on_model.call(format!("{PREFIX}{alias}")),
                            {t(name)}
                            if model.as_deref().and_then(claude::alias_of) == Some(alias) {
                                span { class: "text-xs text-[var(--text-muted)]", " " {t("assistant.model_now")} }
                            }
                        }
                    }
                    p { class: "px-2.5 pt-1.5 text-xs text-[var(--text-muted)]", "data-role": "model-group", {t("assistant.group_ahw")} }
                    if models.is_empty() {
                        p { class: "px-2.5 py-1 text-[var(--text-muted)]", {t("assistant.no_model")} }
                    }
                    for (id, name) in models.clone() {
                        button {
                            key: "{id}",
                            class: ROW,
                            r#type: "button",
                            "data-role": "model-item",
                            "aria-current": if Some(&id) == model.as_ref() { "true" } else { "false" },
                            onclick: {
                                let id = id.clone();
                                move |_| on_model.call(id.clone())
                            },
                            {name}
                            if Some(&id) == model.as_ref() {
                                span { class: "text-xs text-[var(--text-muted)]", " " {t("assistant.model_now")} }
                            }
                        }
                    }
                    {claude_ui::effort_row(&extra, on_claude)}
                }
            }
            if open_extra {
                {claude_ui::mode_list(&extra, on_claude)}
            }
            div { class: "rounded-xl border border-[var(--border-c)] bg-[var(--surface)] p-2 focus-within:border-[var(--accent-c)]",
                if !chips.is_empty() {
                    div { class: "mb-1 flex flex-wrap gap-1", "data-role": "chips",
                        for (i, name) in chips.into_iter().enumerate() {
                            span { key: "{i}-{name}", class: "inline-flex min-w-0 items-center gap-1.5 rounded-md border border-[var(--border-c)] py-0.5 pl-2 pr-1 text-xs",
                                span { class: "truncate", {name.clone()} }
                                button {
                                    class: "shrink-0 rounded px-1.5 py-0.5 hover:bg-[var(--hover-bg)]",
                                    r#type: "button",
                                    "data-role": "chip-remove",
                                    "aria-label": t("assistant.chip_remove").replace("{name}", &name),
                                    onclick: move |_| on_remove.call(i),
                                    {t("assistant.queue_drop")}
                                }
                            }
                        }
                    }
                }
                textarea {
                    class: "block w-full resize-none border-0 bg-transparent px-1.5 py-1 focus-visible:outline-none",
                    rows: "2",
                    spellcheck: "false",
                    "aria-label": t("assistant.input"),
                    placeholder: if running { t("assistant.placeholder_running") } else { t("assistant.placeholder") },
                    "data-role": "assistant-input",
                    value: input,
                    oninput: move |e| on_input.call(e.value()),
                    onkeydown: move |e| {
                        if e.key() == Key::Enter && !e.modifiers().shift() && !e.is_composing() {
                            e.prevent_default();
                            on_send.call(());
                        }
                    },
                }
                div { class: "mt-1 flex items-center gap-0.5",
                    button {
                        class: ICON_BUTTON,
                        r#type: "button",
                        "data-role": "assistant-attach",
                        "aria-label": t("assistant.attach"),
                        title: t("assistant.attach"),
                        onclick: move |_| on_attach.call(()),
                        svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", "aria-hidden": "true",
                            path { d: "M12 5v14M5 12h14" }
                        }
                    }
                    button {
                        class: ICON_BUTTON,
                        r#type: "button",
                        "data-role": "assistant-slash",
                        "aria-label": t("assistant.slash_list"),
                        title: t("assistant.slash_list"),
                        onclick: move |_| on_slash.call(()),
                        svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", "aria-hidden": "true",
                            rect { x: "4", y: "4", width: "16", height: "16", rx: "3" }
                            path { d: "M14 8l-4 8" }
                        }
                    }
                    button {
                        class: "min-w-0 truncate rounded-md px-2 py-1 text-xs hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "assistant-model",
                        "aria-label": t("assistant.model_label").replace("{name}", &model_name),
                        "aria-expanded": if model_open { "true" } else { "false" },
                        onclick: move |_| on_model_toggle.call(()),
                        {model_name.clone()}
                    }
                    span { class: "flex-1" }
                    {claude_ui::mode_button(&extra, on_claude)}
                    if running {
                        button {
                            class: "shrink-0 rounded-md border border-[var(--accent-c)] bg-[var(--accent-c)] p-2 text-[var(--accent-fg)]",
                            r#type: "button",
                            "data-role": "assistant-stop",
                            "aria-label": t("assistant.stop"),
                            title: t("assistant.stop"),
                            onclick: move |_| on_stop.call(()),
                            svg { class: "block", width: "14", height: "14", view_box: "0 0 24 24", fill: "currentColor", "aria-hidden": "true",
                                rect { x: "5", y: "5", width: "14", height: "14", rx: "2" }
                            }
                        }
                    }
                    if !running || !empty {
                        button {
                            class: "ml-1 shrink-0 rounded-md border border-[var(--accent-c)] bg-[var(--accent-c)] p-2 text-[var(--accent-fg)] disabled:opacity-45",
                            r#type: "button",
                            "data-role": "assistant-send",
                            "aria-label": t("assistant.send"),
                            title: t("assistant.send"),
                            disabled: empty,
                            onclick: move |_| on_send.call(()),
                            svg { class: "block", width: "14", height: "14", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "3", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
                                path { d: "M12 19V5M6 11l6-6 6 6" }
                            }
                        }
                    }
                }
            }
        }
    }
}

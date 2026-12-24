//! Automated rules panel (`AutoPanel`) on the Orders tab (spec `auto-quy-tac-bang-don`).

use crate::strings::t;
use ahw_core::plugin_auto::{AutoOp, AutoRule, PRESETS, build_ai_prompt};
use ahw_core::plugin_bang::ColDef;
use dioxus::prelude::*;
use serde_json::Value;

/// The rules last read, by source: the Orders tab is built again on each visit, and its button must not blink off.
#[derive(Clone, Copy)]
pub struct SeenRules(pub Signal<Option<(String, Vec<AutoRule>)>>);

/// Asks the plugin once a minute, from the app's start, to run the rules that are due. `tell` gets
/// what a rule wants shown. A failed ask is tried again a minute later.
pub async fn run_in_background(
    manager: std::sync::Arc<ahw_core::plugins::PluginManager>,
    mut tell: impl FnMut(String) + 'static,
) {
    let mut wait = std::time::Duration::from_secs(15);
    loop {
        tokio::time::sleep(wait).await;
        wait = std::time::Duration::from_secs(60);
        let manager = manager.clone();
        let got = tokio::task::spawn_blocking(move || {
            crate::order_ai::teams_plugin(&manager)
                .map(|(_, plugin)| ahw_core::plugin_auto::run_due(plugin.as_ref()))
        })
        .await;
        match got {
            Ok(Some(Ok(words))) => words.into_iter().for_each(&mut tell),
            Ok(Some(Err(e))) => eprintln!("auto rules: {e}"),
            _ => {}
        }
    }
}

#[derive(Debug, Clone)]
struct JsonDraft {
    /// Original rule name when editing, or `None` when adding a new rule.
    editing: Option<String>,
    text: String,
    message: Option<(bool, String)>,
}

fn copy_to_clipboard(text: &str) {
    let encoded = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_owned());
    let _ = document::eval(&format!("navigator.clipboard?.writeText({encoded})"));
}

#[component]
pub fn AutoPanel(
    source: String,
    cols: Vec<ColDef>,
    workflows: Vec<String>,
    rules: Vec<AutoRule>,
    notice: Option<String>,
    busy: bool,
    on_op: EventHandler<AutoOp>,
    on_close: EventHandler<()>,
) -> Element {
    let mut draft: Signal<Option<JsonDraft>> = use_signal(|| None);
    let mut history_of: Signal<Option<String>> = use_signal(|| None);
    let mut copied = use_signal(|| false);

    let close_all = use_callback(move |()| {
        draft.set(None);
        history_of.set(None);
        on_close.call(());
    });

    rsx! {
        div {
            class: "flex w-80 max-w-[92vw] shrink-0 flex-col gap-3 rounded-xl border border-[var(--border-c)] bg-[var(--surface)] p-3 shadow-lg",
            role: "region",
            "aria-label": t("orders.auto"),
            "data-role": "orders-auto-panel",
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    if draft().is_some() {
                        draft.set(None);
                    } else if history_of().is_some() {
                        history_of.set(None);
                    } else {
                        close_all.call(());
                    }
                }
            },
            // Header
            div { class: "flex items-center justify-between gap-2",
                div { class: "min-w-0",
                    h3 { class: "truncate text-sm font-semibold", {t("orders.auto")} }
                    p { class: "truncate text-xs text-[var(--text-muted)]", "{source}" }
                }
                button {
                    r#type: "button",
                    class: "flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text-main)]",
                    "aria-label": t("orders.close"),
                    onclick: move |_| close_all.call(()),
                    "×"
                }
            }

            if let Some(msg) = notice {
                p {
                    class: "break-words rounded-lg border border-[var(--border-c)] bg-[var(--bg)] px-2.5 py-1.5 text-xs",
                    role: "status",
                    "{msg}"
                }
            }

            // Copy prompt for AI (spec 2.4)
            button {
                r#type: "button",
                class: "h-8 w-full rounded-lg border border-[var(--border-c)] px-2.5 text-xs font-medium hover:bg-[var(--hover-bg)]",
                "data-role": "orders-auto-copy-ai",
                onclick: {
                    let (src, cs, wfs) = (source.clone(), cols.clone(), workflows.clone());
                    move |_| {
                        let prompt = build_ai_prompt(&src, &cs, &wfs);
                        copy_to_clipboard(&prompt);
                        copied.set(true);
                    }
                },
                if copied() {
                    {t("orders.auto_copied_ai")}
                } else {
                    {t("orders.auto_copy_ai")}
                }
            }

            // Rule cards
            if rules.is_empty() && draft().is_none() {
                p { class: "text-xs text-[var(--text-muted)]", {t("orders.auto_empty")} }
            }
            div { class: "flex flex-col gap-2",
                for rule in rules.iter() {
                    {
                        let name_t = rule.ten.clone();
                        let name_dry = rule.ten.clone();
                        let name_run = rule.ten.clone();
                        let name_hist = rule.ten.clone();
                        let name_edit = rule.ten.clone();
                        let name_del = rule.ten.clone();
                        let enabled = rule.bat;
                        let paused = rule.tam_dung_loi;
                        let status = rule.status_line();
                        let raw_json = serde_json::to_string_pretty(&rule.quy_tac).unwrap_or_default();
                        let show_hist = history_of().as_deref() == Some(rule.ten.as_str());
                        rsx! {
                            div {
                                key: "{rule.ten}",
                                class: "flex flex-col gap-1.5 rounded-lg border border-[var(--border-c)] bg-[var(--bg)] p-2.5",
                                "data-role": "orders-auto-rule",
                                div { class: "flex items-start justify-between gap-2",
                                    span { class: "min-w-0 flex-1 break-words text-xs font-semibold", "{rule.ten}" }
                                    span { class: "shrink-0 text-[11px] text-[var(--text-muted)]", "{rule.chu_ky_phut}p" }
                                }
                                label { class: "flex cursor-pointer items-center gap-2 text-xs",
                                    input {
                                        r#type: "checkbox",
                                        checked: enabled,
                                        disabled: busy,
                                        onchange: move |e: Event<FormData>| {
                                            let on = e.value() == "true";
                                            on_op.call(AutoOp::Toggle {
                                                name: name_t.clone(),
                                                enabled: on,
                                            });
                                        },
                                    }
                                    span { {format!("{} {source}", t("orders.auto_enable_prefix"))} }
                                }
                                p { class: "break-words text-[11px] text-[var(--text-muted)]", "{status}" }
                                if paused {
                                    p { class: "text-[11px] font-medium text-[var(--danger)]", role: "alert", {t("orders.auto_paused")} }
                                }
                                div { class: "flex flex-wrap gap-1 pt-0.5",
                                    button {
                                        r#type: "button",
                                        class: "h-6 rounded border border-[var(--border-c)] px-2 text-[11px] hover:bg-[var(--hover-bg)] disabled:opacity-50",
                                        disabled: busy,
                                        onclick: move |_| on_op.call(AutoOp::DryRun { name: name_dry.clone() }),
                                        {t("orders.auto_dry_run")}
                                    }
                                    button {
                                        r#type: "button",
                                        class: "h-6 rounded border border-[var(--border-c)] px-2 text-[11px] hover:bg-[var(--hover-bg)] disabled:opacity-50",
                                        disabled: busy,
                                        onclick: move |_| on_op.call(AutoOp::Run { name: name_run.clone() }),
                                        {t("orders.auto_run_now")}
                                    }
                                    button {
                                        r#type: "button",
                                        class: "h-6 rounded border border-[var(--border-c)] px-2 text-[11px] hover:bg-[var(--hover-bg)]",
                                        onclick: move |_| {
                                            history_of.set(if show_hist { None } else { Some(name_hist.clone()) });
                                        },
                                        {t("orders.auto_history")}
                                    }
                                    button {
                                        r#type: "button",
                                        class: "h-6 rounded border border-[var(--border-c)] px-2 text-[11px] hover:bg-[var(--hover-bg)]",
                                        onclick: move |_| {
                                            draft.set(Some(JsonDraft {
                                                editing: Some(name_edit.clone()),
                                                text: raw_json.clone(),
                                                message: None,
                                            }));
                                        },
                                        {t("orders.auto_edit_json")}
                                    }
                                    button {
                                        r#type: "button",
                                        class: "h-6 rounded border border-[var(--border-c)] px-2 text-[11px] text-[var(--danger)] hover:bg-[var(--hover-bg)] disabled:opacity-50",
                                        disabled: busy,
                                        onclick: move |_| on_op.call(AutoOp::Delete { name: name_del.clone() }),
                                        {t("orders.auto_delete")}
                                    }
                                }
                                if show_hist {
                                    div {
                                        class: "mt-1 flex max-h-40 flex-col gap-1 overflow-y-auto rounded border border-[var(--border-c)] bg-[var(--surface)] p-1.5 text-[11px]",
                                        "data-role": "orders-auto-history",
                                        if rule.lich_su.is_empty() {
                                            span { class: "text-[var(--text-muted)]", {t("orders.auto_no_history")} }
                                        }
                                        for log in rule.lich_su.iter() {
                                            div { class: "flex gap-1.5",
                                                span { class: "shrink-0 font-mono text-[var(--text-muted)]", "{log.luc}" }
                                                span {
                                                    class: if log.ok { "break-words" } else { "break-words text-[var(--danger)]" },
                                                    "{log.tom_tat}"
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

            // Add / Edit JSON editor
            if let Some(d) = draft() {
                div {
                    class: "flex flex-col gap-2 rounded-lg border border-[var(--border-c)] bg-[var(--bg)] p-2.5",
                    "data-role": "orders-auto-editor",
                    div { class: "flex flex-wrap gap-1",
                        for (label, raw) in PRESETS {
                            button {
                                key: "{label}",
                                r#type: "button",
                                class: "rounded border border-[var(--border-c)] px-1.5 py-0.5 text-[11px] hover:bg-[var(--hover-bg)]",
                                onclick: move |_| {
                                    if let Some(cur) = draft.write().as_mut() {
                                        cur.text = (*raw).to_owned();
                                        cur.message = None;
                                    }
                                },
                                "{label}"
                            }
                        }
                    }
                    textarea {
                        class: "min-h-36 w-full rounded-md border border-[var(--border-c)] bg-[var(--surface)] p-2 font-mono text-[11px]",
                        placeholder: t("orders.auto_paste_hint"),
                        "aria-label": t("orders.auto_json"),
                        value: "{d.text}",
                        oninput: move |e: Event<FormData>| {
                            if let Some(cur) = draft.write().as_mut() {
                                cur.text = e.value();
                                cur.message = None;
                            }
                        },
                    }
                    if let Some((ok, msg)) = &d.message {
                        p {
                            class: if *ok { "text-xs text-[var(--accent)]" } else { "text-xs text-[var(--danger)]" },
                            role: "alert",
                            "{msg}"
                        }
                    }
                    div { class: "flex justify-end gap-2",
                        button {
                            r#type: "button",
                            class: "h-7 rounded-md border border-[var(--border-c)] px-2 text-xs hover:bg-[var(--hover-bg)]",
                            onclick: move |_| draft.set(None),
                            {t("orders.cancel")}
                        }
                        button {
                            r#type: "button",
                            class: "h-7 rounded-md border border-[var(--border-c)] px-2 text-xs hover:bg-[var(--hover-bg)]",
                            onclick: move |_| {
                                let Some(cur) = draft() else { return; };
                                match serde_json::from_str::<Value>(&cur.text) {
                                    Ok(v) if v.is_object() => {
                                        on_op.call(AutoOp::Validate { json: cur.text.clone() });
                                        if let Some(w) = draft.write().as_mut() {
                                            w.message = Some((true, t("orders.auto_json_ok").to_owned()));
                                        }
                                    }
                                    Ok(_) => {
                                        if let Some(w) = draft.write().as_mut() {
                                            w.message = Some((false, "JSON phải là một đối tượng {...}.".into()));
                                        }
                                    }
                                    Err(e) => {
                                        if let Some(w) = draft.write().as_mut() {
                                            w.message = Some((false, format!("JSON không hợp lệ: {e}")));
                                        }
                                    }
                                }
                            },
                            {t("orders.auto_check")}
                        }
                        button {
                            r#type: "button",
                            class: "h-7 rounded-md bg-[var(--accent)] px-2.5 text-xs font-medium text-[var(--accent-fg)] disabled:opacity-50",
                            disabled: busy,
                            onclick: move |_| {
                                let Some(cur) = draft() else { return; };
                                match serde_json::from_str::<Value>(&cur.text) {
                                    Ok(v) if v.is_object() => {
                                        if let Some(old) = cur.editing {
                                            on_op.call(AutoOp::Update { name: old, json: cur.text });
                                        } else {
                                            on_op.call(AutoOp::Add { json: cur.text });
                                        }
                                        draft.set(None);
                                    }
                                    _ => {
                                        if let Some(w) = draft.write().as_mut() {
                                            w.message = Some((false, "JSON không hợp lệ, chưa thể lưu.".into()));
                                        }
                                    }
                                }
                            },
                            {t("orders.save")}
                        }
                    }
                }
            }

            // Add button
            button {
                r#type: "button",
                class: "h-8 w-full rounded-lg border border-dashed border-[var(--border-c)] text-xs font-medium text-[var(--accent)] hover:bg-[var(--hover-bg)]",
                "data-role": "orders-auto-add",
                onclick: move |_| {
                    draft.set(Some(JsonDraft {
                        editing: None,
                        text: PRESETS[0].1.to_owned(),
                        message: None,
                    }));
                },
                {t("orders.auto_add")}
            }
        }
    }
}

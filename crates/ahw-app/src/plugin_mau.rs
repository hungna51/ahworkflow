//! Row colour rules panel (`ColorPanel`) next to `FiltersPanel` on the Orders tab
//! (spec `mau-dong-theo-che-do-xem`).

use crate::strings::t;
use ahw_core::plugin_bang::ColDef;
use ahw_core::plugin_mau::{
    MAX_RULES, PALETTE, Rule, condition_label, conditions_for, move_rule, move_to_top, needs_value,
    validate_draft,
};
use ahw_core::plugin_tab::FieldKind;
use dioxus::prelude::*;
use std::collections::BTreeMap;

/// Columns eligible for row colour rules (date, text, multiline, choice, multichoice, person).
pub fn rule_columns(cols: &[ColDef]) -> Vec<&ColDef> {
    cols.iter()
        .filter(|c| !conditions_for(&c.kind).is_empty())
        .collect()
}

/// Three menu items for a rule's `⋯` button; `Đưa lên đầu` is hidden on the first row (spec 1.4).
pub fn rule_menu_items(index: usize) -> Vec<(&'static str, &'static str)> {
    let mut out = vec![("edit", t("orders.colors_edit"))];
    if index > 0 {
        out.push(("top", t("orders.colors_move_top")));
    }
    out.push(("delete", t("orders.colors_delete")));
    out
}

/// Keyboard reordering for rules: Alt+ArrowUp / Alt+ArrowDown (spec 1.5).
pub fn reorder_key(rules: &[Rule], index: usize, key: &str) -> Option<Vec<Rule>> {
    match key {
        "ArrowUp" if index > 0 => Some(move_rule(rules, index, index - 1)),
        "ArrowDown" if index + 1 < rules.len() => Some(move_rule(rules, index, index + 1)),
        _ => None,
    }
}

#[derive(Debug, Clone)]
struct Draft {
    /// Index being edited, or `None` when adding a new rule.
    editing: Option<usize>,
    column: String,
    condition: String,
    value: String,
    color: String,
    error: Option<String>,
}

impl Draft {
    fn new(cols: &[ColDef]) -> Self {
        let first = rule_columns(cols).into_iter().next();
        let column = first.map_or_else(String::new, |c| c.name.clone());
        let condition = first
            .and_then(|c| conditions_for(&c.kind).first().copied())
            .unwrap_or_default()
            .to_owned();
        Self {
            editing: None,
            column,
            condition,
            value: String::new(),
            color: PALETTE[0].1.to_owned(),
            error: None,
        }
    }

    fn from_rule(index: usize, r: &Rule) -> Self {
        Self {
            editing: Some(index),
            column: r.column.clone(),
            condition: r.condition.clone(),
            value: r.value.clone(),
            color: r.color.clone(),
            error: None,
        }
    }
}

#[component]
pub fn ColorPanel(
    view_name: String,
    cols: Vec<ColDef>,
    rules: Vec<Rule>,
    seen: BTreeMap<String, Vec<String>>,
    disabled: bool,
    on_save: EventHandler<Vec<Rule>>,
    on_close: EventHandler<()>,
) -> Element {
    let mut draft: Signal<Option<Draft>> = use_signal(|| None);
    let mut undo_stack: Signal<Option<Vec<Rule>>> = use_signal(|| None);
    let mut menu_at: Signal<Option<usize>> = use_signal(|| None);
    let mut dragging: Signal<Option<usize>> = use_signal(|| None);
    let full = rules.len() >= MAX_RULES;

    let close_all = use_callback(move |()| {
        draft.set(None);
        menu_at.set(None);
        undo_stack.set(None);
        on_close.call(());
    });

    rsx! {
        div {
            class: "flex w-80 max-w-[92vw] shrink-0 flex-col gap-3 rounded-xl border border-[var(--border-c)] bg-[var(--surface)] p-3 shadow-lg",
            role: "region",
            "aria-label": t("orders.colors"),
            "data-role": "orders-colors-panel",
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    if draft().is_some() {
                        draft.set(None);
                    } else if menu_at().is_some() {
                        menu_at.set(None);
                    } else {
                        close_all.call(());
                    }
                }
            },
            // Header
            div { class: "flex items-center justify-between gap-2",
                div { class: "min-w-0",
                    h3 { class: "truncate text-sm font-semibold", {t("orders.colors")} }
                    p { class: "truncate text-xs text-[var(--text-muted)]", "{view_name}" }
                }
                button {
                    r#type: "button",
                    class: "flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text-main)]",
                    "aria-label": t("orders.close"),
                    onclick: move |_| close_all.call(()),
                    "×"
                }
            }

            // Undo banner (stays available until panel closes, spec 1.4)
            if let Some(prev) = undo_stack() {
                div {
                    class: "flex items-center justify-between gap-2 rounded-lg border border-[var(--border-c)] bg-[var(--bg)] px-2.5 py-1.5 text-xs",
                    "data-role": "orders-colors-undo",
                    span { {t("orders.colors_deleted")} }
                    button {
                        r#type: "button",
                        class: "font-medium text-[var(--accent)] hover:underline",
                        disabled,
                        onclick: move |_| {
                            on_save.call(prev.clone());
                            undo_stack.set(None);
                        },
                        {t("orders.colors_undo")}
                    }
                }
            }

            // Rules list
            if rules.is_empty() && draft().is_none() {
                p { class: "text-xs text-[var(--text-muted)]", {t("orders.colors_empty")} }
            }
            div { class: "flex flex-col gap-2",
                for (idx, rule) in rules.iter().enumerate() {
                    {
                        let r_move = rules.clone();
                        let r_del = rules.clone();
                        let r_top = rules.clone();
                        let r_key = rules.clone();
                        let r_edit = rule.clone();
                        let summary = rule.summary(&cols);
                        let swatch = rule.color.clone();
                        let is_missing = rule.missing;
                        let is_menu = menu_at() == Some(idx);
                        rsx! {
                            div {
                                key: "{idx}-{rule.column}-{rule.condition}-{rule.value}",
                                class: "relative flex flex-col gap-1.5 rounded-lg border border-[var(--border-c)] bg-[var(--bg)] p-2",
                                "data-role": "orders-color-rule",
                                draggable: !disabled,
                                tabindex: 0,
                                ondragstart: move |_| dragging.set(Some(idx)),
                                ondragover: move |e| e.prevent_default(),
                                ondrop: move |_| {
                                    if let Some(from) = dragging() && from != idx {
                                        let next = move_rule(&r_move, from, idx);
                                        on_save.call(next);
                                    }
                                    dragging.set(None);
                                },
                                onkeydown: move |e: KeyboardEvent| {
                                    if !e.modifiers().alt() {
                                        return;
                                    }
                                    let k = match e.key() {
                                        Key::ArrowUp => "ArrowUp",
                                        Key::ArrowDown => "ArrowDown",
                                        _ => return,
                                    };
                                    if let Some(next) = reorder_key(&r_key, idx, k) {
                                        e.prevent_default();
                                        on_save.call(next);
                                    }
                                },
                                div { class: "flex items-start justify-between gap-2",
                                    span { class: "min-w-0 flex-1 break-words text-xs font-medium", "{summary}" }
                                    button {
                                        r#type: "button",
                                        class: "flex h-6 w-6 shrink-0 items-center justify-center rounded hover:bg-[var(--hover-bg)]",
                                        "aria-label": t("orders.colors_menu"),
                                        "data-role": "orders-color-menu-btn",
                                        disabled,
                                        onclick: move |_| {
                                            menu_at.set(if is_menu { None } else { Some(idx) });
                                        },
                                        "⋯"
                                    }
                                }
                                if is_missing {
                                    span { class: "text-[11px] text-[var(--danger)]", {t("orders.colors_missing_col")} }
                                }
                                div { class: "flex items-center gap-2",
                                    span {
                                        class: "inline-flex items-center rounded border border-[var(--border-c)] px-2 py-0.5 text-xs font-medium text-[#111827]",
                                        style: "background-color:{swatch};",
                                        {t("orders.colors_sample")}
                                    }
                                    span { class: "font-mono text-[11px] text-[var(--text-muted)]", "{swatch}" }
                                }
                                if is_menu {
                                    div {
                                        class: "absolute right-2 top-8 z-20 flex min-w-36 flex-col rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-1 shadow-lg",
                                        role: "menu",
                                        "data-role": "orders-color-menu",
                                        for (act, label) in rule_menu_items(idx) {
                                            {
                                                let r_edit = r_edit.clone();
                                                let r_top = r_top.clone();
                                                let r_del = r_del.clone();
                                                rsx! {
                                                    button {
                                                        key: "{act}",
                                                        r#type: "button",
                                                        role: "menuitem",
                                                        class: "rounded px-2.5 py-1.5 text-left text-xs hover:bg-[var(--hover-bg)]",
                                                        onclick: move |_| {
                                                            menu_at.set(None);
                                                            match act {
                                                                "edit" => draft.set(Some(Draft::from_rule(idx, &r_edit))),
                                                                "top" => on_save.call(move_to_top(&r_top, idx)),
                                                                _ => {
                                                                    undo_stack.set(Some(r_del.clone()));
                                                                    let mut next = r_del.clone();
                                                                    next.remove(idx);
                                                                    on_save.call(next);
                                                                }
                                                            }
                                                        },
                                                        "{label}"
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
            }

            // Add / Edit form inside panel
            if let Some(d) = draft() {
                {
                    let eligible = rule_columns(&cols);
                    let cur_col = cols.iter().find(|c| c.name == d.column);
                    let conds = cur_col.map_or(&[][..], |c| conditions_for(&c.kind));
                    let show_val = needs_value(&d.condition);
                    let choice_opts: Vec<String> = cur_col
                        .filter(|c| matches!(c.kind, FieldKind::Choice | FieldKind::MultiChoice))
                        .map(|c| c.choices.iter().map(|p| p.label.clone()).collect())
                        .unwrap_or_default();
                    let suggestions = seen.get(&d.column).cloned().unwrap_or_default();
                    let cols_save = cols.clone();
                    let rules_save = rules.clone();
                    rsx! {
                        div {
                            class: "flex flex-col gap-2 rounded-lg border border-[var(--border-c)] bg-[var(--bg)] p-2.5",
                            "data-role": "orders-color-editor",
                            label { class: "flex flex-col gap-1 text-xs",
                                span { class: "text-[var(--text-muted)]", {t("orders.colors_col")} }
                                select {
                                    class: "h-8 rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-2 text-xs",
                                    value: "{d.column}",
                                    onchange: {
                                        let cols_c = cols.clone();
                                        move |e: Event<FormData>| {
                                            let name = e.value();
                                            let first_cond = cols_c
                                                .iter()
                                                .find(|c| c.name == name)
                                                .and_then(|c| conditions_for(&c.kind).first().copied())
                                                .unwrap_or_default()
                                                .to_owned();
                                            if let Some(cur) = draft.write().as_mut() {
                                                cur.column = name;
                                                cur.condition = first_cond;
                                                cur.error = None;
                                            }
                                        }
                                    },
                                    for c in eligible {
                                        option { key: "{c.name}", value: "{c.name}", "{c.label}" }
                                    }
                                }
                            }
                            label { class: "flex flex-col gap-1 text-xs",
                                span { class: "text-[var(--text-muted)]", {t("orders.colors_cond")} }
                                select {
                                    class: "h-8 rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-2 text-xs",
                                    value: "{d.condition}",
                                    onchange: move |e: Event<FormData>| {
                                        if let Some(cur) = draft.write().as_mut() {
                                            cur.condition = e.value();
                                            cur.error = None;
                                        }
                                    },
                                    for cond in conds {
                                        option { key: "{cond}", value: "{cond}", "{condition_label(cond)}" }
                                    }
                                }
                            }
                            if show_val {
                                label { class: "flex flex-col gap-1 text-xs",
                                    span { class: "text-[var(--text-muted)]", {t("orders.colors_val")} }
                                    if !choice_opts.is_empty() {
                                        select {
                                            class: "h-8 rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-2 text-xs",
                                            value: "{d.value}",
                                            onchange: move |e: Event<FormData>| {
                                                if let Some(cur) = draft.write().as_mut() {
                                                    cur.value = e.value();
                                                    cur.error = None;
                                                }
                                            },
                                            option { value: "", "-- Chọn --" }
                                            if !d.value.is_empty() && !choice_opts.iter().any(|c| c == &d.value) {
                                                option { value: "{d.value}", "{d.value}" }
                                            }
                                            for opt in choice_opts.iter() {
                                                option { key: "{opt}", value: "{opt}", "{opt}" }
                                            }
                                        }
                                    } else {
                                        input {
                                            r#type: "text",
                                            class: "h-8 rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-2 text-xs",
                                            value: "{d.value}",
                                            oninput: move |e: Event<FormData>| {
                                                if let Some(cur) = draft.write().as_mut() {
                                                    cur.value = e.value();
                                                    cur.error = None;
                                                }
                                            },
                                        }
                                        if !suggestions.is_empty() {
                                            div { class: "flex flex-wrap gap-1 pt-1",
                                                for s in suggestions.iter().take(6) {
                                                    {
                                                        let sv = s.clone();
                                                        rsx! {
                                                            button {
                                                                key: "{sv}",
                                                                r#type: "button",
                                                                class: "rounded border border-[var(--border-c)] px-1.5 py-0.5 text-[11px] hover:bg-[var(--hover-bg)]",
                                                                onclick: move |_| {
                                                                    if let Some(cur) = draft.write().as_mut() {
                                                                        cur.value = sv.clone();
                                                                        cur.error = None;
                                                                    }
                                                                },
                                                                "{s}"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "flex flex-col gap-1 text-xs",
                                span { class: "text-[var(--text-muted)]", {t("orders.colors_pick")} }
                                div { class: "flex flex-wrap gap-1.5",
                                    for (name, hex) in PALETTE {
                                        button {
                                            key: "{hex}",
                                            r#type: "button",
                                            title: "{name}",
                                            "aria-label": "{name}",
                                            class: if d.color.eq_ignore_ascii_case(hex) {
                                                "h-6 w-6 rounded-full border-2 border-[var(--accent)]"
                                            } else {
                                                "h-6 w-6 rounded-full border border-[var(--border-c)]"
                                            },
                                            style: "background-color:{hex};",
                                            onclick: move |_| {
                                                if let Some(cur) = draft.write().as_mut() {
                                                    cur.color = (*hex).to_owned();
                                                    cur.error = None;
                                                }
                                            },
                                        }
                                    }
                                }
                                input {
                                    r#type: "text",
                                    class: "mt-1 h-8 rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-2 font-mono text-xs",
                                    placeholder: "#F4B6B6",
                                    "aria-label": t("orders.colors_hex"),
                                    value: "{d.color}",
                                    oninput: move |e: Event<FormData>| {
                                        if let Some(cur) = draft.write().as_mut() {
                                            cur.color = e.value();
                                            cur.error = None;
                                        }
                                    },
                                }
                            }
                            if let Some(err) = &d.error {
                                p { class: "text-xs text-[var(--danger)]", role: "alert", "{err}" }
                            }
                            div { class: "flex justify-end gap-2 pt-1",
                                button {
                                    r#type: "button",
                                    class: "h-7 rounded-md border border-[var(--border-c)] px-2.5 text-xs hover:bg-[var(--hover-bg)]",
                                    onclick: move |_| draft.set(None),
                                    {t("orders.cancel")}
                                }
                                button {
                                    r#type: "button",
                                    class: "h-7 rounded-md bg-[var(--accent)] px-2.5 text-xs font-medium text-[var(--accent-fg)] disabled:opacity-50",
                                    disabled,
                                    onclick: move |_| {
                                        let Some(cur) = draft() else { return; };
                                        match validate_draft(&cur.column, &cur.condition, &cur.value, &cur.color, &cols_save) {
                                            Ok(rule) => {
                                                let mut next = rules_save.clone();
                                                if let Some(i) = cur.editing {
                                                    if i < next.len() {
                                                        next[i] = rule;
                                                    }
                                                } else if next.len() < MAX_RULES {
                                                    next.push(rule);
                                                }
                                                on_save.call(next);
                                                draft.set(None);
                                            }
                                            Err(msg) => {
                                                if let Some(w) = draft.write().as_mut() {
                                                    w.error = Some(msg);
                                                }
                                            }
                                        }
                                    },
                                    {t("orders.save")}
                                }
                            }
                        }
                    }
                }
            }

            // Add button (disabled at 10 rules, spec 2.5)
            button {
                r#type: "button",
                class: "h-8 w-full rounded-lg border border-dashed border-[var(--border-c)] text-xs font-medium text-[var(--accent)] hover:bg-[var(--hover-bg)] disabled:cursor-not-allowed disabled:text-[var(--text-muted)] disabled:opacity-60",
                "data-role": "orders-colors-add",
                disabled: disabled || full,
                onclick: {
                    let cs = cols.clone();
                    move |_| draft.set(Some(Draft::new(&cs)))
                },
                if full {
                    {t("orders.colors_full")}
                } else {
                    {t("orders.colors_add")}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_items_and_keyboard_reorder() {
        let first = rule_menu_items(0);
        assert_eq!(first.len(), 2);
        assert!(!first.iter().any(|(k, _)| *k == "top"));

        let second = rule_menu_items(1);
        assert_eq!(
            second.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
            ["edit", "top", "delete"]
        );

        let r = |c: &str| Rule {
            column: c.into(),
            condition: "truoc_hom_nay".into(),
            value: String::new(),
            color: "#111111".into(),
            missing: false,
        };
        let rules = vec![r("A"), r("B")];
        assert!(reorder_key(&rules, 0, "ArrowUp").is_none());
        let moved = reorder_key(&rules, 1, "ArrowUp").unwrap();
        assert_eq!(moved[0].column, "B");
        assert_eq!(moved[1].column, "A");
    }
}

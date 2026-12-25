//! G14 v2 A3 (items 2, 6, 8, 9): the Orders tab as data. The plugin answers `bang_don` to a query; this
//! draws the source tabs, the toolbar (view selector, Group, Sort, Filters) and the table, and turns every
//! click into the next query: it runs at once, on SharePoint, from the first page (G14 item 1.5).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ahw_core::plugin_bang::{ColDef, Edited, Orders, Query, ViewOp, row_keys};
use ahw_core::plugin_tab::{FieldKind, More};
use ahw_core::plugin_tim::{Extra, Search, run_stdin_with};
use dioxus::prelude::*;

use crate::listbox::{Listbox, Opt, Point, PopList};
use crate::plugin_bang_filters::FiltersPanel;
use crate::plugin_chon::{EditDialog, Pick};
use crate::plugin_orders::{ICON_BTN, SourceTabs, icon};
use crate::plugin_search::{SearchBox, use_debounced};
use crate::plugin_tab::{Run, SideRun, Target};
use crate::plugin_table::RichTable;
use crate::plugin_tags::TagRow;
use crate::strings::t;

const NONE: &str = "\u{1}none";
const ADD: &str = "\u{1}add";
const RENAME: &str = "rename";
const DELETE: &str = "delete";
const SET_DEFAULT: &str = "set_default";
const CLEAR_DEFAULT: &str = "clear_default";
const OVERWRITE: &str = "overwrite";
const SAVE_NEW: &str = "save_new";

const ICON_GROUP: &str = "M3 6h18M3 12h12M3 18h6";
const ICON_SORT: &str = "M8 4v16M4 16l4 4 4-4M16 20V4M12 8l4-4 4 4";
const ICON_FILTER: &str = "M3 5h18l-7 8v6l-4 2v-8z";
const ICON_PALETTE: &str = "M12 3a9 9 0 0 0 0 18h1.5a2.5 2.5 0 0 0 0-5H12a1 1 0 0 1-1-1 1 1 0 0 1 1-1h2a7 7 0 0 0 0-11zM7.5 11.5h.01M9.5 7.5h.01M14.5 7.5h.01M16.5 11.5h.01";
const ICON_BOLT: &str = "M13 2 3 14h8l-1 8 10-12h-8z";
const ICON_OFF: &str = "M18 6 6 18M6 6l12 12";
const ICON_EDIT: &str = "M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z";

/// The line icon of a column kind (G14 item 6: text, person, choice, date, number).
pub fn kind_icon(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Text => "M4 7V5h16v2M12 5v14M9 19h6",
        FieldKind::Multiline => "M3 6h18M3 12h18M3 18h12",
        FieldKind::Number => "M4 9h16M4 15h16M10 3 8 21M16 3l-2 18",
        FieldKind::Date | FieldKind::DateTime => {
            "M8 2v4M16 2v4M3 10h18M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z"
        }
        FieldKind::Choice => {
            "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z"
        }
        FieldKind::MultiChoice => {
            "M9 11l3 3 8-8M20 12v7a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h9"
        }
        FieldKind::Person => "M20 21a8 8 0 0 0-16 0M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z",
        FieldKind::Link => {
            "M10 13a5 5 0 0 0 7 0l3-3a5 5 0 0 0-7-7l-1 1M14 11a5 5 0 0 0-7 0l-3 3a5 5 0 0 0 7 7l1-1"
        }
        FieldKind::Files => "M21 12l-9 9a6 6 0 0 1-9-9l9-9a4 4 0 0 1 6 6l-9 9a2 2 0 0 1-3-3l8-8",
    }
}

/// The columns a menu offers: every one but the long text and the files, which cannot group or sort.
pub fn menu_cols(o: &Orders) -> impl Iterator<Item = &ColDef> {
    (o.cols.iter()).filter(|c| !matches!(c.kind, FieldKind::Multiline | FieldKind::Files))
}

fn col_opt(c: &ColDef, hint: String) -> Opt {
    Opt {
        value: c.name.clone(),
        label: c.label.clone(),
        icon: kind_icon(c.kind),
        hint,
        ..Opt::default()
    }
}

fn none_opt(label: &str) -> Opt {
    Opt {
        value: NONE.into(),
        label: label.into(),
        icon: ICON_OFF,
        ..Opt::default()
    }
}

/// The rows of the Group menu: "Bỏ nhóm", then the columns, each marked "cấp 1" or "cấp 2" when in use.
pub fn group_options(o: &Orders) -> Vec<Opt> {
    let mut v = vec![none_opt(t("orders.no_group"))];
    v.extend(menu_cols(o).map(|c| {
        let hint = (o.applied.level(&c.name))
            .map_or(String::new(), |l| format!("{} {l}", t("orders.level")));
        col_opt(c, hint)
    }));
    v
}

pub fn group_heading(q: &Query) -> &'static str {
    match q.group.len() {
        0 => t("orders.group_h1"),
        1 => t("orders.group_h2"),
        _ => t("orders.group_h3"),
    }
}

fn dir(desc: bool) -> &'static str {
    if desc { "Z→A" } else { "A→Z" }
}

/// The rows of the Sort menu: "Bỏ sắp xếp", then the columns; the one in use says A→Z or Z→A.
pub fn sort_options(o: &Orders) -> Vec<Opt> {
    let mut v = vec![none_opt(t("orders.no_sort"))];
    // SharePoint cannot sort a column that holds several values (contract).
    v.extend(menu_cols(o).filter(|c| !c.multi).map(|c| {
        let hint = match &o.applied.sort {
            Some(s) if s.col == c.name => dir(s.desc).to_owned(),
            _ => String::new(),
        };
        col_opt(c, hint)
    }));
    v
}

/// The name of the Group button: it says what groups (G14 item 6.1).
pub fn group_title(o: &Orders) -> String {
    if o.applied.group.is_empty() {
        return t("orders.group").to_owned();
    }
    let names: Vec<&str> = o.applied.group.iter().map(|c| o.label(c)).collect();
    format!("{}: {}", t("orders.group"), names.join(" › "))
}

pub fn sort_title(o: &Orders) -> String {
    match &o.applied.sort {
        Some(s) => format!(
            "{}: {} ({})",
            t("orders.sort"),
            o.label(&s.col),
            dir(s.desc)
        ),
        None => t("orders.sort").to_owned(),
    }
}

pub fn filters_title(o: &Orders) -> String {
    match o.applied.filters_on() {
        0 => t("orders.filters").to_owned(),
        n => format!("{} ({n})", t("orders.filters")),
    }
}

/// Three lines for the Add dialog: what the view will keep (G14 item 8).
pub fn summary(o: &Orders, q: &Query) -> [String; 3] {
    let none = t("orders.sum_none");
    let list = |names: Vec<&str>, sep: &str| {
        if names.is_empty() {
            none.to_owned()
        } else {
            names.join(sep)
        }
    };
    let group = list(q.group.iter().map(|c| o.label(c)).collect(), " › ");
    let sort = q.sort.as_ref().map_or(none.to_owned(), |s| {
        format!("{} ({})", o.label(&s.col), dir(s.desc))
    });
    let filter = list(q.filter.keys().map(|c| o.label(c)).collect(), ", ");
    [
        format!("{}: {group}", t("orders.sum_group")),
        format!("{}: {sort}", t("orders.sum_sort")),
        format!("{}: {filter}", t("orders.sum_filter")),
    ]
}

/// How many rows of the table are orders (the group rows are not).
pub fn data_rows(o: &Orders, more: &More) -> usize {
    (0..o.rows.len())
        .filter(|r| more.group.get(*r).is_none_or(Option::is_none))
        .count()
}

/// The rows of the view selector: ALL, the saved views, then "+ Thêm chế độ xem" under a rule.
pub fn view_options(o: &Orders) -> Vec<Opt> {
    let mut v: Vec<Opt> = (o.views.iter())
        .map(|w| {
            let mut parts = Vec::new();
            if w.default {
                parts.push(t("orders.view_default"));
            }
            if w.name == o.view {
                parts.push("✓");
            }
            Opt {
                hint: parts.join(" · "),
                value: w.name.clone(),
                label: w.name.clone(),
                ..Opt::default()
            }
        })
        .collect();
    if v.is_empty() {
        // An older plugin that lists none: the running view is the only one.
        v.push(Opt {
            value: o.view.clone(),
            label: o.view.clone(),
            hint: "✓".into(),
            ..Opt::default()
        });
    }
    v.push(Opt {
        value: ADD.into(),
        label: t("orders.view_add").into(),
        accent: true,
        divider: true,
        ..Opt::default()
    });
    v
}

/// A saved view can be renamed, deleted or overwritten; ALL cannot.
#[cfg(test)]
fn saved(o: &Orders, name: &str) -> bool {
    o.views.iter().any(|w| w.name == name && !w.built_in)
}

/// Context menu items for a view row in the selector (spec `che-do-xem-mac-dinh` 2.1, 2.4, 4.1-4.3).
pub fn view_menu_options(o: &Orders, name: &str) -> Vec<Opt> {
    if name == ADD {
        return Vec::new();
    }
    let Some(w) = o.views.iter().find(|v| v.name == name) else {
        return Vec::new();
    };
    let mut opts = Vec::new();
    if !w.default {
        opts.push(Opt {
            value: SET_DEFAULT.into(),
            label: t("orders.view_set_default").into(),
            ..Opt::default()
        });
    } else if !w.built_in {
        opts.push(Opt {
            value: CLEAR_DEFAULT.into(),
            label: t("orders.view_clear_default").into(),
            ..Opt::default()
        });
    }
    if o.view == name && o.applied != w.query {
        if w.built_in {
            opts.push(Opt {
                value: SAVE_NEW.into(),
                label: t("orders.view_save_new").into(),
                ..Opt::default()
            });
        } else {
            opts.push(Opt {
                value: OVERWRITE.into(),
                label: t("orders.view_overwrite").into(),
                ..Opt::default()
            });
        }
    }
    if !w.built_in {
        opts.push(Opt {
            value: RENAME.into(),
            label: t("orders.view_rename").into(),
            ..Opt::default()
        });
        opts.push(Opt {
            value: DELETE.into(),
            label: t("orders.view_delete").into(),
            ..Opt::default()
        });
    }
    opts
}

/// `ICON_BTN` of a button that is on. Whole, not added to it: the grey classes come later in app.css and would win.
const ICON_BTN_ON: &str = "flex h-8 w-8 items-center justify-center rounded-lg border border-[var(--accent-c)] bg-[var(--hover-bg)] text-[var(--accent-c)]";

#[component]
fn ToolButton(
    title: String,
    path: &'static str,
    on: bool,
    data_role: &'static str,
    popup: bool,
    expanded: bool,
    disabled: bool,
    trigger: Signal<Option<Rc<MountedData>>>,
    on_click: EventHandler<()>,
) -> Element {
    let mut trigger = trigger;
    rsx! {
        button {
            r#type: "button",
            class: if on { ICON_BTN_ON } else { ICON_BTN },
            title: title.clone(),
            "aria-label": title,
            "aria-haspopup": popup.then_some("listbox"),
            "aria-expanded": expanded.to_string(),
            "aria-pressed": (!popup).then(|| on.to_string()),
            "data-on": on.to_string(),
            "data-role": data_role,
            disabled,
            onmounted: move |e| trigger.set(Some(e.data())),
            onclick: move |_| on_click.call(()),
            {icon(path)}
        }
    }
}

#[derive(Clone, PartialEq)]
enum Dialog {
    Add,
    Rename(String),
}

/// A box with a name: the Add dialog (with what the view keeps) and the Rename dialog. Enter saves, Esc cancels.
#[component]
fn NameDialog(
    title: String,
    initial: String,
    lines: Vec<String>,
    on_save: EventHandler<String>,
    on_cancel: EventHandler<()>,
) -> Element {
    let mut name = use_signal(|| initial.clone());
    let ok = !name().trim().is_empty();
    rsx! {
        div {
            class: "fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4",
            onclick: move |_| on_cancel.call(()),
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    on_cancel.call(());
                }
            },
            form {
                class: "flex w-full max-w-sm flex-col gap-3 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-4 shadow-lg",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": title.clone(),
                "data-role": "orders-view-dialog",
                onclick: move |e| e.stop_propagation(),
                onsubmit: move |e| {
                    e.prevent_default();
                    if ok {
                        on_save.call(name().trim().to_owned());
                    }
                },
                h3 { class: "text-base font-semibold", {title.clone()} }
                label { class: "-mb-1.5 text-xs text-[var(--text-muted)]", r#for: "orders-view-name", {t("orders.view_name")} }
                input {
                    r#type: "text",
                    id: "orders-view-name",
                    class: "h-9 rounded-lg border border-[var(--border-c)] bg-[var(--bg)] px-2 text-sm outline-none focus:border-[var(--accent-c)]",
                    placeholder: t("orders.view_new"),
                    maxlength: "80",
                    value: name(),
                    "data-role": "orders-view-name",
                    onmounted: move |e| async move {
                        let _ = e.set_focus(true).await;
                    },
                    oninput: move |e| name.set(e.value()),
                }
                if !lines.is_empty() {
                    div { class: "flex flex-col gap-1 rounded-lg bg-[var(--bg)] p-3 text-sm",
                        p { class: "text-[var(--text-muted)]", {t("orders.view_keeps")} }
                        ul { class: "flex flex-col gap-0.5", "data-role": "orders-view-summary",
                            for l in lines.iter() {
                                li { "{l}" }
                            }
                        }
                    }
                }
                div { class: "flex justify-end gap-2",
                    button {
                        r#type: "button",
                        class: "h-8 rounded-lg border border-[var(--border-c)] px-3 text-sm hover:bg-[var(--hover-bg)]",
                        "data-role": "orders-view-cancel",
                        onclick: move |_| on_cancel.call(()),
                        {t("orders.cancel")}
                    }
                    button {
                        r#type: "submit",
                        class: "h-8 rounded-lg bg-[var(--accent-c)] px-3 text-sm font-semibold text-[var(--accent-fg)] disabled:opacity-50",
                        disabled: !ok,
                        "data-role": "orders-view-save",
                        {t("orders.save")}
                    }
                }
            }
        }
    }
}

/// The tags the table was run with, when they were for the source on screen.
pub fn tags_now(last: &(String, Vec<String>), source: &str) -> Vec<String> {
    if last.0 == source {
        last.1.clone()
    } else {
        vec![]
    }
}

/// The Orders tab: source tabs, toolbar, table and the Filters panel.
#[component]
pub fn OrdersScreen(
    orders: Orders,
    more: More,
    run: EventHandler<Run>,
    disabled: bool,
    /// Goes up with every answer of the plugin, so the folded groups start again with the new rows.
    #[props(default)]
    rev: u32,
    /// Where the search hints and the tags come from; without it the box and the row stay quiet.
    side: Option<SideRun>,
    /// Goes up when orders were changed (a save), so the tag counts are asked again.
    #[props(default)]
    recount: u32,
    /// A page is loading under the rows.
    #[props(default)]
    loading: bool,
    /// "Sửa N đơn" runs; what the plugin said about the last one, and why a run failed.
    #[props(default)]
    editing: bool,
    #[props(default)] edited: Option<Edited>,
    #[props(default)] notice: Option<String>,
    /// A page failed: no more pages by themselves; "Thử lại" asks again.
    #[props(default)]
    page_failed: bool,
    /// When the list was read, while it is the copy of this computer (`docs/specs/mo-don-nhanh.md` A7).
    #[props(default)]
    copy: Option<u64>,
    /// The list is being read, at first or again: the reload button turns.
    #[props(default)]
    renewing: bool,
) -> Element {
    // On a copy that is being renewed only opening an order works.
    let disabled = disabled || copy.is_some() && renewing;
    let turning = disabled || loading || renewing;
    let mut filters_open = use_signal(|| false);
    let mut colors_open = use_signal(|| false);
    let mut auto_open = use_signal(|| false);
    let seen_rules = try_use_context::<crate::plugin_auto::SeenRules>();
    let mut auto_rules: Signal<Vec<ahw_core::plugin_auto::AutoRule>> = use_signal(|| {
        let seen = seen_rules.and_then(|s| s.0.peek().clone());
        seen.filter(|(source, _)| *source == orders.source)
            .map(|(_, rules)| rules)
            .unwrap_or_default()
    });
    let mut auto_notice: Signal<Option<String>> = use_signal(|| None);
    let mut auto_busy = use_signal(|| false);
    let auto_side = side.clone();
    let auto_source = orders.source.clone();
    let auto_run = use_callback(move |op: ahw_core::plugin_auto::AutoOp| {
        let Some(s) = auto_side.clone() else {
            return;
        };
        let src = auto_source.clone();
        auto_busy.set(true);
        spawn(async move {
            let timeout = match op {
                ahw_core::plugin_auto::AutoOp::Run { .. } => ahw_core::plugin_auto::RUN_TIMEOUT,
                _ => ahw_core::plugin_tab::TIMEOUT,
            };
            match s.call_within("auto", op.stdin(&src), timeout).await {
                Ok(ahw_core::plugin_tim::Side::Auto(reply)) => {
                    if let Some(mut seen) = seen_rules {
                        seen.0.set(Some((src.clone(), reply.rules.clone())));
                    }
                    auto_rules.set(reply.rules);
                    let mut parts = Vec::new();
                    if !reply.message.is_empty() {
                        parts.push(reply.message);
                    }
                    parts.extend(reply.notes);
                    parts.extend(reply.notifications);
                    auto_notice.set((!parts.is_empty()).then(|| parts.join(" · ")));
                }
                Ok(_) => {}
                Err(e) => auto_notice.set(Some(e)),
            }
            auto_busy.set(false);
        });
    });
    // Load Auto rules when the source comes on screen (the button is lit while one is on) and when the panel opens.
    {
        let src = orders.source.clone();
        let opened = auto_open();
        let has_side = side.is_some();
        use_effect(use_reactive!(|src, opened| {
            let _ = (src, opened);
            if has_side {
                auto_run.call(ahw_core::plugin_auto::AutoOp::List);
            }
        }));
    }
    // The rules run from the app's start (`plugin_auto::run_in_background`); the open panel only reads
    // their history again.
    {
        let has_side = side.is_some();
        use_hook(move || {
            if !has_side {
                return;
            }
            spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                    if auto_open() && !auto_busy() {
                        auto_run.call(ahw_core::plugin_auto::AutoOp::List);
                    }
                }
            });
        });
    }
    // Periodic channel notification poller: enabled by default for all sources in Orders tab.
    {
        let notify_side = side.clone();
        let bell_handle = try_use_context::<crate::bell::BellHandle>();
        use_hook(move || {
            let Some(s) = notify_side.clone() else {
                return;
            };
            spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                loop {
                    if let Ok(ahw_core::plugin_tim::Side::Notify(items)) =
                        s.call("thong-bao", serde_json::json!({})).await
                        && let Some(mut bh) = bell_handle
                    {
                        let now_ms = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
                        for item in items {
                            let order = (!item.order_id.is_empty()).then_some((
                                item.source,
                                item.order_id,
                                item.order_code,
                            ));
                            let mut row = crate::bell::Row::plugin_notify(
                                "teams",
                                item.message,
                                order,
                                now_ms,
                            );
                            row.tagged = item.tagged;
                            bh.0.write().push(row);
                        }
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(45)).await;
                }
            });
        });
    }
    let mut zooms = use_signal(crate::plugin_table::load_zooms);
    let zoom_now = zooms
        .read()
        .get(&orders.source)
        .copied()
        .unwrap_or(crate::plugin_table::ZOOM_DEFAULT);
    let set_zoom = {
        let src = orders.source.clone();
        EventHandler::new(move |next: u16| {
            let clamped = crate::plugin_table::clamp_zoom(next);
            let mut map = zooms.write();
            if clamped == crate::plugin_table::ZOOM_DEFAULT {
                map.remove(&src);
            } else {
                map.insert(src.clone(), clamped);
            }
            crate::plugin_table::save_zooms(&map);
        })
    };
    // The orders chosen (G14 item 14): they stay through a new page, a sort or a group, and go when a filter hides them.
    let pick = Pick {
        ids: use_signal(BTreeSet::new),
        anchor: use_signal(|| None),
    };
    let mut menu: Signal<Option<Point>> = use_signal(|| None);
    let mut menu_open = use_signal(|| false);
    let menu_btn: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let mut edit_open = use_signal(|| false);
    // The orders of the box are fixed when it opens; what the plugin answered shows in it until it closes.
    let mut edit_ids: Signal<Vec<String>> = use_signal(Vec::new);
    let mut shown_edit: Signal<Option<Edited>> = use_signal(|| None);
    {
        let ids = more.row_ids.clone();
        let n = orders.rows.len();
        use_effect(use_reactive!(|ids, n| {
            let _ = n;
            let mut p = pick;
            let have: std::collections::HashSet<&String> = ids.iter().collect();
            if !p.ids.peek().iter().all(|i| have.contains(i)) {
                p.ids.write().retain(|i| have.contains(i));
            }
        }));
    }
    let mut group_open = use_signal(|| false);
    let mut sort_open = use_signal(|| false);
    let g_btn: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let s_btn: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let f_btn: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let c_btn: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let a_btn: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let view_btn: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let mut dialog: Signal<Option<Dialog>> = use_signal(|| None);
    let mut ctx: Signal<Option<(String, Option<Point>)>> = use_signal(|| None);
    let mut ctx_open = use_signal(|| false);
    // The values seen in this source so far: the options of Filters must not shrink to the rows a filter left.
    let mut seen: Signal<(String, BTreeMap<String, Vec<String>>)> = use_signal(Default::default);
    {
        let (o, m) = (orders.clone(), more.clone());
        use_effect(use_reactive!(|rev| {
            let _ = rev;
            let fresh = crate::plugin_bang_filters::collect_seen(&o, &m);
            let mut s = seen.write();
            if s.0 != o.source {
                *s = (o.source.clone(), BTreeMap::new());
            }
            for (col, vals) in fresh {
                let all = s.1.entry(col).or_default();
                for v in vals {
                    if !all.contains(&v) {
                        all.push(v);
                    }
                }
            }
        }));
    }

    // Opening Filters asks the plugin for the values of each column over the whole list, one at a time.
    {
        let pend = crate::plugin_bang_filters::pending_values(&orders);
        use_effect(use_reactive!(|disabled, pend| {
            if filters_open()
                && !disabled
                && let Some(col) = pend
            {
                run.call(Run {
                    section: None,
                    target: Target::Values(col),
                    values: vec![],
                });
            }
        }));
    }

    let o = orders.clone();
    // A query with the view as it is: the plugin runs it from the first page.
    // What was typed in the search box, kept back 150 ms; every run carries it.
    let search: Signal<Search> = use_signal(Default::default);
    let settled = use_debounced(move || search.read().clone());
    let mut sent: Signal<Search> = use_signal(Default::default);
    // The tags of the last run and the source they were for: a refresh (a save, a write) keeps them.
    let mut cur_tag: Signal<(String, Vec<String>)> = use_signal(Default::default);
    let go = use_callback({
        let o = o.clone();
        move |(view, over, tag): (Option<String>, Option<Query>, Vec<String>)| {
            // A run while the plugin works is dropped by the panel; `sent` must not say it went out.
            if disabled {
                return;
            }
            let view = view.unwrap_or_else(|| o.view.clone());
            cur_tag.set((o.source.clone(), tag.clone()));
            let extra = Extra {
                tag,
                search: settled.peek().clone(),
            };
            sent.set(extra.search.clone());
            run.call(Run {
                section: None,
                target: Target::Query(run_stdin_with(&o.source, &view, over.as_ref(), &extra)),
                values: vec![],
            });
        }
    });
    // An order saved in its own window (G16 item 16.4): the table asks again, keeping its view and filters.
    let mut refreshed = use_signal(|| 0u32);
    let mut is_busy = use_signal(|| disabled || loading || editing);
    let cur_busy = disabled || loading || editing;
    if *is_busy.peek() != cur_busy {
        is_busy.set(cur_busy);
    }
    let mut shown_source = use_signal(|| orders.source.clone());
    if *shown_source.peek() != orders.source {
        shown_source.set(orders.source.clone());
    }
    let has_side = side.is_some();
    use_hook(|| {
        let mut rx = crate::order_window::subscribe();
        spawn(async move {
            // Only a save/reload in this source refreshes this table; a lag may have missed one, so it refreshes too.
            loop {
                match rx.recv().await {
                    Ok(saved) if !saved.is_of(&shown_source.peek()) => {}
                    news @ (Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_))) => {
                        if !*is_busy.peek() {
                            *refreshed.write() += 1;
                        }
                        // Without an order: the rules may have changed. A run of the user keeps
                        // its notice and its lock.
                        let rules = news.is_ok_and(|n| n.id.is_empty());
                        if has_side && rules && !*auto_busy.peek() {
                            auto_run.call(ahw_core::plugin_auto::AutoOp::List);
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    });
    // Periodic background refresh every 60s so external edits (Teams/SharePoint/AI) appear without restarting.
    use_hook(|| {
        spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                if !*is_busy.peek() {
                    *refreshed.write() += 1;
                }
            }
        });
    });
    {
        let keep = orders.applied.clone();
        let src = orders.source.clone();
        let seen = refreshed();
        use_effect(use_reactive!(|seen| {
            if seen > 0 {
                // The same view and filters; the search box is carried by `go`.
                // The tags are taken before the call: `go` writes `cur_tag`, a borrow held across it panics.
                let tags = tags_now(&cur_tag.peek(), &src);
                go.call((None, Some(keep.clone()), tags));
            }
        }));
    }
    // The table the assistant was asked for (G22 item 23), once the plugin is free. The search box says
    // what is searched, and the tags go: the filters are the whole of it.
    let asked = try_use_context::<crate::quy_trinh::nho::AskedTable>();
    use_effect(use_reactive!(|turning| {
        let mut search = search;
        let Some(mut asked) = asked.map(|a| a.0) else {
            return;
        };
        let Some(stdin) = asked.read().clone().filter(|_| !turning) else {
            return;
        };
        asked.set(None);
        let words = stdin["truy_van"]["tim"]["chuoi"].as_str();
        let now = Search {
            text: words.unwrap_or_default().to_owned(),
            people: vec![],
        };
        search.set(now.clone());
        sent.set(now);
        cur_tag.set(Default::default());
        run.call(Run {
            section: None,
            target: Target::Query(stdin),
            values: vec![],
        });
    }));
    // The table follows the search once it settles; a run that waited for the plugin goes out after it.
    let applied = orders.applied.clone();
    let applied_now = applied.clone();
    let src_now = orders.source.clone();
    use_effect(use_reactive!(|disabled, applied| {
        let now = settled();
        if !disabled && !now.same_query(&sent.peek()) {
            go.call((None, Some(applied), vec![]));
        }
    }));
    let views = use_callback(move |op: ViewOp| {
        run.call(Run {
            section: None,
            target: Target::Views(op),
            values: vec![],
        });
    });
    // The next page: asked for when the table is scrolled near the bottom, and at once when it does not fill its frame.
    let next = use_callback(move |()| {
        run.call(Run {
            section: None,
            target: Target::Page,
            values: vec![],
        });
    });
    {
        let (has_more, n) = (orders.has_more, orders.rows.len());
        let paused = edit_open() || page_failed || renewing || copy.is_some();
        use_effect(use_reactive!(|has_more, n, disabled, paused| {
            if has_more && n > 0 && !disabled && !paused {
                spawn(async move {
                    let short = document::eval("const e = document.querySelector('[data-role=plugin-tab-scroll]'); return !e || e.scrollHeight <= e.clientHeight + 4;")
                        .join::<bool>()
                        .await
                        .unwrap_or(false);
                    if short {
                        next.call(());
                    }
                });
            }
        }));
    }
    {
        // A write came back: the first page is read again; the box closes unless some order was refused.
        use_effect(use_reactive!(|edited| {
            if let Some(e) = edited
                && *edit_open.peek()
            {
                if e.failed.is_empty() && !e.unsure {
                    edit_open.set(false);
                } else if !e.failed.is_empty() {
                    // A second Save writes only the orders that were refused.
                    edit_ids.set(e.failed.iter().map(|(id, _)| id.clone()).collect());
                }
                shown_edit.set(Some(e));
                let tags = tags_now(&cur_tag.peek(), &src_now);
                go.call((None, Some(applied_now.clone()), tags));
            }
        }));
    }
    let keys = row_keys(&more, &orders.row_groups);
    let more_ids = more.row_ids.clone();
    let total = orders
        .total
        .map(|n| format!("{} / {n}", data_rows(&orders, &more)));

    rsx! {
        SourceTabs {
            sources: orders.sources.clone(),
            current: orders.source.clone(),
            disabled,
            on_pick: {
                let (cur, view, keep) = (orders.source.clone(), orders.view.clone(), orders.applied.clone());
                move |name: String| {
                    let (mut search, mut settled) = (search, settled);
                    // The active tab again is a refresh that keeps the view and its filters; another source starts at ALL.
                    let same = name == cur;
                    let stdin = if same {
                        let extra = Extra { tag: vec![], search: settled.peek().clone() };
                        run_stdin_with(&name, &view, Some(&keep), &extra)
                    } else {
                        // Another source starts with an empty box.
                        search.set(Search::default());
                        settled.set(Search::default());
                        sent.set(Search::default());
                        run_stdin_with(&name, "ALL", None, &Extra::default())
                    };
                    run.call(Run {
                        section: None,
                        target: Target::Query(stdin),
                        values: vec![],
                    });
                }
            },
        }
        div {
            class: "flex shrink-0 flex-wrap items-center gap-2",
            role: "toolbar",
            "aria-label": t("orders.toolbar"),
            "data-role": "orders-toolbar",
            div { class: "flex min-w-[14rem] flex-1 items-center gap-2",
                div { class: "relative",
                    Listbox {
                        id: "orders-view-list",
                        label: t("orders.view"),
                        options: view_options(&orders),
                        selected: Some(orders.view.clone()),
                        data_role: "orders-view",
                        btn: view_btn,
                        on_select: {
                            move |v: String| {
                                if v == ADD {
                                    dialog.set(Some(Dialog::Add));
                                } else {
                                    // A view applies its own triple (also when it is the one showing);
                                    // ALL clears everything.
                                    go.call((Some(v), None, vec![]));
                                }
                            }
                        },
                        on_context: {
                            let o = orders.clone();
                            move |(v, at): (String, Option<Point>)| {
                                if !view_menu_options(&o, &v).is_empty() {
                                    ctx.set(Some((v, at)));
                                    ctx_open.set(true);
                                }
                            }
                        },
                    }
                    if let Some((name, at)) = ctx() {
                        div {
                            key: "{name}",
                            class: if at.is_some() { "fixed z-50" } else { "absolute left-0 top-full z-50" },
                            style: at.map(|(x, y)| format!("left:min({x}px,calc(100vw - 16.5rem));top:{y}px")),
                            PopList {
                                id: "orders-view-menu",
                                label: t("orders.view_menu"),
                                options: view_menu_options(&orders, &name),
                                selected: None,
                                open: ctx_open,
                                trigger: view_btn,
                                on_pick: {
                                    let applied = orders.applied.clone();
                                    move |v: String| match v.as_str() {
                                        SET_DEFAULT => views.call(ViewOp::SetDefault { name: name.clone() }),
                                        CLEAR_DEFAULT => views.call(ViewOp::ClearDefault),
                                        OVERWRITE => views.call(ViewOp::Overwrite {
                                            name: name.clone(),
                                            query: applied.clone(),
                                        }),
                                        SAVE_NEW => dialog.set(Some(Dialog::Add)),
                                        RENAME => dialog.set(Some(Dialog::Rename(name.clone()))),
                                        _ => views.call(ViewOp::Delete { name: name.clone() }),
                                    }
                                },
                            }
                        }
                    }
                }
                SearchBox { source: orders.source.clone(), side: side.clone(), search }
            }
            div { class: "ml-auto flex items-center gap-1",
                div { class: "relative",
                    ToolButton {
                        title: group_title(&orders),
                        path: ICON_GROUP,
                        on: !orders.applied.group.is_empty(),
                        data_role: "orders-group",
                        popup: true,
                        expanded: group_open(),
                        disabled,
                        trigger: g_btn,
                        on_click: move |()| {
                            sort_open.set(false);
                            group_open.set(!group_open());
                        },
                    }
                    PopList {
                        id: "orders-group-list",
                        label: t("orders.group_pick"),
                        heading: group_heading(&orders.applied),
                        options: group_options(&orders),
                        selected: None,
                        open: group_open,
                        trigger: g_btn,
                        end: true,
                        on_pick: {
                            let o = orders.clone();
                            move |v: String| {
                                if v == NONE {
                                    if !o.applied.group.is_empty() {
                                        go.call((None, Some(o.applied.no_group()), vec![]));
                                    }
                                } else {
                                    go.call((None, Some(o.applied.pick_group(&v)), vec![]));
                                }
                            }
                        },
                    }
                }
                div { class: "relative",
                    ToolButton {
                        title: sort_title(&orders),
                        path: ICON_SORT,
                        on: orders.applied.sort.is_some(),
                        data_role: "orders-sort",
                        popup: true,
                        expanded: sort_open(),
                        disabled,
                        trigger: s_btn,
                        on_click: move |()| {
                            group_open.set(false);
                            sort_open.set(!sort_open());
                        },
                    }
                    PopList {
                        id: "orders-sort-list",
                        label: t("orders.sort_pick"),
                        heading: t("orders.sort_h"),
                        options: sort_options(&orders),
                        selected: orders.applied.sort.as_ref().map(|s| s.col.clone()),
                        open: sort_open,
                        trigger: s_btn,
                        end: true,
                        on_pick: {
                            let o = orders.clone();
                            move |v: String| {
                                if v == NONE {
                                    if o.applied.sort.is_some() {
                                        go.call((None, Some(o.applied.no_sort()), vec![]));
                                    }
                                } else {
                                    go.call((None, Some(o.applied.pick_sort(&v)), vec![]));
                                }
                            }
                        },
                    }
                }
                ToolButton {
                    title: filters_title(&orders),
                    path: ICON_FILTER,
                    on: orders.applied.filters_on() > 0 || filters_open(),
                    data_role: "orders-filters",
                    popup: false,
                    expanded: filters_open(),
                    disabled: false,
                    trigger: f_btn,
                    on_click: move |()| {
                        let next = !filters_open();
                        filters_open.set(next);
                        if next {
                            colors_open.set(false);
                            auto_open.set(false);
                        }
                    },
                }
                ToolButton {
                    title: t("orders.colors").to_owned(),
                    path: ICON_PALETTE,
                    on: colors_open()
                        || orders
                            .views
                            .iter()
                            .find(|v| v.name == orders.view)
                            .is_some_and(|v| !v.rules.is_empty()),
                    data_role: "orders-colors",
                    popup: false,
                    expanded: colors_open(),
                    disabled: false,
                    trigger: c_btn,
                    on_click: move |()| {
                        let next = !colors_open();
                        colors_open.set(next);
                        if next {
                            filters_open.set(false);
                            auto_open.set(false);
                        }
                    },
                }
                ToolButton {
                    title: t("orders.auto").to_owned(),
                    path: ICON_BOLT,
                    on: auto_open() || auto_rules().iter().any(|r| r.bat),
                    data_role: "orders-auto",
                    popup: false,
                    expanded: auto_open(),
                    disabled: false,
                    trigger: a_btn,
                    on_click: move |()| {
                        let next = !auto_open();
                        auto_open.set(next);
                        if next {
                            filters_open.set(false);
                            colors_open.set(false);
                        }
                    },
                }
                button {
                    class: "flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-[var(--border-c)] bg-[var(--surface)] text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)] disabled:opacity-50",
                    r#type: "button",
                    title: copy.map_or_else(|| "Làm mới danh sách đơn".to_owned(), |at| t("order.kept").replace("{at}", &crate::order_beat::clock(at))),
                    "aria-label": "Làm mới danh sách đơn",
                    "data-role": "orders-refresh",
                    disabled: disabled || loading,
                    onclick: {
                        let keep = orders.applied.clone();
                        let src = orders.source.clone();
                        move |_| {
                            let tags = tags_now(&cur_tag.peek(), &src);
                            go.call((None, Some(keep.clone()), tags));
                        }
                    },
                    svg {
                        class: if turning { "h-4 w-4 ahw-spin" } else { "h-4 w-4" },
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2",
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                        "aria-hidden": "true",
                        path { d: "M21 12a9 9 0 1 1-2.64-6.36L21 8" }
                        path { d: "M21 3v5h-5" }
                    }
                }
            }
        }
        TagRow {
            source: orders.source.clone(),
            view: orders.view.clone(),
            applied: orders.applied.clone(),
            side: side.clone(),
            disabled,
            recount,
            on_pick: move |(q, tag): (Query, Vec<String>)| go.call((None, Some(q), tag)),
        }
        for line in crate::plugin_search::tim_lines(orders.tim.as_ref(), !settled.peek().people.is_empty()) {
            p {
                class: "shrink-0 break-words text-xs text-[var(--text-muted)]",
                role: "status",
                "data-role": "orders-tim-note",
                "{line}"
            }
        }
        for note in orders.notes.iter() {
            p {
                class: "shrink-0 break-words rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-2 text-sm",
                role: "status",
                "data-role": "orders-note",
                "{note}"
            }
        }
        div { class: "relative flex min-h-0 min-w-0 flex-1 items-start gap-3",
            div { class: "flex min-h-0 min-w-0 flex-1 flex-col gap-2", style: "max-height:100%",
                div { class: "flex shrink-0 items-center justify-between gap-2",
                    div { class: "flex items-baseline gap-2",
                        h3 { class: "text-sm font-semibold", {t("orders.list")} }
                        if let Some(n) = total {
                            span { class: "text-xs text-[var(--text-muted)]", "data-role": "orders-total", "{n}" }
                        }
                    }
                    div {
                        class: "flex items-center gap-0.5 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-0.5 py-0.5 text-xs",
                        role: "group",
                        "aria-label": "Thu phóng bảng đơn",
                        "data-role": "orders-zoom",
                        button {
                            r#type: "button",
                            class: "flex h-6 w-6 items-center justify-center rounded hover:bg-[var(--hover-bg)] disabled:opacity-40",
                            title: "Thu nhỏ (Ctrl+-)",
                            "aria-label": "Thu nhỏ",
                            disabled: zoom_now <= crate::plugin_table::ZOOM_MIN,
                            onclick: move |_| set_zoom.call(zoom_now.saturating_sub(crate::plugin_table::ZOOM_STEP)),
                            "−"
                        }
                        button {
                            r#type: "button",
                            class: "h-6 min-w-[3rem] rounded px-1.5 font-medium tabular-nums hover:bg-[var(--hover-bg)]",
                            title: "Đặt lại 100% (Ctrl+0)",
                            "aria-label": "Đặt lại 100%",
                            onclick: move |_| set_zoom.call(crate::plugin_table::ZOOM_DEFAULT),
                            "{zoom_now}%"
                        }
                        button {
                            r#type: "button",
                            class: "flex h-6 w-6 items-center justify-center rounded hover:bg-[var(--hover-bg)] disabled:opacity-40",
                            title: "Phóng to (Ctrl++)",
                            "aria-label": "Phóng to",
                            disabled: zoom_now >= crate::plugin_table::ZOOM_MAX,
                            onclick: move |_| set_zoom.call(zoom_now.saturating_add(crate::plugin_table::ZOOM_STEP)),
                            "+"
                        }
                    }
                }
                if orders.rows.is_empty() {
                    p { class: "text-[var(--text-muted)]", {t("plugintab.empty")} }
                } else {
                    RichTable {
                        key: "{rev}",
                        columns: orders.columns.clone(),
                        rows: orders.rows.clone(),
                        more: more.clone(),
                        row_keys: keys,
                        // An order opens in its own window, whatever the table is doing.
                        disabled: false,
                        pick,
                        loading,
                        fill: true,
                        zoom: zoom_now,
                        on_zoom: set_zoom,
                        on_end: (orders.has_more && !page_failed && !edit_open()).then_some(next),
                        on_menu: move |(_, at): (String, Option<Point>)| {
                            menu.set(at);
                            menu_open.set(true);
                        },
                        // A press on a row opens the order in its own window (G16 item 16.1); `Loaded` takes it.
                        rows_run: Some(run),
                    }
                }
            }
            if filters_open() {
                FiltersPanel {
                    orders: orders.clone(),
                    more: more.clone(),
                    seen: seen().1,
                    disabled,
                    on_change: move |q: Query| go.call((None, Some(q), vec![])),
                    on_clear: {
                        let q = orders.applied.no_filter();
                        move |()| go.call((None, Some(q.clone()), vec![]))
                    },
                    on_close: move |()| {
                        filters_open.set(false);
                        spawn(async move {
                            if let Some(e) = f_btn() {
                                let _ = e.set_focus(true).await;
                            }
                        });
                    },
                }
            }
            if colors_open() {
                crate::plugin_mau::ColorPanel {
                    view_name: orders.view.clone(),
                    cols: orders.cols.clone(),
                    rules: orders
                        .views
                        .iter()
                        .find(|v| v.name == orders.view)
                        .map_or_else(Vec::new, |v| v.rules.clone()),
                    seen: seen().1,
                    disabled,
                    on_save: {
                        let vname = orders.view.clone();
                        move |rules| {
                            views.call(ViewOp::SetRules {
                                name: vname.clone(),
                                rules,
                            });
                        }
                    },
                    on_close: move |()| {
                        colors_open.set(false);
                        spawn(async move {
                            if let Some(e) = c_btn() {
                                let _ = e.set_focus(true).await;
                            }
                        });
                    },
                }
            }
            if auto_open() {
                crate::plugin_auto::AutoPanel {
                    source: orders.source.clone(),
                    cols: orders.cols.clone(),
                    workflows: Vec::new(),
                    rules: auto_rules(),
                    notice: auto_notice(),
                    busy: auto_busy(),
                    on_op: move |op| auto_run.call(op),
                    on_close: move |()| {
                        auto_open.set(false);
                        spawn(async move {
                            if let Some(e) = a_btn() {
                                let _ = e.set_focus(true).await;
                            }
                        });
                    },
                }
            }
        }
        if let Some(at) = menu() {
            div {
                class: "fixed",
                style: format!("left:{}px;top:{}px", at.0, at.1),
                PopList {
                    id: "orders-row-menu",
                    label: t("orders.row_menu"),
                    options: vec![Opt { value: "edit".into(), label: t("orders.edit").into(), icon: ICON_EDIT, ..Opt::default() }],
                    selected: None,
                    open: menu_open,
                    trigger: menu_btn,
                    on_pick: move |_: String| {
                        let chosen = pick.ids.peek();
                        let mut seen = BTreeSet::new();
                        edit_ids.set(
                            (more_ids.iter())
                                .filter(|i| chosen.contains(*i) && seen.insert((*i).clone()))
                                .cloned()
                                .collect(),
                        );
                        shown_edit.set(None);
                        // One order opens its own window (G16), as a press on its row does.
                        let one = edit_ids.peek().first().cloned().filter(|_| edit_ids.peek().len() == 1);
                        match one {
                            Some(id) => run.call(Run { section: None, target: Target::Row(id), values: vec![] }),
                            None => edit_open.set(true),
                        }
                    },
                }
            }
        }
        if edit_open() {
            EditDialog {
                orders: orders.clone(),
                more: more.clone(),
                ids: edit_ids(),
                busy: disabled || copy.is_some() || renewing,
                edited: shown_edit(),
                notice: notice.clone(),
                on_save: move |stdin: serde_json::Value| {
                    run.call(Run { section: None, target: Target::EditMany(stdin), values: vec![] });
                },
                on_close: move |()| {
                    // The answer of a write that runs shows only when the box is open.
                    if !editing {
                        edit_open.set(false);
                        shown_edit.set(None);
                    }
                },
            }
        }
        if page_failed {
            button {
                r#type: "button",
                class: "h-8 shrink-0 self-start rounded-lg border border-[var(--border-c)] px-3 text-sm hover:bg-[var(--hover-bg)]",
                "data-role": "orders-page-retry",
                onclick: move |_| next.call(()),
                {t("orders.retry")}
            }
        }
        if let Some(d) = dialog() {
            NameDialog {
                title: match &d {
                    Dialog::Add => t("orders.view_add_title"),
                    Dialog::Rename(_) => t("orders.view_rename_title"),
                }
                .to_owned(),
                initial: match &d {
                    Dialog::Add => String::new(),
                    Dialog::Rename(n) => n.clone(),
                },
                lines: match &d {
                    Dialog::Add => summary(&orders, &orders.applied).to_vec(),
                    Dialog::Rename(_) => vec![],
                },
                on_cancel: move |()| dialog.set(None),
                on_save: {
                    let q = orders.applied.clone();
                    let cur_rules = orders
                        .views
                        .iter()
                        .find(|v| v.name == orders.view)
                        .map_or_else(Vec::new, |v| v.rules.clone());
                    move |name: String| {
                        match dialog() {
                            Some(Dialog::Rename(old)) => views.call(ViewOp::Rename { name: old, new: name }),
                            _ => views.call(ViewOp::Save { name, query: q.clone(), rules: cur_rules.clone() }),
                        }
                        dialog.set(None);
                    }
                },
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::orders_sample::sample;
    use ahw_core::plugin_bang::Rel;

    /// BG-153: a refresh after a save keeps the tags of the last run, for the source on screen only.
    #[test]
    fn bg_153_a_refresh_keeps_the_tags() {
        let last = ("Đơn hàng".to_owned(), vec!["Quá hạn".to_owned()]);
        assert_eq!(tags_now(&last, "Đơn hàng"), ["Quá hạn"]);
        assert!(tags_now(&last, "Báo giá").is_empty());
        assert!(tags_now(&Default::default(), "Đơn hàng").is_empty());
    }

    #[derive(Props, Clone, PartialEq)]
    struct P {
        o: Orders,
        more: More,
        busy: bool,
    }

    #[allow(non_snake_case)]
    fn Root(p: P) -> Element {
        let run = use_callback(|_: Run| {});
        rsx! { OrdersScreen { orders: p.o, more: p.more, run, disabled: p.busy } }
    }

    fn html(q: Query, busy: bool) -> String {
        let (o, more) = sample(q);
        let mut dom = VirtualDom::new_with_props(Root, P { o, more, busy });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// BG-103: the Group menu: "Bỏ nhóm" first, a type icon on every column, "cấp 1/2" on the ones in use,
    /// no long text; the title says which level is next.
    #[test]
    fn bg_103_group_menu_rows() {
        let (o, _) = sample(Query::default().pick_group("HAN").pick_group("TT"));
        let rows = group_options(&o);
        assert_eq!(rows[0].label, "Bỏ nhóm");
        assert_eq!(rows.len(), 5, "none + 4 columns, the long text left out");
        assert!(rows.iter().skip(1).all(|r| !r.icon.is_empty()));
        let hint = |v: &str| rows.iter().find(|r| r.value == v).unwrap().hint.clone();
        assert_eq!(
            (
                hint("HAN").as_str(),
                hint("TT").as_str(),
                hint("NL").as_str()
            ),
            ("cấp 1", "cấp 2", "")
        );
        assert!(rows.iter().all(|r| r.value != "CY"));
        assert_eq!(group_heading(&Query::default()), "Nhóm cấp 1: chọn cột");
        assert_eq!(
            group_heading(&Query::default().pick_group("TT")),
            "Nhóm cấp 2: chọn cột"
        );
        assert_eq!(group_heading(&o.applied), "Chọn cột thay cho cấp 2");
    }

    /// BG-104: the Sort menu says A→Z or Z→A on the column in use; the titles of the buttons follow the choice.
    #[test]
    fn bg_104_sort_menu_and_titles() {
        let q = Query::default()
            .pick_sort("HAN")
            .pick_sort("HAN")
            .pick_group("TT");
        let (o, _) = sample(q);
        let rows = sort_options(&o);
        assert_eq!(rows[0].label, "Bỏ sắp xếp");
        assert!(
            rows.iter().all(|r| r.value != "TT"),
            "a column of several values cannot sort"
        );
        assert_eq!(
            data_rows(&o, &sample(Query::default()).1),
            2,
            "the group row is not an order"
        );
        assert_eq!(rows.iter().find(|r| r.value == "HAN").unwrap().hint, "Z→A");
        assert_eq!(group_title(&o), "Nhóm theo: Trạng thái");
        assert_eq!(sort_title(&o), "Sắp xếp: Hạn (Z→A)");
        let (o, _) = sample(Query::default());
        assert_eq!(
            (group_title(&o).as_str(), sort_title(&o).as_str()),
            ("Nhóm theo", "Sắp xếp")
        );
        assert_eq!(filters_title(&o), "Filters");
        let (o, _) = sample(Query::default().toggle_value("TT", "Xong"));
        assert_eq!(filters_title(&o), "Filters (1)");
    }

    /// The opening tag of the button that has `data-role` `role`.
    pub(crate) fn tag_of<'a>(s: &'a str, role: &str) -> &'a str {
        let at = s
            .find(&format!("data-role=\"{role}\""))
            .unwrap_or_else(|| panic!("no {role}"));
        let from = s[..at].rfind("<button").unwrap();
        &s[from..at + s[at..].find('>').unwrap()]
    }

    /// BG-105: the toolbar: the three buttons are icon only, have a name, and are lit when their query is on;
    /// the Group and Sort lists are there, closed, with `role=listbox`.
    #[test]
    fn bg_105_toolbar_buttons() {
        let off = html(Query::default(), false);
        for role in ["orders-group", "orders-sort", "orders-filters"] {
            let tag = tag_of(&off, role);
            assert!(
                tag.contains("aria-label=") && tag.contains("title="),
                "{role}"
            );
            assert!(tag.contains("data-on=\"false\""), "{role} is not lit");
            assert!(!tag.contains("accent-c"), "{role}");
        }
        assert!(
            off.contains("id=\"orders-group-list\"") && off.contains("id=\"orders-sort-list\"")
        );
        assert!(off.contains("Nhóm cấp 1: chọn cột"));
        assert!(off.find("orders-group").unwrap() < off.find("orders-filters").unwrap());
        let on = html(Query::default().pick_group("TT").pick_sort("HAN"), false);
        let (g, so) = (tag_of(&on, "orders-group"), tag_of(&on, "orders-sort"));
        assert!(g.contains("data-on=\"true\"") && g.contains("accent-c"));
        assert!(so.contains("data-on=\"true\""));
        assert!(g.contains("title=\"Nhóm theo: Trạng thái\""));
        assert!(so.contains("aria-label=\"Sắp xếp: Hạn (A→Z)\""));
        assert!(on.contains("Nhóm cấp 2: chọn cột"));
    }

    /// BG-106: while the plugin works the buttons are off, the source tabs too.
    #[test]
    fn bg_106_busy_disables_the_controls() {
        let s = html(Query::default(), true);
        assert!(s.matches("disabled").count() >= 5);
    }

    /// BG-107 (updated per spec `che-do-xem-mac-dinh` 1.1, 1.2, 2.4): the view selector lists ALL,
    /// the saved views (no built-in `Tiến độ`), then "+ Thêm chế độ xem" in accent colour under a rule;
    /// the running view has a tick; the default view carries "Mặc định"; only a saved view is renameable/deletable.
    #[test]
    fn bg_107_view_selector() {
        let (mut o, _) = sample(Query::default());
        o.views.retain(|x| x.name != "Tiến độ");
        o.views[1].default = true;
        o.view = "Việc gấp".into();
        let v = view_options(&o);
        let names: Vec<&str> = v.iter().map(|x| x.label.as_str()).collect();
        assert_eq!(names, ["ALL", "Việc gấp", "+ Thêm chế độ xem"]);
        assert!(
            v[1].hint.contains("✓") && v[1].hint.contains("Mặc định"),
            "{}",
            v[1].hint
        );
        assert!(v[0].hint.is_empty() && !v[0].divider);
        let add = v.last().unwrap();
        assert!(add.accent && add.divider);
        assert!(saved(&o, "Việc gấp") && !saved(&o, "ALL") && !saved(&o, "lạ"));
        // An older plugin that lists no view: the running one is shown.
        o.views.clear();
        assert_eq!(view_options(&o)[0].label, "Việc gấp");
        let s = html(Query::default(), false);
        assert!(s.contains("data-role=\"orders-view\"") && s.contains("ALL"));
    }

    #[test]
    fn cd_01_view_context_menu_items() {
        let (mut o, _) = sample(Query::default());
        o.views.retain(|x| x.name != "Tiến độ");
        o.views[0].default = true;
        o.view = "ALL".into();

        let vals = |o: &Orders, name: &str| -> Vec<String> {
            view_menu_options(o, name)
                .into_iter()
                .map(|x| x.value)
                .collect()
        };

        // `+ Thêm chế độ xem` never opens a menu.
        assert!(vals(&o, ADD).is_empty());

        // Active ALL, default, unchanged: no menu actions needed.
        assert!(vals(&o, "ALL").is_empty());

        // Active ALL, changed triple: offers save-as-new.
        o.applied = Query::default().toggle_value("TT", "A");
        assert_eq!(vals(&o, "ALL"), [SAVE_NEW]);

        // Inactive saved non-default view: SetDefault, Rename, Delete.
        assert_eq!(vals(&o, "Việc gấp"), [SET_DEFAULT, RENAME, DELETE]);

        // Active saved non-default view, unchanged: SetDefault, Rename, Delete.
        o.view = "Việc gấp".into();
        o.applied = Query::default();
        assert_eq!(vals(&o, "Việc gấp"), [SET_DEFAULT, RENAME, DELETE]);

        // Active saved non-default view, changed triple: adds Overwrite.
        o.applied = Query::default().pick_group("TT");
        assert_eq!(
            vals(&o, "Việc gấp"),
            [SET_DEFAULT, OVERWRITE, RENAME, DELETE]
        );

        // Active saved default view, changed triple: ClearDefault, Overwrite, Rename, Delete.
        o.views[0].default = false;
        o.views[1].default = true;
        assert_eq!(
            vals(&o, "Việc gấp"),
            [CLEAR_DEFAULT, OVERWRITE, RENAME, DELETE]
        );

        // ALL when not default and not active: offers SetDefault only.
        assert_eq!(vals(&o, "ALL"), [SET_DEFAULT]);
    }

    /// BG-108: the summary of the Add dialog lists the group, the sort and the filtered columns.
    #[test]
    fn bg_108_summary() {
        let (o, _) = sample(Query::default());
        assert_eq!(
            summary(&o, &Query::default()),
            ["Nhóm: không", "Sắp xếp: không", "Lọc: không"]
        );
        let q = Query::default()
            .pick_group("TT")
            .pick_group("HAN")
            .pick_sort("NL")
            .toggle_value("TT", "Xong")
            .toggle_rel("HAN", Rel::Overdue);
        assert_eq!(
            summary(&o, &q),
            [
                "Nhóm: Trạng thái › Hạn",
                "Sắp xếp: Người làm (A→Z)",
                "Lọc: Hạn, Trạng thái"
            ]
        );
    }

    #[derive(Props, Clone, PartialEq)]
    struct D {
        initial: String,
    }

    #[allow(non_snake_case)]
    fn Dlg(p: D) -> Element {
        rsx! {
            NameDialog {
                title: "Thêm chế độ xem".to_owned(),
                initial: p.initial,
                lines: vec!["Nhóm: không".to_owned()],
                on_save: |_| {},
                on_cancel: |()| {},
            }
        }
    }

    fn dialog(initial: &str) -> String {
        let mut dom = VirtualDom::new_with_props(
            Dlg,
            D {
                initial: initial.into(),
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// BG-109: the Add dialog: a dialog with a name box (hint "Chế độ xem mới"), the summary, Hủy and Lưu; Lưu is off
    /// while the name is empty; corners are 8 px.
    #[test]
    fn bg_109_add_dialog() {
        let s = dialog("");
        for want in [
            "role=\"dialog\"",
            "aria-modal=\"true\"",
            "placeholder=\"Chế độ xem mới\"",
            "maxlength=\"80\"",
            "Nhóm: không",
            "Hủy",
            "Lưu",
            "data-role=\"orders-view-save\"",
            "rounded-lg",
        ] {
            assert!(s.contains(want), "missing {want}");
        }
        assert!(tag_of(&s, "orders-view-save").contains("disabled="));
        let s = dialog("Việc gấp");
        assert!(!tag_of(&s, "orders-view-save").contains("disabled="));
        assert!(s.contains("value=\"Việc gấp\""));
    }

    /// BG-110: the screen: source tabs, toolbar, the list title with the count, a note of the plugin, no "500 đơn".
    #[test]
    fn bg_110_screen_parts() {
        let s = html(Query::default(), false);
        assert!(s.contains("role=\"tablist\"") && s.contains("Báo giá"));
        assert!(s.contains("role=\"toolbar\""));
        assert!(s.contains("Danh sách đơn") && s.contains("2 / 183"));
        assert!(s.contains("data-rich=\"true\"") && s.contains("AB-1"));
        assert!(!s.contains("500"));
        // The search box waits for A5: drawn, off.
        assert!(s.contains("Ctrl K"));
        let (mut o, more) = sample(Query::default());
        o.notes = vec!["Chế độ xem không còn.".into()];
        o.rows.clear();
        let mut dom = VirtualDom::new_with_props(
            Root,
            P {
                o,
                more,
                busy: false,
            },
        );
        dom.rebuild_in_place();
        let s = dioxus_ssr::render(&dom);
        assert!(s.contains("Chế độ xem không còn.") && s.contains("Không có gì để hiện."));
    }

    /// BG-150: the lines about the search of the last run are on the screen.
    #[test]
    fn bg_150_tim_notes_on_screen() {
        let (mut o, more) = sample(Query::default());
        o.tim = Some(ahw_core::plugin_tim::TimInfo {
            total: 900,
            cut: true,
            ..Default::default()
        });
        let mut dom = VirtualDom::new_with_props(
            Root,
            P {
                o,
                more,
                busy: false,
            },
        );
        dom.rebuild_in_place();
        let s = dioxus_ssr::render(&dom);
        assert!(s.contains("data-role=\"orders-tim-note\"") && s.contains("Có 900 đơn khớp"));
        assert!(!html(Query::default(), false).contains("orders-tim-note"));
    }

    /// A4: the Add dialog has a visible name label and says what the view keeps; the search box says "Tìm kiếm"
    /// next to a magnifier.
    #[test]
    fn a4_02_dialog_label_and_search_hint() {
        let s = dialog("");
        assert!(s.contains("for=\"orders-view-name\"") && s.contains("Tên chế độ xem"));
        assert!(s.contains("Sẽ lưu cùng chế độ xem:"));
        let s = html(Query::default(), false);
        assert!(s.contains("placeholder=\"Tìm kiếm\""));
        assert!(!s.contains("Tìm trong danh sách"));
    }

    #[derive(Props, Clone, PartialEq)]
    struct S {
        o: Orders,
        more: More,
        side: SideRun,
    }

    #[allow(non_snake_case)]
    fn SideRoot(p: S) -> Element {
        let run = use_callback(|_: Run| {});
        rsx! { OrdersScreen { orders: p.o, more: p.more, run, disabled: false, side: p.side } }
    }

    #[test]
    fn a_button_that_is_on_has_the_accent_and_no_grey() {
        let s = html(Query::default().pick_group("HAN"), false);
        let on = tag_of(&s, "orders-group");
        assert!(on.contains("data-on=\"true\"") && on.contains("text-[var(--accent-c)]"));
        assert!(
            !on.contains("--text-muted") && !on.contains("--border-c"),
            "{on}"
        );
    }

    /// Coming back to the tab, the ⚡ button is lit from the first frame, for the source the rules were read from.
    #[test]
    fn the_auto_button_does_not_blink_on_a_new_visit() {
        #[derive(Props, Clone, PartialEq)]
        struct V {
            source: &'static str,
        }
        #[allow(non_snake_case)]
        fn Visit(p: V) -> Element {
            let (o, more) = sample(Query::default());
            let source = if p.source.is_empty() {
                o.source.clone()
            } else {
                p.source.to_owned()
            };
            use_context_provider(|| {
                let rule = serde_json::json!({ "ten": "Chuyển tin", "bat": true });
                let rules = ahw_core::plugin_auto::AutoRule::from_json(&rule)
                    .into_iter()
                    .collect();
                crate::plugin_auto::SeenRules(Signal::new(Some((source, rules))))
            });
            rsx! { Root { o, more, busy: false } }
        }
        let lit = |source| {
            let mut dom = VirtualDom::new_with_props(Visit, V { source });
            dom.rebuild_in_place();
            tag_of(&dioxus_ssr::render(&dom), "orders-auto").contains("data-on=\"true\"")
        };
        assert!(lit(""));
        assert!(!lit("nguồn khác"));
    }

    /// The ⚡ button says a rule is on as soon as the list is on screen; the panel need not be opened first.
    #[cfg(windows)]
    #[test]
    fn the_auto_button_is_lit_before_its_panel_opens() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("gia.cmd"), "@type tra-loi.json\r\n").unwrap();
        let lit = |on: bool, secs: u64| {
            let reply = serde_json::json!({
                "view": "auto_ds", "auto": [{ "ten": "Chuyển tin", "bat": on }],
            });
            std::fs::write(dir.path().join("tra-loi.json"), reply.to_string()).unwrap();
            let (o, more) = sample(Query::default());
            let command = ["gia.cmd", "tab", "don"].map(str::to_owned).to_vec();
            let side = SideRun::new(None, "p".into(), dir.path().into(), command);
            let mut dom = VirtualDom::new_with_props(SideRoot, S { o, more, side });
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async {
                dom.rebuild_in_place();
                let until = std::time::Instant::now() + std::time::Duration::from_secs(secs);
                while std::time::Instant::now() < until {
                    let step = std::time::Duration::from_millis(200);
                    let _ = tokio::time::timeout(step, dom.wait_for_work()).await;
                    dom.render_immediate(&mut dioxus::core::NoOpMutations);
                    if tag_of(&dioxus_ssr::render(&dom), "orders-auto").contains("data-on=\"true\"")
                    {
                        return true;
                    }
                }
                false
            })
        };
        assert!(lit(true, 20));
        assert!(!lit(false, 3));
    }

    #[derive(Props, Clone, PartialEq)]
    struct Kept {
        copy: Option<u64>,
        renewing: bool,
    }

    /// MN-08 (`docs/specs/mo-don-nhanh.md` A7): on a kept list the reload button turns and says from when it
    /// is; orders open, the rest waits.
    #[test]
    fn mn_08_a_kept_list_opens_orders_while_the_button_turns() {
        #[allow(non_snake_case)]
        fn Root(p: Kept) -> Element {
            let run = use_callback(|_: Run| {});
            let (orders, more) = sample(Query::default());
            rsx! { OrdersScreen { orders, more, run, disabled: false, copy: p.copy, renewing: p.renewing } }
        }
        let html = |copy, renewing| {
            let mut dom = VirtualDom::new_with_props(Root, Kept { copy, renewing });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let h = html(Some(0), true);
        let button = tag_of(&h, "orders-refresh");
        assert!(
            button.contains("title=\"Bản lưu lúc ") && button.contains("disabled"),
            "{button}"
        );
        assert!(h.contains("ahw-spin"), "{h}");
        assert!(tag_of(&h, "orders-group").contains("disabled="), "{h}");
        let row = &h[h.find("<tbody").unwrap()..];
        assert!(!row.contains("disabled="), "a row opens its order: {row}");
        // Not renewed: the button can be pressed again.
        let h = html(Some(0), false);
        assert!(!tag_of(&h, "orders-refresh").contains("disabled=") && !h.contains("ahw-spin"));
        let h = html(None, false);
        assert!(
            tag_of(&h, "orders-refresh").contains("Làm mới danh sách đơn"),
            "{h}"
        );
    }
}

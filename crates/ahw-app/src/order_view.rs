//! G16 A7 (items 17 to 20): what the order window draws, as a function of its state. The window
//! (`order_window.rs`) owns the state and the plugin calls; this file only draws and reports an [`Act`].

use std::path::PathBuf;

use ahw_core::format::{DateFormat, Display};
use ahw_core::order_window::{
    AttachFile, Files, OrderDoc, OrderEdit, add_months, ext_tone, month_grid, name_color,
    size_text, when_text,
};
use ahw_core::plugin_tab::{Field, FieldKind, FieldValue, FormChoice, Rgb};
use chrono::{Datelike, NaiveDate};
use dioxus::prelude::*;

use crate::display::use_display;
use crate::listbox::split_match;
use crate::plugin_form::{icon, initials, kind_name, person, pill};
use crate::strings::t;

#[derive(Debug, Clone, PartialEq)]
pub enum Load {
    /// Grey blocks. A form seen before in this source lends its section titles and cell names.
    Loading(Vec<(String, Vec<String>)>),
    Ready(Box<OrderDoc>),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Set(String, FieldValue),
    /// The time of a `datetime` cell, as typed.
    Time(String, String),
    /// A choice of a `multichoice` or `person` cell was ticked or unticked.
    Toggle(String, String),
    /// The list of a cell opens (or closes with `None`).
    Open(Option<String>),
    Filter(String),
    /// The day the calendar has its cursor on; `slide` says which way the month moved.
    Cursor(NaiveDate, i8),
    /// The row of the open list the selection bar is on (↑↓ or the mouse).
    Active(usize),
    Save,
    Close,
    Keep,
    Discard,
    Retry,
    Remove(String),
    Undo,
    Pause(bool),
    AddFiles(Vec<PathBuf>),
    PickFiles,
    OpenFile(String),
    Drag,
    Minimize,
    Maximize,
}

const SPRING: &str = "ease-[cubic-bezier(.34,1.45,.64,1)]";

/// A control of the form: a button that looks like a box.
const BOX: &str = "flex min-h-9 w-full min-w-0 items-center gap-1.5 rounded-lg border bg-[var(--bg)] px-2 py-1 text-left text-sm disabled:cursor-not-allowed disabled:opacity-60";
const OFF: &str = "border-[var(--border-c)] focus-visible:border-[var(--accent-c)]";
const DIRTY: &str = "border-[var(--accent-c)] ring-1 ring-[var(--accent-c)]";
const MUTED: &str = "text-[var(--text-muted)]";
const CHEVRON: &str = "M6 9l6 6 6-6";

fn svg_path(d: &'static str, class: &'static str) -> Element {
    rsx! {
        svg {
            class,
            width: "16",
            height: "16",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d }
        }
    }
}

fn color_of(c: &FormChoice) -> Rgb {
    c.color.unwrap_or_else(|| name_color(&c.label))
}

fn choice_pill(f: &Field, value: &str) -> Element {
    let c = f.choices.iter().find(|c| c.value == value);
    let label = c.map_or(value, |c| c.label.as_str());
    pill(label, Some(c.map_or_else(|| name_color(label), color_of)))
}

fn focus_on_mount(e: MountedEvent) {
    let el = e.data();
    spawn(async move {
        let _ = el.set_focus(true).await;
    });
}

fn is_esc(e: &KeyboardEvent) -> bool {
    e.key() == Key::Escape
}

/// The list that opens under a cell: backdrop, then the panel.
#[component]
fn Pop(on_act: EventHandler<Act>, #[props(default)] class: String, children: Element) -> Element {
    rsx! {
        div { class: "fixed inset-0 z-30", "aria-hidden": "true", onclick: move |_| on_act.call(Act::Open(None)) }
        div {
            class: format!("ahw-pop absolute left-0 top-full z-40 mt-2 min-w-full w-max max-w-[min(22rem,90vw)] rounded-xl bg-[var(--surface)] p-2 shadow-lg ring-1 ring-[var(--border-c)] outline-none {class}"),
            tabindex: "-1",
            role: "dialog",
            "data-role": "order-pop",
            onkeydown: move |e| {
                if is_esc(&e) {
                    // Esc closes the list only; the window stays.
                    e.stop_propagation();
                    e.prevent_default();
                    on_act.call(Act::Open(None));
                }
            },
            {children}
        }
    }
}

struct Cx<'a> {
    doc: &'a OrderDoc,
    edit: &'a OrderEdit,
    fmt: DateFormat,
    open: &'a Option<String>,
    filter: &'a str,
    cursor: Option<NaiveDate>,
    slide: i8,
    /// The row the selection bar is on in an open list.
    active: usize,
    /// The order is a copy whose new version did not come.
    stale: bool,
    /// The cells are being read again: they look the same and take nothing (`docs/specs/mo-don-nhanh.md` A6).
    wait: bool,
    /// Shown from a copy: nothing moves when the new values come.
    still: bool,
    on_act: EventHandler<Act>,
}

/// The bar that slides to the active row with the spring of the lists (A2), one row (32 px) per step.
fn bar(active: usize) -> Element {
    rsx! {
        li {
            class: format!("{SPRING} pointer-events-none absolute inset-x-0 top-0 h-8 rounded-lg bg-[var(--hover-bg)] transition-transform duration-[350ms] motion-reduce:transition-none"),
            style: format!("transform:translateY({}px)", active * 32),
            "aria-hidden": "true",
            role: "presentation",
            "data-role": "order-bar",
        }
    }
}

fn fmt_day(d: NaiveDate, f: DateFormat) -> String {
    match f {
        DateFormat::Dmy => d.format("%d/%m/%Y").to_string(),
        DateFormat::Ymd => d.format("%Y/%m/%d").to_string(),
    }
}

fn search(
    cx: &Cx,
    placeholder: &'static str,
    name: &str,
    enter: Vec<Act>,
    back: Option<Act>,
    n: usize,
) -> Element {
    let on = cx.on_act;
    let active = cx.active;
    let label = t(placeholder);
    rsx! {
        input {
            class: "mb-2 w-full rounded-lg bg-[var(--hover-bg)] px-3 py-2 text-sm outline-none",
            r#type: "text",
            value: cx.filter.to_owned(),
            placeholder: label,
            "aria-label": format!("{} ({name})", label),
            "data-role": "order-filter",
            onmounted: focus_on_mount,
            oninput: move |e| on.call(Act::Filter(e.value())),
            onkeydown: {
                let (enter, back, empty) = (enter.clone(), back.clone(), cx.filter.is_empty());
                move |e: KeyboardEvent| match e.key() {
                    Key::Enter => {
                        e.prevent_default();
                        for a in enter.clone() {
                            on.call(a);
                        }
                    }
                    Key::ArrowDown if n > 0 => {
                        e.prevent_default();
                        on.call(Act::Active((active + 1).min(n - 1)));
                    }
                    Key::ArrowUp if n > 0 => {
                        e.prevent_default();
                        on.call(Act::Active(active.saturating_sub(1)));
                    }
                    Key::Backspace if empty => {
                        if let Some(a) = back.clone() {
                            on.call(a);
                        }
                    }
                    _ => {}
                }
            },
        }
    }
}

fn fits(c: &FormChoice, needle: &str) -> bool {
    needle.is_empty() || !split_match(&c.label, needle).1.is_empty()
}

/// Opens or closes the list of `name`.
fn toggle(cx: &Cx, name: &str) -> Act {
    Act::Open(if cx.open.as_deref() == Some(name) {
        None
    } else {
        Some(name.to_owned())
    })
}

fn many(v: &FieldValue) -> Vec<String> {
    match v {
        FieldValue::Many(m) => m.clone(),
        _ => Vec::new(),
    }
}

fn choice_cell(cx: &Cx, f: &Field, locked: bool, dirty: bool) -> Element {
    let (on, name) = (cx.on_act, f.name.clone());
    let cur = match cx.edit.value(f) {
        FieldValue::Text(s) => s.clone(),
        _ => String::new(),
    };
    let shown: Vec<&FormChoice> = f.choices.iter().filter(|c| fits(c, cx.filter)).collect();
    // Row 0 is "Để trống", then the labels; Enter takes the row the bar is on.
    let at = cx.active.min(shown.len());
    let first: Vec<Act> = vec![
        Act::Set(
            name.clone(),
            match at.checked_sub(1) {
                Some(i) => FieldValue::Text(shown[i].value.clone()),
                None => FieldValue::Empty,
            },
        ),
        Act::Open(None),
    ];
    let n_rows = shown.len() + 1;
    let pick = move |v: String| {
        let value = if v.is_empty() {
            FieldValue::Empty
        } else {
            FieldValue::Text(v)
        };
        on.call(Act::Set(name.clone(), value));
        on.call(Act::Open(None));
    };
    let is_open = cx.open.as_deref() == Some(f.name.as_str());
    rsx! {
        button {
            class: format!("{BOX} {}", if dirty { DIRTY } else { OFF }),
            r#type: "button",
            disabled: locked,
            "aria-haspopup": "listbox",
            "aria-expanded": is_open.to_string(),
            "aria-label": f.label.clone(),
            "data-role": "order-choice",
            onclick: { let a = toggle(cx, &f.name); move |_| on.call(a.clone()) },
            if cur.is_empty() {
                span { class: MUTED, "—" }
            } else {
                {choice_pill(f, &cur)}
            }
            span { class: "ml-auto", {svg_path(CHEVRON, MUTED)} }
        }
        if is_open {
            Pop { on_act: on,
                {search(cx, "order.filter", &f.label, first, None, n_rows)}
                ul { role: "listbox", class: "relative flex max-h-64 flex-col overflow-y-auto",
                    {bar(at)}
                    li { role: "option", class: "relative", "aria-selected": cur.is_empty().to_string(), onmousemove: move |_| on.call(Act::Active(0)),
                        button {
                            class: "flex h-8 w-full items-center rounded-lg px-2 text-left text-sm text-[var(--text-muted)]",
                            r#type: "button",
                            onclick: { let pick = pick.clone(); move |_| pick(String::new()) },
                            {t("order.blank")}
                        }
                    }
                    for (i, c) in shown.into_iter().enumerate() {
                        li { key: "{c.value}", role: "option", class: "relative", "aria-selected": (c.value == cur).to_string(), onmousemove: move |_| on.call(Act::Active(i + 1)),
                            button {
                                class: "flex h-8 w-full items-center justify-between gap-3 rounded-lg px-2 text-left",
                                r#type: "button",
                                onclick: { let (pick, v) = (pick.clone(), c.value.clone()); move |_| pick(v.clone()) },
                                {choice_pill(f, &c.value)}
                                if c.value == cur {
                                    span { class: "text-[var(--accent-c)]", {svg_path("M5 12l5 5 9-10", "")} }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn multi_cell(cx: &Cx, f: &Field, locked: bool, dirty: bool) -> Element {
    let (on, name) = (cx.on_act, f.name.clone());
    let ticked = many(cx.edit.value(f));
    let shown: Vec<&FormChoice> = f.choices.iter().filter(|c| fits(c, cx.filter)).collect();
    let last = ticked.last().map(|v| Act::Toggle(name.clone(), v.clone()));
    let is_open = cx.open.as_deref() == Some(f.name.as_str());
    rsx! {
        div {
            class: format!("{BOX} flex-wrap {}", if dirty { DIRTY } else { OFF }),
            role: "group",
            "aria-label": f.label.clone(),
            "data-role": "order-multi",
            for v in ticked.iter() {
                span { key: "{v}", class: "inline-flex items-center gap-1",
                    {choice_pill(f, v)}
                    button {
                        class: "rounded text-xs text-[var(--text-muted)] hover:text-[var(--text)] disabled:hidden",
                        r#type: "button",
                        disabled: locked,
                        "aria-label": format!("{} {v}", t("order.remove")),
                        onclick: { let (n, v) = (name.clone(), v.clone()); move |_| on.call(Act::Toggle(n.clone(), v.clone())) },
                        "×"
                    }
                }
            }
            button {
                class: "ml-auto flex h-7 min-w-6 flex-1 items-center justify-end",
                r#type: "button",
                disabled: locked,
                "aria-haspopup": "listbox",
                "aria-expanded": is_open.to_string(),
                "aria-label": format!("{} ({})", f.label, t("order.filter")),
                onclick: { let a = toggle(cx, &f.name); move |_| on.call(a.clone()) },
                {svg_path(CHEVRON, MUTED)}
            }
        }
        if is_open {
            Pop { on_act: on,
                {search(cx, "order.filter", &f.label, Vec::new(), last, 0)}
                // The label grid: a label not chosen has a dashed edge, a chosen one its colour, no tick.
                div { class: "flex max-h-64 flex-wrap gap-2 overflow-y-auto p-1", role: "listbox", "aria-multiselectable": "true",
                    for c in shown {
                        {
                            let on_now = ticked.contains(&c.value);
                            let (n, v) = (name.clone(), c.value.clone());
                            rsx! {
                                button {
                                    key: "{c.value}",
                                    class: if on_now { "rounded-lg" } else { "rounded-lg border border-dashed border-[var(--text-muted)] text-xs px-2.5 py-0.5" },
                                    r#type: "button",
                                    role: "option",
                                    "aria-selected": on_now.to_string(),
                                    "data-role": "order-label",
                                    onclick: move |_| on.call(Act::Toggle(n.clone(), v.clone())),
                                    if on_now { {choice_pill(f, &c.value)} } else { {c.label.clone()} }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn person_cell(cx: &Cx, f: &Field, locked: bool, dirty: bool) -> Element {
    let (on, name) = (cx.on_act, f.name.clone());
    let ticked = many(cx.edit.value(f));
    let several = cx.doc.many.contains(&f.name);
    let shown: Vec<&FormChoice> = f
        .choices
        .iter()
        .filter(|c| fits(c, cx.filter))
        .take(8)
        .collect();
    let step = {
        let name = name.clone();
        move |v: String, ticked: Vec<String>| {
            if several {
                on.call(Act::Toggle(name.clone(), v));
            } else {
                let now = if ticked.contains(&v) {
                    Vec::new()
                } else {
                    vec![v]
                };
                on.call(Act::Set(name.clone(), FieldValue::Many(now)));
                on.call(Act::Open(None));
            }
        }
    };
    let at = cx.active.min(shown.len().saturating_sub(1));
    let n_rows = shown.len();
    let first: Vec<Act> = match shown.get(at) {
        Some(c) if several => vec![Act::Toggle(name.clone(), c.value.clone())],
        Some(c) => vec![
            Act::Set(name.clone(), FieldValue::Many(vec![c.value.clone()])),
            Act::Open(None),
        ],
        None => Vec::new(),
    };
    let is_open = cx.open.as_deref() == Some(f.name.as_str());
    rsx! {
        div {
            class: format!("{BOX} flex-wrap {}", if dirty { DIRTY } else { OFF }),
            role: "group",
            "aria-label": f.label.clone(),
            "data-role": "order-person",
            for v in ticked.iter() {
                span { key: "{v}", class: "inline-flex items-center gap-1",
                    {person(f.choices.iter().find(|c| &c.value == v).map_or(v.as_str(), |c| c.label.as_str()), None)}
                    if several {
                        button {
                            class: "rounded text-xs text-[var(--text-muted)] hover:text-[var(--text)] disabled:hidden",
                            r#type: "button",
                            disabled: locked,
                            "aria-label": format!("{} {v}", t("order.remove")),
                            onclick: { let (n, v) = (name.clone(), v.clone()); move |_| on.call(Act::Toggle(n.clone(), v.clone())) },
                            "×"
                        }
                    }
                }
            }
            button {
                class: format!("flex h-7 min-w-6 flex-1 items-center justify-between gap-2 text-left {MUTED}"),
                r#type: "button",
                disabled: locked,
                "aria-haspopup": "listbox",
                "aria-expanded": is_open.to_string(),
                "aria-label": format!("{} ({})", f.label, t("order.filter")),
                onclick: { let a = toggle(cx, &f.name); move |_| on.call(a.clone()) },
                span { class: "truncate",
                    if ticked.is_empty() { {t("order.enter_person")} }
                }
                {svg_path(CHEVRON, "")}
            }
        }
        if is_open {
            Pop { on_act: on,
                // Names only, as in the @ list (item 22): no title, no column.
                {search(cx, "order.enter_person", &f.label, first, None, n_rows)}
                ul { role: "listbox", class: "relative flex max-h-64 flex-col overflow-y-auto", "data-role": "order-people",
                    {bar(at)}
                    for (i, c) in shown.into_iter().enumerate() {
                        {
                            let on_now = ticked.contains(&c.value);
                            let (v, t2) = (c.value.clone(), ticked.clone());
                            let step = step.clone();
                            let (before, mid, after) = split_match(&c.label, cx.filter);
                            rsx! {
                                li { key: "{c.value}", role: "option", class: "relative", "aria-selected": on_now.to_string(), onmousemove: move |_| on.call(Act::Active(i)),
                                    button {
                                        class: "flex h-8 w-full items-center gap-2 rounded-lg px-2 text-left text-sm",
                                        r#type: "button",
                                        onclick: move |_| step(v.clone(), t2.clone()),
                                        span { class: "flex h-6 w-6 shrink-0 items-center justify-center rounded-lg border border-[var(--border-c)] text-[10px] font-semibold", "aria-hidden": "true", {initials(&c.label)} }
                                        span { class: "min-w-0 flex-1 truncate",
                                            "{before}"
                                            b { "{mid}" }
                                            "{after}"
                                        }
                                        if on_now {
                                            span { class: "text-[var(--accent-c)]", {svg_path("M5 12l5 5 9-10", "")} }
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

const WEEK: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

fn calendar(cx: &Cx, f: &Field) -> Element {
    let (on, name) = (cx.on_act, f.name.clone());
    let today = chrono::Local::now().date_naive();
    let chosen = match cx.edit.value(f) {
        FieldValue::Date(d) => Some(*d),
        FieldValue::DateTime(d) => Some(d.date()),
        _ => None,
    };
    let cur = cx.cursor.or(chosen).unwrap_or(today);
    let grid = month_grid(cur);
    let (row, col) = grid
        .iter()
        .enumerate()
        .find_map(|(r, w)| w.iter().position(|d| *d == cur).map(|c| (r, c)))
        .unwrap_or((0, 0));
    let set = {
        let (n, kind, old) = (name.clone(), f.kind, cx.edit.value(f).clone());
        move |d: Option<NaiveDate>| {
            let v = match (d, kind, &old) {
                (None, ..) => FieldValue::Empty,
                (Some(d), FieldKind::DateTime, FieldValue::DateTime(o)) => {
                    FieldValue::DateTime(d.and_time(o.time()))
                }
                (Some(d), FieldKind::DateTime, _) => {
                    FieldValue::DateTime(d.and_time(chrono::NaiveTime::MIN))
                }
                (Some(d), ..) => FieldValue::Date(d),
            };
            on.call(Act::Set(n.clone(), v));
            on.call(Act::Open(None));
        }
    };
    let slide = match cx.slide.signum() {
        1 => "ahw-slide-l",
        -1 => "ahw-slide-r",
        _ => "",
    };
    let key = move |e: KeyboardEvent| {
        use chrono::Days;
        let to = match e.key() {
            Key::ArrowLeft => Some((cur - Days::new(1), 0)),
            Key::ArrowRight => Some((cur + Days::new(1), 0)),
            Key::ArrowUp => Some((cur - Days::new(7), 0)),
            Key::ArrowDown => Some((cur + Days::new(7), 0)),
            Key::PageUp => Some((add_months(cur, -1), -1)),
            Key::PageDown => Some((add_months(cur, 1), 1)),
            _ => None,
        };
        (to, e.key())
    };
    let set_key = set.clone();
    rsx! {
        Pop { on_act: on, class: "w-[18rem]",
            div {
                class: "outline-none",
                tabindex: "0",
                "data-role": "order-calendar",
                onmounted: focus_on_mount,
                onkeydown: move |e: KeyboardEvent| {
                    let (to, k) = key(e.clone());
                    if let Some((d, s)) = to {
                        e.prevent_default();
                        let s = if s == 0 && d.month() != cur.month() { if d > cur { 1 } else { -1 } } else { s };
                        on.call(Act::Cursor(d, s));
                    } else if k == Key::Enter {
                        e.prevent_default();
                        set_key(Some(cur));
                    }
                },
                div { class: "mb-1 flex items-center justify-between px-1",
                    button {
                        class: "rounded-lg p-1.5 hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "aria-label": t("order.prev_month"),
                        onclick: move |_| on.call(Act::Cursor(add_months(cur, -1), -1)),
                        {svg_path("M15 6l-6 6 6 6", "")}
                    }
                    span { class: "text-sm font-semibold", "aria-live": "polite", "Tháng {cur.month()} {cur.year()}" }
                    button {
                        class: "rounded-lg p-1.5 hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "aria-label": t("order.next_month"),
                        onclick: move |_| on.call(Act::Cursor(add_months(cur, 1), 1)),
                        {svg_path("M9 6l6 6-6 6", "")}
                    }
                }
                div { class: "grid grid-cols-7 text-center text-xs text-[var(--text-muted)]",
                    for w in WEEK {
                        span { key: "{w}", class: "h-7 leading-7", {w} }
                    }
                }
                div { key: "{cur.year()}-{cur.month()}", class: format!("relative {slide}"),
                    // The ring slides to the day that was pressed, with the same spring as the lists.
                    span {
                        class: format!("{SPRING} pointer-events-none absolute left-0 top-0 h-9 w-[calc(100%/7)] rounded-full ring-2 ring-[var(--accent-c)] transition-transform duration-[350ms] motion-reduce:transition-none"),
                        style: format!("transform:translate({}%,{}px)", col * 100, row * 36),
                        "data-role": "calendar-ring",
                        "aria-hidden": "true",
                    }
                    div { class: "grid grid-cols-7",
                        for d in grid.iter().flatten() {
                            {
                                let d = *d;
                                let set = set.clone();
                                let other = d.month() != cur.month();
                                rsx! {
                                    button {
                                        key: "{d}",
                                        class: format!("relative h-9 rounded-full text-sm hover:bg-[var(--hover-bg)] {}", if other { MUTED } else { "" }),
                                        r#type: "button",
                                        "aria-label": fmt_day(d, cx.fmt),
                                        "aria-pressed": (chosen == Some(d)).to_string(),
                                        "data-today": (d == today).then_some("true"),
                                        onclick: move |_| set(Some(d)),
                                        "{d.day()}"
                                        if d == today {
                                            span { class: "absolute bottom-1 left-1/2 h-1 w-1 -translate-x-1/2 rounded-full bg-[var(--accent-c)]" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "mt-1 flex justify-between border-t border-[var(--border-c)] pt-2 text-sm",
                    button {
                        class: "rounded-lg px-2 py-1 hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        onclick: { let set = set.clone(); move |_| set(Some(today)) },
                        {t("order.today")}
                    }
                    button {
                        class: "rounded-lg px-2 py-1 hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        onclick: move |_| set(None),
                        {t("order.clear")}
                    }
                }
            }
        }
    }
}

fn date_cell(cx: &Cx, f: &Field, locked: bool, dirty: bool) -> Element {
    let (on, name) = (cx.on_act, f.name.clone());
    let v = cx.edit.value(f);
    let (day, time) = match v {
        FieldValue::Date(d) => (Some(*d), None),
        FieldValue::DateTime(d) => (Some(d.date()), Some(d.format("%H:%M").to_string())),
        _ => (None, None),
    };
    let is_open = cx.open.as_deref() == Some(f.name.as_str());
    rsx! {
        div { class: "flex flex-wrap gap-2",
            button {
                class: format!("{BOX} flex-1 {}", if dirty { DIRTY } else { OFF }),
                r#type: "button",
                disabled: locked,
                "aria-haspopup": "dialog",
                "aria-expanded": is_open.to_string(),
                "aria-label": f.label.clone(),
                "data-role": "order-date",
                onclick: { let a = toggle(cx, &f.name); move |_| on.call(a.clone()) },
                match day {
                    Some(d) => rsx! { span { {fmt_day(d, cx.fmt)} } },
                    None => rsx! { span { class: MUTED, {t("order.enter_date")} } },
                }
            }
            if f.kind == FieldKind::DateTime {
                input {
                    class: format!("{BOX} w-32 flex-none {OFF}"),
                    r#type: "time",
                    value: time.unwrap_or_default(),
                    disabled: locked || day.is_none(),
                    readonly: cx.wait,
                    "aria-label": format!("{} ({})", f.label, t("order.time")),
                    oninput: move |e| on.call(Act::Time(name.clone(), e.value())),
                }
            }
        }
        if is_open {
            {calendar(cx, f)}
        }
    }
}

fn text_cell(cx: &Cx, f: &Field, locked: bool, dirty: bool) -> Element {
    let (on, name) = (cx.on_act, f.name.clone());
    let kind = f.kind;
    let value = match cx.edit.value(f) {
        FieldValue::Text(s) => s.clone(),
        FieldValue::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{n:.0}"),
        FieldValue::Number(n) => n.to_string(),
        _ => String::new(),
    };
    let class = format!("{BOX} {}", if dirty { DIRTY } else { OFF });
    let required = f.required.then_some("true");
    let bad = cx.edit.missing.contains(&f.name).then_some("true");
    let put = move |raw: String| {
        if let Some(v) = ahw_core::order_window::from_text(kind, &raw) {
            on.call(Act::Set(name.clone(), v));
        }
    };
    match kind {
        FieldKind::Multiline => rsx! {
            textarea {
                class: format!("{class} min-h-[7.5rem] resize-y"),
                rows: "5",
                value,
                disabled: locked,
                readonly: cx.wait,
                placeholder: t("order.enter_value"),
                "aria-label": f.label.clone(),
                "aria-required": required,
                "aria-invalid": bad,
                oninput: move |e| put(e.value()),
            }
        },
        _ => rsx! {
            input {
                class,
                // A text box, not `number`: "-" or "1e" is kept as typed until it is a number.
                r#type: "text",
                inputmode: if kind == FieldKind::Number { "decimal" } else { "text" },
                value,
                disabled: locked,
                readonly: cx.wait,
                placeholder: if kind == FieldKind::Number { t("order.enter_number") } else { t("order.enter_value") },
                "aria-label": f.label.clone(),
                "aria-required": required,
                "aria-invalid": bad,
                oninput: move |e| put(e.value()),
            }
        },
    }
}

fn cell(cx: &Cx, f: &Field, delay: usize) -> Element {
    let locked = !cx.doc.can_edit || !f.editable || cx.stale;
    let dirty = cx.edit.changed(f);
    let wide = matches!(f.kind, FieldKind::Multiline);
    // The cell with a list open paints above the cells after it (each has its own stacking context).
    let lifted = cx.open.as_deref() == Some(f.name.as_str());
    let body = match f.kind {
        FieldKind::Choice => choice_cell(cx, f, locked, dirty),
        FieldKind::MultiChoice => multi_cell(cx, f, locked, dirty),
        FieldKind::Person => person_cell(cx, f, locked, dirty),
        FieldKind::Date | FieldKind::DateTime => date_cell(cx, f, locked, dirty),
        _ => text_cell(cx, f, locked, dirty),
    };
    rsx! {
        div {
            class: format!("{} relative flex min-w-0 flex-col gap-1.5 {} {}", if cx.still { "" } else { "ahw-reveal" }, if wide { "row-span-2" } else { "" }, if lifted { "z-30" } else { "" }),
            style: format!("animation-delay:{}ms", delay * 35),
            "data-field": f.name.clone(),
            "data-kind": kind_name(f.kind),
            "data-changed": dirty.then_some("true"),
            "aria-disabled": cx.wait.then_some("true"),
            div { class: "flex min-w-0 items-center gap-1.5 text-xs font-bold uppercase text-[var(--text)]",
                span { class: "text-[var(--text-muted)]", {icon(f.icon)} }
                span { class: "truncate", title: f.label.clone(), "data-role": "form-label",
                    {f.label.clone()}
                    if f.required { " *" }
                }
                if dirty {
                    span { class: "h-1.5 w-1.5 shrink-0 rounded-full bg-[var(--accent-c)]", role: "img", "aria-label": t("order.changed"), "data-role": "changed-dot" }
                }
            }
            {body}
            if cx.edit.missing.contains(&f.name) {
                p { class: "text-xs text-[var(--err)]", role: "alert", {t("plugintab.err.required")} }
            }
        }
    }
}

const GRID: &str = "grid grid-cols-1 gap-x-4 gap-y-4 [@container(min-width:520px)]:grid-cols-2 [@container(min-width:780px)]:grid-cols-3 [@container(min-width:990px)]:grid-cols-4";

fn skeleton(seen: &[(String, Vec<String>)]) -> Element {
    let blank: Vec<(String, Vec<String>)> = vec![(String::new(), vec![String::new(); 8]); 2];
    let sections = if seen.is_empty() { &blank[..] } else { seen };
    rsx! {
        for (g, (title, labels)) in sections.iter().enumerate() {
            section { key: "{g}", class: "flex flex-col gap-3", "data-role": "skeleton-group",
                if title.is_empty() {
                    div { class: "ahw-skel h-4 w-32" }
                } else {
                    h2 { class: "text-sm font-bold uppercase", {title.clone()} }
                }
                div { class: GRID,
                    for (i, l) in labels.iter().enumerate() {
                        div { key: "{i}", class: "flex flex-col gap-1.5", "data-role": "skeleton-cell",
                            if l.is_empty() {
                                div { class: "ahw-skel h-3 w-24" }
                            } else {
                                span { class: "truncate text-xs font-bold uppercase", {l.clone()} }
                            }
                            div { class: "ahw-skel h-9 w-full" }
                        }
                    }
                }
            }
        }
    }
}

fn card(
    f: &AttachFile,
    state: &str,
    can: bool,
    now_ms: u64,
    d: &Display,
    on: EventHandler<Act>,
    n: usize,
) -> Element {
    let (ext, color) = ext_tone(&f.name);
    let sub = [size_text(f.size), when_text(f, now_ms, d)]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let (open, del) = (f.key.clone(), f.name.clone());
    rsx! {
        li {
            key: "{f.name}",
            class: format!("{state} flex h-[52px] w-full max-w-[320px] items-center gap-3 rounded-xl border border-[var(--border-c)] bg-[var(--surface)] px-2"),
            "data-role": "order-file",
            div {
                class: "flex h-9 w-9 shrink-0 items-center justify-center rounded-lg text-[10px] font-bold text-white",
                style: format!("background-color:{color}"),
                "aria-hidden": "true",
                {ext}
            }
            div { class: "min-w-0 flex-1",
                button {
                    class: "block max-w-full truncate text-left text-sm text-[var(--accent-c)] hover:underline",
                    r#type: "button",
                    title: f.name.clone(),
                    onclick: move |_| on.call(Act::OpenFile(open.clone())),
                    {f.name.clone()}
                }
                p { class: "truncate text-xs text-[var(--text-muted)]", {sub} }
            }
            button {
                id: "ahw-trash-{n}",
                class: "rounded-lg p-1.5 text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)] disabled:hidden",
                r#type: "button",
                disabled: !can,
                title: t("order.delete_file"),
                "aria-label": format!("{} {}", t("order.delete_file"), f.name),
                "data-role": "order-file-delete",
                onclick: move |_| {
                    on.call(Act::Remove(del.clone()));
                    let _ = document::eval("setTimeout(()=>document.getElementById('ahw-undo')?.focus(),60)");
                },
                {svg_path("M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14M10 11v5M14 11v5", "")}
            }
        }
    }
}

fn attachments(
    files: &Files,
    uploading: &[String],
    can: bool,
    restored: &str,
    d: &Display,
    // Being read: at first, or again over the ones on screen.
    (wait, still): (bool, bool),
    on: EventHandler<Act>,
) -> Element {
    let now_ms = u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap_or(0);
    // The file being deleted stays in its place while it shrinks away, so the ones after it slide over it.
    let mut rows: Vec<(&AttachFile, &str)> = files
        .list
        .iter()
        .map(|f| {
            (
                f,
                if f.name == restored {
                    "ahw-back"
                } else if still && !f.fresh {
                    ""
                } else {
                    "ahw-reveal"
                },
            )
        })
        .collect();
    if let Some(p) = &files.pending {
        rows.insert(p.at.min(rows.len()), (&p.file, "ahw-leave"));
    }
    let empty = rows.is_empty() && uploading.is_empty();
    rsx! {
        section {
            class: "flex flex-col gap-2",
            "data-role": "order-attachments",
            ondragover: move |e| e.prevent_default(),
            ondrop: move |e| {
                e.prevent_default();
                if can {
                    on.call(Act::AddFiles(e.data_transfer().files().iter().map(|f| f.path()).collect()));
                }
            },
            h2 { class: "flex items-center gap-1.5 text-xs font-bold uppercase",
                span { class: "text-[var(--text-muted)]", {icon(ahw_core::plugin_tab::FormIcon::Files)} }
                {t("order.attach")}
            }
            ul { class: "flex max-h-[7.5rem] flex-wrap gap-2 overflow-y-auto", "data-role": "order-file-list",
                for (i, (f, state)) in rows.iter().enumerate() {
                    {card(f, state, can, now_ms, d, on, i)}
                }
                for name in uploading {
                    li { key: "up-{name}", class: "flex h-[52px] w-full max-w-[320px] flex-col justify-center gap-1.5 overflow-hidden rounded-xl border border-[var(--border-c)] px-3", "data-role": "order-upload",
                        span { class: "truncate text-sm", {name.clone()} }
                        div { class: "h-1 w-full overflow-hidden rounded bg-[var(--hover-bg)]", role: "progressbar", "aria-label": t("order.uploading"),
                            div { class: "ahw-indet h-full w-1/4 rounded bg-[var(--accent-c)]" }
                        }
                    }
                }
            }
            if empty && wait && !still {
                div { class: "ahw-skel h-[52px] w-full max-w-[320px]", "data-role": "order-files-loading" }
            } else if empty {
                p { class: "text-sm text-[var(--text-muted)]", {t("order.no_files")} }
            }
            if can {
                button {
                    class: "flex h-[52px] w-full max-w-[320px] items-center justify-center rounded-xl border border-dashed border-[var(--text-muted)] text-xl text-[var(--accent-c)] hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    title: t("order.add_file"),
                    "aria-label": t("order.add_file"),
                    "data-role": "order-add-file",
                    "aria-disabled": wait.then_some("true"),
                    onclick: move |_| on.call(Act::PickFiles),
                    "+"
                }
            }
        }
    }
}

/// The button that brings a deleted file back, with its five-second ring (item 18.6).
fn undo(files: &Files, on: EventHandler<Act>) -> Element {
    let Some(p) = &files.pending else {
        return rsx! {};
    };
    let secs = p.left_ms.div_ceil(1000);
    let play = if p.paused { "paused" } else { "running" };
    let name = p.file.name.clone();
    rsx! {
        button {
            id: "ahw-undo",
            key: "{name}",
            class: "ahw-undo absolute bottom-20 left-1/2 z-40 flex items-center gap-2 rounded-xl bg-[var(--surface)] px-4 py-2.5 text-sm font-semibold shadow-lg ring-1 ring-[var(--border-c)]",
            r#type: "button",
            "data-role": "order-undo",
            onmouseenter: move |_| on.call(Act::Pause(true)),
            onmouseleave: move |_| on.call(Act::Pause(false)),
            onfocus: move |_| on.call(Act::Pause(true)),
            onblur: move |_| on.call(Act::Pause(false)),
            onclick: move |_| {
                on.call(Act::Undo);
                let _ = document::eval("document.getElementById('ahw-trash-0')?.focus()");
            },
            svg { class: "h-6 w-6", view_box: "0 0 24 24", "aria-hidden": "true",
                circle { cx: "12", cy: "12", r: "7", fill: "none", stroke: "var(--border-c)", stroke_width: "2" }
                circle {
                    cx: "12", cy: "12", r: "7", fill: "none", stroke: "var(--accent-c)", stroke_width: "2",
                    stroke_dasharray: "44", transform: "rotate(-90 12 12)",
                    style: format!("animation:ahw-ring {}ms linear forwards;animation-play-state:{play}", ahw_core::order_window::UNDO_MS),
                }
                text { x: "12", y: "15.5", text_anchor: "middle", font_size: "9", fill: "currentColor", "{secs}" }
            }
            {t("order.undo")}
            {svg_path("M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3", "")}
        }
    }
}

fn confirm(on: EventHandler<Act>) -> Element {
    rsx! {
        div { class: "fixed inset-0 z-50 flex items-center justify-center bg-black/50", "data-role": "order-confirm-backdrop",
            div {
                class: "ahw-pop w-[22rem] max-w-[92vw] rounded-xl bg-[var(--surface)] p-5 shadow-lg ring-1 ring-[var(--border-c)]",
                role: "alertdialog",
                "aria-modal": "true",
                "aria-labelledby": "order-confirm-title",
                "aria-describedby": "order-confirm-text",
                onkeydown: move |e| {
                    if is_esc(&e) {
                        e.stop_propagation();
                        on.call(Act::Keep);
                    }
                },
                h2 { id: "order-confirm-title", class: "text-base font-semibold", {t("order.close_title")} }
                p { id: "order-confirm-text", class: "mt-1 text-sm text-[var(--text-muted)]", {t("order.close_text")} }
                div { class: "mt-4 flex justify-end gap-2",
                    button {
                        class: "rounded-lg border border-[var(--border-c)] px-3 py-1.5 text-sm hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "order-discard",
                        onclick: move |_| on.call(Act::Discard),
                        {t("order.discard")}
                    }
                    button {
                        class: "rounded-lg bg-[var(--accent-c)] px-3 py-1.5 text-sm font-semibold text-[var(--accent-fg)]",
                        r#type: "button",
                        "data-role": "order-keep",
                        onmounted: focus_on_mount,
                        onclick: move |_| on.call(Act::Keep),
                        {t("order.keep")}
                    }
                }
            }
        }
    }
}

fn win_button(
    label: &'static str,
    role: &'static str,
    hover: &'static str,
    d: &'static str,
    act: Act,
    on: EventHandler<Act>,
) -> Element {
    rsx! {
        button {
            class: format!("inline-flex h-8 w-8 items-center justify-center rounded-md text-[var(--text-muted)] {hover}"),
            r#type: "button",
            "aria-label": t(label),
            title: t(label),
            "data-role": role,
            onclick: move |_| on.call(act.clone()),
            {svg_path(d, "")}
        }
    }
}

#[derive(Props, Clone, PartialEq)]
pub struct ViewProps {
    pub title: String,
    pub load: Load,
    #[props(default)]
    pub edit: OrderEdit,
    #[props(default)]
    pub files: Files,
    #[props(default)]
    pub uploading: Vec<String>,
    #[props(default)]
    pub status: Option<(bool, String)>,
    #[props(default)]
    pub saving: bool,
    #[props(default)]
    pub ask: bool,
    #[props(default)]
    pub open: Option<String>,
    #[props(default)]
    pub filter: String,
    #[props(default)]
    pub cursor: Option<NaiveDate>,
    #[props(default)]
    pub slide: i8,
    #[props(default)]
    pub active: usize,
    /// The grey blocks that fade away over the real form just after the load (item 17.3).
    #[props(default)]
    pub veil: Option<Vec<(String, Vec<String>)>>,
    #[props(default)]
    pub restored: String,
    #[props(default)]
    pub announce: String,
    /// The order whose chat column (A8) fills the 360 px slot; `None` leaves the slot to the grey blocks.
    #[props(default)]
    pub chat: Option<crate::order_window::OrderOpen>,
    /// Each new number brings the AI tab to the front.
    #[props(default)]
    pub show_ai: u32,
    /// The cells, and the files, are being read again: what is on screen can be looked at only.
    #[props(default)]
    pub wait_cells: bool,
    #[props(default)]
    pub wait_files: bool,
    /// The list of files could not be read again.
    #[props(default)]
    pub files_old: bool,
    /// When the order on screen was read.
    #[props(default)]
    pub read_at: Option<u64>,
    /// Why the order on screen could not be read again.
    #[props(default)]
    pub stale: Option<String>,
    /// The order came from the copy on this computer.
    #[props(default)]
    pub still: bool,
    /// A copy is about to show: no grey blocks for that moment.
    #[props(default)]
    pub quiet: bool,
    /// Files with a newer version that waits until the AI stops.
    #[props(default)]
    pub files_wait: Vec<String>,
    pub on_act: EventHandler<Act>,
}

/// Whether `act` has to wait for the cells or the files that are being read (A6).
pub fn held(act: &Act, wait_cells: bool, wait_files: bool) -> bool {
    match act {
        Act::Set(..) | Act::Time(..) | Act::Toggle(..) | Act::Open(Some(_)) | Act::Save => {
            wait_cells
        }
        Act::Remove(_) | Act::AddFiles(_) | Act::PickFiles => wait_files,
        _ => false,
    }
}

/// The code the thread buttons carry: "Re: <code>".
fn chat_code(load: &Load, o: &crate::order_window::OrderOpen) -> String {
    match load {
        Load::Ready(d) if !d.code.is_empty() => d.code.clone(),
        _ if !o.code.is_empty() => o.code.clone(),
        _ => o.id.clone(),
    }
}

/// The whole window: title bar, form (or the grey blocks), the chat column's place, and the footer.
#[allow(non_snake_case)]
pub fn OrderView(p: ViewProps) -> Element {
    let on = p.on_act;
    let display = use_display();
    let fmt = display.date;
    let busy = matches!(p.load, Load::Loading(_));
    let mut ai_on = use_signal(|| false);
    // The AI waits for the PO; under 1000 px the column opens over the form.
    let mut ai_wait = use_signal(|| false);
    let mut narrow = use_signal(|| false);
    let mut shown_ai = use_signal(|| 0u32);
    if p.show_ai != *shown_ai.peek() {
        shown_ai.set(p.show_ai);
        ai_on.set(true);
        narrow.set(true);
    }
    let mut refresh_seq = use_signal(|| 0u32);
    let mut chat_busy = use_signal(|| false);
    // The chat of an order that is gone went away in the middle of its read.
    let turning = p.wait_cells || p.wait_files || chat_busy() && p.chat.is_some();
    let reload = match p.read_at {
        Some(at) if turning || p.stale.is_some() => {
            t("order.kept").replace("{at}", &crate::order_beat::clock(at))
        }
        _ => t("order.reload").to_owned(),
    };
    let ai_tab = match &p.load {
        Load::Ready(d) => d.tabs.iter().find(|x| x.frame == "job"),
        _ => None,
    };
    let (editable, dirty, can_files) = match &p.load {
        Load::Ready(d) => {
            let can = d.can_edit && p.stale.is_none();
            (can, p.edit.dirty(&d.form), can && !p.files_old)
        }
        _ => (false, false, false),
    };
    rsx! {
        div {
            class: "relative flex h-screen w-screen flex-col overflow-hidden bg-[var(--bg)] text-[var(--text)]",
            "data-role": "order-window",
            onkeydown: move |e: KeyboardEvent| {
                let ctrl = e.modifiers().contains(Modifiers::CONTROL);
                if ctrl && matches!(e.key(), Key::Character(ref c) if c.eq_ignore_ascii_case("s")) {
                    e.prevent_default();
                    on.call(Act::Save);
                } else if is_esc(&e) {
                    on.call(Act::Close);
                }
            },
            header {
                class: "flex h-10 shrink-0 select-none items-center justify-between gap-2 border-b border-[var(--border-c)] bg-[var(--surface)] px-3",
                "data-role": "title-bar",
                onmousedown: move |e: MouseEvent| {
                    if e.trigger_button() == Some(dioxus::html::input_data::MouseButton::Primary) {
                        on.call(Act::Drag);
                    }
                },
                ondoubleclick: move |_| on.call(Act::Maximize),
                span { class: "truncate text-sm font-semibold", "data-role": "order-title", {p.title.clone()} }
                div {
                    class: "flex shrink-0 items-center gap-1",
                    onmousedown: |e: MouseEvent| e.stop_propagation(),
                    ondoubleclick: |e: MouseEvent| e.stop_propagation(),
                    if let Some(tab) = ai_tab {
                        button {
                            class: "flex h-7 items-center justify-center rounded-md px-2 text-xs font-semibold hover:bg-[var(--hover-bg)] min-[1000px]:hidden",
                            r#type: "button",
                            "aria-pressed": narrow().to_string(),
                            "data-role": "ai-narrow",
                            onclick: move |_| {
                                let open = !narrow();
                                narrow.set(open);
                                if open {
                                    ai_on.set(true);
                                }
                            },
                            {tab.label.clone()}
                            if ai_wait() {
                                span { class: "ml-1 text-[var(--warn)]", "aria-label": t("order.ai.tab_wait_label"), {t("order.ai.tab_wait")} }
                            }
                        }
                    }
                    button {
                        class: "flex h-7 w-7 items-center justify-center rounded-md text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]",
                        r#type: "button",
                        title: reload.clone(),
                        "aria-label": t("order.reload"),
                        "aria-busy": turning.to_string(),
                        "data-role": "order-reload",
                        onclick: move |_| {
                            if !turning {
                                on.call(Act::Retry);
                                *refresh_seq.write() += 1;
                            }
                        },
                        svg { class: if turning { "h-4 w-4 ahw-spin" } else { "h-4 w-4" }, view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
                            path { d: "M21 12a9 9 0 1 1-2.64-6.36L21 8" }
                            path { d: "M21 3v5h-5" }
                        }
                    }
                    {win_button("win.minimize", "win-minimize", "hover:bg-[var(--hover-bg)] hover:text-[var(--text)]", "M5 12h14", Act::Minimize, on)}
                    {win_button("win.maximize", "win-maximize", "hover:bg-[var(--hover-bg)] hover:text-[var(--text)]", "M6 6h12v12H6z", Act::Maximize, on)}
                    {win_button("win.close", "win-close", "hover:bg-[var(--err)] hover:text-white", "M18 6 6 18M6 6l12 12", Act::Close, on)}
                }
            }
            div { class: "flex min-h-0 flex-1",
                div {
                    class: "relative min-w-0 flex-1 overflow-y-auto p-6 [container-type:inline-size]",
                    "aria-busy": busy.to_string(),
                    "data-role": "order-form",
                    h1 { class: "mb-5 text-lg font-bold", {p.title.clone()} }
                    match &p.load {
                        Load::Loading(_) if p.quiet => rsx! {},
                        Load::Loading(seen) => skeleton(seen),
                        Load::Failed(why) => rsx! {
                            div { class: "flex flex-col items-start gap-3", role: "alert", "data-role": "order-error",
                                p { class: "text-sm text-[var(--err)]", {t("order.load_error")} ": " {why.clone()} }
                                button {
                                    class: "rounded-lg border border-[var(--border-c)] px-3 py-1.5 text-sm hover:bg-[var(--hover-bg)]",
                                    r#type: "button",
                                    onclick: move |_| on.call(Act::Retry),
                                    {t("order.retry")}
                                }
                            }
                        },
                        Load::Ready(doc) => {
                            let cx = Cx { doc, edit: &p.edit, fmt, open: &p.open, filter: &p.filter, cursor: p.cursor, slide: p.slide, active: p.active, stale: p.stale.is_some(), wait: p.wait_cells, still: p.still, on_act: on };
                            // Each cell opens after the one before (item 17.3): its place in the whole form.
                            let starts: Vec<usize> = doc.form.groups.iter().scan(0, |acc, g| { let at = *acc; *acc += g.fields.len(); Some(at) }).collect();
                            rsx! {
                                if let (Some(why), Some(at)) = (&p.stale, p.read_at) {
                                    p { class: "mb-4 rounded-lg border border-[var(--warn)] bg-[var(--surface)] px-3 py-2 text-sm", role: "status", "data-role": "order-stale",
                                        {crate::plugin_tab::not_fresh(at)} ". {why}"
                                    }
                                }
                                if !doc.can_edit {
                                    p { class: "mb-4 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-2 text-sm text-[var(--text-muted)]", role: "note", "data-role": "order-readonly",
                                        {doc.note.clone().unwrap_or_else(|| t("order.readonly").to_owned())}
                                    }
                                }
                                div { class: "flex flex-col gap-8",
                                    for (g, group) in doc.form.groups.iter().enumerate() {
                                        section { key: "{g}", class: "flex flex-col gap-3", "data-role": "form-group",
                                            if !group.title.is_empty() {
                                                h2 { class: "text-sm font-bold uppercase", {group.title.clone()} }
                                            }
                                            div { class: GRID,
                                                for (i, f) in group.fields.iter().enumerate() {
                                                    {cell(&cx, f, starts[g] + i)}
                                                }
                                            }
                                        }
                                    }
                                    {attachments(&p.files, &p.uploading, can_files, &p.restored, &display, (p.wait_files, p.still), on)}
                                    if !p.files_wait.is_empty() {
                                        p { class: "text-sm text-[var(--warn)]", role: "status", "data-role": "order-files-wait",
                                            {t("order.files_wait").replace("{names}", &p.files_wait.join(", "))}
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if let Some(seen) = &p.veil {
                        div { class: "ahw-fadeout pointer-events-none absolute inset-0 overflow-hidden bg-[var(--bg)] p-6", "aria-hidden": "true", "data-role": "order-veil",
                            h1 { class: "mb-5 text-lg font-bold", {p.title.clone()} }
                            {skeleton(seen)}
                        }
                    }
                }
                // The chat column of A8 (items 21 to 23) goes here: 360 px, hidden under 1000 px.
                aside {
                    class: if narrow() { "absolute bottom-14 left-0 right-0 top-10 z-30 flex shrink-0 flex-col gap-4 bg-[var(--surface)] p-4 min-[1000px]:static min-[1000px]:w-[360px] min-[1000px]:border-l min-[1000px]:border-[var(--border-c)]" } else { "hidden w-[360px] shrink-0 flex-col gap-4 border-l border-[var(--border-c)] bg-[var(--surface)] p-4 min-[1000px]:flex" },
                    "aria-label": t("order.chat"),
                    "data-role": "chat-slot",
                    // G17 A10: the plugin-declared `job` frame is a tab beside the chat.
                    if let Some(tab) = ai_tab {
                        div { class: "flex shrink-0 gap-2", role: "tablist", "data-role": "col-tabs",
                            button { class: if ai_on() { "rounded-lg border border-[var(--border-c)] px-3 py-1 text-xs font-semibold" } else { "rounded-lg border border-[var(--accent-c)] px-3 py-1 text-xs font-semibold" }, role: "tab", "aria-selected": (!ai_on()).to_string(), "data-role": "col-tab-chat", onclick: move |_| ai_on.set(false), {t("order.chat")} }
                            button { class: if ai_on() { "rounded-lg border border-[var(--accent-c)] px-3 py-1 text-xs font-semibold" } else { "rounded-lg border border-[var(--border-c)] px-3 py-1 text-xs font-semibold" }, role: "tab", "aria-selected": ai_on().to_string(), "data-role": "col-tab-ai", onclick: move |_| ai_on.set(true),
                                {tab.label.clone()}
                                if ai_wait() {
                                    span { class: "ml-1 text-[var(--warn)]", "aria-label": t("order.ai.tab_wait_label"), {t("order.ai.tab_wait")} }
                                }
                            }
                        }
                    }
                    if let (Some(tab), Some(o)) = (ai_tab, &p.chat) {
                        div { class: if ai_on() { "flex min-h-0 flex-1 flex-col" } else { "hidden" },
                            crate::order_ai::AiTab {
                                key: "{tab.name}",
                                o: o.clone(),
                                code: tab.ma_don.clone(),
                                wait: p.wait_cells || p.wait_files || p.files_old || p.stale.is_some(),
                                on_wait: move |w| ai_wait.set(w),
                            }
                        }
                    }
                    div { class: if ai_on() && ai_tab.is_some() { "hidden" } else { "flex min-h-0 flex-1 flex-col" },
                        if let Some(o) = &p.chat {
                            crate::order_chat::ChatPane { o: o.clone(), code: chat_code(&p.load, o), refresh_seq: Some(refresh_seq.into()), on_busy: move |b| chat_busy.set(b) }
                        } else if busy {
                            for (i, w) in [("w-2/3", "w-1/3"), ("w-5/6", "w-1/2"), ("w-3/4", "w-1/4")].iter().enumerate() {
                                div { key: "{i}", class: "flex gap-2",
                                    div { class: "ahw-skel h-9 w-9 shrink-0" }
                                    div { class: "flex flex-1 flex-col gap-1.5 pt-1",
                                        div { class: format!("ahw-skel h-3 {}", w.0) }
                                        div { class: format!("ahw-skel h-3 {}", w.1) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            footer { class: "flex h-14 shrink-0 items-center justify-between gap-3 border-t border-[var(--border-c)] bg-[var(--surface)] px-6",
                span { class: "truncate text-xs text-[var(--text-muted)]", "data-role": "order-hint",
                    match &p.status {
                        Some((err, text)) => rsx! {
                            span { class: if *err { "text-[var(--err)]" } else { "" }, role: if *err { "alert" } else { "status" }, "data-role": "order-status", {text.clone()} }
                        },
                        None => rsx! { {t("order.hint")} },
                    }
                }
                if editable || busy {
                    button {
                        class: if dirty && !p.saving && !p.wait_cells { "rounded-lg bg-[var(--accent-c)] px-5 py-2 text-sm font-semibold text-[var(--accent-fg)]" } else { "cursor-not-allowed rounded-lg bg-[var(--hover-bg)] px-5 py-2 text-sm font-semibold text-[var(--text-muted)]" },
                        r#type: "button",
                        disabled: !dirty || p.saving || p.wait_cells,
                        "aria-busy": p.saving.then_some("true"),
                        "data-role": "order-save",
                        onclick: move |_| on.call(Act::Save),
                        if p.saving { {t("order.saving")} } else { {t("order.save")} }
                    }
                }
            }
            {undo(&p.files, on)}
            span { class: "sr-only", role: "status", "aria-live": "polite", "data-role": "order-live", {p.announce.clone()} }
            if p.ask {
                {confirm(on)}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::order_window::parse_doc;
    use serde_json::json;

    fn doc(can_edit: bool) -> OrderDoc {
        let v = json!({
            "don": { "id": "7", "ma": "AB-7" },
            "form": { "groups": [
                { "title": "OHTA COMPANY", "fields": [
                    { "name": "TT", "label": "Trạng thái", "kind": "choice", "editable": true, "value": "X",
                      "choices": [ { "value": "X", "label": "X", "color": "#F2C94C" }, { "value": "Y", "label": "Y" } ] },
                    { "name": "GC", "label": "Gia công", "kind": "multichoice", "editable": true, "value": ["a"],
                      "choices": [ { "value": "a", "label": "a" }, { "value": "b", "label": "b" } ] },
                    { "name": "NL", "label": "Người làm", "kind": "person", "editable": true, "value": ["Trần Thị B"],
                      "choices": [ { "value": "Trần Thị B", "label": "Trần Thị B" }, { "value": "Lê C", "label": "Lê C" } ] },
                    { "name": "HAN", "label": "Hạn", "kind": "date", "editable": true, "value": "2026-12-25" },
                    { "name": "CC", "label": "Chú ý", "kind": "multiline", "editable": true },
                    { "name": "SL", "label": "Số lượng", "kind": "number", "editable": true, "value": 3 } ] } ] },
            "cot": [ { "ten": "NL", "nhieu": true } ],
            "quyen": { "sua": can_edit }
        });
        parse_doc(&v, std::path::Path::new(".")).expect("doc")
    }

    fn file(n: &str) -> AttachFile {
        AttachFile {
            name: n.into(),
            size: 214_016,
            time: None,
            key: format!("/x/{n}"),
            fresh: false,
        }
    }

    #[derive(Props, Clone, PartialEq)]
    struct H {
        load: Load,
        #[props(default)]
        edit: OrderEdit,
        #[props(default)]
        files: Files,
        #[props(default)]
        ask: bool,
        #[props(default)]
        open: Option<String>,
        #[props(default)]
        status: Option<(bool, String)>,
        #[props(default)]
        active: usize,
        #[props(default)]
        veil: Option<Vec<(String, Vec<String>)>>,
        #[props(default)]
        wait: (bool, bool),
        #[props(default)]
        read_at: Option<u64>,
        #[props(default)]
        stale: Option<String>,
        #[props(default)]
        still: bool,
        #[props(default)]
        quiet: bool,
        #[props(default)]
        files_wait: Vec<String>,
        #[props(default)]
        files_old: bool,
    }

    #[allow(non_snake_case)]
    fn Host(h: H) -> Element {
        rsx! {
            OrderView {
                title: "Đơn AB-7",
                load: h.load,
                edit: h.edit,
                files: h.files,
                ask: h.ask,
                open: h.open,
                status: h.status,
                active: h.active,
                veil: h.veil,
                wait_cells: h.wait.0,
                wait_files: h.wait.1,
                read_at: h.read_at,
                stale: h.stale,
                still: h.still,
                quiet: h.quiet,
                files_wait: h.files_wait,
                files_old: h.files_old,
                on_act: |_| {},
            }
        }
    }

    fn html(h: H) -> String {
        let mut dom = VirtualDom::new_with_props(Host, h);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn ready(can_edit: bool) -> H {
        H {
            load: Load::Ready(Box::new(doc(can_edit))),
            edit: OrderEdit::default(),
            files: Files::default(),
            ask: false,
            open: None,
            status: None,
            active: 0,
            veil: None,
            wait: (false, false),
            read_at: None,
            stale: None,
            still: false,
            quiet: false,
            files_wait: vec![],
            files_old: false,
        }
    }

    fn changed() -> OrderEdit {
        let mut e = OrderEdit::default();
        e.set("CC", FieldValue::Text("mới".into()));
        e
    }

    fn three() -> Files {
        Files {
            list: vec![file("a.pdf"), file("b.dxf"), file("c.xls")],
            pending: None,
        }
    }

    /// The opening tag of the first element with `data-role="<role>"`.
    fn tag<'a>(h: &'a str, role: &str) -> &'a str {
        let at = h
            .find(&format!("data-role=\"{role}\""))
            .unwrap_or_else(|| panic!("{role} in {h}"));
        let from = h[..at].rfind('<').unwrap();
        &h[from..from + h[from..].find('>').unwrap()]
    }

    #[test]
    fn cs_12_loading_shows_grey_blocks_a_dim_save_and_the_title_at_once() {
        let h = html(H {
            load: Load::Loading(vec![]),
            ..ready(true)
        });
        assert!(tag(&h, "order-form").contains("aria-busy=\"true\""), "{h}");
        assert!(h.matches("data-role=\"skeleton-cell\"").count() >= 8, "{h}");
        assert!(
            !h.contains("<input") && !h.contains("<textarea"),
            "nothing to type in: {h}"
        );
        assert!(tag(&h, "order-save").contains("disabled"), "{h}");
        assert!(
            h.matches("Đơn AB-7").count() >= 2,
            "title in the bar and the form: {h}"
        );
        assert!(
            h.contains("data-role=\"chat-slot\"") && h.contains("ahw-skel"),
            "{h}"
        );
        // A form seen before lends its names.
        let h = html(H {
            load: Load::Loading(vec![("OHTA".into(), vec!["Trạng thái".into()])]),
            ..ready(true)
        });
        assert!(h.contains("Trạng thái") && h.contains(">OHTA<"), "{h}");
    }

    #[test]
    fn cs_13_a_loaded_order_has_cells_by_kind_no_banner_and_the_chat_column_place() {
        let h = html(ready(true));
        assert!(tag(&h, "order-form").contains("aria-busy=\"false\""), "{h}");
        for kind in [
            "choice",
            "multichoice",
            "person",
            "date",
            "multiline",
            "number",
        ] {
            assert!(h.contains(&format!("data-kind=\"{kind}\"")), "{kind}: {h}");
        }
        assert!(
            !h.contains("form-header") && !h.contains("Sao chép liên kết"),
            "{h}"
        );
        assert!(
            h.contains("animation-delay:35ms") && h.contains("animation-delay:70ms"),
            "cells open one by one: {h}"
        );
        let slot = tag(&h, "chat-slot");
        assert!(
            slot.contains("w-[360px]")
                && slot.contains("min-[1000px]:flex")
                && slot.contains("hidden"),
            "{slot}"
        );
        assert!(h.contains("Ctrl+S"), "{h}");
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn cs_14_a_changed_cell_has_a_dot_and_a_ring_and_save_lights_up() {
        let mut e = OrderEdit::default();
        let clean = html(H {
            edit: e.clone(),
            ..ready(true)
        });
        assert!(
            tag(&clean, "order-save").contains("disabled") && !clean.contains("changed-dot"),
            "{clean}"
        );
        e.set("CC", FieldValue::Text("abc".into()));
        let h = html(H {
            edit: e,
            ..ready(true)
        });
        assert!(!tag(&h, "order-save").contains("disabled"), "{h}");
        assert!(
            h.contains("data-role=\"changed-dot\"") && h.contains("ring-[var(--accent-c)]"),
            "{h}"
        );
    }

    #[test]
    fn cs_15_without_the_right_to_edit_everything_is_locked_and_there_is_no_save() {
        let mut r = ready(false);
        r.files = three();
        let h = html(r);
        assert!(!h.contains("data-role=\"order-save\""), "no Save: {h}");
        assert!(h.contains("data-role=\"order-readonly\""), "{h}");
        assert!(
            !h.contains("data-role=\"order-add-file\""),
            "no add tile: {h}"
        );
        for c in ["order-choice", "order-date"] {
            assert!(tag(&h, c).contains("disabled"), "{c}: {h}");
        }
        assert!(tag(&h, "order-file-delete").contains("disabled"), "{h}");
        assert!(h.contains("a.pdf"), "files can still be seen: {h}");
    }

    #[test]
    fn cs_16_attachments_are_cards_with_a_dashed_plus_tile_the_size_of_one() {
        let mut r = ready(true);
        r.files = three();
        let h = html(r);
        assert_eq!(h.matches("data-role=\"order-file\"").count(), 3, "{h}");
        let card = tag(&h, "order-file");
        assert!(
            card.contains("max-w-[320px]") && card.contains("h-[52px]"),
            "{card}"
        );
        let add = tag(&h, "order-add-file");
        assert!(
            add.contains("border-dashed")
                && add.contains("max-w-[320px]")
                && add.contains("h-[52px]"),
            "{add}"
        );
        assert!(
            h.contains("209 KB") && h.contains(">PDF<") && h.contains(">DXF<"),
            "{h}"
        );
        assert!(
            tag(&h, "order-file-list").contains("overflow-y-auto"),
            "many files scroll: {h}"
        );
        assert!(
            h.contains("title=\"a.pdf\"") && h.contains("Xóa tệp"),
            "{h}"
        );
        let none = html(ready(true));
        assert!(
            none.contains("Không có tệp") && none.contains("order-add-file"),
            "{none}"
        );
    }

    #[test]
    fn cs_17_a_deleted_file_shrinks_away_and_the_undo_button_counts_five_seconds() {
        let mut files = three();
        files.remove("b.dxf");
        let mut r = ready(true);
        r.files = files.clone();
        let h = html(r.clone());
        assert!(h.contains("ahw-leave"), "the card shrinks in place: {h}");
        assert!(tag(&h, "order-undo").contains("ahw-undo"), "{h}");
        assert!(
            h.contains("Hoàn tác")
                && h.contains("animation-play-state:running")
                && h.contains(">5<"),
            "{h}"
        );
        assert!(h.contains("b.dxf"), "{h}");
        files.tick(2500);
        files.pause(true);
        r.files = files;
        let h = html(r);
        assert!(
            h.contains("animation-play-state:paused") && h.contains(">3<"),
            "{h}"
        );
    }

    #[test]
    fn cs_18_the_close_question_is_an_alert_dialog_with_keep_editing_first_choice() {
        let h = html(H {
            ask: true,
            ..ready(true)
        });
        assert!(
            h.contains("role=\"alertdialog\"") && h.contains("Đóng mà chưa lưu?"),
            "{h}"
        );
        assert!(
            h.contains("Còn thay đổi chưa lưu. Đóng thì các thay đổi này sẽ mất."),
            "{h}"
        );
        let (keep, discard) = (
            h.find("Tiếp tục sửa").expect("keep"),
            h.find("Bỏ thay đổi").expect("discard"),
        );
        assert!(
            discard < keep && tag(&h, "order-keep").contains("bg-[var(--accent-c)]"),
            "{h}"
        );
        assert!(!html(ready(true)).contains("alertdialog"));
    }

    #[test]
    fn cs_19_a_failed_load_says_why_and_can_be_retried() {
        let h = html(H {
            load: Load::Failed("hết giờ".into()),
            ..ready(true)
        });
        assert!(
            h.contains("role=\"alert\"") && h.contains("hết giờ") && h.contains("Thử lại"),
            "{h}"
        );
    }

    #[test]
    fn cs_20_the_lists_by_kind() {
        // One choice: a search box, a blank row, a coloured label per row.
        let h = html(H {
            open: Some("TT".into()),
            ..ready(true)
        });
        assert!(
            h.contains("Type to filter")
                && h.contains("Để trống")
                && h.contains("role=\"listbox\""),
            "{h}"
        );
        assert!(
            h.contains("background-color:#f2c94c"),
            "the sheet's colour: {h}"
        );
        // Many: a grid, the unchosen with a dashed edge.
        let h = html(H {
            open: Some("GC".into()),
            ..ready(true)
        });
        assert!(
            h.contains("aria-multiselectable=\"true\"") && h.contains("border-dashed"),
            "{h}"
        );
        // People: names only.
        let h = html(H {
            open: Some("NL".into()),
            ..ready(true)
        });
        let list = &h[h.find("data-role=\"order-people\"").expect("people")..];
        assert!(list.contains("Lê C") && !list.contains("Chức"), "{h}");
        // Date: a month, today's dot, the ring, Hôm nay and Xóa.
        let h = html(H {
            open: Some("HAN".into()),
            ..ready(true)
        });
        assert!(
            h.contains("Tháng 12 2026") && h.contains("data-role=\"calendar-ring\""),
            "{h}"
        );
        assert!(h.contains("Hôm nay") && h.contains(">Xóa<"), "{h}");
        assert_eq!(h.matches("aria-pressed").count(), 42, "six weeks: {h}");
    }

    #[test]
    fn cs_21_the_selection_bar_sits_on_the_active_row_of_a_choice_or_person_list() {
        // Row 0 is "Để trống", so active 2 is the second label: 2 rows of 32 px down.
        let h = html(H {
            open: Some("TT".into()),
            active: 2,
            ..ready(true)
        });
        assert!(tag(&h, "order-bar").contains("translateY(64px)"), "{h}");
        let h = html(H {
            open: Some("NL".into()),
            active: 1,
            ..ready(true)
        });
        assert!(tag(&h, "order-bar").contains("translateY(32px)"), "{h}");
        assert!(
            tag(&h, "order-bar").contains("duration-[350ms]")
                && tag(&h, "order-bar").contains("motion-reduce:transition-none"),
            "{h}"
        );
    }

    #[test]
    fn cs_22_grey_blocks_fade_over_the_real_form_after_the_load() {
        let veil = Some(vec![("OHTA".to_owned(), vec!["Trạng thái".to_owned()])]);
        let h = html(H {
            veil,
            ..ready(true)
        });
        assert!(
            tag(&h, "order-veil").contains("ahw-fadeout") && h.contains("data-kind=\"choice\""),
            "{h}"
        );
        assert!(!html(ready(true)).contains("order-veil"));
        let css = include_str!("../../../docs/prototype/ohta_teams_rust_preview.html");
        assert!(
            css.contains(".ahw-fadeout{animation:none;display:none}"),
            "reduced motion switches at once"
        );
    }

    #[test]
    fn cs_23_the_cell_with_an_open_list_is_lifted_above_the_next_cells() {
        let h = html(H {
            open: Some("TT".into()),
            ..ready(true)
        });
        let cell = |name: &str| {
            let at = h.find(&format!("data-field=\"{name}\"")).unwrap();
            h[h[..at].rfind("<div").unwrap()..at].to_owned()
        };
        assert!(
            cell("TT").contains("z-30") && !cell("CC").contains("z-30"),
            "{h}"
        );
    }

    /// Not a check: writes one HTML page per state of the window (real CSS, both themes) for the
    /// comparison with the images of the spec. Run with `AHW_CAPTURE_DIR`, `AHW_CAPTURE_DOC` (the `doc`
    /// answer) and `AHW_CAPTURE_FILES` (the `tep-ds` answer) set, and `-- --ignored`.
    #[test]
    #[ignore = "writes pages for the visual comparison"]
    fn capture_pages() {
        let (Some(dir), Some(doc_at), Some(files_at)) = (
            std::env::var_os("AHW_CAPTURE_DIR"),
            std::env::var_os("AHW_CAPTURE_DOC"),
            std::env::var_os("AHW_CAPTURE_FILES"),
        ) else {
            return;
        };
        let read = |p: &std::ffi::OsStr| -> serde_json::Value {
            serde_json::from_str(
                std::fs::read_to_string(p)
                    .expect("file")
                    .trim_start_matches('\u{feff}'),
            )
            .expect("json")
        };
        let doc = parse_doc(&read(&doc_at), std::path::Path::new(".")).expect("doc");
        let list = ahw_core::order_window::parse_files(&read(&files_at));
        let names: Vec<(String, Vec<String>)> = doc
            .form
            .groups
            .iter()
            .map(|g| {
                (
                    g.title.clone(),
                    g.fields.iter().map(|f| f.label.clone()).collect(),
                )
            })
            .collect();
        let ready = || H {
            load: Load::Ready(Box::new(doc.clone())),
            ..ready(true)
        };
        let mut states: Vec<(&str, H)> = vec![
            (
                "20-cua-so-don-dang-tai",
                H {
                    load: Load::Loading(names),
                    ..ready()
                },
            ),
            ("21-cua-so-don-da-tai", ready()),
            (
                "22-o-mot-lua-chon",
                H {
                    open: Some("PT".into()),
                    ..ready()
                },
            ),
            (
                "23-o-nhieu-lua-chon",
                H {
                    open: Some("GC".into()),
                    ..ready()
                },
            ),
            (
                "25-o-ngay-lich",
                H {
                    open: Some("HAN".into()),
                    ..ready()
                },
            ),
            (
                "27-xac-nhan-khi-dong",
                H {
                    ask: true,
                    ..ready()
                },
            ),
        ];
        let mut e = OrderEdit::default();
        e.set(
            "NL",
            FieldValue::Many(vec!["Nguyễn A Hùng".into(), "Phạm Anh Tuấn".into()]),
        );
        states.push((
            "24-o-nguoi-nhieu-nguoi",
            H {
                open: Some("NL".into()),
                edit: e,
                ..ready()
            },
        ));
        let mut e = OrderEdit::default();
        e.set("CY", FieldValue::Text("Cần gấp, kiểm tra bản vẽ".into()));
        states.push(("26-save-sang-khi-co-thay-doi", H { edit: e, ..ready() }));
        let files = Files {
            list: list.clone(),
            pending: None,
        };
        states.push(("34-tep-dinh-kem-cua-don", H { files, ..ready() }));
        let mut files = Files {
            list,
            pending: None,
        };
        files.remove(&files.list[1].name.clone());
        states.push(("36-tep-dinh-kem-xoa-hoan-tac", H { files, ..ready() }));
        for (name, h) in states {
            let body = html(h);
            for (theme, accent) in [("dark", "theme-dark"), ("light", "theme-light")] {
                let page = format!(
                    "<!doctype html><meta charset=\"utf-8\"><style>{}</style><div class=\"{accent}\" data-theme=\"{theme}\" style=\"{}\">{body}</div>",
                    crate::APP_CSS,
                    crate::settings::accent_style(
                        if theme == "dark" {
                            ahw_core::settings::Theme::Dark
                        } else {
                            ahw_core::settings::Theme::Light
                        },
                        "blue"
                    ),
                );
                std::fs::write(
                    std::path::Path::new(&dir).join(format!("{name}-{theme}.html")),
                    page,
                )
                .expect("write");
            }
        }
    }

    /// MN-10 (`docs/specs/mo-don-nhanh.md` A6): a kept order shows whole at once while the button turns; it
    /// can be read, copied and its files opened, not changed.
    #[test]
    fn mn_10_a_kept_order_shows_at_once_and_waits() {
        let h = html(H {
            wait: (true, true),
            read_at: Some(0),
            still: true,
            files: three(),
            edit: changed(),
            ..ready(true)
        });
        assert!(
            !h.contains("skeleton-cell") && !h.contains("ahw-reveal"),
            "{h}"
        );
        let button = tag(&h, "order-reload");
        assert!(
            button.contains("aria-busy=\"true\"") && button.contains("title=\"Bản lưu lúc "),
            "{button}"
        );
        assert!(h.contains("ahw-spin"), "{h}");
        assert!(tag(&h, "order-save").contains("disabled"), "{h}");
        let cc = &h[h.find("data-field=\"CC\"").unwrap()..];
        assert!(cc.contains("readonly") && cc.contains("mới"), "{cc}");
        // It looks as it will a second later: nothing is dimmed.
        assert!(
            !cc[..cc.find("</textarea>").unwrap()].contains("disabled=true"),
            "{cc}"
        );
        assert_eq!(h.matches("data-role=\"order-file\"").count(), 3);
        assert!(!h.contains("order-stale"), "{h}");
    }

    #[test]
    fn mn_11_what_waits_for_the_cells_does_not_wait_for_the_files() {
        let text = || FieldValue::Text("x".into());
        let cells = [
            Act::Set("CC".into(), text()),
            Act::Time("HAN".into(), "10:00".into()),
            Act::Toggle("GC".into(), "a".into()),
            Act::Open(Some("GC".into())),
            Act::Save,
        ];
        let files = [
            Act::Remove("a.pdf".into()),
            Act::AddFiles(vec![]),
            Act::PickFiles,
        ];
        let free = [
            Act::OpenFile("/x/a.pdf".into()),
            Act::Open(None),
            Act::Close,
            Act::Undo,
            Act::Retry,
        ];
        for a in &cells {
            assert!(held(a, true, false) && !held(a, false, true), "{a:?}");
        }
        for a in &files {
            assert!(held(a, false, true) && !held(a, true, false), "{a:?}");
        }
        for a in &free {
            assert!(!held(a, true, true), "{a:?}");
        }
    }

    #[test]
    fn mn_12_an_order_that_could_not_be_read_again_says_from_when_it_is() {
        let h = html(H {
            read_at: Some(0),
            stale: Some("Mất mạng".into()),
            still: true,
            files: three(),
            ..ready(true)
        });
        let note = &h[h.find("data-role=\"order-stale\"").expect("the note")..];
        let note = &note[..note.find("</p>").unwrap()];
        assert!(
            note.contains("Chưa cập nhật được, đang xem bản lưu lúc ") && note.contains("Mất mạng"),
            "{note}"
        );
        assert!(!h.contains("ahw-spin") && !h.contains("order-save"), "{h}");
        assert!(
            tag(&h, "order-reload").contains("title=\"Bản lưu lúc "),
            "{h}"
        );
        assert!(!h.contains("order-add-file") && h.contains("a.pdf"), "{h}");
        // Only the files could not be read: they take nothing, the button can be pressed again.
        let h = html(H {
            files_old: true,
            files: three(),
            ..ready(true)
        });
        assert!(!h.contains("order-add-file") && h.contains("a.pdf"), "{h}");
        assert!(!h.contains("ahw-spin") && h.contains("order-save"), "{h}");
        // Up to date: the button only offers to read again.
        let h = html(H {
            read_at: Some(0),
            ..ready(true)
        });
        assert!(
            tag(&h, "order-reload").contains("title=\"Tải lại đơn\""),
            "{h}"
        );
        assert!(!h.contains("ahw-spin"), "{h}");
    }

    #[test]
    fn mn_13_nothing_flashes_before_the_copy_and_files_show_as_loading_without_one() {
        let h = html(H {
            load: Load::Loading(vec![]),
            quiet: true,
            ..ready(true)
        });
        assert!(!h.contains("skeleton-cell"), "{h}");
        let h = html(H {
            wait: (false, true),
            ..ready(true)
        });
        assert!(
            h.contains("order-files-loading") && !h.contains("Không có tệp"),
            "{h}"
        );
        let h = html(H {
            files_wait: vec!["a.pdf".into(), "b.dxf".into()],
            files: three(),
            ..ready(true)
        });
        assert!(
            h.contains("Teams có bản mới, chờ AI dừng rồi thay: a.pdf, b.dxf"),
            "{h}"
        );
    }
}

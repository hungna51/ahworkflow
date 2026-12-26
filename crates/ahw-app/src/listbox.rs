//! G14 v2 item 25: the shared drop-down list of the plugin screen (view selector now; Group and Sort
//! menus, search suggestions, form selects and @ lists later). This is the **single-select list**;
//! the multi-select label grid (principle 1.3) is a separate variant, due with the forms of G16
//! (no code yet: it will take the same `Opt` rows and report a set of values through its own callback).
//!
//! Lucian UX/UI Prompt #031 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#031
//! Timings and curves are kept from the sample (spring open 0.4 s, bar 0.35 s, rows 35 ms apart);
//! colours come from the theme variables, corners are 8 px, motion is off under `prefers-reduced-motion`.

use std::rc::Rc;
use std::time::{Duration, Instant};

use dioxus::prelude::*;

/// A point in window px.
pub type Point = (f64, f64);

/// One row: the value reported on choose and the text shown. `icon` is the path of a 24 px line icon,
/// `hint` a small text at the right end, `accent` an accent-coloured row, `divider` a rule above it.
#[derive(Clone, PartialEq, Default)]
pub struct Opt {
    pub value: String,
    pub label: String,
    pub icon: &'static str,
    pub hint: String,
    /// Letters in a small square where the icon goes (the initials of a person).
    pub badge: String,
    pub accent: bool,
    pub divider: bool,
    /// The words of a × at the right end (empty: none); a click on it, or Delete, reports `on_remove`.
    pub remove: String,
    /// Only the icon shows, in the middle of the row; `label` is still its name.
    pub icon_only: bool,
}

/// Row height in px; the selection bar moves by this step.
const ROW: usize = 32;
/// Row height of the search hints.
const ROW_TALL: usize = 40;
/// Gap between rows entering, in ms.
const STAGGER: usize = 35;
/// A pause longer than this starts a new type-ahead word.
const TYPE_PAUSE: Duration = Duration::from_millis(600);
const SPRING: &str = "ease-[cubic-bezier(.34,1.45,.64,1)]";

const FOLD: [(&str, char); 7] = [
    ("àáạảãâầấậẩẫăằắặẳẵ", 'a'),
    ("èéẹẻẽêềếệểễ", 'e'),
    ("ìíịỉĩ", 'i'),
    ("òóọỏõôồốộổỗơờớợởỡ", 'o'),
    ("ùúụủũưừứựửữ", 'u'),
    ("ỳýỵỷỹ", 'y'),
    ("đ", 'd'),
];

fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

fn fold_char(c: char) -> char {
    let l = c.to_lowercase().next().unwrap_or(c);
    FOLD.iter()
        .find(|(s, _)| s.contains(l))
        .map_or(l, |&(_, base)| base)
}

/// Lower case, no Vietnamese marks (precomposed or combining), with the char index each kept char had in `s`.
fn fold(s: &str) -> (Vec<char>, Vec<usize>) {
    s.chars()
        .enumerate()
        .filter(|&(_, c)| !is_mark(c))
        .map(|(i, c)| (fold_char(c), i))
        .unzip()
}

/// Where `query` first occurs in `label`, ignoring case and marks: char range `(start, end)` in `label`
/// (the end takes in the combining marks after the last matched letter).
pub fn match_span(label: &str, query: &str) -> Option<(usize, usize)> {
    let ((l, at), (q, _)) = (fold(label), fold(query));
    if q.is_empty() || q.len() > l.len() {
        return None;
    }
    let i = (0..=l.len() - q.len()).find(|&i| l[i..i + q.len()] == q[..])?;
    let end = at[i + q.len() - 1] + 1;
    let tail = label.chars().skip(end).take_while(|&c| is_mark(c)).count();
    Some((at[i], end + tail))
}

/// `label` cut into (before, matched, after) around the match of `query`.
pub fn split_match(label: &str, query: &str) -> (String, String, String) {
    let Some((a, b)) = match_span(label, query) else {
        return (label.to_owned(), String::new(), String::new());
    };
    let part = |from: usize, to: usize| label.chars().skip(from).take(to - from).collect();
    (part(0, a), part(a, b), part(b, label.chars().count()))
}

/// The first row whose label starts with `typed` (marks and case ignored).
pub fn type_ahead(labels: &[&str], typed: &str) -> Option<usize> {
    let q = fold(typed).0;
    (!q.is_empty())
        .then(|| labels.iter().position(|l| fold(l).0.starts_with(&q)))
        .flatten()
}

/// What a key does to an open list.
#[derive(Debug, PartialEq)]
pub enum Act {
    /// The active row becomes this one.
    Move(usize),
    /// Choose the active row.
    Pick,
    /// Close and give the focus back to the trigger.
    Close,
    /// Close, the focus moves on (Tab).
    Leave,
    /// A letter for type-ahead.
    Char(char),
    None,
}

/// The key table. `wrap`: ↑↓ go round at the ends (else stop). `tab_picks`: Tab chooses the row (search
/// suggestions) instead of leaving. A space picks unless a word is being typed.
pub fn key_act_with(
    key: &Key,
    active: usize,
    n: usize,
    typing: bool,
    wrap: bool,
    tab_picks: bool,
) -> Act {
    if n == 0 {
        return Act::None;
    }
    match key {
        Key::ArrowDown if wrap => Act::Move((active + 1) % n),
        Key::ArrowUp if wrap => Act::Move((active + n - 1) % n),
        Key::ArrowDown => Act::Move((active + 1).min(n - 1)),
        Key::ArrowUp => Act::Move(active.saturating_sub(1)),
        Key::Home => Act::Move(0),
        Key::End => Act::Move(n - 1),
        Key::Enter => Act::Pick,
        Key::Escape => Act::Close,
        Key::Tab if tab_picks => Act::Pick,
        Key::Tab => Act::Leave,
        Key::Character(s) => match s.chars().next() {
            Some(' ') if !typing => Act::Pick,
            Some(c) if s.chars().count() == 1 => Act::Char(c),
            _ => Act::None,
        },
        _ => Act::None,
    }
}

/// The default table: no wrap, Tab leaves.
pub fn key_act(key: &Key, active: usize, n: usize, typing: bool) -> Act {
    key_act_with(key, active, n, typing, false, false)
}

/// A label with the part that matches `mark` in bold.
#[component]
fn Label(text: String, mark: String) -> Element {
    let (a, b, c) = split_match(&text, &mark);
    rsx! {
        "{a}"
        if !b.is_empty() {
            b { class: "font-bold", "{b}" }
        }
        "{c}"
    }
}

/// The list itself, without trigger, backdrop or focus handling: the caller owns the keys (`on_key`),
/// the focus (`on_mounted`) and `active`. Positioned `absolute` under a `relative` parent. Hover moves
/// `active`; a click calls `on_pick(row)`. `selected` none: no row is marked selected.
#[component]
pub fn ListPanel(
    id: String,
    options: Vec<Opt>,
    active: Signal<usize>,
    open: bool,
    selected: Option<String>,
    on_pick: EventHandler<usize>,
    #[props(default)] label: String,
    #[props(default)] mark: String,
    #[props(default)] end: bool,
    on_key: Option<EventHandler<KeyboardEvent>>,
    on_mounted: Option<EventHandler<Rc<MountedData>>>,
    /// A title above the rows (not a row). It is one row high: the bar moves down by it.
    #[props(default)]
    heading: String,
    /// A right click (or the Menu key, with no point) on row `.0`; `.1` is the pointer in window px.
    on_context: Option<EventHandler<(usize, Option<Point>)>>,
    /// A click on the × of a row (see [`Opt::remove`]).
    on_remove: Option<EventHandler<usize>>,
    /// A ↵ at the end of the active row: Enter chooses it (search suggestions).
    #[props(default)]
    enter: bool,
) -> Element {
    let mut active = active;
    // The search hints are taller (40 px) and wider than a menu, as in the sample.
    let row = if enter { ROW_TALL } else { ROW };
    let base = if heading.is_empty() { 0 } else { row };
    let n = options.len();
    let at = active().min(n.saturating_sub(1));
    let opt_id = |i: usize| format!("{id}-opt-{i}");
    // Keep the active row in view when the keys move it in a long list.
    let eid = opt_id(at);
    use_effect(use_reactive!(|open, eid| {
        if open {
            let _ = document::eval(&format!(
                "document.getElementById('{eid}')?.scrollIntoView({{block:'nearest'}})"
            ));
        }
    }));
    let hcls = if enter { "h-10" } else { "h-8" };
    let wide = if enter {
        "min-w-[min(26rem,calc(100vw-2rem))] max-w-[min(30rem,calc(100vw-1rem))]"
    } else {
        "min-w-full max-w-[min(20rem,calc(100vw-1rem))]"
    };
    let place = if end { "right-0" } else { "left-0" };
    let cls = format!(
        "absolute {place} top-full z-40 mt-2 max-h-64 {wide} w-max origin-top overflow-y-auto rounded-lg bg-[var(--surface)] p-1.5 shadow-lg ring-1 ring-[var(--border-c)] outline-none transition-[opacity,transform] duration-[400ms] {SPRING} motion-reduce:transition-none {}",
        if open {
            "opacity-100"
        } else {
            "pointer-events-none -translate-y-1.5 scale-y-90 opacity-0"
        }
    );
    rsx! {
        ul {
            id: "{id}",
            role: "listbox",
            class: cls,
            tabindex: "-1",
            "aria-label": label,
            "aria-hidden": (!open).to_string(),
            "aria-activedescendant": if open && n > 0 { opt_id(at) } else { String::new() },
            onmounted: move |e| {
                if let Some(h) = on_mounted {
                    h.call(e.data());
                }
            },
            onkeydown: move |e| {
                if let Some(h) = on_key {
                    h.call(e);
                }
            },
            // The bar slides to the active row, whether the mouse or the keys put it there.
            li {
                class: format!("pointer-events-none absolute inset-x-1.5 top-1.5 {hcls} rounded-lg bg-[var(--hover-bg)] transition-transform duration-[350ms] {SPRING} motion-reduce:transition-none"),
                style: "transform: translateY({base + at * row}px)",
                "aria-hidden": "true",
                role: "presentation",
                "data-role": "listbox-bar",
            }
            if !heading.is_empty() {
                li {
                    class: format!("relative flex {hcls} items-center px-2.5 text-xs font-semibold text-[var(--text-muted)]"),
                    role: "presentation",
                    "data-role": "listbox-heading",
                    "{heading}"
                }
            }
            for (i, o) in options.iter().enumerate() {
                li {
                    key: "{o.value}",
                    id: opt_id(i),
                    role: "option",
                    "aria-selected": (selected.as_deref() == Some(o.value.as_str())).to_string(),
                    "aria-label": o.icon_only.then(|| o.label.clone()),
                    "aria-keyshortcuts": (!o.remove.is_empty()).then_some("Delete"),
                    title: o.icon_only.then(|| o.label.clone()),
                    class: format!(
                        "relative flex {hcls} shrink-0 cursor-pointer items-center whitespace-nowrap rounded-lg px-2.5 text-sm transition-[opacity,transform] duration-[400ms] {SPRING} motion-reduce:transition-none {} {}",
                        if selected.as_deref() == Some(o.value.as_str()) || o.accent { "font-semibold text-[var(--accent-c)]" } else { "font-medium" },
                        if open { "translate-y-0 opacity-100" } else { "-translate-y-1.5 opacity-0" }
                    ) + if o.divider { " shadow-[inset_0_1px_0_var(--border-c)]" } else { "" }
                        + if o.icon_only { " justify-center" } else { "" },
                    style: format!("transition-delay: {}ms", if open { i * STAGGER } else { 0 }),
                    onmousemove: move |_| {
                        if active() != i {
                            active.set(i);
                        }
                    },
                    onclick: move |_| on_pick.call(i),
                    oncontextmenu: move |e| {
                        if let Some(h) = on_context {
                            e.prevent_default();
                            let p = e.client_coordinates();
                            h.call((i, Some((p.x, p.y))));
                        }
                    },
                    if o.icon.is_empty() && o.hint.is_empty() && o.badge.is_empty() && o.remove.is_empty() && !enter {
                        Label { text: o.label.clone(), mark: mark.clone() }
                    } else {
                        if !o.badge.is_empty() {
                            span {
                                class: "mr-2 flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-[var(--hover-bg)] text-[10px] font-semibold text-[var(--accent-c)]",
                                "aria-hidden": "true",
                                "{o.badge}"
                            }
                        }
                        if !o.icon.is_empty() {
                            svg {
                                class: if o.icon_only { "h-4 w-4 shrink-0 text-[var(--text-muted)]" } else { "mr-2 h-4 w-4 shrink-0 text-[var(--text-muted)]" },
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "2",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                "aria-hidden": "true",
                                path { d: o.icon }
                            }
                        }
                        if !o.icon_only {
                            span { class: "min-w-0 flex-1 truncate", Label { text: o.label.clone(), mark: mark.clone() } }
                        }
                        if !o.hint.is_empty() {
                            span {
                                class: if enter { "ml-4 shrink-0 rounded-lg bg-[var(--hover-bg)] px-2 py-0.5 text-xs font-normal text-[var(--text-muted)]" } else { "ml-4 shrink-0 text-xs font-normal text-[var(--text-muted)]" },
                                "{o.hint}"
                            }
                        }
                        if !o.remove.is_empty() {
                            // Not a button: a row of a listbox holds no control, the keys have Delete.
                            span {
                                class: "-mr-1.5 ml-4 flex h-6 w-6 shrink-0 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-[var(--surface-2)] hover:text-[var(--err)]",
                                title: o.remove.clone(),
                                "aria-hidden": "true",
                                "data-role": "{id}-remove-{o.value}",
                                onclick: move |e| {
                                    e.stop_propagation();
                                    if let Some(h) = on_remove {
                                        h.call(i);
                                    }
                                },
                                svg {
                                    class: "h-3.5 w-3.5",
                                    view_box: "0 0 24 24",
                                    fill: "none",
                                    stroke: "currentColor",
                                    stroke_width: "2.2",
                                    stroke_linecap: "round",
                                    path { d: "M18 6 6 18M6 6l12 12" }
                                }
                            }
                        }
                        if enter && i == at {
                            kbd { class: "ml-2 shrink-0 rounded-lg border border-[var(--border-c)] px-1 text-xs font-normal text-[var(--text-muted)]", "aria-hidden": "true", "↵" }
                        }
                    }
                }
            }
        }
    }
}

/// Single-select drop-down. `id` must be unique on the screen (it builds the ARIA ids). `end` right-aligns
/// the list to the trigger (use it for triggers at the right edge); the list never grows past the window.
/// `mark` is the text to show in bold inside the rows. `start_open` draws it open (first paint, tests).
#[component]
pub fn Listbox(
    id: String,
    label: String,
    options: Vec<Opt>,
    selected: Option<String>,
    on_select: EventHandler<String>,
    #[props(default)] data_role: String,
    #[props(default)] mark: String,
    #[props(default)] end: bool,
    #[props(default)] start_open: bool,
    /// The signal that keeps the trigger button, for a caller that gives the focus back to it.
    btn: Option<Signal<Option<Rc<MountedData>>>>,
    /// A right click on a row, or the Menu key or Shift+F10 on the active row (no point): the row's value.
    on_context: Option<EventHandler<(String, Option<Point>)>>,
    /// The × of a row, or Delete on it (see [`Opt::remove`]): the row's value. The list closes and leaves
    /// the focus to the caller.
    on_remove: Option<EventHandler<String>>,
) -> Element {
    let n = options.len();
    let sel = selected
        .as_ref()
        .and_then(|s| options.iter().position(|o| &o.value == s));
    let mut open = use_signal(|| start_open);
    let mut active = use_signal(|| sel.unwrap_or(0));
    let mut typed = use_signal(|| (String::new(), Instant::now()));
    let mut list_el: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let own_btn: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let mut btn_el = btn.unwrap_or(own_btn);
    let is_open = open();
    let current = sel
        .and_then(|i| options.get(i))
        .map(|o| o.label.clone())
        .unwrap_or_default();

    let focus = move |el: Signal<Option<Rc<MountedData>>>| {
        spawn(async move {
            if let Some(e) = el() {
                let _ = e.set_focus(true).await;
            }
        });
    };
    let mut show = move || {
        active.set(sel.unwrap_or(0));
        open.set(true);
        focus(list_el);
    };
    let mut choose = move |v: String| {
        on_select.call(v);
        open.set(false);
        focus(btn_el);
    };
    let values: Vec<String> = options.iter().map(|o| o.value.clone()).collect();
    let labels: Vec<String> = options.iter().map(|o| o.label.clone()).collect();
    let removable: Vec<bool> = options.iter().map(|o| !o.remove.is_empty()).collect();
    let mut remove = move |v: String| {
        if let Some(h) = on_remove {
            open.set(false);
            h.call(v);
        }
    };
    let on_key = move |e: KeyboardEvent| {
        if e.modifiers()
            .intersects(Modifiers::CONTROL | Modifiers::META)
        {
            return;
        }
        let at = active().min(n.saturating_sub(1));
        if e.key() == Key::Delete && removable.get(at) == Some(&true) {
            e.prevent_default();
            remove(values[at].clone());
            return;
        }
        let menu_key = e.key() == Key::ContextMenu
            || (e.key() == Key::F10 && e.modifiers().contains(Modifiers::SHIFT));
        if let (true, Some(h), Some(v)) = (menu_key, on_context, values.get(at)) {
            e.prevent_default();
            open.set(false);
            h.call((v.clone(), None));
            return;
        }
        let typing = !typed().0.is_empty() && typed().1.elapsed() < TYPE_PAUSE;
        match key_act(&e.key(), at, n, typing) {
            Act::Move(i) => {
                e.prevent_default();
                active.set(i);
            }
            Act::Pick => {
                e.prevent_default();
                if let Some(v) = values.get(at) {
                    choose(v.clone());
                }
            }
            Act::Close => {
                // Esc closes the list only: a form or window around it must not close too.
                e.prevent_default();
                e.stop_propagation();
                open.set(false);
                focus(btn_el);
            }
            Act::Leave => open.set(false),
            Act::Char(c) => {
                e.prevent_default();
                let mut word = if typing { typed().0 } else { String::new() };
                word.push(c);
                let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                if let Some(i) = type_ahead(&refs, &word) {
                    active.set(i);
                }
                typed.set((word, Instant::now()));
            }
            Act::None => {}
        }
    };
    let pick_values: Vec<String> = options.iter().map(|o| o.value.clone()).collect();
    let ctx_values = pick_values.clone();
    let remove_values = pick_values.clone();
    let selected_ctx = selected.clone();

    rsx! {
        div { class: "relative inline-block",
            if is_open {
                div { class: "fixed inset-0 z-30", "aria-hidden": "true", onclick: move |_| open.set(false) }
            }
            button {
                r#type: "button",
                class: "flex h-8 items-center gap-1.5 rounded-lg border border-[var(--border-c)] px-3 text-sm font-medium hover:bg-[var(--hover-bg)] focus-visible:border-[var(--accent-c)]",
                title: label.clone(),
                "aria-label": label.clone(),
                "aria-haspopup": "listbox",
                "aria-expanded": is_open.to_string(),
                "aria-controls": "{id}",
                "data-role": data_role,
                onmounted: move |e| btn_el.set(Some(e.data())),
                onclick: move |_| if is_open { open.set(false) } else { show() },
                onkeydown: move |e: KeyboardEvent| {
                    if matches!(e.key(), Key::ArrowDown | Key::ArrowUp) {
                        e.prevent_default();
                        show();
                    }
                },
                oncontextmenu: move |e: MouseEvent| {
                    if let (Some(h), Some(v)) = (on_context, selected_ctx.clone()) {
                        e.prevent_default();
                        open.set(false);
                        let p = e.client_coordinates();
                        h.call((v, Some((p.x, p.y))));
                    }
                },
                span { "{current}" }
                svg {
                    class: format!(
                        "h-4 w-4 shrink-0 text-[var(--text-muted)] transition-transform duration-[450ms] {SPRING} motion-reduce:transition-none {}",
                        if is_open { "rotate-180" } else { "" }
                    ),
                    view_box: "0 0 24 24",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2.2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    "aria-hidden": "true",
                    path { d: "m6 9 6 6 6-6" }
                }
            }
            ListPanel {
                id: id.clone(),
                options: options.clone(),
                active,
                open: is_open,
                selected: selected.clone(),
                label: label.clone(),
                mark: mark.clone(),
                end,
                on_pick: move |i: usize| {
                    if let Some(v) = pick_values.get(i) {
                        choose(v.clone());
                    }
                },
                on_key,
                on_mounted: move |h| list_el.set(Some(h)),
                on_remove: move |i: usize| {
                    if let Some(v) = remove_values.get(i) {
                        remove(v.clone());
                    }
                },
                on_context: on_context.map(|h| {
                    let vs = ctx_values.clone();
                    EventHandler::new(move |(i, at): (usize, Option<Point>)| {
                        if let Some(v) = vs.get(i) {
                            h.call((v.clone(), at));
                        }
                    })
                }),
            }
        }
    }
}

/// A list that a button of the caller opens (icon buttons, a context menu): the caller owns `open` and the
/// trigger, this owns the keys, the focus and the active row. Choosing a row or Esc closes it and the
/// focus goes back to `trigger`. `heading` is a title above the rows.
#[component]
pub fn PopList(
    id: String,
    label: String,
    options: Vec<Opt>,
    selected: Option<String>,
    open: Signal<bool>,
    trigger: Signal<Option<Rc<MountedData>>>,
    on_pick: EventHandler<String>,
    #[props(default)] heading: String,
    #[props(default)] end: bool,
) -> Element {
    let n = options.len();
    let sel = selected
        .as_ref()
        .and_then(|s| options.iter().position(|o| &o.value == s));
    let mut open = open;
    let mut active = use_signal(|| sel.unwrap_or(0));
    let mut typed = use_signal(|| (String::new(), Instant::now()));
    let mut list_el: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let is_open = open();
    // Opening puts the bar on the chosen row and the focus in the list.
    use_effect(use_reactive!(|is_open, sel| {
        if is_open {
            active.set(sel.unwrap_or(0));
            spawn(async move {
                if let Some(e) = list_el() {
                    let _ = e.set_focus(true).await;
                }
            });
        }
    }));
    let mut back = move || {
        open.set(false);
        spawn(async move {
            if let Some(e) = trigger() {
                let _ = e.set_focus(true).await;
            }
        });
    };
    let values: Vec<String> = options.iter().map(|o| o.value.clone()).collect();
    let labels: Vec<String> = options.iter().map(|o| o.label.clone()).collect();
    let keys = values.clone();
    let on_key = move |e: KeyboardEvent| {
        if e.modifiers()
            .intersects(Modifiers::CONTROL | Modifiers::META)
        {
            return;
        }
        let at = active().min(n.saturating_sub(1));
        let typing = !typed().0.is_empty() && typed().1.elapsed() < TYPE_PAUSE;
        match key_act(&e.key(), at, n, typing) {
            Act::Move(i) => {
                e.prevent_default();
                active.set(i);
            }
            Act::Pick => {
                e.prevent_default();
                if let Some(v) = keys.get(at) {
                    on_pick.call(v.clone());
                    back();
                }
            }
            Act::Close => {
                // Esc closes the list only: a form or window around it must not close too.
                e.prevent_default();
                e.stop_propagation();
                back();
            }
            Act::Leave => open.set(false),
            Act::Char(c) => {
                e.prevent_default();
                let mut word = if typing { typed().0 } else { String::new() };
                word.push(c);
                let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                if let Some(i) = type_ahead(&refs, &word) {
                    active.set(i);
                }
                typed.set((word, Instant::now()));
            }
            Act::None => {}
        }
    };
    rsx! {
        if is_open {
            div { class: "fixed inset-0 z-30", "aria-hidden": "true", onclick: move |_| open.set(false) }
        }
        ListPanel {
            id,
            options,
            active,
            open: is_open,
            selected,
            label,
            heading,
            end,
            on_pick: move |i: usize| {
                if let Some(v) = values.get(i) {
                    on_pick.call(v.clone());
                    back();
                }
            },
            on_key,
            on_mounted: move |h| list_el.set(Some(h)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Vec<Opt> {
        [("all", "ALL"), ("tien-do", "Tiến độ"), ("don", "Đơn gấp")]
            .map(|(v, l)| Opt {
                value: v.into(),
                label: l.into(),
                ..Opt::default()
            })
            .to_vec()
    }

    fn html(selected: &str, open: bool, mark: &str, end: bool) -> String {
        #[component]
        fn Root(selected: String, open: bool, mark: String, end: bool) -> Element {
            rsx! {
                Listbox {
                    id: "vw",
                    label: "Chế độ xem",
                    options: opts(),
                    selected: (!selected.is_empty()).then_some(selected),
                    on_select: |_| {},
                    data_role: "orders-view",
                    mark,
                    end,
                    start_open: open,
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(
            Root,
            RootProps {
                selected: selected.into(),
                open,
                mark: mark.into(),
                end,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// BG-87: matching ignores case and Vietnamese marks, and says where the match is.
    #[test]
    fn bg_87_matching_ignores_case_and_marks() {
        assert_eq!(match_span("Nguyễn Văn Đức", "nguyen"), Some((0, 6)));
        assert_eq!(match_span("Nguyễn Văn Đức", "duc"), Some((11, 14)));
        assert_eq!(match_span("Đơn gấp", "DON"), Some((0, 3)));
        assert_eq!(match_span("ALL", ""), None);
        assert_eq!(match_span("ALL", "xyz"), None);
        assert_eq!(match_span("ab", "abc"), None);
        assert_eq!(
            split_match("Người check", "ngu"),
            (String::new(), "Ngư".into(), "ời check".into())
        );
        assert_eq!(
            split_match("Tiến độ", "do"),
            ("Tiến ".into(), "độ".into(), String::new())
        );
        // Decomposed text (letter + combining marks): same spans, the marks stay inside the match.
        let nfd = "Tie\u{302}\u{301}n d\u{f4}\u{323}"; // "Tiến độ" typed with combining marks
        assert_eq!(match_span(nfd, "tien"), Some((0, 6)));
        assert_eq!(match_span("Ngu\u{31b}\u{31b}", "ngu"), Some((0, 5)));
        assert_eq!(split_match(nfd, "tien").1, "Tie\u{302}\u{301}n");
        assert_eq!(type_ahead(&[nfd], "tien d"), Some(0));
        assert_eq!(
            split_match("ALL", "zz"),
            ("ALL".into(), String::new(), String::new())
        );
    }

    /// BG-88: type-ahead jumps to the first row that starts with the typed word.
    #[test]
    fn bg_88_type_ahead_jumps_to_the_first_row_starting_with_the_word() {
        let l = ["ALL", "Tiến độ", "Đơn gấp"];
        assert_eq!(type_ahead(&l, "t"), Some(1));
        assert_eq!(type_ahead(&l, "tien d"), Some(1));
        assert_eq!(type_ahead(&l, "d"), Some(2));
        assert_eq!(type_ahead(&l, "q"), None);
        assert_eq!(type_ahead(&l, ""), None);
    }

    /// BG-89: the key table of the open list.
    #[test]
    fn bg_89_keys_move_pick_close_and_type() {
        let k = |key: Key, at: usize| key_act(&key, at, 3, false);
        assert_eq!(k(Key::ArrowDown, 0), Act::Move(1));
        assert_eq!(k(Key::ArrowDown, 2), Act::Move(2));
        assert_eq!(k(Key::ArrowUp, 1), Act::Move(0));
        assert_eq!(k(Key::ArrowUp, 0), Act::Move(0));
        assert_eq!(k(Key::Home, 2), Act::Move(0));
        assert_eq!(k(Key::End, 0), Act::Move(2));
        assert_eq!(k(Key::Enter, 1), Act::Pick);
        assert_eq!(k(Key::Escape, 1), Act::Close);
        assert_eq!(k(Key::Tab, 1), Act::Leave);
        assert_eq!(k(Key::Character(" ".into()), 1), Act::Pick);
        assert_eq!(
            key_act(&Key::Character(" ".into()), 1, 3, true),
            Act::Char(' ')
        );
        assert_eq!(k(Key::Character("t".into()), 0), Act::Char('t'));
        assert_eq!(k(Key::F1, 0), Act::None);
        assert_eq!(key_act(&Key::ArrowDown, 0, 0, false), Act::None);
    }

    /// BG-90: closed, the trigger and the list carry the ARIA of a listbox.
    #[test]
    fn bg_90_the_closed_list_has_the_aria_of_a_listbox() {
        let h = html("all", false, "", false);
        assert!(
            h.contains("aria-haspopup=\"listbox\"") && h.contains("aria-expanded=\"false\""),
            "{h}"
        );
        assert!(
            h.contains("aria-controls=\"vw\"") && h.contains("id=\"vw\""),
            "{h}"
        );
        assert!(
            h.contains("role=\"listbox\"") && h.contains("aria-hidden=\"true\""),
            "{h}"
        );
        assert_eq!(h.matches("role=\"option\"").count(), 3, "{h}");
        assert!(
            h.contains("aria-selected=\"true\"")
                && h.matches("aria-selected=\"false\"").count() == 2,
            "{h}"
        );
        assert!(
            h.contains("data-role=\"orders-view\"") && h.contains(">ALL<"),
            "{h}"
        );
        assert!(
            !h.contains("fixed inset-0"),
            "no backdrop while closed: {h}"
        );
        crate::a11y::assert_controls_named(&h);
    }

    /// BG-91: open, the trigger says so, the caret turns, the active row is named, the bar sits on it and the rows enter 35 ms apart.
    #[test]
    fn bg_91_the_open_list_names_the_active_row_and_staggers_the_rows() {
        let h = html("tien-do", true, "", false);
        assert!(
            h.contains("aria-expanded=\"true\"") && h.contains("rotate-180"),
            "{h}"
        );
        assert!(
            h.contains("aria-activedescendant=\"vw-opt-1\"") && h.contains("id=\"vw-opt-1\""),
            "{h}"
        );
        assert!(
            h.contains("translateY(32px)"),
            "bar on the selected row: {h}"
        );
        for ms in ["0ms", "35ms", "70ms"] {
            assert!(h.contains(&format!("transition-delay: {ms}")), "{ms}: {h}");
        }
        assert!(h.contains("fixed inset-0"), "a click outside closes: {h}");
        assert!(h.contains("aria-hidden=\"false\""), "{h}");
    }

    /// BG-92: the spring, the 8 px corners, the theme colours and the reduced-motion switch.
    #[test]
    fn bg_92_spring_corners_theme_and_reduced_motion() {
        let h = html("all", true, "", true);
        let (list, bar) = (
            &h[h.find("<ul").unwrap()..],
            &h[h.find("listbox-bar").unwrap() - 300..],
        );
        assert!(
            list.contains("cubic-bezier(.34,1.45,.64,1)") && list.contains("duration-[400ms]"),
            "{list}"
        );
        assert!(bar.contains("duration-[350ms]"), "{bar}");
        // Every moving part switches its transition off.
        let moving = h.matches("transition-").count();
        let calm = h.matches("motion-reduce:transition-none").count();
        assert!(
            moving > 0 && moving >= calm && calm >= 4,
            "{moving} vs {calm}: {h}"
        );
        assert!(
            h.contains("rounded-lg") && !h.contains("rounded-full") && !h.contains("rounded-xl"),
            "{h}"
        );
        assert!(
            h.contains("var(--surface)") && h.contains("var(--hover-bg)"),
            "{h}"
        );
        assert!(!h.contains("#"), "no raw colours: {h}");
        // Right-aligned to the trigger, never wider than the window.
        assert!(h.contains("right-0") && h.contains("100vw"), "{h}");
        assert!(html("all", false, "", false).contains("left-0"));
    }

    /// BG-94: wrap and Tab-picks are switches; the default table is unchanged.
    #[test]
    fn bg_94_wrap_and_tab_picks_are_options() {
        let w = |key: Key, at| key_act_with(&key, at, 3, false, true, true);
        assert_eq!(w(Key::ArrowDown, 2), Act::Move(0));
        assert_eq!(w(Key::ArrowUp, 0), Act::Move(2));
        assert_eq!(w(Key::Tab, 1), Act::Pick);
        assert_eq!(key_act(&Key::ArrowDown, 2, 3, false), Act::Move(2));
        assert_eq!(key_act(&Key::Tab, 1, 3, false), Act::Leave);
    }

    /// BG-95: no selected value: no row is selected and the trigger shows no label; a long list scrolls.
    #[test]
    fn bg_95_no_selection_and_a_scrolling_list() {
        let h = html("", true, "", false);
        assert!(!h.contains("aria-selected=\"true\""), "{h}");
        assert!(
            h.contains("max-h-64") && h.contains("overflow-y-auto"),
            "{h}"
        );
        assert!(!h.contains(">ALL</span>"), "{h}");
    }

    /// BG-93: the matched text is bold, also when it matches without marks.
    #[test]
    fn bg_93_the_matched_text_is_bold() {
        let h = html("all", true, "tien", false);
        assert!(h.contains("<b class=\"font-bold\">Tiến</b> độ"), "{h}");
        assert_eq!(html("all", true, "", false).matches("<b ").count(), 0);
    }

    fn opts3() -> Vec<Opt> {
        vec![
            Opt {
                value: "a".into(),
                label: "Bỏ nhóm".into(),
                icon: "M0 0",
                ..Opt::default()
            },
            Opt {
                value: "b".into(),
                label: "Hạn".into(),
                icon: "M1 1",
                hint: "cấp 1".into(),
                ..Opt::default()
            },
            Opt {
                value: "c".into(),
                label: "+ Thêm".into(),
                accent: true,
                divider: true,
                ..Opt::default()
            },
        ]
    }

    /// BG-119: a row can have an icon and a hint at the right, be accent coloured, have a rule above it;
    /// a heading is not a row and moves the bar down by one row.
    #[test]
    fn bg_119_rows_with_icon_hint_and_heading() {
        #[component]
        fn Root() -> Element {
            let active = use_signal(|| 1usize);
            rsx! {
                ListPanel { id: "m", options: opts3(), active, open: true, selected: None, on_pick: |_| {},
                    heading: "Nhóm cấp 1: chọn cột".to_owned() }
            }
        }
        let mut dom = VirtualDom::new(Root);
        dom.rebuild_in_place();
        let s = dioxus_ssr::render(&dom);
        assert!(s.contains("Nhóm cấp 1: chọn cột") && s.contains("data-role=\"listbox-heading\""));
        // Heading (32) + row 1 (32).
        assert!(s.contains("translateY(64px)"), "{s}");
        assert!(s.contains("d=\"M0 0\"") && s.contains("d=\"M1 1\"") && s.contains("cấp 1</span>"));
        assert_eq!(
            s.matches("shadow-[inset_0_1px_0_var(--border-c)]").count(),
            1
        );
        let last = &s[s.find("id=\"m-opt-2\"").unwrap()..];
        assert!(last.contains("text-[var(--accent-c)]") && last.contains("inset_0_1px_0"));
        // Without icon or hint the row is the plain label, as before.
        assert!(s.contains(">+ Thêm</li>") || s.contains("+ Thêm"));
        assert_eq!(s.matches("role=\"option\"").count(), 3);
    }

    /// A row with a × reports its value and closes the list, by a click or by Delete, without choosing the
    /// row; a row without one ignores Delete; an icon-only row keeps its name for the screen reader.
    #[test]
    fn a_row_can_be_removed_and_an_icon_row_has_a_name() {
        fn app() -> Element {
            let mut said = use_signal(String::new);
            let options = vec![
                Opt {
                    label: "Tất cả".into(),
                    ..Opt::default()
                },
                Opt {
                    value: "a".into(),
                    label: "Báo giá".into(),
                    remove: "Bỏ Báo giá".into(),
                    ..Opt::default()
                },
                Opt {
                    value: "add".into(),
                    label: "Thêm".into(),
                    icon: "M0 0",
                    icon_only: true,
                    ..Opt::default()
                },
            ];
            rsx! {
                p { "said:{said}" }
                Listbox {
                    id: "r", label: "Chọn", options, selected: Some(String::new()), start_open: true,
                    on_select: move |v| said.set(format!("select {v}")),
                    on_remove: move |v| said.set(format!("remove {v}")),
                }
            }
        }
        let mut page = crate::hands::Page::new(app);
        let h = page.html();
        assert_eq!(h.matches("r-remove-").count(), 1, "{h}");
        assert!(
            h.contains("aria-label=\"Thêm\"") && !h.contains(">Thêm<"),
            "{h}"
        );
        crate::a11y::assert_controls_named(&h);
        page.key("r", Key::Delete);
        assert!(page.html().contains("said:<") && page.html().contains("aria-expanded=\"true\""));
        page.key("r", Key::ArrowDown);
        page.key("r", Key::Delete);
        assert!(page.html().contains("said:remove a<"), "{}", page.html());
        assert!(page.html().contains("aria-expanded=\"false\""));

        let mut page = crate::hands::Page::new(app);
        page.press("r-remove-a");
        assert!(page.html().contains("said:remove a<"), "{}", page.html());
        assert!(page.html().contains("aria-expanded=\"false\""));
    }

    /// BG-120: a list a button opens: closed it is a hidden `listbox` with no cover over the page.
    #[test]
    fn bg_120_pop_list_closed() {
        #[component]
        fn Root() -> Element {
            let open = use_signal(|| false);
            let trigger = use_signal(|| None);
            rsx! {
                PopList { id: "p", label: "Nhóm theo", options: opts3(), selected: None, open, trigger, on_pick: |_| {}, end: true }
            }
        }
        let mut dom = VirtualDom::new(Root);
        dom.rebuild_in_place();
        let s = dioxus_ssr::render(&dom);
        assert!(
            s.contains("role=\"listbox\"")
                && s.contains("aria-hidden=\"true\"")
                && s.contains("right-0")
        );
        assert!(!s.contains("fixed inset-0"));
    }
}

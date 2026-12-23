//! G16 A8 (items 21 to 23): the chat column of the order window. `ChatView` draws a state and reports a
//! [`Ca`]; `ChatPane` owns the state and runs the plugin's `chat-*` commands (`order_window::OrderOpen`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ahw_core::order_chat::{
    Chat, MAX_FILES, MAX_MEMBERS, Member, Msg, Pick, RECENT, Reaction, channel_code, channel_title,
    drop_mention, emoji, insert_mention, is_image, keywords, mention_query, parse_chat,
    parse_members, plan_files, split_mentions, tags_in, unbase64,
};
use ahw_core::order_window::{name_color, safe_to_open, size_text};
use chrono::Timelike;
use dioxus::html::HasFileData;
use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::listbox::{match_span, split_match};
use crate::order_window::OrderOpen;
use crate::plugin_form::initials;
use crate::strings::t;

#[derive(Debug, Clone, PartialEq)]
pub enum Tr {
    Busy,
    Done(String),
    Failed(String),
}

/// The reaction picker of one message.
#[derive(Debug, Clone, PartialEq)]
pub struct Picker {
    pub msg: String,
    pub query: String,
    pub at: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ca {
    Thread(usize),
    Draft(String),
    Send,
    /// The row of the `@` list under the pointer or the arrow keys.
    Mention(usize),
    PickMember(String),
    /// Esc on the `@` list.
    Dismiss,
    /// The `@` button.
    AtButton,
    PickFiles,
    Remove(usize),
    Over(bool),
    Drop(Vec<PathBuf>),
    Translate(String),
    OpenPicker(Option<String>),
    PickerQuery(String),
    PickerAt(usize),
    React(String, String),
    CopyLink(String),
    OpenImage(String),
    OpenChatFile(String, String),
}

/// What the column draws.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatLoad {
    Loading,
    Failed(String),
    Ready(Chat),
}

#[derive(Props, Clone, PartialEq)]
pub struct ChatProps {
    pub code: String,
    pub load: ChatLoad,
    #[props(default)]
    pub active: usize,
    #[props(default)]
    pub members: Vec<Member>,
    #[props(default)]
    pub draft: String,
    /// Files waiting to be sent, each with a thumbnail when it is a picture.
    #[props(default)]
    pub picks: Vec<(Pick, Option<String>)>,
    #[props(default)]
    pub mention_at: usize,
    #[props(default)]
    pub dismissed: bool,
    #[props(default)]
    pub picker: Option<Picker>,
    #[props(default)]
    pub recent: Vec<String>,
    #[props(default)]
    pub trans: BTreeMap<String, Tr>,
    /// Pictures of the messages: path on this machine to a `data:` address.
    #[props(default)]
    pub pics: BTreeMap<String, String>,
    #[props(default)]
    pub sending: bool,
    #[props(default)]
    pub status: Option<String>,
    #[props(default)]
    pub over: bool,
    /// URL of a chat file attachment currently being downloaded/opened.
    #[props(default)]
    pub opening_file: Option<String>,
    pub on_act: EventHandler<Ca>,
}

/// The accent at 18% over what is behind: mine (bubble, reaction, thread button). Not a class: Tailwind escapes the commas.
const TINT: &str = "background-color:color-mix(in srgb, var(--accent-c) 18%, transparent)";
const SPRING: &str = "ease-[cubic-bezier(.34,1.45,.64,1)]";
const GHOST: &str = "flex h-7 w-7 shrink-0 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)] focus-visible:outline focus-visible:outline-2 focus-visible:outline-[var(--accent-c)]";

fn svg(d: &'static str) -> Element {
    rsx! {
        svg { class: "h-4 w-4", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
            path { d }
        }
    }
}

fn avatar(name: &str) -> Element {
    let c = name_color(name);
    rsx! {
        span {
            class: "flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-[10px] font-bold",
            style: format!("background-color:rgb({},{},{});color:#1f2937", c.r, c.g, c.b),
            "aria-hidden": "true",
            {initials(name)}
        }
    }
}

fn clock(at: chrono::NaiveDateTime) -> String {
    format!("{:02}:{:02}", at.hour(), at.minute())
}

/// The members the `@` list shows for what is typed.
pub fn mention_rows<'a>(draft: &str, members: &'a [Member]) -> Vec<&'a Member> {
    let Some(q) = mention_query(draft) else {
        return Vec::new();
    };
    members
        .iter()
        .filter(|m| q.is_empty() || match_span(&m.name, q).is_some())
        .take(MAX_MEMBERS)
        .collect()
}

/// The reactions the picker shows for a search, the recent ones first when nothing is typed.
pub fn picker_rows(kinds: &[String], recent: &[String], query: &str) -> Vec<String> {
    let q = query.trim().to_lowercase();
    let hit = |k: &String| {
        q.is_empty()
            || keywords(k).to_lowercase().contains(&q)
            || k.to_lowercase().contains(&q)
            || emoji(k) == q
    };
    let mut out: Vec<String> = recent
        .iter()
        .filter(|r| kinds.contains(r))
        .cloned()
        .collect();
    for k in kinds {
        if !out.contains(k) {
            out.push(k.clone());
        }
    }
    out.retain(hit);
    out
}

fn bubble(m: &Msg, p: &ChatProps, names: &[String]) -> Element {
    let on = p.on_act;
    let runs = split_mentions(&m.text, &m.mentions);
    let _ = names;
    rsx! {
        div {
            class: format!("flex max-w-full flex-col gap-1.5 rounded-lg px-2.5 py-1.5 text-sm {}", if m.mine { "" } else { "bg-[var(--hover-bg)]" }),
            style: m.mine.then_some(TINT),
            "data-role": "chat-bubble",
            if !m.text.is_empty() {
                p { class: "whitespace-pre-wrap break-words",
                    for (i, (s, tag)) in runs.iter().enumerate() {
                        if *tag {
                            span { key: "{i}", class: "font-semibold text-[var(--accent-c)]", "data-role": "chat-mention", "{s}" }
                        } else {
                            span { key: "{i}", "{s}" }
                        }
                    }
                }
            }
            for (i, path) in m.images.iter().enumerate() {
                {
                    let path_str = path.to_string_lossy().into_owned();
                    if let Some(src) = p.pics.get(&path_str) {
                        rsx! {
                            button {
                                key: "{i}",
                                class: "group/img relative block max-w-full cursor-pointer overflow-hidden rounded-md text-left focus-visible:outline focus-visible:outline-2 focus-visible:outline-[var(--accent-c)]",
                                r#type: "button",
                                title: "Xem ảnh phóng to",
                                "aria-label": "Xem ảnh phóng to",
                                onclick: { let ps = path_str.clone(); move |_| on.call(Ca::OpenImage(ps.clone())) },
                                img { class: "max-h-48 max-w-full rounded-md object-contain transition group-hover/img:brightness-110", src: "{src}", alt: t("chat.image"), "data-role": "chat-image" }
                            }
                        }
                    } else {
                        rsx! {}
                    }
                }
            }
            for (i, f) in m.files.iter().enumerate() {
                div { key: "{i}", class: "flex items-center gap-2 rounded-md bg-[var(--bg)] px-2 py-1.5", "data-role": "chat-file",
                    if !f.url.is_empty() {
                        {
                            let busy = p.opening_file.as_deref() == Some(f.url.as_str());
                            let name = f.name.clone();
                            let url = f.url.clone();
                            rsx! {
                                button {
                                    class: "flex min-w-0 flex-1 items-center gap-2 rounded text-left hover:text-[var(--accent-c)] focus-visible:outline focus-visible:outline-2 focus-visible:outline-[var(--accent-c)] disabled:opacity-60",
                                    r#type: "button",
                                    title: format!("Mở tệp {}", f.name),
                                    "aria-label": format!("Mở tệp {}", f.name),
                                    "data-role": "chat-file-open",
                                    disabled: busy,
                                    onclick: move |_| on.call(Ca::OpenChatFile(name.clone(), url.clone())),
                                    span { class: "shrink-0 text-[var(--text-muted)]",
                                        if busy {
                                            svg { class: "h-4 w-4 ahw-spin", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
                                                path { d: "M21 12a9 9 0 1 1-2.64-6.36L21 8" }
                                                path { d: "M21 3v5h-5" }
                                            }
                                        } else {
                                            {svg("M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5")}
                                        }
                                    }
                                    span { class: "min-w-0 flex-1 truncate", {f.name.clone()} }
                                }
                                button {
                                    class: GHOST,
                                    r#type: "button",
                                    title: t("chat.copy_link"),
                                    "aria-label": format!("{} {}", t("chat.copy_link"), f.name),
                                    onclick: { let u = f.url.clone(); move |_| on.call(Ca::CopyLink(u.clone())) },
                                    {svg("M10 13a5 5 0 0 0 7 0l3-3a5 5 0 0 0-7-7l-1 1M14 11a5 5 0 0 0-7 0l-3 3a5 5 0 0 0 7 7l1-1")}
                                }
                            }
                        }
                    } else {
                        span { class: "text-[var(--text-muted)]", {svg("M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5")} }
                        span { class: "min-w-0 flex-1 truncate", title: f.name.clone(), {f.name.clone()} }
                    }
                }
            }
        }
    }
}

fn reactions(m: &Msg, p: &ChatProps, open: bool) -> Element {
    let on = p.on_act;
    let kinds = match &p.load {
        ChatLoad::Ready(c) => c.kinds.clone(),
        _ => Vec::new(),
    };
    let rows = p
        .picker
        .as_ref()
        .map(|k| picker_rows(&kinds, &p.recent, &k.query))
        .unwrap_or_default();
    rsx! {
        div { class: format!("relative flex flex-wrap items-center gap-1 {}", if m.mine { "justify-end" } else { "" }), "data-role": "chat-reactions",
            for r in m.reactions.iter() {
                {reaction_chip(m, r, &kinds, on)}
            }
            button {
                class: format!("{GHOST} h-6 w-6 {}", if m.reactions.is_empty() && !open { "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100" } else { "" }),
                r#type: "button",
                title: t("chat.react"),
                "aria-label": t("chat.react"),
                "aria-haspopup": "dialog",
                "aria-expanded": open.to_string(),
                "data-role": "chat-react-open",
                id: format!("chat-react-{}", m.id),
                onclick: { let id = m.id.clone(); move |_| on.call(Ca::OpenPicker(if open { None } else { Some(id.clone()) })) },
                {svg("M12 21a9 9 0 1 1 0-18 9 9 0 0 1 0 18zM8 14s1.5 2 4 2 4-2 4-2M9 9h.01M15 9h.01")}
            }
            if open && let Some(k) = &p.picker {
                {picker(m, k, &rows, &p.recent, on)}
            }
        }
    }
}

/// The name a reader hears for a reaction; one that is not Teams' own (an emoji put there in Teams) is read as it is.
fn kind_label(kind: &str) -> String {
    match kind {
        "like" => t("chat.k_like"),
        "heart" => t("chat.k_heart"),
        "laugh" => t("chat.k_laugh"),
        "surprised" => t("chat.k_surprised"),
        "sad" => t("chat.k_sad"),
        "angry" => t("chat.k_angry"),
        other => return other.to_owned(),
    }
    .to_owned()
}

fn reaction_chip(m: &Msg, r: &Reaction, kinds: &[String], on: EventHandler<Ca>) -> Element {
    let label = format!("{} {}", kind_label(&r.kind), r.n);
    // Someone else's reaction that Graph would not take from us (M19) cannot be switched on from here.
    let locked = !r.mine && !kinds.contains(&r.kind);
    rsx! {
        button {
            key: "{r.kind}",
            class: format!("flex h-6 items-center gap-1 rounded-full border px-2 text-xs {}", if r.mine { "border-[var(--accent-c)]" } else { "border-[var(--border-c)] hover:bg-[var(--hover-bg)] disabled:cursor-default disabled:hover:bg-transparent" }),
            style: r.mine.then_some(TINT),
            r#type: "button",
            disabled: locked,
            "aria-pressed": r.mine.to_string(),
            "aria-label": label,
            title: r.who.join(", "),
            "data-role": "chat-reaction",
            onclick: { let (id, k) = (m.id.clone(), r.kind.clone()); move |_| on.call(Ca::React(id.clone(), k.clone())) },
            span { "aria-hidden": "true", {emoji(&r.kind).to_owned()} }
            span { "{r.n}" }
        }
    }
}

/// The box of item 21.5: search, the recent ones, then the grid of eight columns.
fn picker(
    m: &Msg,
    k: &Picker,
    rows: &[String],
    recent: &[String],
    on: EventHandler<Ca>,
) -> Element {
    let n = rows.len();
    let (at, rows_now) = (k.at, rows.to_vec());
    let id = m.id.clone();
    let cell = {
        let id = id.clone();
        move |kind: &String, i: Option<usize>| {
            let (id2, k2) = (id.clone(), kind.clone());
            let lit = i.is_some_and(|i| i == k.at);
            rsx! {
                button {
                    key: "{kind}-{i:?}",
                    class: format!("flex h-8 w-8 items-center justify-center rounded-lg text-lg transition-transform duration-200 {SPRING} hover:scale-125 focus-visible:scale-125 motion-reduce:transition-none motion-reduce:hover:scale-100 motion-reduce:focus-visible:scale-100 {}", if lit { "bg-[var(--hover-bg)]" } else { "" }),
                    r#type: "button",
                    "aria-label": format!("{} {}", t("chat.react"), kind_label(kind)),
                    "data-role": "chat-emoji",
                    onclick: move |_| on.call(Ca::React(id2.clone(), k2.clone())),
                    span { "aria-hidden": "true", {emoji(kind).to_owned()} }
                }
            }
        }
    };
    let mid = id.clone();
    rsx! {
        div {
            class: "ahw-pop absolute bottom-full left-0 z-40 mb-1 w-72 max-w-[90vw] rounded-xl bg-[var(--surface)] p-2 shadow-lg ring-1 ring-[var(--border-c)]",
            role: "dialog",
            "aria-label": t("chat.picker"),
            "data-role": "chat-picker",
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    // Closes the box only; the window stays.
                    e.stop_propagation();
                    e.prevent_default();
                    on.call(Ca::OpenPicker(None));
                }
            },
            input {
                // The arrows and Enter belong to the search box only: Enter on another button is that button's click.
                onkeydown: move |e: KeyboardEvent| {
                    if e.is_composing() {
                        return;
                    }
                    let step = |d: isize| {
                        if n > 0 {
                            e.prevent_default();
                            on.call(Ca::PickerAt((at as isize + d).clamp(0, n as isize - 1) as usize));
                        }
                    };
                    match e.key() {
                        Key::ArrowRight => step(1),
                        Key::ArrowLeft => step(-1),
                        Key::ArrowDown => step(8),
                        Key::ArrowUp => step(-8),
                        Key::Home => step(-(at as isize)),
                        Key::End => step(n as isize),
                        Key::Enter => {
                            e.prevent_default();
                            if let Some(kind) = rows_now.get(at).or(rows_now.first()) {
                                on.call(Ca::React(mid.clone(), kind.clone()));
                            }
                        }
                        _ => {}
                    }
                },
                class: "mb-2 h-8 w-full rounded-lg border border-[var(--accent-c)] bg-[var(--bg)] px-2 text-sm outline-none",
                r#type: "text",
                placeholder: t("chat.search_emoji"),
                "aria-label": t("chat.search_emoji"),
                value: k.query.clone(),
                onmounted: |e: MountedEvent| { let el = e.data(); spawn(async move { let _ = el.set_focus(true).await; }); },
                oninput: move |e| on.call(Ca::PickerQuery(e.value())),
            }
            if k.query.is_empty() && !recent.is_empty() {
                div { class: "mb-2 grid grid-cols-8 gap-0.5 border-b border-[var(--border-c)] pb-2", role: "group", "aria-label": t("chat.recent"),
                    for kind in recent.iter().take(RECENT) {
                        {cell(kind, None)}
                    }
                }
            }
            div { class: "grid grid-cols-8 gap-0.5", role: "group", "data-role": "chat-emoji-grid",
                for (i, kind) in rows.iter().enumerate() {
                    {cell(kind, Some(i))}
                }
                if rows.is_empty() {
                    p { class: "col-span-8 px-1 py-2 text-sm text-[var(--text-muted)]", {t("chat.no_emoji")} }
                }
            }
        }
    }
}

fn message(m: &Msg, p: &ChatProps, names: &[String]) -> Element {
    let on = p.on_act;
    let open = p.picker.as_ref().is_some_and(|k| k.msg == m.id);
    let tr = p.trans.get(&m.id);
    rsx! {
        article {
            class: format!("group flex gap-2 {}", if m.mine { "flex-row-reverse" } else { "" }),
            "data-role": if m.mine { "chat-msg-mine" } else { "chat-msg" },
            {avatar(&m.who)}
            div { class: format!("flex min-w-0 max-w-[85%] flex-col gap-1 {}", if m.mine { "items-end" } else { "items-start" }),
                div { class: format!("flex items-baseline gap-2 text-xs {}", if m.mine { "flex-row-reverse" } else { "" }),
                    span { class: "font-semibold", {if m.mine { t("chat.you").to_owned() } else { m.who.clone() }} }
                    if let Some(at) = m.at {
                        span { class: "text-[var(--text-muted)]", {clock(at)} }
                    }
                    if !m.text.is_empty() {
                        button {
                            class: "text-[var(--accent-c)] hover:underline",
                            r#type: "button",
                            "data-role": "chat-translate",
                            onclick: { let id = m.id.clone(); move |_| on.call(Ca::Translate(id.clone())) },
                            {t("chat.translate")}
                        }
                    }
                }
                {bubble(m, p, names)}
                match tr {
                    Some(Tr::Busy) => rsx! { p { class: "text-xs text-[var(--text-muted)]", role: "status", {t("chat.translating")} } },
                    Some(Tr::Done(s)) => rsx! {
                        p { class: "whitespace-pre-wrap break-words rounded-md border border-dashed border-[var(--border-c)] px-2 py-1 text-xs", "data-role": "chat-translation",
                            span { class: "mr-1 text-[var(--text-muted)]", {t("chat.translated")} }
                            "{s}"
                        }
                    },
                    Some(Tr::Failed(why)) => rsx! { p { class: "text-xs text-[var(--err)]", role: "alert", "{why}" } },
                    None => rsx! {},
                }
                {reactions(m, p, open)}
            }
        }
    }
}

fn day_rule(label: String) -> Element {
    rsx! {
        div { class: "flex items-center gap-2 text-xs text-[var(--text-muted)]", role: "separator", "data-role": "chat-day",
            span { class: "h-px flex-1 bg-[var(--border-c)]" }
            span { "{label}" }
            span { class: "h-px flex-1 bg-[var(--border-c)]" }
        }
    }
}

fn skeleton() -> Element {
    rsx! {
        div { class: "flex flex-col gap-4", "aria-busy": "true", "data-role": "chat-loading",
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

/// The whole column.
#[allow(non_snake_case)]
pub fn ChatView(p: ChatProps) -> Element {
    let on = p.on_act;
    let (threads, msgs) = match &p.load {
        ChatLoad::Ready(c) => (
            c.threads.as_slice(),
            c.threads
                .get(p.active)
                .map(|t| t.msgs.as_slice())
                .unwrap_or(&[]),
        ),
        _ => (&[][..], &[][..]),
    };
    let active_thread = threads.get(p.active);
    let active_empty_hint = active_thread.and_then(|th| {
        th.id.is_empty().then(|| {
            let code = channel_code(&th.channel).unwrap_or("VN");
            format!("Chưa có cuộc hội thoại {code}. Gửi tin nhắn đầu tiên để tạo mới.")
        })
    });
    let names: Vec<String> = p.members.iter().map(|m| m.name.clone()).collect();
    let rows = if p.dismissed {
        Vec::new()
    } else {
        mention_rows(&p.draft, &p.members)
    };
    let list_open = !rows.is_empty();
    let query = mention_query(&p.draft).unwrap_or_default().to_owned();
    let can_send = !p.sending && (!p.draft.trim().is_empty() || !p.picks.is_empty());
    let mut day = None;
    rsx! {
        div {
            class: "relative flex min-h-0 flex-1 flex-col gap-3",
            "data-role": "chat-col",
            ondragover: move |e| { e.prevent_default(); on.call(Ca::Over(true)); },
            ondragleave: move |_| on.call(Ca::Over(false)),
            ondrop: move |e| {
                e.prevent_default();
                on.call(Ca::Drop(e.files().iter().map(|f| f.path()).collect()));
            },
            if !threads.is_empty() {
                div { class: "flex shrink-0 gap-2", role: "tablist", "aria-label": t("order.chat"), "data-role": "chat-threads",
                    for (i, th) in threads.iter().enumerate() {
                        {
                            let code = channel_code(&th.channel);
                            let title = (!th.channel_name.is_empty())
                                .then_some(th.channel_name.as_str())
                                .or_else(|| channel_title(&th.channel));
                            let count = th.msgs.len();
                            let label = match code {
                                Some(c) => c.to_owned(),
                                None if i > 0 => format!("Re: {} ({})", p.code, i + 1),
                                None => format!("Re: {}", p.code),
                            };
                            let badge_cls = if i == p.active {
                                "rounded px-1.5 py-0.5 text-[11px] font-medium tabular-nums leading-none text-[var(--text)]"
                            } else {
                                "rounded px-1.5 py-0.5 text-[11px] font-medium tabular-nums leading-none bg-[var(--hover-bg)] text-[var(--text-muted)]"
                            };
                            rsx! {
                                button {
                                    key: "{i}",
                                    class: format!("inline-flex h-8 items-center gap-1.5 rounded-lg border px-3 text-xs font-semibold {}", if i == p.active { "border-[var(--accent-c)]" } else { "border-[var(--border-c)] hover:bg-[var(--hover-bg)]" }),
                                    style: (i == p.active).then_some(TINT),
                                    r#type: "button",
                                    role: "tab",
                                    title: title,
                                    "aria-selected": (i == p.active).to_string(),
                                    onclick: move |_| on.call(Ca::Thread(i)),
                                    "{label}"
                                    if code.is_some() {
                                        span {
                                            class: badge_cls,
                                            style: (i == p.active).then_some(TINT),
                                            "data-role": "chat-thread-count",
                                            "{count}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div {
                id: "chat-scroll",
                class: "flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto pr-1",
                tabindex: "0",
                role: "log",
                "aria-label": t("order.chat"),
                "data-role": "chat-scroll",
                match &p.load {
                    ChatLoad::Loading => skeleton(),
                    ChatLoad::Failed(why) => rsx! {
                        p { class: "text-sm text-[var(--err)]", role: "alert", "data-role": "chat-error", {t("chat.load_error")} ": " "{why}" }
                    },
                    ChatLoad::Ready(_) => rsx! {
                        if msgs.is_empty() {
                            p { class: "m-auto text-center text-sm text-[var(--text-muted)]", "data-role": "chat-empty",
                                if let Some(hint) = active_empty_hint { "{hint}" } else { {t("chat.empty")} }
                            }
                        }
                        for m in msgs.iter() {
                            {
                                let d = m.at.map(|a| a.date());
                                let rule = (d.is_some() && d != day).then(|| d.map(ahw_core::order_chat::day_label)).flatten();
                                if d.is_some() { day = d; }
                                rsx! {
                                    div { key: "{m.id}", class: "flex flex-col gap-3",
                                        if let Some(l) = rule { {day_rule(l)} }
                                        {message(m, &p, &names)}
                                    }
                                }
                            }
                        }
                    },
                }
            }
            div { class: "relative shrink-0",
                if list_open {
                    ul {
                        id: "chat-mentions",
                        class: "ahw-pop absolute bottom-full left-0 right-0 z-40 mb-2 flex flex-col gap-0.5 rounded-xl bg-[var(--surface)] p-1.5 shadow-lg ring-1 ring-[var(--border-c)]",
                        role: "listbox",
                        "aria-label": t("chat.members"),
                        "data-role": "chat-mentions",
                        for (i, m) in rows.iter().enumerate() {
                            {
                                let (before, mid, after) = split_match(&m.name, &query);
                                let name = m.name.clone();
                                rsx! {
                                    li { key: "{m.name}", id: "chat-mention-{i}", role: "option", "aria-selected": (i == p.mention_at).to_string(),
                                        button {
                                            class: format!("flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm {}", if i == p.mention_at { "bg-[var(--hover-bg)]" } else { "" }),
                                            r#type: "button",
                                            onmouseenter: move |_| on.call(Ca::Mention(i)),
                                            onclick: move |_| on.call(Ca::PickMember(name.clone())),
                                            {avatar(&m.name)}
                                            span { class: "min-w-0 flex-1 truncate", "{before}" b { "{mid}" } "{after}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div {
                    class: "flex flex-col gap-2 rounded-xl border border-[var(--border-c)] bg-[var(--bg)] p-2 focus-within:border-[var(--accent-c)] focus-within:ring-1 focus-within:ring-[var(--accent-c)]",
                    "data-role": "chat-composer",
                    if !p.picks.is_empty() {
                        div { class: "flex max-h-28 flex-wrap gap-2 overflow-y-auto", "data-role": "chat-picks",
                            for (i, (f, thumb)) in p.picks.iter().enumerate() {
                                div { key: "{i}", class: "flex max-w-full items-center gap-2 rounded-lg bg-[var(--hover-bg)] px-2 py-1.5 text-xs", "data-role": "chat-pick",
                                    if let Some(src) = thumb {
                                        img { class: "h-8 w-8 rounded object-cover", src: "{src}", alt: "" }
                                    } else {
                                        span { class: "flex h-8 w-8 items-center justify-center rounded bg-[var(--bg)] text-[var(--text-muted)]", {svg("M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8zM14 3v5h5")} }
                                    }
                                    span { class: "flex min-w-0 flex-col",
                                        span { class: "max-w-[8rem] truncate font-semibold", title: f.name.clone(), {f.name.clone()} }
                                        span { class: "text-[var(--text-muted)]", {size_text(f.size)} }
                                    }
                                    button {
                                        class: "rounded px-1 text-[var(--text-muted)] hover:text-[var(--text)]",
                                        r#type: "button",
                                        "aria-label": format!("{} {}", t("order.remove"), f.name),
                                        onclick: move |_| on.call(Ca::Remove(i)),
                                        "×"
                                    }
                                }
                            }
                        }
                    }
                    textarea {
                        id: "chat-input",
                        class: "w-full resize-none bg-transparent text-sm outline-none",
                        rows: p.draft.lines().count().clamp(2, 6).to_string(),
                        placeholder: t("chat.placeholder"),
                        "aria-label": t("chat.placeholder"),
                        value: p.draft.clone(),
                        role: "combobox",
                        "aria-expanded": list_open.to_string(),
                        "aria-controls": "chat-mentions",
                        "aria-activedescendant": list_open.then(|| format!("chat-mention-{}", p.mention_at)),
                        "aria-autocomplete": "list",
                        "data-role": "chat-input",
                        oninput: move |e| on.call(Ca::Draft(e.value())),
                        onkeydown: {
                            let (rows, draft, names) = (rows.iter().map(|m| m.name.clone()).collect::<Vec<_>>(), p.draft.clone(), names.clone());
                            let at = p.mention_at;
                            move |e: KeyboardEvent| {
                                // A key that settles an IME word (Telex) is not a command.
                                if e.is_composing() {
                                    return;
                                }
                                let n = rows.len();
                                match e.key() {
                                    Key::ArrowDown if n > 0 => { e.prevent_default(); on.call(Ca::Mention((at + 1) % n)); }
                                    Key::ArrowUp if n > 0 => { e.prevent_default(); on.call(Ca::Mention((at + n - 1) % n)); }
                                    Key::Enter | Key::Tab if n > 0 => {
                                        e.prevent_default();
                                        on.call(Ca::PickMember(rows[at.min(n - 1)].clone()));
                                    }
                                    Key::Escape if n > 0 => {
                                        // Closes the list only; the window stays.
                                        e.stop_propagation();
                                        e.prevent_default();
                                        on.call(Ca::Dismiss);
                                    }
                                    Key::Enter if !e.modifiers().contains(Modifiers::SHIFT) => {
                                        e.prevent_default();
                                        on.call(Ca::Send);
                                    }
                                    Key::Backspace => {
                                        if let Some(rest) = drop_mention(&draft, &names) {
                                            e.prevent_default();
                                            on.call(Ca::Draft(rest));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        },
                    }
                    div { class: "flex items-center gap-1",
                        button {
                            class: GHOST, r#type: "button", title: t("chat.attach"), "aria-label": t("chat.attach"), "data-role": "chat-attach",
                            onclick: move |_| on.call(Ca::PickFiles),
                            {svg("M21 11l-9 9a5 5 0 0 1-7-7l9-9a3 3 0 0 1 4 4l-9 9a1 1 0 0 1-2-2l8-8")}
                        }
                        button {
                            class: GHOST, r#type: "button", title: t("chat.at"), "aria-label": t("chat.at"), "data-role": "chat-at",
                            onclick: move |_| on.call(Ca::AtButton),
                            {svg("M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0zM16 12v1.5a2.5 2.5 0 0 0 5 0V12a9 9 0 1 0-3.5 7.1")}
                        }
                        span { class: "min-w-0 flex-1 truncate px-1 text-xs text-[var(--text-muted)]", "data-role": "chat-hint", {t("chat.hint")} }
                        button {
                            class: format!("flex h-7 w-7 shrink-0 items-center justify-center rounded-lg {}", if can_send { "text-[var(--accent-c)] hover:bg-[var(--hover-bg)]" } else { "cursor-not-allowed text-[var(--text-muted)] opacity-60" }),
                            r#type: "button",
                            disabled: !can_send,
                            title: t("assistant.send"),
                            "aria-label": t("assistant.send"),
                            "aria-busy": p.sending.then_some("true"),
                            "data-role": "chat-send",
                            onclick: move |_| on.call(Ca::Send),
                            {svg("M22 2 11 13M22 2l-7 20-4-9-9-4z")}
                        }
                    }
                }
            }
            if let Some(s) = &p.status {
                p { class: "shrink-0 text-xs text-[var(--err)]", role: "alert", "data-role": "chat-status", "{s}" }
            }
            if p.over {
                div {
                    class: "pointer-events-none absolute inset-0 z-50 flex items-center justify-center rounded-xl border-2 border-dashed border-[var(--accent-c)] text-sm font-semibold text-[var(--accent-c)]",
                    style: "background-color:color-mix(in srgb, var(--surface) 85%, transparent)",
                    "data-role": "chat-drop",
                    {t("chat.drop")}
                }
            }
        }
    }
}

/// How big a thumbnail of a file waiting to be sent may be, and a picture in a message.
const THUMB_MAX: u64 = 1 << 20;
const PIC_MAX: u64 = 10 << 20;

fn data_url(path: &Path, size_cap: u64) -> Option<String> {
    let size = std::fs::metadata(path).ok()?.len();
    if size > size_cap {
        return None;
    }
    let ext = path.extension()?.to_str()?.to_lowercase();
    let kind = if ext == "jpg" { "jpeg".to_owned() } else { ext };
    Some(format!(
        "data:image/{kind};base64,{}",
        ahw_core::files::base64(&std::fs::read(path).ok()?)
    ))
}

/// Pasted pictures wait as `<temp>/ahw-chat/<n>/<name>`; one folder per file.
fn temp_root() -> PathBuf {
    std::env::temp_dir().join("ahw-chat")
}

/// Deletes the folder of a pasted file; any other file is left alone.
fn drop_temp(p: &Path) {
    if let Some(d) = p.parent()
        && d.parent() == Some(temp_root().as_path())
    {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Pasted files of a window that went away without sending are cleared a day later, when a window opens.
fn sweep_temp() {
    let day = Duration::from_secs(24 * 3600);
    for e in std::fs::read_dir(temp_root())
        .into_iter()
        .flatten()
        .flatten()
    {
        let old = (e.metadata().and_then(|m| m.modified()).ok())
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > day);
        if old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Whether the thread goes to its newest message whatever the reader was doing: a new thread, the first
/// read, or one more message that is the reader's own. Someone else's message only follows a reader at the end.
fn scrolls_down(old: (usize, usize), new: (usize, usize), last_mine: bool) -> bool {
    old.1 != new.1 || (old.0 == 0 && new.0 > 0) || (new.0 > old.0 && last_mine)
}

fn picks_of(paths: Vec<PathBuf>) -> (Vec<Pick>, Vec<String>) {
    let mut said = Vec::new();
    let mut found = Vec::new();
    for p in paths {
        let name = p
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        match std::fs::metadata(&p) {
            Ok(m) if m.is_file() => found.push(Pick {
                name,
                size: m.len(),
                path: p,
            }),
            Ok(_) => said.push(t("chat.is_dir").replace("{name}", &name)),
            Err(e) => said.push(format!("{name}: {e}")),
        }
    }
    (found, said)
}

/// "Dịch" with the AI account of the app (item 21.2): the model the assistant uses, else the first one.
fn translate(text: &str) -> Result<String, String> {
    use ahw_core::ai::models::Models;
    use ahw_core::ai::provider::{Message, Request};
    let dir = crate::data_dir();
    let models = Models::open(dir.join("models.json"));
    let chosen = ahw_core::assistant::AssistantSettings::load(&dir)
        .ok()
        .and_then(|s| s.model);
    let def = match chosen {
        Some(id) => models
            .resolve("chat", Some(&id))
            .map_err(|e| e.to_string())?,
        None => (models.list().map_err(|e| e.to_string())?)
            .into_iter()
            .next()
            .ok_or_else(|| t("chat.no_model").to_owned())?,
    };
    let ctx = ahw_core::context::Context::new();
    let _keys = ahw_core::secrets::provide(&ctx, ahw_core::secrets::default_store());
    let provider = ahw_core::ai::provider_for(Some(&ctx), &def, &dir).map_err(|e| e.to_string())?;
    let req = Request {
        system: "Dịch tin nhắn của người dùng sang tiếng Việt. Chỉ trả bản dịch, không giải thích. Giữ nguyên tên người, mã đơn, tên tệp.".into(),
        messages: vec![Message::User(text.to_owned())],
        tools: Vec::new(),
        timeout: Duration::from_secs(60),
    };
    // `provider_for` errors never carry the key (ProviderError::redact).
    let r = provider.complete(&req).map_err(|e| e.to_string())?;
    Ok(r.text.trim().to_owned())
}

fn focus_react(msg: &str) {
    let id = serde_json::to_string(&format!("chat-react-{msg}")).unwrap_or_default();
    let _ = document::eval(&format!("document.getElementById({id})?.focus()"));
}

type Waiting = Vec<(Pick, Option<String>)>;

/// Makes the files ready to wait (size, thumbnail) off the interface thread, and says what was refused.
async fn prepare(found: Vec<Pick>, have: usize) -> (Waiting, Vec<String>) {
    tokio::task::spawn_blocking(move || {
        let (ok, said) = plan_files(have, found);
        let ok = ok
            .into_iter()
            .map(|p| {
                let thumb = is_image(&p.name)
                    .then(|| data_url(&p.path, THUMB_MAX))
                    .flatten();
                (p, thumb)
            })
            .collect();
        (ok, said)
    })
    .await
    .unwrap_or_default()
}

/// Puts files in the waiting row.
async fn add_picks(
    found: Vec<Pick>,
    mut picks: Signal<Waiting>,
    mut status: Signal<Option<String>>,
) {
    let (ok, said) = prepare(found, picks.peek().len()).await;
    if !said.is_empty() {
        status.set(Some(said.join(" · ")));
    }
    // Two additions can overlap while the files are read: the room is counted again here.
    let room = MAX_FILES.saturating_sub(picks.peek().len());
    for (i, (p, thumb)) in ok.into_iter().enumerate() {
        if i < room {
            picks.write().push((p, thumb));
        } else {
            drop_temp(&p.path);
        }
    }
}

/// Files named by path (the dialog, a drop): looked at off the interface thread.
async fn add_paths(
    paths: Vec<PathBuf>,
    picks: Signal<Waiting>,
    mut status: Signal<Option<String>>,
) {
    let (found, said) = tokio::task::spawn_blocking(move || picks_of(paths))
        .await
        .unwrap_or_default();
    if !said.is_empty() {
        status.set(Some(said.join(" · ")));
    }
    add_picks(found, picks, status).await;
}

#[derive(Debug, Clone, PartialEq)]
struct GalleryImg {
    path: String,
    src: String,
    name: String,
    who: String,
    at: String,
}

fn collect_gallery(
    load: &ChatLoad,
    active: usize,
    pics: &BTreeMap<String, String>,
) -> Vec<GalleryImg> {
    let ChatLoad::Ready(c) = load else {
        return Vec::new();
    };
    let Some(th) = c.threads.get(active) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for m in &th.msgs {
        let who = if m.who.is_empty() {
            if m.mine {
                "Bạn".to_owned()
            } else {
                "Thành viên".to_owned()
            }
        } else {
            m.who.clone()
        };
        let at = m.at.map(clock).unwrap_or_default();
        for p in &m.images {
            let path = p.to_string_lossy().into_owned();
            if let Some(src) = pics.get(&path) {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("image")
                    .to_owned();
                out.push(GalleryImg {
                    path,
                    src: src.clone(),
                    name,
                    who: who.clone(),
                    at: at.clone(),
                });
            }
        }
    }
    out
}

fn open_image_external(path: &str) {
    let p = path.to_owned();
    tokio::task::spawn_blocking(move || {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("rundll32")
                .args(["url.dll,FileProtocolHandler", &p])
                .creation_flags(0x0800_0000)
                .spawn();
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = std::process::Command::new("xdg-open").arg(&p).spawn();
        }
    });
}

fn save_image_as(path: &str, name: &str, mut status: Signal<Option<String>>) {
    let src = PathBuf::from(path);
    let file_name = name.to_owned();
    spawn(async move {
        let res = tokio::task::spawn_blocking(move || {
            let ext = src
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("png")
                .to_owned();
            let Some(dest) = rfd::FileDialog::new()
                .set_file_name(&file_name)
                .add_filter("Ảnh", &[ext.as_str(), "png", "jpg", "jpeg", "webp", "gif"])
                .save_file()
            else {
                return Ok(false);
            };
            std::fs::copy(&src, &dest)
                .map(|_| true)
                .map_err(|e| format!("Không lưu được ảnh: {e}"))
        })
        .await
        .unwrap_or_else(|e| Err(format!("Không lưu được ảnh: {e}")));
        if let Err(e) = res {
            status.set(Some(e));
        }
    });
}

fn lb_icon(d: &'static str) -> Element {
    rsx! {
        svg { class: "h-4 w-4", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true",
            path { d }
        }
    }
}

/// Full-window dark image viewer modeled after Microsoft Teams: top bar (back, sender/meta,
/// zoom -, reset, zoom +, open external, save), prev/next chevrons, wheel zoom, drag pan,
/// and a bottom thumbnail strip.
#[component]
fn ImageLightbox(
    gallery: Vec<GalleryImg>,
    current: String,
    mut lightbox: Signal<Option<String>>,
    mut zoom: Signal<f64>,
    mut pan: Signal<(f64, f64)>,
    mut drag: Signal<Option<(f64, f64, f64, f64)>>,
    status: Signal<Option<String>>,
) -> Element {
    let idx = gallery.iter().position(|g| g.path == current).unwrap_or(0);
    let Some(item) = gallery.get(idx).cloned() else {
        return rsx! {};
    };
    let count = gallery.len();
    let z = zoom();
    let (px, py) = pan();
    let pct = (z * 100.0).round() as i32;
    let subtitle = if item.at.is_empty() {
        format!("{} · {} / {}", item.name, idx + 1, count)
    } else if count > 1 {
        format!("{} · {} · {} / {}", item.name, item.at, idx + 1, count)
    } else {
        format!("{} · {}", item.name, item.at)
    };
    let btn_cls = "ahw-lb-btn";
    let g_key = gallery.clone();
    let g_prev = gallery.clone();
    let g_next = gallery.clone();
    let cur_path_open = item.path.clone();
    let cur_path_save = item.path.clone();
    let cur_name_save = item.name.clone();
    let close_lb = move || {
        let mut lb = lightbox;
        let mut zm = zoom;
        let mut pn = pan;
        let mut dr = drag;
        lb.set(None);
        zm.set(1.0);
        pn.set((0.0, 0.0));
        dr.set(None);
    };
    let go_lb = move |g: &[GalleryImg], next_idx: usize| {
        if let Some(target) = g.get(next_idx) {
            let mut lb = lightbox;
            let mut zm = zoom;
            let mut pn = pan;
            let mut dr = drag;
            lb.set(Some(target.path.clone()));
            zm.set(1.0);
            pn.set((0.0, 0.0));
            dr.set(None);
        }
    };
    rsx! {
        div {
            id: "chat-lightbox",
            class: "ahw-lb",
            tabindex: "0",
            role: "dialog",
            "aria-modal": "true",
            "aria-label": "Xem ảnh phóng to",
            "data-role": "chat-lightbox",
            onkeydown: move |e: KeyboardEvent| {
                match e.key() {
                    Key::Escape => {
                        e.stop_propagation();
                        e.prevent_default();
                        close_lb();
                    }
                    Key::ArrowLeft if count > 1 => {
                        e.stop_propagation();
                        e.prevent_default();
                        let prev = if idx == 0 { count - 1 } else { idx - 1 };
                        go_lb(&g_key, prev);
                    }
                    Key::ArrowRight if count > 1 => {
                        e.stop_propagation();
                        e.prevent_default();
                        go_lb(&g_key, (idx + 1) % count);
                    }
                    Key::Character(ref c) if c == "+" || c == "=" => {
                        e.prevent_default();
                        let nz = (*zoom.peek() + 0.25).min(5.0);
                        zoom.set(nz);
                    }
                    Key::Character(ref c) if c == "-" => {
                        e.prevent_default();
                        let nz = (*zoom.peek() - 0.25).max(0.5);
                        zoom.set(nz);
                        if nz <= 1.0 { pan.set((0.0, 0.0)); }
                    }
                    Key::Character(ref c) if c == "0" => {
                        e.prevent_default();
                        zoom.set(1.0);
                        pan.set((0.0, 0.0));
                    }
                    _ => {}
                }
            },
            // Top bar (Microsoft Teams layout)
            header {
                class: "ahw-lb-bar",
                onclick: move |e| e.stop_propagation(),
                div { class: "flex min-w-0 items-center gap-3",
                    button {
                        class: "ahw-lb-btn ahw-lb-back",
                        r#type: "button",
                        title: "Đóng (Esc)",
                        "aria-label": "Đóng (Esc)",
                        "data-role": "lightbox-close",
                        onclick: move |_| close_lb(),
                        {lb_icon("M19 12H5M12 19l-7-7 7-7")}
                    }
                    div { class: "min-w-0 leading-tight",
                        div { class: "truncate text-sm font-semibold", {item.who.clone()} }
                        div { class: "ahw-lb-sub truncate", {subtitle} }
                    }
                }
                div { class: "flex shrink-0 items-center gap-1",
                    button {
                        class: btn_cls,
                        r#type: "button",
                        title: "Thu nhỏ (-)",
                        "aria-label": "Thu nhỏ",
                        "data-role": "lightbox-zoom-out",
                        onclick: move |_| {
                            let nz = (*zoom.peek() - 0.25).max(0.5);
                            zoom.set(nz);
                            if nz <= 1.0 { pan.set((0.0, 0.0)); }
                        },
                        {lb_icon("M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM21 21l-4.35-4.35M8 11h6")}
                    }
                    button {
                        class: "ahw-lb-pct",
                        r#type: "button",
                        title: "Đặt lại tỷ lệ 100% (0)",
                        "data-role": "lightbox-zoom-reset",
                        onclick: move |_| {
                            zoom.set(1.0);
                            pan.set((0.0, 0.0));
                        },
                        "{pct}%"
                    }
                    button {
                        class: btn_cls,
                        r#type: "button",
                        title: "Phóng to (+)",
                        "aria-label": "Phóng to",
                        "data-role": "lightbox-zoom-in",
                        onclick: move |_| {
                            let nz = (*zoom.peek() + 0.25).min(5.0);
                            zoom.set(nz);
                        },
                        {lb_icon("M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM21 21l-4.35-4.35M11 8v6M8 11h6")}
                    }
                    div { class: "ahw-lb-sep" }
                    button {
                        class: btn_cls,
                        r#type: "button",
                        title: "Mở bằng ứng dụng ngoài",
                        "aria-label": "Mở bằng ứng dụng ngoài",
                        "data-role": "lightbox-open-ext",
                        onclick: move |_| open_image_external(&cur_path_open),
                        {lb_icon("M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6M15 3h6v6M10 14 21 3")}
                    }
                    button {
                        class: btn_cls,
                        r#type: "button",
                        title: "Lưu ảnh về máy",
                        "aria-label": "Lưu ảnh về máy",
                        "data-role": "lightbox-save",
                        onclick: move |_| save_image_as(&cur_path_save, &cur_name_save, status),
                        {lb_icon("M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3")}
                    }
                }
            }
            // Center image stage
            div {
                class: format!(
                    "ahw-lb-stage {}",
                    if drag().is_some() { "is-grabbing" } else if z > 1.0 { "is-grab" } else { "is-zoom-in" }
                ),
                onclick: move |_| close_lb(),
                onwheel: move |e: WheelEvent| {
                    e.prevent_default();
                    let dy = e.delta().strip_units().y;
                    let step = if dy < 0.0 { 0.25 } else { -0.25 };
                    let nz = (*zoom.peek() + step).clamp(0.5, 5.0);
                    zoom.set(nz);
                    if nz <= 1.0 {
                        pan.set((0.0, 0.0));
                    }
                },
                onmousemove: move |e: MouseEvent| {
                    if let Some((sx, sy, ox, oy)) = *drag.peek() {
                        let c = e.client_coordinates();
                        pan.set((ox + (c.x - sx), oy + (c.y - sy)));
                    }
                },
                onmouseup: move |_| drag.set(None),
                onmouseleave: move |_| drag.set(None),
                if count > 1 {
                    button {
                        class: "ahw-lb-nav ahw-lb-prev",
                        r#type: "button",
                        title: "Ảnh trước (←)",
                        "aria-label": "Ảnh trước",
                        "data-role": "lightbox-prev",
                        onclick: move |e: MouseEvent| {
                            e.stop_propagation();
                            let prev = if idx == 0 { count - 1 } else { idx - 1 };
                            go_lb(&g_prev, prev);
                        },
                        {lb_icon("M15 18l-6-6 6-6")}
                    }
                }
                img {
                    class: "ahw-lb-img",
                    style: format!("transform: translate({px}px, {py}px) scale({z});"),
                    src: "{item.src}",
                    alt: item.name.clone(),
                    draggable: "false",
                    "data-role": "lightbox-image",
                    onclick: move |e: MouseEvent| e.stop_propagation(),
                    ondoubleclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        if *zoom.peek() > 1.0 {
                            zoom.set(1.0);
                            pan.set((0.0, 0.0));
                        } else {
                            zoom.set(2.0);
                        }
                    },
                    onmousedown: move |e: MouseEvent| {
                        if *zoom.peek() > 1.0 && e.trigger_button() == Some(dioxus::html::input_data::MouseButton::Primary) {
                            e.stop_propagation();
                            let c = e.client_coordinates();
                            let (ox, oy) = *pan.peek();
                            drag.set(Some((c.x, c.y, ox, oy)));
                        }
                    },
                }
                if count > 1 {
                    button {
                        class: "ahw-lb-nav ahw-lb-next",
                        r#type: "button",
                        title: "Ảnh sau (→)",
                        "aria-label": "Ảnh sau",
                        "data-role": "lightbox-next",
                        onclick: move |e: MouseEvent| {
                            e.stop_propagation();
                            go_lb(&g_next, (idx + 1) % count);
                        },
                        {lb_icon("M9 18l6-6-6-6")}
                    }
                }
            }
            // Bottom thumbnail strip (Microsoft Teams layout)
            if count > 1 {
                div {
                    class: "ahw-lb-strip",
                    "data-role": "lightbox-thumbs",
                    onclick: move |e| e.stop_propagation(),
                    for (i, g) in gallery.iter().enumerate() {
                        button {
                            key: "{g.path}",
                            class: if i == idx { "ahw-lb-thumb is-active" } else { "ahw-lb-thumb" },
                            r#type: "button",
                            title: g.name.clone(),
                            "aria-label": format!("Ảnh {}/{count}", i + 1),
                            "aria-current": (i == idx).to_string(),
                            onclick: {
                                let p = g.path.clone();
                                move |_| {
                                    lightbox.set(Some(p.clone()));
                                    zoom.set(1.0);
                                    pan.set((0.0, 0.0));
                                    drag.set(None);
                                }
                            },
                            img { src: "{g.src}", alt: "", draggable: "false" }
                        }
                    }
                }
            }
        }
    }
}

/// The column, with its state and its plugin calls.
#[component]
pub fn ChatPane(
    o: OrderOpen,
    code: String,
    #[props(default)] refresh_seq: Option<ReadSignal<u32>>,
) -> Element {
    let mut load = use_signal(|| ChatLoad::Loading);
    let mut active = use_signal(|| 0usize);
    let mut members = use_signal(Vec::<Member>::new);
    let mut draft = use_signal(String::new);
    let mut picks = use_signal(Waiting::new);
    let mut mention_at = use_signal(|| 0usize);
    let mut dismissed = use_signal(|| false);
    let mut picker = use_signal(|| None::<Picker>);
    let mut recent = use_signal(Vec::<String>::new);
    let mut trans = use_signal(BTreeMap::<String, Tr>::new);
    let mut pics = use_signal(BTreeMap::<String, String>::new);
    let mut sending = use_signal(|| false);
    let mut status = use_signal(|| None::<String>);
    let mut over = use_signal(|| false);
    let mut opening_file = use_signal(|| None::<String>);
    let mut lightbox = use_signal(|| None::<String>);
    let mut lb_zoom = use_signal(|| 1.0f64);
    let mut lb_pan = use_signal(|| (0.0f64, 0.0f64));
    let mut lb_drag = use_signal(|| None::<(f64, f64, f64, f64)>);
    // A read that starts is numbered; only the newest number may change the screen, and a change made on
    // screen (a sent message, a reaction) numbers too, so a read that began before it cannot undo it.
    let mut generation = use_signal(|| 0u64);
    let mut reading = use_signal(|| 0u32);
    let mut reacting = use_signal(Vec::<String>::new);
    let mut seen = use_signal(|| (0usize, usize::MAX));

    // Reads the thread(s) again. `beat`: the 30 second look, which waits if a read is still running.
    let o1 = o.clone();
    let refresh = use_callback(move |beat: bool| {
        if beat && *reading.peek() > 0 {
            return;
        }
        let o = o1.clone();
        let mine = *generation.peek() + 1;
        generation.set(mine);
        *reading.write() += 1;
        spawn(async move {
            let got = o
                .call("chat-doc", json!({}), 150)
                .await
                .and_then(|v| parse_chat(&v))
                .map(Chat::with_both_tabs);
            *reading.write() -= 1;
            if *generation.peek() != mine {
                return;
            }
            match got {
                Ok(c) => {
                    let new: Vec<PathBuf> = c
                        .threads
                        .iter()
                        .flat_map(|t| &t.msgs)
                        .flat_map(|m| m.images.iter().cloned())
                        .filter(|p| !pics.peek().contains_key(&p.to_string_lossy().into_owned()))
                        .collect();
                    let was_loading = matches!(&*load.peek(), ChatLoad::Loading);
                    if was_loading
                        && c.threads.first().is_some_and(|t| t.id.is_empty())
                        && let Some(idx) = c.threads.iter().position(|t| !t.id.is_empty())
                    {
                        active.set(idx);
                    } else if *active.peek() >= c.threads.len() {
                        active.set(0);
                    }
                    // Nothing new: nothing is drawn again (and nothing scrolls).
                    let now = ChatLoad::Ready(c);
                    if *load.peek() != now {
                        load.set(now);
                    }
                    if !new.is_empty() {
                        let found = tokio::task::spawn_blocking(move || {
                            new.into_iter()
                                .filter_map(|p| {
                                    Some((p.to_string_lossy().into_owned(), data_url(&p, PIC_MAX)?))
                                })
                                .collect::<Vec<_>>()
                        })
                        .await
                        .unwrap_or_default();
                        pics.write().extend(found);
                    }
                }
                // A beat that fails keeps what is on screen.
                Err(e) if matches!(&*load.peek(), ChatLoad::Ready(_)) => status.set(Some(e)),
                Err(e) => load.set(ChatLoad::Failed(e)),
            }
        });
    });
    let mut last_seq = use_signal(|| refresh_seq.map_or(0, |s| *s.peek()));
    use_effect(move || {
        if let Some(s) = refresh_seq {
            let seq = s();
            if seq != *last_seq.peek() {
                last_seq.set(seq);
                refresh.call(false);
            }
        }
    });
    let o2 = o.clone();
    use_hook(move || {
        refresh.call(false);
        tokio::task::spawn_blocking(sweep_temp);
        spawn(async move {
            // The people of the order's group: read once, filtered where they are typed.
            match o2
                .call("chat-thanh-vien", json!({ "toi_da": 200 }), 150)
                .await
            {
                Ok(v) => members.set(parse_members(&v)),
                Err(_) => status.set(Some(t("chat.members_error").to_owned())),
            }
        });
    });
    // Others write too: the thread is read again every 30 seconds (the command keeps no state).
    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            if !*sending.peek() {
                refresh.call(true);
            }
        }
    });
    // The newest message comes into view when the thread changed, on the first read, after the reader's own
    // message, or when the reader was already at the end before it grew (the scroll listener keeps that); a reader of older messages is left where they are.
    use_effect(move || {
        let a = active();
        let (count, last_mine) = match &*load.read() {
            ChatLoad::Ready(c) => c.threads.get(a).map_or((0, false), |t| {
                (t.msgs.len(), t.msgs.last().is_some_and(|m| m.mine))
            }),
            _ => (0, false),
        };
        let (old_count, old_a) = *seen.peek();
        // Scrolls down for a new thread, the first read, or the reader's own message; a message from
        // someone else only when the reader is already at the end (the check in the script).
        let changed = scrolls_down((old_count, old_a), (count, a), last_mine);
        if (old_count, old_a) != (count, a) {
            seen.set((count, a));
        }
        let _ = document::eval(&format!(
            "const e=document.getElementById('chat-scroll'); if(e) {{ \
             if(!e.dataset.watch) {{ e.dataset.watch='1'; e.addEventListener('scroll',()=>{{ e.dataset.end=String(e.scrollHeight-e.scrollTop-e.clientHeight<80) }}) }} \
             if({changed} || e.dataset.end!=='false') {{ e.scrollTop=e.scrollHeight; e.dataset.end='true' }} }}"
        ));
    });
    // Ctrl+V of a file or a screenshot: the web view gives bytes, they wait as a temp file (item 23.1).
    use_future(move || async move {
        let mut ev = document::eval(
            "for (let i=0;i<100&&!document.getElementById('chat-input');i++) await new Promise(r=>setTimeout(r,100));\
             const el=document.getElementById('chat-input'); if(!el) return;\
             el.addEventListener('paste', async (e)=>{\
               const fs=[...(e.clipboardData?e.clipboardData.files:[])]; if(!fs.length) return; e.preventDefault();\
               for (const f of fs) {\
                 if (f.size>26214400) { dioxus.send({name:f.name||'image.png', big:f.size}); continue; }\
                 const b=await new Promise(r=>{const x=new FileReader(); x.onload=()=>r(String(x.result).split(',')[1]); x.readAsDataURL(f);});\
                 dioxus.send({name:f.name||'image.png', b64:b});\
               }\
             });\
             await new Promise(()=>{});",
        );
        while let Ok(v) = ev.recv::<Value>().await {
            // The name is the web view's: only its last part is used as a file name.
            let name = v
                .get("name")
                .and_then(Value::as_str)
                .and_then(|n| Path::new(n).file_name())
                .map_or_else(
                    || "image.png".to_owned(),
                    |n| n.to_string_lossy().into_owned(),
                );
            let found = if let Some(b64) = v.get("b64").and_then(Value::as_str).map(str::to_owned) {
                let name = name.clone();
                tokio::task::spawn_blocking(move || {
                    let bytes =
                        unbase64(&b64).ok_or_else(|| "không đọc được tệp dán".to_owned())?;
                    let dir = temp_root().join(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_nanos())
                            .to_string(),
                    );
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    std::fs::write(dir.join(&name), &bytes).map_err(|e| format!("{name}: {e}"))?;
                    Ok::<_, String>(Pick {
                        size: bytes.len() as u64,
                        path: dir.join(&name),
                        name,
                    })
                })
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r)
            } else if let Some(size) = v.get("big").and_then(Value::as_u64) {
                // Too big to be read at all: plan_files names it.
                Ok(Pick {
                    name,
                    size,
                    path: PathBuf::new(),
                })
            } else {
                continue;
            };
            match found {
                Ok(p) => add_picks(vec![p], picks, status).await,
                Err(e) => status.set(Some(e)),
            }
        }
    });

    let o3 = o.clone();
    let on_act = use_callback(move |a: Ca| match a {
        Ca::Thread(i) => {
            active.set(i);
            picker.set(None);
        }
        Ca::Draft(s) => {
            draft.set(s);
            dismissed.set(false);
            mention_at.set(0);
        }
        Ca::Mention(i) => mention_at.set(i),
        Ca::PickMember(name) => {
            let now = insert_mention(&draft.peek(), &name);
            draft.set(now);
            mention_at.set(0);
        }
        Ca::Dismiss => dismissed.set(true),
        Ca::AtButton => {
            if mention_query(&draft.peek()).is_none() {
                let mut d = draft.peek().clone();
                if !d.is_empty() && !d.ends_with(char::is_whitespace) {
                    d.push(' ');
                }
                d.push('@');
                draft.set(d);
            }
            dismissed.set(false);
            mention_at.set(0);
            let _ = document::eval("document.getElementById('chat-input')?.focus()");
        }
        Ca::PickFiles => {
            spawn(async move {
                let chosen = rfd::AsyncFileDialog::new()
                    .set_title(t("chat.attach"))
                    .pick_files()
                    .await;
                if let Some(files) = chosen {
                    let paths = files.iter().map(|f| f.path().to_path_buf()).collect();
                    add_paths(paths, picks, status).await;
                }
            });
        }
        Ca::Remove(i) => {
            if i < picks.peek().len() {
                let (p, _) = picks.write().remove(i);
                drop_temp(&p.path);
            }
        }
        Ca::Over(b) => {
            if *over.peek() != b {
                over.set(b);
            }
        }
        Ca::Drop(paths) => {
            over.set(false);
            spawn(add_paths(paths, picks, status));
        }
        Ca::Translate(id) => {
            let now = trans.peek().get(&id).cloned();
            match now.as_ref() {
                // A second click while it works does nothing; on a result it hides the result.
                Some(Tr::Busy) => return,
                Some(_) => {
                    trans.write().remove(&id);
                    return;
                }
                None => {}
            }
            let ChatLoad::Ready(c) = &*load.peek() else {
                return;
            };
            let text = c
                .threads
                .get(*active.peek())
                .and_then(|t| t.msgs.iter().find(|m| m.id == id))
                .map(|m| m.text.clone())
                .unwrap_or_default();
            trans.write().insert(id.clone(), Tr::Busy);
            spawn(async move {
                let r = tokio::task::spawn_blocking(move || translate(&text))
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r);
                trans.write().insert(
                    id,
                    match r {
                        Ok(s) => Tr::Done(s),
                        Err(e) => Tr::Failed(e),
                    },
                );
            });
        }
        Ca::OpenPicker(x) => {
            if x.is_none()
                && let Some(k) = picker.peek().as_ref()
            {
                focus_react(&k.msg);
            }
            picker.set(x.map(|msg| Picker {
                msg,
                query: String::new(),
                at: 0,
            }));
        }
        Ca::PickerQuery(q) => {
            if let Some(k) = picker.write().as_mut() {
                k.query = q;
                k.at = 0;
            }
        }
        Ca::PickerAt(i) => {
            if let Some(k) = picker.write().as_mut() {
                k.at = i;
            }
        }
        Ca::React(id, kind) => {
            // One call at a time per message: a second click waits for the first to be answered.
            if reacting.peek().contains(&id) {
                return;
            }
            picker.set(None);
            focus_react(&id);
            // On screen at once; the plugin call follows and the thread is read again.
            let on = {
                let ChatLoad::Ready(c) = &mut *load.write() else {
                    return;
                };
                let hit = c.threads.iter_mut().enumerate().find_map(|(i, t)| {
                    t.msgs
                        .iter_mut()
                        .find(|m| m.id == id)
                        .map(|m| (i, m.toggle(&kind)))
                });
                let Some((i, on)) = hit else {
                    return;
                };
                (c.threads[i].id.clone(), on)
            };
            *generation.write() += 1;
            reacting.write().push(id.clone());
            let mut r = recent.write();
            r.retain(|x| x != &kind);
            r.insert(0, kind.clone());
            r.truncate(RECENT);
            drop(r);
            let o = o3.clone();
            spawn(async move {
                let sent = o
                    .call(
                        "chat-cam-xuc",
                        json!({ "chuoi": on.0, "tin": id, "loai": kind, "bat": on.1 }),
                        150,
                    )
                    .await;
                reacting.write().retain(|x| x != &id);
                match sent {
                    Ok(_) => status.set(None),
                    Err(e) => status.set(Some(e)),
                }
                refresh.call(false);
            });
        }
        Ca::CopyLink(url) => {
            let js = format!(
                "navigator.clipboard.writeText({})",
                serde_json::to_string(&url).unwrap_or_default()
            );
            let _ = document::eval(&js);
        }
        Ca::OpenImage(path) => {
            lb_zoom.set(1.0);
            lb_pan.set((0.0, 0.0));
            lb_drag.set(None);
            lightbox.set(Some(path));
            let _ = document::eval(
                "setTimeout(() => document.getElementById('chat-lightbox')?.focus(), 0)",
            );
        }
        Ca::OpenChatFile(name, url) => {
            if url.is_empty() || opening_file.peek().is_some() {
                return;
            }
            opening_file.set(Some(url.clone()));
            status.set(None);
            let o = o3.clone();
            spawn(async move {
                match o
                    .call("chat-tep-mo", json!({ "ten": name, "url": url }), 330)
                    .await
                {
                    Ok(v) => match v.get("duong_dan_may").and_then(Value::as_str) {
                        Some(p) if !safe_to_open(p) => {
                            status.set(Some(t("order.err_unsafe").replace("{name}", p)))
                        }
                        Some(p) => crate::order_window::open_path(p),
                        None => {}
                    },
                    Err(e) => status.set(Some(e)),
                }
                opening_file.set(None);
            });
        }
        Ca::Send => {
            if *sending.peek() {
                return;
            }
            let text = draft.peek().trim_end().to_owned();
            let waiting: Vec<Pick> = picks.peek().iter().map(|(p, _)| p.clone()).collect();
            if text.trim().is_empty() && waiting.is_empty() {
                return;
            }
            let files: Vec<String> = waiting
                .iter()
                .map(|p| p.path.to_string_lossy().into_owned())
                .collect();
            let tag = tags_in(&text, &members.peek());
            let (thread, vung, at) = match &*load.peek() {
                ChatLoad::Ready(c) => {
                    let i = *active.peek();
                    let th = c.threads.get(i);
                    (
                        th.map(|t| t.id.clone()).filter(|id| !id.is_empty()),
                        th.and_then(|t| channel_code(&t.channel)),
                        i,
                    )
                }
                _ => (None, None, 0),
            };
            let mut input = json!({ "noi_dung": text, "tag": tag, "tep": files });
            if let Some(id) = thread {
                input["chuoi"] = json!(id);
            }
            if let Some(v) = vung {
                input["vung"] = json!(v);
            }
            // Item 21.4: the message shows at once; it is replaced by the real one when the thread is read again.
            let tmp = format!("tmp-{}", *generation.peek() + 1);
            if let ChatLoad::Ready(c) = &mut *load.write()
                && let Some(th) = c.threads.get_mut(at)
            {
                th.msgs.push(Msg {
                    id: tmp.clone(),
                    mine: true,
                    at: Some(chrono::Local::now().naive_local()),
                    text: text.clone(),
                    mentions: tag.clone(),
                    files: waiting
                        .iter()
                        .map(|p| ahw_core::order_chat::ChatFile {
                            name: p.name.clone(),
                            url: String::new(),
                        })
                        .collect(),
                    ..Msg::default()
                });
            }
            *generation.write() += 1;
            sending.set(true);
            status.set(None);
            let o = o3.clone();
            spawn(async move {
                match o.call("chat-gui", input, 330).await {
                    Ok(_) => {
                        // Only what was sent goes: more typed or dropped meanwhile stays.
                        if draft.peek().trim_end() == text {
                            draft.set(String::new());
                        }
                        let n = waiting.len().min(picks.peek().len());
                        for (p, _) in picks.write().drain(..n) {
                            drop_temp(&p.path);
                        }
                    }
                    // The draft and the files stay for another try.
                    Err(e) => {
                        if let ChatLoad::Ready(c) = &mut *load.write() {
                            for th in &mut c.threads {
                                th.msgs.retain(|m| m.id != tmp);
                            }
                        }
                        // A call that ran out of time may have gone through.
                        let lost = ["kết nối", "hết giờ", "timeout"]
                            .iter()
                            .any(|w| e.to_lowercase().contains(w));
                        status.set(Some(if lost {
                            format!("{e} — {}", t("chat.maybe_sent"))
                        } else {
                            e
                        }));
                    }
                }
                sending.set(false);
                refresh.call(false);
            });
        }
    });

    let cur_load = load();
    let cur_active = active();
    let cur_pics = pics();
    let gallery = if lightbox().is_some() {
        collect_gallery(&cur_load, cur_active, &cur_pics)
    } else {
        Vec::new()
    };
    rsx! {
        ChatView {
            code,
            load: cur_load,
            active: cur_active,
            members: members(),
            draft: draft(),
            picks: picks(),
            mention_at: mention_at(),
            dismissed: dismissed(),
            picker: picker(),
            recent: recent(),
            trans: trans(),
            pics: cur_pics,
            sending: sending(),
            status: status(),
            over: over(),
            opening_file: opening_file(),
            on_act,
        }
        if let Some(cur) = lightbox() {
            ImageLightbox {
                gallery,
                current: cur,
                lightbox,
                zoom: lb_zoom,
                pan: lb_pan,
                drag: lb_drag,
                status,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_thread_scrolls_down_only_for_a_new_thread_the_first_read_or_an_own_message() {
        use super::scrolls_down;
        assert!(scrolls_down((0, usize::MAX), (5, 0), false));
        assert!(scrolls_down((5, 0), (5, 1), false));
        assert!(scrolls_down((5, 0), (6, 0), true));
        assert!(
            !scrolls_down((5, 0), (6, 0), false),
            "a reader of old messages stays"
        );
        assert!(!scrolls_down((5, 0), (5, 0), true));
    }

    use super::*;
    use ahw_core::order_chat::Thread;

    fn msg(id: &str, who: &str, mine: bool, at: &str, text: &str) -> Msg {
        Msg {
            id: id.into(),
            who: who.into(),
            mine,
            at: chrono::NaiveDateTime::parse_from_str(at, "%Y-%m-%dT%H:%M:%S").ok(),
            text: text.into(),
            ..Msg::default()
        }
    }

    fn chat(two: bool) -> Chat {
        let mut a = msg(
            "m1",
            "Người B",
            false,
            "2026-12-02T09:22:00",
            "Người C ko có thì phải đặt",
        );
        a.mentions = vec!["Người C".into()];
        a.reactions = vec![Reaction {
            kind: "heart".into(),
            n: 1,
            mine: false,
            who: vec![],
        }];
        a.files = vec![ahw_core::order_chat::ChatFile {
            name: "bv.dxf".into(),
            url: "https://x.test/bv".into(),
        }];
        let b = msg("m2", "AI", true, "2026-12-03T09:45:00", "em đã nhận");
        let mut threads = vec![Thread {
            id: "c1".into(),
            channel: "VN".into(),
            channel_name: String::new(),
            msgs: vec![a, b],
        }];
        if two {
            threads.push(Thread {
                id: "c2".into(),
                channel: "JP".into(),
                channel_name: String::new(),
                msgs: vec![],
            });
        }
        Chat {
            kinds: ahw_core::order_chat::DEFAULT_KINDS
                .map(str::to_owned)
                .to_vec(),
            threads,
        }
    }

    fn members() -> Vec<Member> {
        ["Nam An", "Nam Bình", "Bắc Cường"]
            .iter()
            .map(|n| Member {
                name: (*n).into(),
                email: String::new(),
            })
            .collect()
    }

    /// `ChatProps` without the handler, which can only be made inside a runtime.
    #[derive(Props, Clone, PartialEq)]
    struct H {
        code: String,
        load: ChatLoad,
        active: usize,
        members: Vec<Member>,
        draft: String,
        picks: Vec<(Pick, Option<String>)>,
        mention_at: usize,
        dismissed: bool,
        picker: Option<Picker>,
        recent: Vec<String>,
        trans: BTreeMap<String, Tr>,
        pics: BTreeMap<String, String>,
        sending: bool,
        status: Option<String>,
        over: bool,
        opening_file: Option<String>,
    }

    #[allow(non_snake_case)]
    fn Host(h: H) -> Element {
        rsx! {
            ChatView {
                code: h.code,
                load: h.load,
                active: h.active,
                members: h.members,
                draft: h.draft,
                picks: h.picks,
                mention_at: h.mention_at,
                dismissed: h.dismissed,
                picker: h.picker,
                recent: h.recent,
                trans: h.trans,
                pics: h.pics,
                sending: h.sending,
                status: h.status,
                over: h.over,
                opening_file: h.opening_file,
                on_act: |_| {},
            }
        }
    }

    fn props(load: ChatLoad) -> H {
        H {
            code: "MAU-1".into(),
            load,
            active: 0,
            members: members(),
            draft: String::new(),
            picks: vec![],
            mention_at: 0,
            dismissed: false,
            picker: None,
            recent: vec![],
            trans: BTreeMap::new(),
            pics: BTreeMap::new(),
            sending: false,
            status: None,
            over: false,
            opening_file: None,
        }
    }

    fn html(p: H) -> String {
        let mut dom = VirtualDom::new_with_props(Host, p);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn cs_28_two_threads_show_vn_before_jp_with_counts() {
        let h = html(props(ChatLoad::Ready(chat(true))));
        let vn_pos = h.find(">VN<").expect("VN tab");
        let jp_pos = h.find(">JP<").expect("JP tab");
        assert!(
            h.contains("data-role=\"chat-threads\"")
                && vn_pos < jp_pos
                && h.contains("data-role=\"chat-thread-count\"")
                && h.contains("注文書 - 新規"),
            "{h}"
        );
        let one = html(props(ChatLoad::Ready(chat(false))));
        assert!(
            one.contains("data-role=\"chat-threads\"") && one.contains(">VN<"),
            "{one}"
        );
    }

    #[test]
    fn cs_29_messages_mine_on_the_right_the_accent_name_the_day_line_and_translate() {
        let h = html(props(ChatLoad::Ready(chat(false))));
        assert!(
            h.contains("chat-msg-mine")
                && h.contains("flex-row-reverse")
                && h.contains("items-end"),
            "{h}"
        );
        assert!(
            h.contains("data-role=\"chat-mention\"") && h.contains("text-[var(--accent-c)]"),
            "{h}"
        );
        assert!(
            h.matches("data-role=\"chat-day\"").count() == 2 && h.contains("Thứ tư, 2 tháng 12"),
            "{h}"
        );
        assert!(
            h.contains("data-role=\"chat-translate\"") && h.contains("Dịch"),
            "{h}"
        );
        assert!(
            h.contains("data-role=\"chat-file\"") && h.contains("bv.dxf"),
            "{h}"
        );
        assert!(h.contains("09:22") && h.contains("Bạn"), "{h}");
    }

    #[test]
    fn cs_30_the_reply_box_has_a_hint_attach_at_and_send_that_waits_for_something_to_send() {
        let h = html(props(ChatLoad::Ready(chat(false))));
        assert!(
            h.contains("Enter gửi · @ nhắc tên · kéo thả tệp")
                && h.contains("data-role=\"chat-attach\"")
                && h.contains("data-role=\"chat-at\""),
            "{h}"
        );
        assert!(
            h.contains("disabled") && h.contains("cursor-not-allowed"),
            "{h}"
        );
        let mut p = props(ChatLoad::Ready(chat(false)));
        p.draft = "chào".into();
        let h2 = html(p);
        assert!(!h2.contains("cursor-not-allowed"), "{h2}");
    }

    #[test]
    fn cs_31_at_lists_up_to_five_members_with_the_match_in_bold_and_no_list_when_dismissed() {
        let mut p = props(ChatLoad::Ready(chat(false)));
        p.draft = "anh ơi @nam".into();
        let h = html(p.clone());
        assert!(
            h.contains("data-role=\"chat-mentions\"") && h.contains("<b>Nam</b>"),
            "{h}"
        );
        assert!(
            h.contains("</b> An") && h.contains("</b> Bình") && !h.contains("Bắc Cường"),
            "{h}"
        );
        p.dismissed = true;
        assert!(!html(p).contains("data-role=\"chat-mentions\""));
        let many: Vec<Member> = (0..9)
            .map(|i| Member {
                name: format!("Nam {i}"),
                email: String::new(),
            })
            .collect();
        assert_eq!(mention_rows("@", &many).len(), 5);
    }

    #[test]
    fn cs_32_waiting_files_are_cards_with_name_size_and_a_remove_button() {
        let mut p = props(ChatLoad::Ready(chat(false)));
        p.picks = vec![(
            Pick {
                name: "don-mau-dvl.dxf".into(),
                size: 3,
                path: PathBuf::from("x"),
            },
            None,
        )];
        let h = html(p);
        assert!(
            h.contains("data-role=\"chat-pick\"")
                && h.contains("don-mau-dvl.dxf")
                && h.contains("3 B"),
            "{h}"
        );
        assert!(
            h.contains("Bỏ don-mau-dvl.dxf") || h.contains("don-mau-dvl.dxf\""),
            "{h}"
        );
        assert!(
            !h.contains("cursor-not-allowed"),
            "files alone can be sent: {h}"
        );
    }

    #[test]
    fn cs_33_dragging_over_shows_the_dashed_drop_text_and_the_column_is_a_drop_target() {
        let mut p = props(ChatLoad::Ready(chat(false)));
        p.over = true;
        let h = html(p);
        assert!(
            h.contains("border-dashed")
                && h.contains("Thả tệp vào đây để đính kèm")
                && h.contains("data-role=\"chat-drop\""),
            "{h}"
        );
    }

    #[test]
    fn cs_34_the_picker_has_search_the_six_reactions_and_labels_for_the_reader() {
        let mut p = props(ChatLoad::Ready(chat(false)));
        p.picker = Some(Picker {
            msg: "m1".into(),
            query: String::new(),
            at: 0,
        });
        let h = html(p.clone());
        assert!(
            h.contains("data-role=\"chat-picker\"")
                && h.contains("Tìm biểu cảm")
                && h.contains("w-72"),
            "{h}"
        );
        assert_eq!(h.matches("data-role=\"chat-emoji\"").count(), 6, "{h}");
        assert!(
            h.contains("👍") && h.contains("😡") && h.contains("aria-label"),
            "{h}"
        );
        assert!(
            h.contains("hover:scale-125") && h.contains("aria-pressed"),
            "{h}"
        );
        // A search narrows it; the recent one is first, and the row of recent ones shows when there are any.
        let kinds = chat(false).kinds;
        assert_eq!(picker_rows(&kinds, &[], "tim"), vec!["heart".to_owned()]);
        assert_eq!(picker_rows(&kinds, &["sad".into()], "")[0], "sad");
        p.recent = vec!["sad".into()];
        assert_eq!(html(p).matches("data-role=\"chat-emoji\"").count(), 7);
    }

    #[test]
    fn cs_35_a_reaction_chip_is_a_toggle_that_says_if_it_is_mine() {
        let h = html(props(ChatLoad::Ready(chat(false))));
        assert!(
            h.contains("data-role=\"chat-reaction\"")
                && h.contains("aria-pressed=\"false\"")
                && h.contains("❤️"),
            "{h}"
        );
        assert!(
            h.contains("data-role=\"chat-react-open\"")
                && h.contains("opacity-0 group-hover:opacity-100"),
            "the button of a message with none hides: {h}"
        );
    }

    #[test]
    fn cs_36_the_column_has_a_loading_state_an_error_and_a_first_message_hint() {
        assert!(html(props(ChatLoad::Loading)).contains("data-role=\"chat-loading\""));
        let h = html(props(ChatLoad::Failed("Graph 403".into())));
        assert!(
            h.contains("role=\"alert\"") && h.contains("Graph 403"),
            "{h}"
        );
        let none = html(props(ChatLoad::Ready(Chat::default())));
        assert!(none.contains("data-role=\"chat-empty\""), "{none}");
    }

    #[test]
    fn cs_37_a_translation_shows_under_the_message_and_a_failure_says_why() {
        let mut p = props(ChatLoad::Ready(chat(false)));
        p.trans.insert(
            "m1".into(),
            Tr::Done("Người C nếu không có thì phải đặt".into()),
        );
        p.trans
            .insert("m2".into(), Tr::Failed("Chưa có model AI".into()));
        let h = html(p);
        assert!(
            h.contains("data-role=\"chat-translation\"") && h.contains("nếu không có"),
            "{h}"
        );
        assert!(h.contains("Chưa có model AI"), "{h}");
    }

    #[test]
    fn cs_39_someone_elses_reaction_that_cannot_be_set_is_a_dead_chip_and_the_names_are_words() {
        let mut c = chat(false);
        c.threads[0].msgs[0].reactions.push(Reaction {
            kind: "🙏".into(),
            n: 2,
            mine: false,
            who: vec![],
        });
        let h = html(props(ChatLoad::Ready(c)));
        assert_eq!(h.matches("data-role=\"chat-reaction\"").count(), 2, "{h}");
        let btn = |emoji: &str| {
            let at = h.find(emoji).unwrap();
            h[h[..at].rfind("<button").unwrap()..at].to_owned()
        };
        assert!(btn("🙏").contains("disabled="), "{h}");
        assert!(!btn("❤️").contains("disabled="), "{h}");
        assert!(
            h.contains("aria-label=\"Yêu thích 1\""),
            "the label is a word, not the Graph name: {h}"
        );
    }

    #[test]
    fn cs_40_the_reply_box_is_a_combobox_that_names_its_list_and_the_row_in_use() {
        let mut p = props(ChatLoad::Ready(chat(false)));
        p.draft = "@nam".into();
        let h = html(p.clone());
        assert!(
            h.contains("role=\"combobox\"")
                && h.contains("aria-expanded=\"true\"")
                && h.contains("aria-controls=\"chat-mentions\"")
                && h.contains("aria-activedescendant=\"chat-mention-0\"")
                && h.contains("id=\"chat-mention-1\""),
            "{h}"
        );
        p.draft = String::new();
        assert!(html(p).contains("aria-expanded=\"false\""));
    }

    #[test]
    fn cs_41_a_pasted_file_goes_with_its_folder_and_nothing_else_is_deleted() {
        let dir = temp_root().join("test-cs41");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("anh.png");
        std::fs::write(&file, b"x").unwrap();
        let other = tempfile::tempdir().unwrap();
        let keep = other.path().join("giu.txt");
        std::fs::write(&keep, b"x").unwrap();
        drop_temp(&keep);
        assert!(keep.exists(), "a file the user picked is never deleted");
        drop_temp(&file);
        assert!(!dir.exists());
    }

    #[test]
    fn cs_42_a_dropped_folder_is_named_and_a_file_is_kept() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a.txt");
        std::fs::write(&f, b"abc").unwrap();
        let sub = d.path().join("thu-muc");
        std::fs::create_dir(&sub).unwrap();
        let (found, said) = picks_of(vec![f, sub]);
        assert_eq!((found.len(), found[0].size), (1, 3));
        assert_eq!(
            said,
            vec!["thu-muc là thư mục, không đính kèm được".to_owned()]
        );
    }

    #[test]
    fn cs_43_chat_files_with_url_can_be_opened() {
        let h = html(props(ChatLoad::Ready(chat(false))));
        assert!(
            h.contains("data-role=\"chat-file-open\"")
                && h.contains("title=\"Mở tệp bv.dxf\"")
                && h.contains("bv.dxf"),
            "{h}"
        );
    }
}

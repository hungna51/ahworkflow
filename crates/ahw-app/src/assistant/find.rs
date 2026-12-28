//! The search box over the list of chats (G31 part 1), and going to a line of a chat.

use ahw_core::assistant::search::{By, Found, Hit, Query};
use ahw_core::format::{Display, fmt_clock, fmt_date};
use dioxus::prelude::*;

use crate::display::use_display;
use crate::strings::t;

/// Opens a chat, also one of an order, at a line of it. Absent where no window can.
#[derive(Clone, Copy)]
pub struct OpenAt(pub Callback<(String, usize)>);

/// The chat may still be loading, and an order's window opening: looked for until it is there. A
/// summary or a line that is not drawn is shown by the one before it.
const JUMP_JS: &str = r#"
const mine = window.__ahwJump = (window.__ahwJump || 0) + 1;
for (let i = 0; i < 600 && window.__ahwJump === mine; i++) {
  const root = document.querySelector(ROOT);
  const all = root ? [...root.querySelectorAll('[data-at]')] : [];
  const to = all.filter((e) => +e.dataset.at <= LINE && e.offsetParent)
    .sort((a, b) => b.dataset.at - a.dataset.at)[0];
  if (to) {
    to.scrollIntoView({ block: 'center' });
    to.tabIndex = -1;
    to.focus({ preventScroll: true });
    to.animate([{ backgroundColor: 'color-mix(in srgb, var(--accent-c) 30%, transparent)' },
      { backgroundColor: 'transparent' }], { duration: 2600 });
    break;
  }
  await new Promise((r) => setTimeout(r, 200));
}
"#;

/// Brings line `line` into view under the element `root` (a CSS selector) of this window.
pub fn jump(root: &str, line: usize) {
    let root = serde_json::Value::from(root).to_string();
    document::eval(
        &JUMP_JS
            .replace("ROOT", &root)
            .replace("LINE", &line.to_string()),
    );
}

fn when(time_ms: u64, d: &Display) -> String {
    let clock = fmt_clock(time_ms, d);
    format!("{} {}", fmt_date(time_ms, d), &clock[..5])
}

const DAY: &str = "min-w-0 flex-1 rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-1.5 py-0.5 text-xs";

/// The box, its days, and what was found in place of the list of chats (`children`).
#[component]
pub fn ChatFind(
    /// `None` while nothing is looked for, or not answered yet.
    found: Option<Result<Found, String>>,
    /// `None`: the box is empty again.
    on_find: EventHandler<Option<Query>>,
    on_open: EventHandler<(String, usize)>,
    children: Element,
) -> Element {
    let zone = use_display();
    let mut typed = use_signal(String::new);
    let mut from = use_signal(String::new);
    let mut to = use_signal(String::new);
    let look = move || {
        let day = |s: &str| s.parse().ok();
        let q = Query {
            words: typed.peek().trim().to_owned(),
            from: day(&from.peek()),
            to: day(&to.peek()),
            offset_min: zone.offset_min,
            ..Query::default()
        };
        let empty = q.words.is_empty() && q.from.is_none() && q.to.is_none();
        on_find.call((!empty).then_some(q));
    };
    let looking =
        !typed.read().trim().is_empty() || !from.read().is_empty() || !to.read().is_empty();
    rsx! {
        div { class: "flex flex-col gap-1.5 px-1 pb-1.5",
            input {
                class: "w-full rounded-md border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1",
                r#type: "search",
                "data-role": "chat-find",
                "aria-label": t("assistant.find"),
                placeholder: t("assistant.find_hint"),
                value: typed(),
                oninput: move |e| {
                    typed.set(e.value());
                    look();
                },
            }
            div { class: "flex items-center gap-1.5 text-xs text-[var(--text-muted)]",
                {t("assistant.find_from")}
                input {
                    class: DAY,
                    r#type: "date",
                    "data-role": "chat-find-from",
                    "aria-label": t("assistant.find_from_label"),
                    value: from(),
                    oninput: move |e| {
                        from.set(e.value());
                        look();
                    },
                }
                {t("assistant.find_to")}
                input {
                    class: DAY,
                    r#type: "date",
                    "data-role": "chat-find-to",
                    "aria-label": t("assistant.find_to_label"),
                    value: to(),
                    oninput: move |e| {
                        to.set(e.value());
                        look();
                    },
                }
            }
        }
        match found {
            Some(Ok(found)) => rsx! {
                p { class: "sr-only", role: "status", {t("assistant.find_count").replace("{n}", &found.hits.len().to_string())} }
                ul { class: "max-h-72 overflow-y-auto", "aria-label": t("assistant.find_results"), "data-role": "chat-hits",
                    if found.hits.is_empty() {
                        li { class: "px-2 py-1 text-[var(--text-muted)]", {t("assistant.find_none")} }
                    }
                    for (i, hit) in found.hits.into_iter().enumerate() {
                        li { key: "{i}", {row(hit, &zone, on_open)} }
                    }
                    if found.more {
                        li { class: "px-2.5 py-1 text-xs text-[var(--text-muted)]", {t("assistant.find_more")} }
                    }
                }
            },
            Some(Err(why)) => rsx! {
                p { class: "break-words px-2 py-1 text-[var(--err)]", role: "alert", {why} }
            },
            None if looking => rsx! {
                p { class: "px-2 py-1 text-[var(--text-muted)]", role: "status", {t("assistant.find_wait")} }
            },
            None => children,
        }
    }
}

fn row(hit: Hit, zone: &Display, on_open: EventHandler<(String, usize)>) -> Element {
    let by = match hit.by {
        By::User => t("assistant.you"),
        By::Assistant => t("assistant.name"),
        By::Summary => t("assistant.find_summary"),
    };
    let about = format!("{} · {by}", when(hit.time_ms, zone));
    let (chat, line) = (hit.chat, hit.line);
    rsx! {
        button {
            class: "flex w-full min-w-0 flex-col rounded-md px-2.5 py-1.5 text-left hover:bg-[var(--hover-bg)]",
            r#type: "button",
            "data-role": "chat-hit",
            onclick: move |_| on_open.call((chat.clone(), line)),
            span { class: "max-w-full truncate font-semibold", {hit.name} }
            span { class: "text-xs text-[var(--text-muted)]", {about} }
            span { class: "max-w-full break-words text-xs", {hit.words} }
        }
    }
}

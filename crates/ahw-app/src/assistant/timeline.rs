//! The chat log as a vertical timeline (G19): the user's messages in a box at the right, every
//! tool call and its result as one folded line with a dot of its state.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use ahw_core::assistant::ask::{self, ASK_USER};
use ahw_core::assistant::session::{Line, SessionEvent as E};
use dioxus::prelude::*;
use serde_json::Value;

use super::markdown::Markdown;
use super::picture::Shown;
use super::{money, words};
use crate::strings::{t, try_t};

/// The colour of a line's dot; the line's words say the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dot {
    Plain,
    Ok,
    Error,
    Waiting,
    Running,
}

impl Dot {
    fn class(self) -> &'static str {
        match self {
            Dot::Plain => {
                "absolute left-[3px] top-[7px] h-2 w-2 rounded-full bg-[var(--text-muted)]"
            }
            Dot::Ok => "absolute left-[3px] top-[7px] h-2 w-2 rounded-full bg-[var(--ok)]",
            Dot::Error => "absolute left-[3px] top-[7px] h-2 w-2 rounded-full bg-[var(--err)]",
            Dot::Waiting => "absolute left-[3px] top-[7px] h-2 w-2 rounded-full bg-[var(--warn)]",
            Dot::Running => {
                "absolute left-[3px] top-[7px] h-2 w-2 rounded-full bg-[var(--accent-c)]"
            }
        }
    }
}

/// Where the bars "Đã tóm tắt N tin cũ" go: after the last line each summary took the place of,
/// with the number of messages up to there and the summary's own line. The lines themselves all stay
/// in the chat.
fn summary_bars(lines: &[Line]) -> BTreeMap<usize, (usize, usize)> {
    let mut bars = BTreeMap::new();
    for (own, l) in lines.iter().enumerate() {
        if let E::Summary { upto, .. } = l.event {
            let at = upto.min(lines.len().saturating_sub(1));
            let said = lines[..=at]
                .iter()
                .filter(|l| matches!(l.event, E::User { .. } | E::Assistant { .. }))
                .count();
            bars.insert(at, (said, own));
        }
    }
    bars
}

/// The tool's name in words; a plugin's tool shows its own.
pub fn tool_words(tool: &str) -> String {
    try_t(&format!("assistant.tool.{tool}")).map_or_else(|| tool.to_owned(), str::to_owned)
}

/// The arguments in a few words, for the folded line.
pub fn short_args(args: &Value) -> String {
    // The tools of Claude Code: the path or the command says it, not the text they write.
    let one = [
        "command",
        "file_path",
        "notebook_path",
        "pattern",
        "url",
        "query",
    ];
    if let Some(v) = one.iter().find_map(|k| args[*k].as_str())
        && args.get("workflow").is_none()
    {
        return v.chars().take(60).collect();
    }
    let words: Vec<&str> = args
        .as_object()
        .map_or_else(Vec::new, |o| o.values().filter_map(Value::as_str).collect());
    words.join(" ").chars().take(60).collect()
}

enum Item {
    User { text: String, images: usize },
    Node(Dot, Element),
    Bar(usize),
}

/// What happened to the calls of `lines`: the results by call id, and the last state of every
/// permission card with what it asked.
struct Seen<'a> {
    results: HashMap<&'a str, (bool, &'a str)>,
    confirms: HashMap<&'a str, (&'a str, String)>,
    /// Tool and arguments of each call, and the diffs under it.
    calls: HashMap<&'a str, (&'a str, &'a Value)>,
    diffs: HashMap<&'a str, Vec<(&'a str, &'a [String])>>,
    /// The questions of a call with their kept pictures.
    asked: HashMap<&'a str, &'a Value>,
    /// The pictures of the chat, by file name.
    pictures: &'a BTreeMap<String, Arc<str>>,
}

impl<'a> Seen<'a> {
    fn of(lines: &'a [Line], pictures: &'a BTreeMap<String, Arc<str>>) -> Self {
        let mut asked = HashMap::new();
        let mut results = HashMap::new();
        let mut confirms: HashMap<&str, (&str, String)> = HashMap::new();
        let mut calls = HashMap::new();
        let mut diffs: HashMap<&str, Vec<(&str, &[String])>> = HashMap::new();
        for l in lines {
            match &l.event {
                E::ToolCall { id, tool, args, .. } => {
                    calls.insert(id.as_str(), (tool.as_str(), args));
                }
                E::AskPictures { id, questions } => {
                    asked.insert(id.as_str(), questions);
                }
                E::Diff { id, path, lines } => {
                    diffs
                        .entry(id.as_str())
                        .or_default()
                        .push((path.as_str(), lines.as_slice()));
                }
                E::ToolResult { id, ok, summary } => {
                    results.insert(id.as_str(), (*ok, summary.as_str()));
                }
                E::Confirm {
                    id,
                    tool,
                    summary,
                    state,
                } => {
                    let entry = confirms.entry(id.as_str()).or_default();
                    entry.0 = state.as_str();
                    if let Some(what) = summary.clone().or_else(|| tool.clone()) {
                        entry.1 = what;
                    }
                }
                _ => {}
            }
        }
        Self {
            results,
            confirms,
            calls,
            diffs,
            asked,
            pictures,
        }
    }
}

fn call_node(id: &str, tool: &str, args: &Value, seen: &Seen, running: bool) -> (Dot, Element) {
    let result = seen.results.get(id).copied();
    let dot = match result {
        Some((true, _)) => Dot::Ok,
        Some((false, _)) => Dot::Error,
        None if running
            && (tool == ASK_USER || seen.confirms.get(id).is_some_and(|c| c.0 == "asked")) =>
        {
            Dot::Waiting
        }
        None if running => Dot::Running,
        None => Dot::Plain,
    };
    let (name, rest) = if tool == ASK_USER {
        let n = ask::parse(args).map_or(1, |q| q.len()).to_string();
        let words = match result {
            Some((true, _)) => t("assistant.asked_done"),
            Some((false, _)) => t("assistant.asked_no"),
            None if running => t("assistant.asked_waiting"),
            None => t("assistant.asked_left"),
        };
        (words.replace("{n}", &n), String::new())
    } else {
        (tool_words(tool), short_args(args))
    };
    let title = format!("{}: {tool}", t("assistant.tool"));
    let diffs = seen.diffs.get(id).cloned().unwrap_or_default();
    let body = rsx! {
        details { class: "min-w-0", "data-role": "msg-tool",
            summary { class: "cursor-pointer truncate", title,
                strong { class: "font-semibold", {name} }
                " "
                span { class: "text-[var(--text-muted)]", {rest} }
            }
            pre { class: "mt-1 overflow-x-auto whitespace-pre-wrap font-mono text-xs text-[var(--text-muted)]", {args.to_string()} }
            if let Some((ok, summary)) = result {
                {result_block(ok, summary)}
            }
        }
        for (i, (path, lines)) in diffs.into_iter().enumerate() {
            div { key: "{i}", {diff_block(path, lines)} }
        }
        if let Some(questions) = seen.asked.get(id) {
            {asked_pictures(questions, seen.pictures)}
        }
    };
    (dot, body)
}

/// The pictures of a question card, shown again with the words they went with.
fn asked_pictures(questions: &Value, pictures: &BTreeMap<String, Arc<str>>) -> Element {
    let Ok(questions) = ask::parse(&serde_json::json!({ "questions": questions })) else {
        return rsx! {};
    };
    let url_of = |p: &ask::Picture| p.file.as_ref().and_then(|f| pictures.get(f).cloned());
    rsx! {
        for (n, q) in questions.into_iter().enumerate() {
            div { key: "{n}", class: "mt-1.5 min-w-0", "data-role": "msg-pictures",
                p { class: "break-words text-xs text-[var(--text-muted)]", {q.question.clone()} }
                if let Some(picture) = q.image.clone() {
                    Shown { url: url_of(&picture), picture }
                }
                div { class: "flex flex-wrap gap-2",
                    for (i, label, picture) in q.options.iter().enumerate().filter_map(|(i, o)| Some((i, o.label.clone(), o.image.clone()?))) {
                        div { key: "{i}", class: "mt-1 min-w-0",
                            p { class: "w-28 break-words text-xs", {label} }
                            Shown { url: url_of(&picture), picture, small: true }
                        }
                    }
                }
            }
        }
    }
}

/// What an edit changes, folded; added and removed lines have a colour and keep their sign.
fn diff_block(path: &str, lines: &[String]) -> Element {
    let count = |sign: char| lines.iter().filter(|l| l.starts_with(sign)).count();
    let words = t("assistant.diff")
        .replace("{add}", &count('+').to_string())
        .replace("{del}", &count('-').to_string());
    rsx! {
        details { class: "mt-1 min-w-0", "data-role": "msg-diff",
            summary { class: "cursor-pointer truncate text-xs text-[var(--text-muted)]", title: path.to_owned(), {words} }
            div { class: "mt-1 max-h-64 overflow-auto rounded-lg border border-[var(--border-c)] font-mono text-xs",
                for (i, l) in lines.iter().enumerate() {
                    div {
                        key: "{i}",
                        class: if l.starts_with('+') {
                            "whitespace-pre bg-[color-mix(in_srgb,var(--ok)_18%,transparent)] px-2.5 py-px"
                        } else if l.starts_with('-') {
                            "whitespace-pre bg-[color-mix(in_srgb,var(--err)_18%,transparent)] px-2.5 py-px"
                        } else {
                            "whitespace-pre px-2.5 py-px"
                        },
                        "data-line": if l.starts_with('+') { "add" } else if l.starts_with('-') { "del" } else { "same" },
                        {l.clone()}
                    }
                }
            }
        }
    }
}

fn result_block(ok: bool, summary: &str) -> Element {
    rsx! {
        div { class: "mt-1 text-xs text-[var(--text-muted)]", "data-role": "msg-result",
            p { class: if ok { "" } else { "text-[var(--err)]" },
                if ok { {t("assistant.result_ok")} } else { {t("assistant.result_err")} }
            }
            pre { class: "overflow-x-auto whitespace-pre-wrap font-mono", {summary.to_owned()} }
        }
    }
}

/// Each with the number of its line, to go to; `None` for what is no line of the chat.
fn items(
    lines: &[Line],
    running: bool,
    pictures: &BTreeMap<String, Arc<str>>,
) -> Vec<(Option<usize>, Item)> {
    let seen = Seen::of(lines, pictures);
    let bars = summary_bars(lines);
    let calls: Vec<&str> = lines
        .iter()
        .filter_map(|l| match &l.event {
            E::ToolCall { id, .. } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    let mut pictures = 0;
    for (i, line) in lines.iter().enumerate() {
        let mut put = |item: Item| out.push((Some(i), item));
        match &line.event {
            E::Images { files } => pictures = files.len(),
            E::User { text } => put(Item::User {
                text: text.clone(),
                images: std::mem::take(&mut pictures),
            }),
            E::Assistant {
                text,
                tokens_in,
                tokens_out,
                cost,
            } => {
                let used = t("assistant.tokens")
                    .replace("{tin}", &tokens_in.to_string())
                    .replace("{tout}", &tokens_out.to_string())
                    .replace("{cost}", &money(*cost));
                let tip = used.clone();
                // A text block of Claude Code before the end of its turn has no numbers yet.
                let numbers = *tokens_in > 0 || *tokens_out > 0 || *cost > 0.0;
                if text.is_empty() && !numbers {
                    continue;
                }
                put(Item::Node(
                    Dot::Plain,
                    rsx! {
                        div { "data-role": "msg-assistant", title: numbers.then_some(tip),
                            span { class: "sr-only", {t("assistant.name")} ": " }
                            Markdown { text: text.clone() }
                            if numbers {
                                p { class: "sr-only", "data-role": "msg-usage", {used} }
                            }
                        }
                    },
                ));
            }
            E::ToolCall { id, tool, args, .. } => {
                let (dot, body) = call_node(id, tool, args, &seen, running);
                put(Item::Node(dot, body));
            }
            // A result whose call is not in the list is drawn alone.
            E::ToolResult { id, ok, summary } if !calls.contains(&id.as_str()) => {
                let dot = if *ok { Dot::Ok } else { Dot::Error };
                put(Item::Node(dot, result_block(*ok, summary)));
            }
            E::Confirm { id, state, .. } => {
                // One line per card, with its last state.
                let (last, what) = seen.confirms.get(id.as_str()).cloned().unwrap_or_default();
                // A turn stopped on a card waits for nothing any more.
                if last == state && (running || last != "asked") {
                    let (word, dot) = match last {
                        "approved" => (t("assistant.state_approved"), Dot::Ok),
                        "denied" => (t("assistant.state_denied"), Dot::Error),
                        "timeout" => (t("assistant.state_timeout"), Dot::Error),
                        _ => (t("assistant.state_asked"), Dot::Waiting),
                    };
                    let call = seen.calls.get(id.as_str());
                    let (what, exact) = match call {
                        Some((tool, args)) => {
                            let said = words::readable(tool, args, &what);
                            let title = match said.full {
                                Some(full) => format!("{}: {full}", said.title),
                                None => said.title,
                            };
                            (title, words::exact(tool, args))
                        }
                        None => (what, None),
                    };
                    put(Item::Node(
                        dot,
                        rsx! {
                            p { class: "break-words text-[var(--text-muted)]", "data-role": "msg-confirm", {word} ": " {what} }
                            if let Some(exact) = exact {
                                details { class: "text-xs text-[var(--text-muted)]", "data-role": "confirm-args",
                                    summary { class: "cursor-pointer", {t("assistant.exact")} }
                                    pre { class: "overflow-x-auto whitespace-pre-wrap break-all font-mono", {exact} }
                                }
                            }
                        },
                    ));
                }
            }
            E::Error { text } => put(Item::Node(
                Dot::Error,
                rsx! {
                    div { class: "text-[var(--err)]", role: "alert", "data-role": "msg-error",
                        {t("assistant.error")} ": " {text.clone()}
                    }
                },
            )),
            E::Cancelled => put(Item::Node(
                Dot::Plain,
                rsx! { p { class: "text-[var(--text-muted)]", "data-role": "msg-cancelled", {t("assistant.cancelled")} } },
            )),
            E::SystemNote { text } => put(Item::Node(
                Dot::Plain,
                rsx! { p { class: "text-[var(--text-muted)]", "data-role": "msg-note", {text.clone()} } },
            )),
            // A diff whose call is not in the list is drawn alone.
            E::Diff { id, path, lines } if !calls.contains(&id.as_str()) => {
                put(Item::Node(Dot::Plain, diff_block(path, lines)));
            }
            E::ToolResult { .. }
            | E::Summary { .. }
            | E::Context { .. }
            | E::ClaudeSession { .. }
            | E::AskPictures { .. }
            | E::Diff { .. }
            | E::Engine { .. }
            | E::Limit { .. } => {}
        }
        if let Some((n, own)) = bars.get(&i) {
            out.push((Some(*own), Item::Bar(*n)));
        }
    }
    if running {
        out.push((
            None,
            Item::Node(
                Dot::Running,
                rsx! { p { class: "text-[var(--text-muted)]", role: "status", "data-role": "assistant-running", {t("assistant.running")} } },
            ),
        ));
    }
    out
}

#[component]
pub fn Transcript(
    lines: Vec<Line>,
    #[props(default)] running: bool,
    #[props(default)] pictures: BTreeMap<String, Arc<str>>,
) -> Element {
    let items = items(&lines, running, &pictures);
    // Whether the line under each one is on the timeline too: it gets the connecting line.
    let joined: Vec<bool> = (0..items.len())
        .map(|i| matches!(items.get(i + 1), Some((_, Item::Node(..)))))
        .collect();
    rsx! {
        // Reversed, so the newest line stays in view; the content still reads from the top.
        div {
            class: "flex min-h-[4rem] flex-1 flex-col-reverse overflow-y-auto p-3.5",
            role: "log",
            "aria-live": "polite",
            "aria-label": t("assistant.messages"),
            "data-role": "assistant-messages",
            div { class: "mb-auto",
                if lines.is_empty() {
                    p { class: "text-[var(--text-muted)]", {t("assistant.empty")} }
                }
                for (i, (at, item)) in items.into_iter().enumerate() {
                    div { key: "{i}", "data-at": at.map(|n| n.to_string()),
                        match item {
                            Item::User { text, images } => rsx! {
                                div { class: "flex justify-end pb-3.5 pl-10",
                                    div { class: "min-w-0 rounded-xl border border-[var(--border-c)] bg-[var(--surface-2)] px-3 py-2", "data-role": "msg-user",
                                        span { class: "sr-only", {t("assistant.you")} ": " }
                                        p { class: "whitespace-pre-wrap break-words", {text} }
                                        if images > 0 {
                                            p { class: "mt-1 text-xs text-[var(--text-muted)]", "data-role": "msg-images",
                                                {t("assistant.images").replace("{n}", &images.to_string())}
                                            }
                                        }
                                    }
                                }
                            },
                            Item::Node(dot, body) => rsx! {
                                div { class: "relative min-w-0 pb-3.5 pl-[22px]",
                                    span { class: dot.class(), "aria-hidden": "true" }
                                    if joined[i] {
                                        span { class: "absolute -bottom-[3px] left-[6.5px] top-[19px] w-px bg-[var(--border-c)]", "aria-hidden": "true" }
                                    }
                                    {body}
                                }
                            },
                            Item::Bar(n) => rsx! {
                                div {
                                    class: "flex items-center gap-2 pb-3.5 text-center text-xs text-[var(--text-muted)]",
                                    role: "separator",
                                    "aria-label": t("assistant.summarised").replace("{n}", &n.to_string()),
                                    "data-role": "msg-summary",
                                    span { class: "h-px flex-1 bg-[var(--border-c)]" }
                                    {t("assistant.summarised").replace("{n}", &n.to_string())}
                                    span { class: "h-px flex-1 bg-[var(--border-c)]" }
                                }
                            },
                        }
                    }
                }
            }
        }
    }
}

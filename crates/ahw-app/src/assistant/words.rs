//! What a call that asks first says in words (G19 batch 2): a readable title, why it asks and,
//! for Claude Code's own tools, the whole command. The exact arguments stay one click away.

use ahw_core::assistant::ALWAYS_ASK;
use ahw_core::assistant::tools::always_asks;
use serde_json::Value;

use super::timeline::{short_args, tool_words};
use crate::strings::t;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readable {
    pub title: String,
    pub why: Option<String>,
    /// The command or path Claude Code wants to use, in full.
    pub full: Option<String>,
}

/// The one thing Claude Code's permission text names; the core puts it after "Tool: ".
fn detail_of(args: &Value) -> Option<&str> {
    ["command", "file_path", "notebook_path", "path", "url"]
        .iter()
        .find_map(|k| args[*k].as_str())
}

/// `summary` is what the core wrote for the card: words for some tools, `name {json}` for the
/// rest of AHW's, `Tool: detail (why)` for Claude Code's.
pub fn readable(tool: &str, args: &Value, summary: &str) -> Readable {
    let plain = summary
        .strip_prefix(tool)
        .is_some_and(|rest| rest.trim_start().starts_with('{'));
    if let Some(rest) = summary
        .strip_prefix(tool)
        .and_then(|r| r.strip_prefix(": "))
    {
        let full = detail_of(args);
        let why = full
            .and_then(|d| rest.strip_prefix(d))
            .map(str::trim)
            .and_then(|w| w.strip_prefix('(')?.strip_suffix(')'))
            .map(str::to_owned);
        return Readable {
            title: tool_words(tool),
            why,
            // Arguments without a known name are all in the expandable part.
            full: Some(full.map_or_else(|| rest.to_owned(), str::to_owned)),
        };
    }
    let title = if plain {
        format!("{} {}", tool_words(tool), short_args(args))
            .trim()
            .to_owned()
    } else {
        summary.to_owned()
    };
    // The lines after the first are what changes, line by line.
    let (title, full) = match title.split_once('\n') {
        Some((head, rest)) => (head.to_owned(), Some(rest.to_owned())),
        None => (title, None),
    };
    Readable {
        title,
        why: always_asks(tool).then(|| {
            // Those of the app can be taken back; they ask for what they touch.
            let key = match ALWAYS_ASK.contains(&tool) {
                true => "assistant.always_why",
                false => "assistant.always_why_app",
            };
            t(key).to_owned()
        }),
        full,
    }
}

/// The exact arguments, for the expandable part; `None` when there are none.
pub fn exact(tool: &str, args: &Value) -> Option<String> {
    let empty = args.as_object().is_some_and(serde_json::Map::is_empty);
    (!args.is_null() && !empty).then(|| {
        let text = serde_json::to_string_pretty(args).unwrap_or_else(|_| args.to_string());
        format!("{tool}\n{text}")
    })
}

//! What a skill may send on Teams and Lists without a card (G25 item 12 to 19): the line
//! `gui-khong-hoi` at the head of its `SKILL.md`, and which of its words a command stands for.

use std::path::Path;

use serde_json::Value;

use super::{SEND_TOOLS, TEAMS_VALUE_OPTIONS, flags, script_run, teams_args};

/// The key of the line in a skill.
pub const KEY: &str = "gui-khong-hoi";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Send {
    Check,
    Done,
    Message,
    Order,
}

impl Send {
    pub fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "gui-check" => Self::Check,
            "gui-hoan-thanh" => Self::Done,
            "gui-tin" => Self::Message,
            "sua-don" => Self::Order,
            _ => return None,
        })
    }
}

/// The value of the line in the head of a skill, if it has one.
fn line(text: &str) -> Option<&str> {
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    (lines.next()?.trim() == "---").then_some(())?;
    lines
        .take_while(|l| l.trim() != "---")
        .find_map(|l| l.strip_prefix(KEY)?.trim_start().strip_prefix(':'))
        .map(str::trim)
}

/// What a skill may send unasked.
pub fn allowed(text: &str) -> Vec<Send> {
    let value = line(text).unwrap_or_default();
    (value.split(|c: char| c.is_whitespace() || matches!(c, ',' | '[' | ']' | '"' | '\'')))
        .filter_map(Send::parse)
        .collect()
}

/// Whether a skill may send something else after a change.
pub fn grants_differ(old: &str, new: &str) -> bool {
    line(old).unwrap_or_default() != line(new).unwrap_or_default()
}

/// Why a tool that writes a file asks: it changes what a skill may send.
pub(super) fn changed(tool: &str, input: &Value, cwd: &Path) -> Option<String> {
    let path = input["file_path"].as_str()?;
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    // Windows opens the same file under `skill.md.` and `SKILL.md::$DATA` too.
    let name = name.split(':').next().unwrap_or_default();
    if !(name.trim_end_matches(['.', ' '])).eq_ignore_ascii_case("skill.md") {
        return None;
    }
    let old = std::fs::read_to_string(cwd.join(path)).unwrap_or_default();
    let one = |text: &str, e: &Value| {
        let (from, to) = (e["old_string"].as_str(), e["new_string"].as_str());
        let (from, to) = (from.unwrap_or_default(), to.unwrap_or_default());
        match e["replace_all"].as_bool() {
            _ if from.is_empty() => format!("{to}{text}"),
            Some(true) => text.replace(from, to),
            _ => text.replacen(from, to, 1),
        }
    };
    // The file may have the other line ends than the text of the call.
    let old = old.replace("\r\n", "\n");
    let new = match tool {
        "Write" => input["content"].as_str().unwrap_or_default().to_owned(),
        "Edit" => one(&old, input),
        _ => (input["edits"].as_array().into_iter().flatten()).fold(old.clone(), |t, e| one(&t, e)),
    };
    grants_differ(&old, &new).then(|| format!("{path}: đổi việc skill được gửi không hỏi"))
}

/// What a command that sends stands for; `None` when no word of [`Send`] covers it.
pub(super) fn kind(words: &[String]) -> Option<Send> {
    let has = |names: &[&str]| {
        flags(words).any(|f| names.contains(&f.split('=').next().unwrap_or_default()))
    };
    let mut kinds = Vec::new();
    if has(&["--gui-chuoi-don"]) {
        kinds.push(Send::Check);
    }
    if has(&["--gui-hoan-thanh"]) {
        kinds.push(Send::Done);
    }
    if has(&["--nhan-don"]) {
        kinds.push(Send::Order);
    }
    if let Some((_, args)) = script_run(words) {
        kinds.extend(
            (flags(args).filter(|a| SEND_TOOLS.contains(a))).filter_map(|a| match a {
                "dinh-tep" => Some(Send::Message),
                a => Send::parse(a),
            }),
        );
    }
    if kinds.is_empty() {
        let (args, _) = teams_args(words)?;
        let mut commands = Vec::new();
        let mut rest = args.iter();
        while let Some(word) = rest.next() {
            if TEAMS_VALUE_OPTIONS.contains(&word.as_str()) {
                rest.next();
            } else if !word.starts_with('-') {
                commands.push(word.to_lowercase());
            }
        }
        let at = |i: usize| commands.get(i).map_or("", String::as_str);
        kinds.push(match (at(0), at(1)) {
            ("lamdon", "send-check") => Send::Check,
            ("lamdon", "send-done") => Send::Done,
            ("chat", "send" | "reply") | ("files", "upload") => Send::Message,
            ("orders", "edit" | "assign" | "pin") => Send::Order,
            _ => return None,
        });
    }
    let first = *kinds.first()?;
    kinds.iter().all(|k| *k == first).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_line_of_a_skill_says_what_it_may_send() {
        let skill = |line: &str| format!("---\nname: a\n{line}\ndescription: b\n---\n\nChữ.\n");
        assert_eq!(allowed(&skill("gui-khong-hoi: sua-don")), [Send::Order]);
        assert_eq!(
            allowed(&skill("gui-khong-hoi: [gui-check, gui-tin]")),
            [Send::Check, Send::Message]
        );
        assert!(allowed(&skill("gui-khong-hoi: xoa-don")).is_empty());
        assert!(allowed(&skill("x: 1")).is_empty());
        // Only the head counts.
        assert!(allowed("---\nname: a\n---\ngui-khong-hoi: sua-don\n").is_empty());
        assert!(allowed("gui-khong-hoi: sua-don\n").is_empty());
    }

    #[test]
    fn a_change_of_the_line_is_seen_however_it_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("SKILL.md");
        std::fs::write(&file, "---\r\nname: a\r\nx: 1\r\n---\r\nChữ.\r\n").unwrap();
        let path = file.to_string_lossy();
        let asks = |tool: &str, mut input: Value| {
            input["file_path"] = json!(path);
            changed(tool, &input, dir.path()).is_some()
        };
        assert!(!asks(
            "Edit",
            json!({ "old_string": "Chữ", "new_string": "Lời" })
        ));
        assert!(asks(
            "Edit",
            json!({ "old_string": "x: 1", "new_string": "gui-khong-hoi: gui-tin" })
        ));
        assert!(asks(
            "Edit",
            json!({ "old_string": "name: a\nx: 1", "new_string": "name: a\ngui-khong-hoi: gui-tin" })
        ));
        assert!(asks(
            "Write",
            json!({ "content": "---\nname: a\ngui-khong-hoi: gui-tin\n---\n" })
        ));
        assert!(!asks("Write", json!({ "content": "---\nname: b\n---\n" })));
        // In two steps of one call.
        assert!(asks(
            "MultiEdit",
            json!({ "edits": [
                { "old_string": "x: 1", "new_string": "gui-khong: gui-tin" },
                { "old_string": "gui-khong:", "new_string": "gui-khong-hoi:" }] })
        ));
    }
}

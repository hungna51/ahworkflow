//! What Claude Code may do without asking (G19 items 24 and 25), checked before every tool.
// shortcut: paths are compared lexically and a shell command is read word by word; this is a
// guard against mistakes, not a sandbox (see plan-dot-2.md "Giới hạn đã biết").

use std::path::{Path, PathBuf};

use serde_json::Value;

mod order;
pub use order::check_order;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Guard {
    Pass,
    /// Ask the user first; the text says why.
    Ask(String),
    /// Never; the text is for Claude Code.
    Deny(String),
}

const WRITERS: &[&str] = &["Write", "Edit", "MultiEdit", "NotebookEdit"];
const RISKY_MCP: &[&str] = &[
    "send",
    "post",
    "delete",
    "remove",
    "upload",
    "reply",
    "create_message",
];
const DELETES: &[&str] = &[
    "rm",
    "del",
    "erase",
    "rmdir",
    "rd",
    "remove-item",
    "unlink",
    "shred",
];
/// Words that delete only where a command is named.
const DELETES_FIRST: &[&str] = &["ri", "format", "trash"];
const WEB: &[&str] = &[
    "curl",
    "wget",
    "invoke-webrequest",
    "invoke-restmethod",
    "iwr",
    "irm",
];

/// `tool` with `input`, run in `cwd`. The allowed folders are `dirs`, or `cwd` when there
/// are none.
pub fn check(tool: &str, input: &Value, cwd: &Path, dirs: &[PathBuf], data_dir: &Path) -> Guard {
    if let Some(rest) = tool.strip_prefix("mcp__") {
        if rest.starts_with("ahw__") {
            return Guard::Pass;
        }
        let name = rest
            .split_once("__")
            .map_or(rest, |(_, n)| n)
            .to_lowercase();
        return if RISKY_MCP.iter().any(|w| name.contains(w)) {
            Guard::Ask(format!("Công cụ `{tool}` có thể gửi hoặc xóa"))
        } else {
            Guard::Pass
        };
    }
    let base = parts(&cwd.to_string_lossy(), &[]);
    let allowed: Vec<Vec<String>> = if dirs.is_empty() {
        vec![base.clone()]
    } else {
        dirs.iter()
            .map(|d| parts(&d.to_string_lossy(), &base))
            .collect()
    };
    let inside = |p: &[String]| allowed.iter().any(|a| p.starts_with(a));
    if matches!(tool, "Bash" | "PowerShell" | "Monitor") {
        let command = input["command"].as_str().unwrap_or_default();
        return shell(command, &base, &inside);
    }
    let data = parts(&data_dir.to_string_lossy(), &base);
    let mut paths: Vec<&str> = ["file_path", "notebook_path", "path"]
        .iter()
        .filter_map(|k| input[*k].as_str())
        .collect();
    if tool == "Glob"
        && let Some(pattern) = input["pattern"].as_str()
    {
        let fixed = pattern.split(['*', '?', '{', '[']).next().unwrap_or("");
        if is_absolute(fixed) || climbs(fixed) {
            paths.push(fixed);
        }
    }
    let mut answer = Guard::Pass;
    for path in paths {
        let p = parts(path, &base);
        if WRITERS.contains(&tool) && protected(&p, &data) {
            return Guard::Deny(
                "Tệp này của AHW không sửa trực tiếp được: sửa workflow bằng các công cụ \
                 mcp__ahw__, cài đặt do người dùng đổi trong app."
                    .into(),
            );
        }
        if !inside(&p) {
            answer = Guard::Ask(format!("`{path}` nằm ngoài các thư mục đã chọn"));
        }
    }
    answer
}

/// A workflow file, the assistant's settings or the model list of the data folder.
fn protected(path: &[String], data: &[String]) -> bool {
    let Some(rest) = path.strip_prefix(data) else {
        return false;
    };
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    matches!(
        rest.as_slice(),
        ["workflows", .., "workflow.json"] | ["assistant", "settings.json"] | ["models.json"]
    )
}

fn is_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    path.starts_with(['/', '\\', '~'])
        || (b.len() > 1 && b[0].is_ascii_alphabetic() && b[1] == b':')
}

fn climbs(path: &str) -> bool {
    path.split(['/', '\\']).any(|p| p == "..")
}

/// The components of `path`, taken from `base` when it is relative, with `.` and `..`
/// resolved; lower case on Windows.
fn parts(path: &str, base: &[String]) -> Vec<String> {
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let mut out = if is_absolute(path) {
        Vec::new()
    } else {
        base.to_vec()
    };
    for (i, part) in path.split(['/', '\\']).enumerate() {
        let mut part = part.to_owned();
        if cfg!(windows) {
            part = part.to_lowercase();
            // Windows opens the same file with a stream name or trailing dots and spaces.
            if i > 0
                && let Some(at) = part.find(':')
            {
                part.truncate(at);
            }
            if part != "." && part != ".." {
                part.truncate(part.trim_end_matches(['.', ' ']).len());
            }
        }
        match part.as_str() {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            _ => out.push(part),
        }
    }
    out
}

/// A word of a command without its quotes, its folder and `.exe`, in lower case.
fn name_of(word: &str) -> String {
    let w = word.to_lowercase();
    let w = w.rsplit(['/', '\\']).next().unwrap_or("");
    w.strip_suffix(".exe").unwrap_or(w).to_owned()
}

fn shell(command: &str, base: &[String], inside: &dyn Fn(&[String]) -> bool) -> Guard {
    let ask = |why: &str| Guard::Ask(why.to_owned());
    if command.to_lowercase().contains("workflow.json") {
        return ask("Lệnh đụng tới tệp workflow.json");
    }
    for segment in command.split([';', '|', '&', '\n', '(', ')', '{', '}', '`']) {
        let words: Vec<&str> = segment
            .split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ','))
            .filter(|w| !w.is_empty())
            .collect();
        let names: Vec<String> = words.iter().map(|w| name_of(w)).collect();
        let has = |n: &str| names.iter().any(|w| w == n);
        if names.iter().any(|w| DELETES.contains(&w.as_str()))
            || names
                .first()
                .is_some_and(|w| DELETES_FIRST.contains(&w.as_str()))
            || has("-delete")
        {
            return ask("Lệnh xóa");
        }
        if has("git") && (has("push") || has("clean") || (has("reset") && has("--hard"))) {
            return ask("Lệnh git đẩy mã hoặc bỏ thay đổi");
        }
        let sends = words.iter().any(|w| {
            let low = w.to_lowercase();
            ["-d", "-F", "-T"].iter().any(|f| w.starts_with(f))
                || ["--data", "--form", "--upload-file", "--post", "--json"]
                    .iter()
                    .any(|f| low.starts_with(f))
                || matches!(low.as_str(), "-body" | "-infile" | "-form")
                || ["post", "put", "delete", "patch"].iter().any(|m| {
                    low == *m || low.ends_with(&format!("x{m}")) || low.ends_with(&format!("={m}"))
                })
        });
        if (names.iter().any(|w| WEB.contains(&w.as_str())) && sends)
            || has("send-mailmessage")
            || has("scp")
            || has("sftp")
        {
            return ask("Lệnh gửi dữ liệu ra ngoài");
        }
        for word in &words {
            let word = word.rsplit('=').next().unwrap_or("");
            // `/s`, `/q`: switches of cmd, not paths.
            let switch = word.len() <= 3 && word.starts_with('/') && word.len() > 1;
            if switch || word == "/dev/null" {
                continue;
            }
            let low = word.to_lowercase();
            let home = [
                "$home",
                "$env:",
                "%userprofile%",
                "%appdata%",
                "%localappdata%",
            ]
            .iter()
            .any(|h| low.starts_with(h));
            if home || ((is_absolute(word) || climbs(word)) && !inside(&parts(word, base))) {
                return ask("Lệnh đụng tới đường dẫn ngoài các thư mục đã chọn");
            }
        }
    }
    Guard::Pass
}

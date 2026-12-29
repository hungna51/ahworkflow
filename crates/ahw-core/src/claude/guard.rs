//! What Claude Code may do without asking (G19 items 24 and 25), checked before every tool.
// shortcut: paths are compared lexically and a shell command is read word by word; this is a
// guard against mistakes, not a sandbox (see plan-dot-2.md "Giới hạn đã biết").

use std::path::{Path, PathBuf};

use serde_json::Value;

mod calls;
mod code;
mod danger;
mod folders;
mod gate;
mod order;
mod plain;
mod psread;
mod pycode;
mod reads;
mod sends;
mod server;
mod vars;
mod words;
pub use folders::{Folder, folder_refusal};
pub use order::{check_order, check_order_python, check_order_with};
pub use sends::{KEY as SENDS_KEY, Send, allowed as skill_sends, grants_differ};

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
/// Programs that run the program named after them.
const LAUNCHERS: &[&str] = &[
    "cmd",
    "powershell",
    "pwsh",
    "bash",
    "sh",
    "wsl",
    "call",
    "start",
    "start-process",
    "saps",
    "sudo",
    "env",
    "nohup",
    "time",
    "timeout",
    "nice",
    "xargs",
    "exec",
    "command",
    "iex",
    "invoke-expression",
    "npx",
    "uv",
    "uvx",
    "pipx",
    "poetry",
    ".",
];
/// Words that may stand before the command itself.
const KEYWORDS: &[&str] = &["if", "then", "elif", "else", "while", "do", "!", "="];
/// Options of a Teams tool whose value is the next word.
const TEAMS_VALUE_OPTIONS: &[&str] = &[
    "--profile",
    "--config",
    "--account",
    "--format",
    "--output",
    "--kenh",
    "--out-dir",
];
const TEAMS_READS: &[&str] = &[
    "get", "list", "read", "sync", "download", "status", "doc-don",
];
const TEAMS_LOCAL: &[&str] = &["ai", "cad", "lab", "templates"];
/// Tools of the Teams skill that send or change something.
const SEND_TOOLS: &[&str] = &["gui-tin", "sua-don", "dinh-tep"];
/// Endings of a file that Python or Node runs.
const SCRIPT_ENDS: &[&str] = &[".py", ".pyw", ".js", ".mjs", ".cjs"];
/// Options of Python and Node whose value is the next word.
const RUNNER_VALUE_OPTIONS: &[&str] = &[
    "-X",
    "-W",
    "--check-hash-based-pycs",
    "-r",
    "--require",
    "--import",
    "--loader",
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
            Guard::Ask(format!("Công cụ {tool} có thể gửi hoặc xóa"))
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
        return shell(command, &|word| inside(&parts(word, &base)));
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
                "Tệp này của AHW không sửa trực tiếp được: sửa sơ đồ, quy trình, workflow bằng \
                 các công cụ mcp__ahw__, cài đặt do người dùng đổi trong app."
                    .into(),
            );
        }
        if !inside(&p) {
            answer = Guard::Ask(format!("{path} nằm ngoài các thư mục đã chọn"));
        }
    }
    answer
}

/// [`check`] for the assistant in Auto (G25 item 5): no card but for what [`danger`] names, and
/// none at all for what surely only reads and may be read. `may` is what the skills opened in
/// the chat let it send.
pub fn check_auto(
    tool: &str,
    input: &Value,
    cwd: &Path,
    dirs: &[PathBuf],
    data_dir: &Path,
    may: &[Send],
) -> Guard {
    if tool.starts_with("mcp__") && !tool.starts_with("mcp__ahw__") {
        return server::check(tool, input, cwd, dirs, data_dir, may);
    }
    if (folders::paths_of(tool, input).iter()).any(|p| gate::plugin_key(&cwd.join(p), data_dir)) {
        return Guard::Ask("Tệp này chứa khóa của plugin".to_owned());
    }
    let command = input["command"].as_str().unwrap_or_default().to_lowercase();
    let why = match check(tool, input, cwd, dirs, data_dir) {
        Guard::Ask(why) => why,
        // `check` does not see every place a command names (`$LOCALAPPDATA/x` of Git Bash).
        Guard::Pass if matches!(tool, "Bash" | "PowerShell" | "Monitor") => String::new(),
        Guard::Pass if WRITERS.contains(&tool) => {
            return danger::own_settings(tool, input, cwd).map_or(Guard::Pass, Guard::Ask);
        }
        other => return other,
    };
    // The settings of a plugin hold its key, in a folder that is open otherwise.
    let keys = command.contains("settings.json") || command.contains("plugins");
    if !keys && reads::only(tool, input, cwd, dirs, data_dir) {
        return Guard::Pass;
    }
    danger::reason(why, tool, input, cwd, dirs, data_dir, may).map_or(Guard::Pass, Guard::Ask)
}

/// Why moving `path` to the Recycle Bin asks: there is none for it, or it is a place of keys.
pub fn trash_asks(path: &Path, data_dir: &Path) -> Option<&'static str> {
    let text = path.to_string_lossy();
    let full = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    if folders::network(&text) || !folders::has_bin(&full) {
        return Some("chỗ này không có Thùng rác, xóa là mất hẳn");
    }
    danger::keeps_keys(path, data_dir).then_some("chỗ này chứa khóa, mật khẩu hoặc mức quyền")
}

/// What the app keeps in the data folder and changes only through its own tools: workflows,
/// diagrams, processes and their conditions, the calendar, settings, the model list, the assistant's settings
/// and undo book, or anything of the send gate (`donai`: its switch, rules and outbox).
fn protected(path: &[String], data: &[String]) -> bool {
    let Some(rest) = path.strip_prefix(data) else {
        return false;
    };
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    matches!(
        rest.as_slice(),
        ["workflows", .., "workflow.json"]
            | [
                "assistant",
                "settings.json" | "undo.json" | "bai-hoc.json" | "muc-tieu.json"
            ]
            | ["models.json" | "settings.json" | "calendar.json"]
            | ["mo-ta" | "quy-trinh", ..]
            | ["donai", ..]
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

/// The rules of a shell command read on its whole text.
fn text_rules(command: &str) -> Option<Guard> {
    // Before the other rules: a send cannot be undone, so it is what the user must read.
    (app_files(command))
        .or_else(|| writes_teams(command, &[true, false]).then_some("Lệnh gửi hoặc sửa trên Teams"))
        .map(|why| Guard::Ask(why.to_owned()))
}

/// Why a command that names the files of AHW asks.
fn app_files(command: &str) -> Option<&'static str> {
    if command.to_lowercase().contains("workflow.json") {
        return Some("Lệnh đụng tới tệp workflow.json");
    }
    if command.to_lowercase().contains("donai") {
        return Some("Lệnh đụng tới sổ và cài đặt gửi của AHW");
    }
    // The files of `protected`, by name: a command may write them from any folder.
    const KEPT: [&str; 9] = [
        "quy-trinh",
        "quy-trinh.json",
        "mo-ta",
        "settings.json",
        "undo.json",
        "bai-hoc.json",
        "muc-tieu.json",
        "models.json",
        "calendar.json",
    ];
    if (command.to_lowercase())
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '.' | '-' | '_')))
        .any(|w| KEPT.contains(&w.trim_end_matches('.')))
    {
        return Some("Lệnh đụng tới tệp dữ liệu của AHW");
    }
    None
}

/// A command of git that sends the code away or drops what was changed.
fn discards(names: &[String]) -> bool {
    let has = |n: &str| names.iter().any(|w| w == n);
    has("git") && (has("push") || has("clean") || (has("reset") && has("--hard")))
}

/// The rules of a shell command; `inside` says whether it may name a path without asking.
fn shell(command: &str, inside: &dyn Fn(&str) -> bool) -> Guard {
    let ask = |why: &str| Guard::Ask(why.to_owned());
    if let Some(answer) = text_rules(command) {
        return answer;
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
        if discards(&names) {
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
            if home || ((is_absolute(word) || climbs(word)) && !inside(word)) {
                return ask("Lệnh đụng tới đường dẫn ngoài các thư mục đã chọn");
            }
        }
    }
    Guard::Pass
}

/// Whether a command may send or change something on Teams, read with quoted text kept as one
/// word (`true` in `quotes`), with quotes ignored (`cmd /c "..."`, odd escapes), or both ways;
/// either reading asks.
fn writes_teams(command: &str, quotes: &[bool]) -> bool {
    !teams_writes(command, quotes).is_empty()
}

/// Each part of a command that [`writes_teams`], and what it stands for in the line of a skill.
fn teams_writes(command: &str, quotes: &[bool]) -> Vec<Option<Send>> {
    let command = command
        .replace("\r\n", "\n")
        .replace(" \\\n", " ")
        .replace(" `\n", " ");
    (quotes.iter())
        .flat_map(|&quotes| segments(&command, quotes))
        .filter(|words| {
            teams_tool_writes(words) || teams_script_sends(words) || script_sends_tool(words)
        })
        .map(|words| sends::kind(&words))
        .collect()
}

/// The words of each command in a line. With `quotes`, quoted text is one word.
fn segments(command: &str, quotes: bool) -> Vec<Vec<String>> {
    let mut all = Vec::new();
    let mut words = Vec::new();
    let mut word = String::new();
    let mut open = None;
    for c in command.chars() {
        if let Some(q) = open {
            if c == q {
                open = None;
            } else {
                word.push(c);
            }
            continue;
        }
        let separator = matches!(c, ';' | '|' | '&' | '\n' | '(' | ')' | '{' | '}' | '`');
        let quote = matches!(c, '"' | '\'');
        if quote && quotes {
            open = Some(c);
        } else if separator || quote || c.is_whitespace() || matches!(c, '<' | '>' | ',') {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            if separator && !words.is_empty() {
                all.push(std::mem::take(&mut words));
            }
        } else {
            word.push(c);
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    all.push(words);
    all
}

/// Whether `word` names the program of a Teams tool.
fn is_teams(word: &str) -> bool {
    let name = name_of(word);
    name.contains("teams")
        && (!name.contains(char::is_whitespace) || word.to_lowercase().ends_with(".exe"))
}

/// The arguments before `--` or a comment: only there does a flag count.
fn flags(words: &[String]) -> impl Iterator<Item = &str> {
    words
        .iter()
        .map(String::as_str)
        .take_while(|w| *w != "--" && !w.starts_with('#'))
}

/// Python or Node, by the name of the program.
fn is_runner(name: &str) -> bool {
    name.starts_with("python") || name == "py" || name == "node"
}

fn is_script(name: &str) -> bool {
    SCRIPT_ENDS.iter().any(|e| name.ends_with(e))
}

/// Whether `timeout` runs a program that only reads: a name after it is a file or a folder.
fn times_a_read(launcher: &str, after: &[String]) -> bool {
    let program = (after.iter())
        .find(|w| !w.starts_with(|c: char| c == '-' || c.is_ascii_digit()))
        .map(|w| name_of(w));
    launcher == "timeout"
        && program.is_some_and(|p| {
            ["grep", "egrep", "fgrep", "cat", "head", "tail", "ls", "wc"].contains(&p.as_str())
        })
}

/// The script (or `-m` module) that a command runs with Python or Node, and its arguments.
fn script_run(words: &[String]) -> Option<(&str, &[String])> {
    let mut skip = false;
    for (at, word) in words.iter().enumerate() {
        let after = words.get(at + 1..).unwrap_or_default();
        // The options of a runner that a variable names: `"$PY" -I x.py`.
        if skip {
            skip = false;
            continue;
        }
        if word.starts_with('-') && at > 0 && words[..at].iter().any(|w| w.starts_with('$')) {
            skip = RUNNER_VALUE_OPTIONS.contains(&word.as_str());
            continue;
        }
        let value = word.split_once('=').map(|(_, v)| v);
        // `$name=python` runs it; `NAME=value` and `$name` come before the command.
        let program = match value {
            Some(v) if word.starts_with('$') => v,
            _ if KEYWORDS.contains(&word.as_str())
                || word.starts_with('$')
                || (value.is_some() && !word.contains(['/', '\\'])) =>
            {
                continue;
            }
            _ => word,
        };
        let name = name_of(program);
        if is_script(&name) {
            return Some((program, after));
        }
        if is_runner(&name) {
            let mut rest = after.iter().enumerate();
            while let Some((i, w)) = rest.next() {
                if RUNNER_VALUE_OPTIONS.contains(&w.as_str()) {
                    rest.next();
                } else if !w.starts_with('-') {
                    return Some((w, &after[i + 1..]));
                }
            }
            return None;
        }
        if LAUNCHERS.contains(&name.as_str()) {
            if times_a_read(&name, after) {
                return None;
            }
            // A Teams program named first is what runs, whatever files it is given.
            let next = after.iter().position(|w| {
                let n = name_of(w);
                is_runner(&n) || is_script(&n) || is_teams(w)
            })?;
            return script_run(&after[next..]);
        }
        // Anything else may only be the variable of `$name=tool`.
        if program == word {
            return None;
        }
    }
    None
}

/// The words after the Teams program that a command runs, if it runs one, and whether that
/// program is a script.
fn teams_args(words: &[String]) -> Option<(&[String], bool)> {
    if let Some((script, args)) = script_run(words) {
        return is_teams(script).then_some((args, true));
    }
    for (at, word) in words.iter().enumerate() {
        let after = words.get(at + 1..).unwrap_or_default();
        let value = word.split_once('=').map(|(_, v)| v);
        // `$name=tool` runs the tool; `NAME=value` and `$name` come before the command.
        if word.starts_with('$') && value.is_some_and(is_teams) {
            return Some((after, false));
        }
        // `$folder/tool`.
        if word.starts_with('$') && word.contains(['/', '\\']) && is_teams(word) {
            return Some((after, false));
        }
        if KEYWORDS.contains(&word.as_str())
            || word.starts_with('$')
            || (value.is_some() && !word.contains(['/', '\\']))
        {
            continue;
        }
        if is_teams(word) {
            return Some((after, false));
        }
        let name = name_of(word);
        if !LAUNCHERS.contains(&name.as_str()) || times_a_read(&name, after) {
            return None;
        }
        let program = after.iter().position(|w| is_teams(w));
        return program.map(|i| (&after[i + 1..], false));
    }
    None
}

/// Whether `args` make a script run a trial: the skill scripts know `--thu` alone and ignore
/// every flag they do not know.
fn tries(args: &[String]) -> bool {
    flags(args).any(|f| f == "--thu")
}

/// Whether `args` ask for help and name no command at all.
fn only_help(args: &[String]) -> bool {
    flags(args).any(|f| matches!(f, "--help" | "--version"))
        && flags(args).all(|f| f.starts_with('-'))
}

/// A Teams tool run with anything but a read, a local job or a trial (for a known program
/// also its help).
fn teams_tool_writes(words: &[String]) -> bool {
    let Some((args, script)) = teams_args(words) else {
        return false;
    };
    let excused = if script {
        tries(args) || only_help(args)
    } else {
        flags(args).any(|f| matches!(f, "--dry-run" | "--help" | "--version"))
    };
    if excused {
        return false;
    }
    let mut commands = Vec::new();
    let mut rest = args.iter();
    while let Some(word) = rest.next() {
        if TEAMS_VALUE_OPTIONS.contains(&word.as_str()) {
            rest.next();
        } else if !word.starts_with('-') {
            commands.push(word.to_lowercase());
        }
    }
    let group = commands.first().map_or("", String::as_str);
    let verb = commands.get(1).map_or("", String::as_str);
    let local = TEAMS_LOCAL.contains(&group)
        || (group == "lamdon"
            && (matches!(verb, "render" | "redraw" | "open")
                || verb.starts_with("cap")
                || verb.starts_with("ref")));
    !(local || TEAMS_READS.contains(&group) || TEAMS_READS.contains(&verb))
}

/// Any script, whatever its name, told to use a sending tool, not as a trial.
fn script_sends_tool(words: &[String]) -> bool {
    script_run(words)
        .is_some_and(|(_, args)| !tries(args) && flags(args).any(|a| SEND_TOOLS.contains(&a)))
}

/// A Python or Node script told to send a chain of orders or to take an order (which writes to
/// Teams and Lists), not as a trial.
fn teams_script_sends(words: &[String]) -> bool {
    let script = words.iter().any(|w| {
        let name = name_of(w);
        is_runner(&name) || is_script(&name)
    });
    script
        && flags(words).any(|f| {
            matches!(
                f.split('=').next(),
                Some("--gui-chuoi-don" | "--gui-hoan-thanh" | "--nhan-don")
            )
        })
        && !tries(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teams(command: &str) -> bool {
        let input = serde_json::json!({ "command": command });
        let answer = check(
            "PowerShell",
            &input,
            Path::new(r"C:\work"),
            &[],
            Path::new(r"C:\data"),
        );
        answer == Guard::Ask("Lệnh gửi hoặc sửa trên Teams".into())
    }

    fn asks(commands: &[&str]) {
        for c in commands {
            assert!(teams(c), "should ask: {c}");
        }
    }

    fn passes(commands: &[&str]) {
        for c in commands {
            assert!(!teams(c), "should not ask: {c}");
        }
    }

    #[test]
    fn g22_a_command_that_names_the_files_of_the_app_asks() {
        for c in [
            r#"sed -i 's/"auto":false/"auto":true/' quy-trinh/quy-trinh.json"#,
            r"cd mo-ta && echo x > a.json",
            r#"python -c "open('quy-trinh\quy-trinh.json','w')""#,
            "echo {} > settings.json",
            "echo {} > calendar.json",
            "cp a assistant/undo.json",
        ] {
            assert!(matches!(text_rules(c), Some(Guard::Ask(_))), "{c}");
        }
        // A skill whose name starts alike is another thing.
        assert_eq!(text_rules("python mo-ta-dxf-anh/run.py"), None);
    }

    #[test]
    fn every_write_group_asks() {
        for group in [
            "chat reply",
            "chat send",
            "orders edit",
            "orders assign",
            "orders pin",
            "files upload",
            "files delete",
            "lamdon start",
            "lamdon send-check",
            "lamdon send-done",
        ] {
            for command in [
                format!("cli-anything-ohta-teams.exe {group} x"),
                format!("teams-plugin --json --profile x {group}"),
            ] {
                assert!(teams(&command), "should ask: {command}");
            }
        }
    }

    #[test]
    fn unknown_commands_ask() {
        asks(&[
            "teams-plugin tool gui-tin x",
            "teams-plugin tool sua-don x",
            "teams-plugin tool dinh-tep x",
            "teams-plugin tab cua-so-don chat-gui",
            "teams-plugin tab cua-so-don chat-cam-xuc",
            "teams-plugin tab cua-so-don luu",
            "teams-plugin tab cua-so-don tep-them",
            "teams-plugin tab cua-so-don tep-xoa",
            "x-teams chat archive",
            "x-teams lamdon reset",
            "x-teams --unknown value chat list",
            "x-teams",
            "echo chat send hi | x-teams",
        ]);
    }

    #[test]
    fn reads_local_work_and_help_pass() {
        passes(&[
            "x-teams chat list",
            "x-teams --json orders get 1",
            "x-teams --profile x chat read general",
            "x-teams files download a.txt",
            "x-teams orders sync",
            "x-teams status",
            "x-teams ai ask hi",
            "x-teams cad open a.dwg",
            "x-teams lab run",
            "x-teams templates edit a",
            "x-teams lamdon render a",
            "x-teams lamdon redraw a",
            "x-teams lamdon open a",
            "x-teams lamdon capture a",
            "x-teams --help",
            "x-teams chat send --help",
            "x-teams --version",
            "x-teams orders list | Select-Object -First 3",
            "x-teams orders \\\n list",
        ]);
    }

    #[test]
    fn other_programs_pass() {
        passes(&[
            "cargo test teams",
            "git switch fix/guard-teams",
            "cat src/teams.rs",
            "Get-Command x-teams",
            "python -m pytest tests/test_teams.py",
            "# x-teams chat send hi",
            "cmd /c dir",
        ]);
    }

    #[test]
    fn dry_run_excuses_only_its_own_command() {
        passes(&[
            "x-teams chat send hi --dry-run",
            "x-teams --dry-run orders edit 1",
            "cmd /c \"x-teams chat send hi --dry-run\"",
        ]);
        asks(&[
            "x-teams chat send hi --dry-run && x-teams chat send hi",
            "x-teams chat send hi; x-teams orders list --dry-run",
            "x-teams chat send hi\nx-teams orders list --dry-run",
            "x-teams chat send hi | tee --dry-run",
            "x-teams chat send \"use --dry-run first\"",
            "x-teams chat send hi # --dry-run",
            "x-teams chat send -- --dry-run",
        ]);
    }

    #[test]
    fn quotes_paths_and_launchers_are_read() {
        asks(&[
            r#"& "C:\Program Files\Some Tool\cli-anything-ohta-teams.exe" chat send "hi""#,
            r#""C:\Program Files (x86)\Tool\x-teams.exe" orders pin 1"#,
            r"C:\work\bin\x-teams.exe files upload a.txt",
            "'x-teams' 'chat' 'send' 'hi'",
            "cmd /c x-teams chat send hi",
            r#"cmd /c "x-teams chat send hi""#,
            r#"cmd /c ""C:\Program Files\T\x-teams.exe" chat send hi""#,
            "bash -c 'cd a && x-teams chat send hi'",
            r#"Start-Process x-teams.exe -ArgumentList "chat","send""#,
            "cd a && x-teams chat send hi",
            "x-teams chat list; x-teams chat send hi",
            "x-teams chat list | x-teams chat reply",
            "x-teams chat list\r\nx-teams chat send hi",
            "x-teams chat `\n send hi",
            "$r = x-teams chat send hi",
            "$r=x-teams chat send hi",
            "A=1 x-teams chat send hi",
            "timeout 30 x-teams chat send hi",
            "echo \"$(x-teams chat send hi)\"",
            "echo \"\\\"\" ; x-teams chat send hi",
            "python -m x_teams chat send hi",
            "py ohta_teams.py orders assign 1",
        ]);
    }

    #[test]
    fn the_script_flag_asks_unless_a_trial() {
        asks(&[
            "python gui.py --gui-chuoi-don",
            "node gui.js --gui-chuoi-don=1",
            r#"& "C:\Program Files\Python\python.exe" gui.py --gui-chuoi-don"#,
            "cmd /c \"python gui.py --gui-chuoi-don\"",
            "python gui.py --gui-chuoi-don --thu && python gui.py --gui-chuoi-don",
        ]);
        passes(&[
            "python gui.py --gui-chuoi-don --thu",
            "node gui.js --thu --gui-chuoi-don",
            "rg -- --gui-chuoi-don src",
            "python gui.py",
        ]);
    }
}

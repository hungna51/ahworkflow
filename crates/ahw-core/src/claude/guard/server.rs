//! The tools of other MCP servers in Auto: one that deletes, or changes something in Teams or
//! SharePoint, asks; code that one runs is read as if the assistant ran it itself.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{Guard, Send, check_auto, danger};

const OFFICE: &[&str] = &["teams", "sharepoint", "microsoft"];
const READS: &[&str] = &[
    "get", "list", "read", "search", "find", "fetch", "view", "query", "download",
];
const WRITES: &[&str] = &[
    "send", "post", "reply", "edit", "update", "create", "add", "set", "upload", "write", "move",
    "rename", "assign", "react", "patch", "put",
];

pub(super) fn check(
    tool: &str,
    input: &Value,
    cwd: &Path,
    dirs: &[PathBuf],
    data_dir: &Path,
    may: &[Send],
) -> Guard {
    let low = tool.to_lowercase();
    let name = low.rsplit("__").next().unwrap_or_default();
    let has = |list: &[&str]| name.split(['_', '-']).any(|w| list.contains(&w));
    let changes = OFFICE.iter().any(|o| low.contains(o)) && (has(WRITES) || !has(READS));
    if name.contains("delete") || name.contains("remove") || changes {
        return Guard::Ask(format!("Công cụ {tool} có thể gửi hoặc xóa"));
    }
    let ask = |tool: &str, input: Value| check_auto(tool, &input, cwd, dirs, data_dir, may);
    let several = input["commands"].as_array().into_iter().flatten();
    let runs = (several.flat_map(|c| [c, &c["command"], &c["code"]]))
        .chain([&input["command"], &input["code"]])
        .filter_map(Value::as_str);
    let language = input["language"].as_str().unwrap_or("shell").to_lowercase();
    let runs = runs.map(|text| match language.as_str() {
        "shell" | "bash" | "sh" => ask("Bash", json!({ "command": text })),
        "powershell" | "pwsh" => ask("PowerShell", json!({ "command": text })),
        _ => danger::code(text, cwd, dirs, data_dir, may).map_or(Guard::Pass, Guard::Ask),
    });
    let files = (["file", "path", "file_path"].iter())
        .filter_map(|k| input[*k].as_str())
        .map(|path| ask("Read", json!({ "file_path": path })));
    (runs.chain(files))
        .find(|answer| *answer != Guard::Pass)
        .unwrap_or(Guard::Pass)
}

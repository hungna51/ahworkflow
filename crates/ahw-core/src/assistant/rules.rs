//! What the user taught the assistant (G25): lines `- ...` of `CLAUDE.md` in the data folder. Claude
//! Code reads that file by itself when it runs there; the other models get it in their prompt.

use std::path::{Path, PathBuf};

const HEAD: &str = "# Quy tắc của Trợ lý\n\n";
/// The most a prompt carries: a batch file (Claude Code from npm) takes a command line of 8,191
/// characters.
const MAX: usize = 4000;

pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("CLAUDE.md")
}

/// The file's text; empty when there is none.
pub fn text(data_dir: &Path) -> Result<String, String> {
    match std::fs::read_to_string(file(data_dir)) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("CLAUDE.md: {e}")),
    }
}

fn rule(line: &str) -> Option<&str> {
    line.trim_end().strip_prefix("- ").map(str::trim)
}

pub fn list(text: &str) -> Vec<&str> {
    text.lines().filter_map(rule).collect()
}

/// `text` with one more rule, on one line.
pub fn add(text: &str, new: &str) -> Result<String, String> {
    let new = new.split_whitespace().collect::<Vec<_>>().join(" ");
    if new.is_empty() {
        return Err("`text` trống".into());
    }
    if list(text).contains(&new.as_str()) {
        return Err("quy tắc này đã có".into());
    }
    let mut out = if text.is_empty() { HEAD } else { text }.to_owned();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    Ok(format!("{out}- {new}\n"))
}

/// `text` with the rule `new` in place of `old`, or as one more when `old` is empty.
pub fn swap(text: &str, old: &str, new: &str) -> Result<String, String> {
    let (old, new) = (
        old.trim(),
        new.split_whitespace().collect::<Vec<_>>().join(" "),
    );
    if old.is_empty() {
        return add(text, &new);
    }
    if !list(text).contains(&old) {
        return Err("quy tắc cũ không còn; bỏ bài học này hoặc sửa lại".into());
    }
    let lines = text.split_inclusive('\n').map(|l| match rule(l) {
        Some(r) if r == old => format!("- {new}\n"),
        _ => l.to_owned(),
    });
    Ok(lines.collect())
}

/// `text` without the one rule that holds `words`, and that rule.
pub fn remove(text: &str, words: &str) -> Result<(String, String), String> {
    let words = words.trim().to_lowercase();
    let is = |line: &str| rule(line).is_some_and(|r| r.to_lowercase().contains(&words));
    let mut found = text.lines().filter(|l| is(l)).filter_map(rule);
    let (Some(one), None, false) = (found.next(), found.next(), words.is_empty()) else {
        return Err("`text` phải khớp đúng một quy tắc. Xem `list`".into());
    };
    let kept = text.split_inclusive('\n').filter(|l| !is(l)).collect();
    Ok((kept, one.to_owned()))
}

/// The section of a prompt that carries the rules; `None` when there are none.
pub fn section(data_dir: &Path) -> Option<String> {
    let text = text(data_dir).ok()?;
    let text = text.trim();
    let at = file(data_dir);
    match text.len() {
        0 => None,
        n if n > MAX => Some(format!(
            "Quy tắc người dùng đã dạy nằm ở {}. Đọc tệp đó trước khi làm việc đầu tiên của chat.",
            at.display()
        )),
        _ => Some(format!(
            "## Quy tắc người dùng đã dạy ({})\n{text}",
            at.display()
        )),
    }
}

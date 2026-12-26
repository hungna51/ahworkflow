//! What decides how the assistant asks, or holds the key of a plugin: only the user changes those,
//! however a command writes them.

use std::path::Path;

use super::folders::real;
use super::sends::{self, Send, grants_differ};
use super::{name_of, reads::wild};

const COPIERS: &[&str] = &[
    "cp",
    "mv",
    "copy",
    "move",
    "copy-item",
    "move-item",
    "cpi",
    "mi",
    "install",
    "rsync",
];

/// Why a command asks that names how AHW is allowed to send, or how the assistant is allowed to
/// work.
pub(super) fn named(text: &str) -> Option<&'static str> {
    let low = text.to_lowercase();
    if low.contains("donai") {
        return Some("Lệnh đụng tới sổ và cài đặt gửi của AHW");
    }
    if low.contains("settings.json") && low.contains("assistant") {
        return Some("Lệnh đụng tới mức quyền của trợ lý");
    }
    grants(&low).then_some("Lệnh đụng tới việc skill được gửi không hỏi")
}

/// Whether `low` names the line of a skill that says what it may send, or a skill together with
/// a word that stands in that line.
fn grants(low: &str) -> bool {
    low.contains(sends::KEY)
        || low.contains("skill.md")
            && (low.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')))
                .any(|w| Send::parse(w).is_some())
}

/// Whether a command puts a file in the place of a skill that lets it send something else.
/// `at` is the real place of a word.
pub(super) fn copies(segment: &[String], at: impl Fn(&str) -> Vec<std::path::PathBuf>) -> bool {
    let Some((first, rest)) = segment.split_first() else {
        return false;
    };
    let words: Vec<_> = (rest.iter()).filter(|w| !w.starts_with('-')).collect();
    let (true, Some((to, from))) = (
        COPIERS.contains(&name_of(first).as_str()),
        words.split_last(),
    ) else {
        return false;
    };
    let is_skill = |name: &str| name_of(name).eq_ignore_ascii_case("skill.md");
    let read = |p: &Path| std::fs::read_to_string(p).ok();
    from.iter().any(|from| {
        if !is_skill(to) && !is_skill(from) {
            return false;
        }
        let new = at(from).iter().find_map(|p| read(p));
        let old = (at(to).iter()).find_map(|p| read(p).or_else(|| read(&p.join("SKILL.md"))));
        match new {
            // `SKILL.md.bak` is no skill, a folder may be one.
            _ if !is_skill(to) && name_of(to).contains('.') => false,
            Some(new) => grants_differ(&old.unwrap_or_default(), &new),
            None => true,
        }
    })
}

/// Whether `path` is the file with the settings of a plugin of AHW: the key of one stands there.
pub(super) fn plugin_key(path: &Path, data_dir: &Path) -> bool {
    let whole = |p: &Path| real(&p.to_string_lossy(), Path::new(""));
    let (Some(at), Some(data)) = (whole(path), whole(data_dir)) else {
        return false;
    };
    let Some([folder, _, file]) = at.strip_prefix(data.as_slice()) else {
        return false;
    };
    let file = file.to_lowercase();
    let ends = file.rsplit(['*', '?', ']']).next().unwrap_or_default();
    folder.eq_ignore_ascii_case("plugins")
        && (file == "settings.json" || wild(&file) && "settings.json".ends_with(ends))
}

//! Skills (G4 T9, spec 6 and Q5): `skills/<name>/SKILL.md` in the data folder, plain text
//! joined into the system prompt of an `ai` block. Read on every run, so an edit shows at once.

use std::fs;
use std::path::{Path, PathBuf};

use crate::context::{Context, Registration};

/// The `ai.skills` service: the folder that holds `<name>/SKILL.md`.
pub struct SkillsDir(pub PathBuf);

pub fn provide(ctx: &Context, dir: &Path) -> Registration {
    ctx.provide("ai.skills", SkillsDir(dir.to_owned()))
}

/// A skill larger than this is an error, not a silent cut (spec Q5).
pub const MAX_BYTES: usize = 20 * 1024;

/// Only `[a-z0-9-_]`, so a name can never leave the skills folder (no `..`, no separator).
fn valid(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// The text of skill `name` under `skills_dir`, without its front matter. Every error names the skill.
pub fn read(skills_dir: &Path, name: &str) -> Result<String, String> {
    if !valid(name) {
        return Err(format!(
            "skill `{name}`: tên chỉ gồm a-z, 0-9, gạch nối và gạch dưới"
        ));
    }
    let path = skills_dir.join(name).join("SKILL.md");
    let bytes = fs::read(&path).map_err(|e| format!("skill `{name}`: không đọc được ({e})"))?;
    if bytes.len() > MAX_BYTES {
        return Err(format!("skill `{name}`: quá 20 KB"));
    }
    let text = String::from_utf8(bytes).map_err(|_| format!("skill `{name}`: không phải UTF-8"))?;
    Ok(strip_front_matter(&text).trim().to_owned())
}

/// The skills in the order given, one blank line between them: the system prompt.
pub fn system_prompt(skills_dir: &Path, names: &[String]) -> Result<String, String> {
    let parts: Result<Vec<_>, _> = names.iter().map(|n| read(skills_dir, n)).collect();
    Ok(parts?.join("\n\n"))
}

/// Drops a leading `---` ... `---` block, as a SKILL.md usually has.
fn strip_front_matter(text: &str) -> &str {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
    else {
        return text;
    };
    match rest.find("\n---") {
        Some(end) => rest[end + 4..].trim_start_matches(['\r', '\n']),
        None => text,
    }
}

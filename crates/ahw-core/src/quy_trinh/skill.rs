//! A skill folder as the Workflow tab changes it: only the pieces of the changed steps, only
//! after the user agreed, never over a change made elsewhere, and with the old text kept.

use std::fs;
use std::path::{Path, PathBuf};

use super::so_do::{Found, find};
use super::{hash, plain_name};
use crate::store::write_atomic;

pub const SKILL_FILE: &str = "SKILL.md";
const OLD_DIR: &str = "ban-cu";
/// An installed copy says where its original is: "OHTA_TOOL trên máy này: `<folder>`".
pub(crate) const ORIGIN: &str = "OHTA_TOOL trên máy này: `";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SkillError {
    #[error("Tên skill chỉ gồm chữ không dấu, số, dấu gạch.")]
    Name,
    #[error("Không thấy skill {0} trên máy này.")]
    Missing(String),
    #[error("Đã có skill {0}. Chọn tên khác.")]
    There(String),
    #[error("Skill vừa được sửa ở nơi khác. Chưa ghi gì; xem lại phần đổi rồi lưu lại.")]
    Changed,
    #[error("Không còn thấy đoạn của bước \"{0}\" trong skill. Vẽ lại sơ đồ rồi sửa tiếp.")]
    Lost(String),
    #[error("Đoạn của bước \"{0}\" có ở nhiều chỗ trong skill nên không sửa tự động được.")]
    Twice(String),
    #[error("{0}")]
    Io(String),
}

fn io(path: &Path, e: std::io::Error) -> SkillError {
    SkillError::Io(format!("{}: {e}", path.display()))
}

/// The piece `old` becomes `new`; both word for word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    /// The step it is for, in words.
    pub step: String,
    pub old: String,
    pub new: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    /// Where Claude Code reads it.
    installed: PathBuf,
    /// Where it is written and kept; the same folder when it was not installed from another.
    folder: PathBuf,
    pub text: String,
}

/// What a save did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub text: String,
    /// The installed copy has the change too, so the next session runs it.
    pub installed: bool,
}

fn read(path: &Path, name: &str) -> Result<String, SkillError> {
    match fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err(SkillError::Missing(name.to_owned()))
        }
        Err(e) => Err(io(path, e)),
    }
}

/// `text` with `edits` made in order. What they do not name keeps every byte.
pub fn apply(text: &str, edits: &[Edit]) -> Result<String, SkillError> {
    let crlf = text.contains("\r\n");
    let mut out = text.to_owned();
    for e in edits {
        match find(&out, &e.old) {
            Found::Once => {}
            Found::No => return Err(SkillError::Lost(e.step.clone())),
            Found::Many => return Err(SkillError::Twice(e.step.clone())),
        }
        // Where each byte of the text with plain line ends is in `out`.
        let mut plain = Vec::with_capacity(out.len());
        let mut at = Vec::with_capacity(out.len() + 1);
        let bytes = out.as_bytes();
        for (i, b) in bytes.iter().enumerate() {
            if *b == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
                continue;
            }
            plain.push(*b);
            at.push(i);
        }
        at.push(out.len());
        let old = e.old.replace("\r\n", "\n");
        let start = String::from_utf8_lossy(&plain)
            .find(&old)
            .ok_or_else(|| SkillError::Lost(e.step.clone()))?;
        let (from, mut to) = (at[start], at[start + old.len()]);
        // The line end after the piece is not part of it.
        if to > from && bytes.get(to) == Some(&b'\n') && bytes[to - 1] == b'\r' {
            to -= 1;
        }
        let mut new = e.new.replace("\r\n", "\n");
        if crlf {
            new = new.replace('\n', "\r\n");
        }
        out.replace_range(from..to, &new);
    }
    Ok(out)
}

impl Skill {
    pub fn open(skills_dir: &Path, name: &str) -> Result<Self, SkillError> {
        if !plain_name(name) {
            return Err(SkillError::Name);
        }
        let installed = skills_dir.join(name);
        let copy = read(&installed.join(SKILL_FILE), name)?;
        let origin = copy
            .split_once(ORIGIN)
            .and_then(|(_, rest)| rest.split_once('`'))
            .map(|(root, _)| Path::new(root).join(".claude").join("skills").join(name))
            .filter(|f| f.is_absolute() && f.join(SKILL_FILE).is_file());
        let (folder, text) = match origin {
            Some(f) => {
                let text = read(&f.join(SKILL_FILE), name)?;
                (f, text)
            }
            None => (installed.clone(), copy),
        };
        Ok(Self {
            name: name.to_owned(),
            installed,
            folder,
            text,
        })
    }

    /// A skill that is not there yet. Nothing is written over.
    pub fn create(skills_dir: &Path, name: &str, text: &str) -> Result<Self, SkillError> {
        if !plain_name(name) {
            return Err(SkillError::Name);
        }
        let folder = skills_dir.join(name);
        let path = folder.join(SKILL_FILE);
        if path.exists() {
            return Err(SkillError::There(name.to_owned()));
        }
        fs::create_dir_all(&folder).map_err(|e| io(&folder, e))?;
        write_atomic(&path, text.as_bytes()).map_err(|e| io(&path, e))?;
        Self::open(skills_dir, name)
    }

    /// The Markdown files of its folder that its text leads to, by name.
    pub fn led_to(&self) -> Vec<(String, String)> {
        let mut names: Vec<&str> = (self.text.split("](").skip(1))
            .filter_map(|r| r.split_once(')').map(|(to, _)| to))
            .filter(|n| n.strip_suffix(".md").is_some_and(plain_name))
            .collect();
        names.sort_unstable();
        names.dedup();
        (names.into_iter())
            .filter_map(|n| {
                let text = fs::read_to_string(self.folder.join(n)).ok()?;
                Some((n.to_owned(), text))
            })
            .collect()
    }

    /// The folder of the original, where `so-do.json` is.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Writes `edits`, if the skill is still the one that was read. `stamp` names the kept text.
    pub fn save(&self, edits: &[Edit], stamp: &str) -> Result<Saved, SkillError> {
        let new = apply(&self.text, edits)?;
        self.write(&new, stamp)?;
        let mut installed = true;
        if self.installed != self.folder {
            let path = self.installed.join(SKILL_FILE);
            // The copy may be older; it then waits for its next install.
            installed = fs::read_to_string(&path)
                .ok()
                .and_then(|copy| apply(&copy, edits).ok())
                .is_some_and(|t| write_atomic(&path, t.as_bytes()).is_ok());
        }
        Ok(Saved {
            text: new,
            installed,
        })
    }

    fn write(&self, new: &str, stamp: &str) -> Result<(), SkillError> {
        if !plain_name(stamp) {
            return Err(SkillError::Name);
        }
        let path = self.folder.join(SKILL_FILE);
        let now = read(&path, &self.name)?;
        if hash(&now) != hash(&self.text) {
            return Err(SkillError::Changed);
        }
        let old_dir = self.folder.join(OLD_DIR);
        fs::create_dir_all(&old_dir).map_err(|e| io(&old_dir, e))?;
        let kept = old_dir.join(format!("SKILL.{stamp}.md"));
        write_atomic(&kept, now.as_bytes()).map_err(|e| io(&kept, e))?;
        write_atomic(&path, new.as_bytes()).map_err(|e| io(&path, e))
    }

    /// The kept texts, newest first, by their stamps.
    pub fn kept(&self) -> Vec<String> {
        let mut all: Vec<String> = fs::read_dir(self.folder.join(OLD_DIR))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter_map(|n| Some(n.strip_prefix("SKILL.")?.strip_suffix(".md")?.to_owned()))
            .filter(|s| plain_name(s))
            .collect();
        all.sort_unstable_by(|a, b| b.cmp(a));
        all
    }

    /// One of the kept texts.
    pub fn kept_text(&self, kept: &str) -> Result<String, SkillError> {
        if !plain_name(kept) {
            return Err(SkillError::Name);
        }
        let path = self.folder.join(OLD_DIR).join(format!("SKILL.{kept}.md"));
        read(&path, &self.name)
    }

    /// Goes back to a kept text; the text of now is kept as `stamp`.
    pub fn restore(&self, kept: &str, stamp: &str) -> Result<Saved, SkillError> {
        if kept == stamp {
            return Err(SkillError::Name);
        }
        let old = self.kept_text(kept)?;
        self.write(&old, stamp)?;
        let mut installed = true;
        if self.installed != self.folder {
            let path = self.installed.join(SKILL_FILE);
            // The line that says where the original is stays in the copy.
            let whole = Edit {
                step: self.name.clone(),
                old: body(&self.text).to_owned(),
                new: body(&old).to_owned(),
            };
            installed = front(&self.text) == front(&old)
                && fs::read_to_string(&path)
                    .ok()
                    .and_then(|copy| apply(&copy, &[whole]).ok())
                    .is_some_and(|t| write_atomic(&path, t.as_bytes()).is_ok());
        }
        Ok(Saved {
            text: old,
            installed,
        })
    }
}

/// The text after the front matter.
pub fn body(text: &str) -> &str {
    text.strip_prefix(front(text)).unwrap_or(text).trim()
}

pub fn front(text: &str) -> &str {
    let Some(rest) = text.strip_prefix("---") else {
        return "";
    };
    rest.find("\n---").map_or("", |end| &text[..3 + end + 4])
}

/// One line of a comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffLine {
    Same(String),
    Out(String),
    In(String),
}

/// `old` and `new` line by line. Only the part between the first and the last difference is
/// compared.
pub fn diff(old: &str, new: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = (a[head..].iter().rev())
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (am, bm) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    // Longest common subsequence; a skill has some hundred lines.
    let mut len = vec![vec![0u32; bm.len() + 1]; am.len() + 1];
    for i in (0..am.len()).rev() {
        for j in (0..bm.len()).rev() {
            len[i][j] = if am[i] == bm[j] {
                len[i + 1][j + 1] + 1
            } else {
                len[i + 1][j].max(len[i][j + 1])
            };
        }
    }
    let same = |l: &&str| DiffLine::Same((*l).to_owned());
    let mut out: Vec<DiffLine> = a[..head].iter().map(same).collect();
    let (mut i, mut j) = (0, 0);
    while i < am.len() || j < bm.len() {
        if i < am.len() && j < bm.len() && am[i] == bm[j] {
            out.push(same(&am[i]));
            i += 1;
            j += 1;
        } else if i < am.len() && (j == bm.len() || len[i + 1][j] >= len[i][j + 1]) {
            out.push(DiffLine::Out(am[i].to_owned()));
            i += 1;
        } else {
            out.push(DiffLine::In(bm[j].to_owned()));
            j += 1;
        }
    }
    out.extend(a[a.len() - tail..].iter().map(same));
    out
}

/// The skills installed on this machine, by name.
pub fn installed(skills_dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(skills_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join(SKILL_FILE).is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| plain_name(n))
        .collect();
    all.sort_unstable();
    all
}

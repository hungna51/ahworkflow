//! What the assistant's last changes were made over (`assistant/undo.json`), so that each can
//! be taken back whole, and only while nobody changed the same file after it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::config::Was;
use super::views::Back;
use crate::claude::guard::grants_differ;
use crate::store::write_atomic;

/// Changes that can be taken back; older ones are forgotten.
const MOST: usize = 50;

/// Two chats may write at once.
static LOCK: Mutex<()> = Mutex::new(());

/// A file and its text; `None`: it was not there.
type State = (PathBuf, Option<String>);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FileWas {
    path: PathBuf,
    before: Option<String>,
    /// The hash of what the assistant wrote; `None`: it took the file away.
    after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub words: String,
    /// `diagram/<id>`, `process/<skill>`...
    pub target: String,
    /// The user was asked first; taking it back asks too.
    pub asked: bool,
    files: Vec<FileWas>,
    /// The plugin keeps it, not a file of the app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<Back>,
    /// One setting or model, not a whole file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<Was>,
    #[serde(default)]
    undone: bool,
    /// It is itself the taking back of a change.
    #[serde(default)]
    back: bool,
}

impl Entry {
    /// Whether taking it back changes what a skill may send unasked.
    pub(crate) fn changes_sends(&self) -> bool {
        let skill = |f: &&FileWas| (f.path.file_name()).is_some_and(|n| n == "SKILL.md");
        self.files.iter().filter(skill).any(|f| {
            let now = fs::read_to_string(&f.path).unwrap_or_default();
            grants_differ(&now, f.before.as_deref().unwrap_or_default())
        })
    }
}

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join("assistant").join("undo.json")
}

fn load(data_dir: &Path) -> Result<Vec<Entry>, String> {
    let path = path(data_dir);
    match fs::read(&path) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{} bị hỏng: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn store(data_dir: &Path, all: &[Entry]) -> Result<(), String> {
    let path = path(data_dir);
    let dir = data_dir.join("assistant");
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let bytes = serde_json::to_vec(all).map_err(|e| e.to_string())?;
    write_atomic(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn hash_of(path: &Path) -> Result<Option<String>, String> {
    let hex = |b: Vec<u8>| {
        Sha256::digest(b)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    Ok(read(path)?.map(hex))
}

/// Whether a change can be kept at all; asked before anything is written.
pub(super) fn ready(data_dir: &Path) -> Result<(), String> {
    load(data_dir).map(drop)
}

/// The files as they are now. One that is no text cannot be kept.
pub(super) fn states(files: &[PathBuf]) -> Result<Vec<State>, String> {
    (files.iter())
        .map(|p| {
            let text = read(p)?.map(String::from_utf8).transpose();
            let text = text.map_err(|_| format!("{} không phải tệp chữ", p.display()))?;
            Ok((p.clone(), text))
        })
        .collect()
}

/// After a change that failed half way: the files that did change are as before again.
pub(super) fn put_back(before: &[State]) {
    for (path, text) in before {
        let now = read(path).ok().flatten();
        let _ = match text {
            Some(t) if now.as_deref() != Some(t.as_bytes()) => write_atomic(path, t.as_bytes()),
            None if now.is_some() => fs::remove_file(path),
            _ => Ok(()),
        };
    }
}

fn push(
    all: &mut Vec<Entry>,
    words: &str,
    target: &str,
    asked: bool,
    before: Vec<State>,
    back: bool,
) -> Result<u64, String> {
    let files = (before.into_iter())
        .map(|(path, before)| {
            let after = hash_of(&path)?;
            Ok(FileWas {
                path,
                before,
                after,
            })
        })
        .collect::<Result<_, String>>()?;
    let id = all.last().map_or(1, |e| e.id + 1);
    all.push(Entry {
        id,
        words: words.to_owned(),
        target: target.to_owned(),
        asked,
        files,
        plugin: None,
        setting: None,
        undone: false,
        back,
    });
    let extra = all.len().saturating_sub(MOST);
    all.drain(..extra);
    Ok(id)
}

/// Keeps a change the plugin made; its id.
pub(super) fn keep_back(
    data_dir: &Path,
    words: &str,
    target: &str,
    asked: bool,
    plugin: Back,
) -> Result<u64, String> {
    keep_with(data_dir, words, target, asked, |e| e.plugin = Some(plugin))
}

/// Keeps the change of one setting; its id.
pub(super) fn keep_setting(
    data_dir: &Path,
    words: &str,
    target: &str,
    asked: bool,
    was: Was,
) -> Result<u64, String> {
    keep_with(data_dir, words, target, asked, |e| e.setting = Some(was))
}

fn keep_with(
    data_dir: &Path,
    words: &str,
    target: &str,
    asked: bool,
    fill: impl FnOnce(&mut Entry),
) -> Result<u64, String> {
    let _one = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut all = load(data_dir)?;
    let id = push(&mut all, words, target, asked, vec![], false)?;
    if let Some(e) = all.last_mut() {
        fill(e);
    }
    store(data_dir, &all)?;
    Ok(id)
}

/// Change `id` was taken back by the plugin.
pub(super) fn done(data_dir: &Path, id: u64) -> Result<(), String> {
    let _one = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut all = load(data_dir)?;
    for e in all.iter_mut().filter(|e| e.id == id) {
        e.undone = true;
    }
    store(data_dir, &all)
}

/// Keeps a change that was just written over `before`; its id.
pub(super) fn keep(
    data_dir: &Path,
    words: &str,
    target: &str,
    asked: bool,
    before: Vec<State>,
) -> Result<u64, String> {
    let _one = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut all = load(data_dir)?;
    let id = push(&mut all, words, target, asked, before, false)?;
    store(data_dir, &all)?;
    Ok(id)
}

/// Change `id`, or the last one that was not taken back.
pub(super) fn find(data_dir: &Path, id: Option<u64>) -> Result<Entry, String> {
    let all = load(data_dir)?;
    let found = match id {
        Some(id) => all.into_iter().find(|e| e.id == id),
        None => (all.into_iter().rev()).find(|e| !e.undone && !e.back),
    };
    let entry = found.ok_or("không còn việc nào để hoàn tác")?;
    if entry.undone {
        return Err(format!("việc này đã hoàn tác rồi: {}", entry.words));
    }
    Ok(entry)
}

/// Puts the files of `entry` back; the id of the entry that does it again.
pub(super) fn back(data_dir: &Path, entry: &Entry) -> Result<Option<u64>, String> {
    let _one = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut all = load(data_dir)?;
    // Checked first, all of them: a change is taken back whole or not at all.
    for f in &entry.files {
        if hash_of(&f.path)? != f.after {
            return Err(format!(
                "{} đã được sửa tiếp sau việc này nên không hoàn tác được. Chưa ghi gì",
                f.path.display()
            ));
        }
    }
    let paths: Vec<PathBuf> = entry.files.iter().map(|f| f.path.clone()).collect();
    // A picture is only taken away; it cannot be put back.
    let now = states(&paths).ok();
    for f in &entry.files {
        let done = match &f.before {
            Some(text) => write_atomic(&f.path, text.as_bytes()),
            None if f.after.is_some() => fs::remove_file(&f.path),
            None => Ok(()),
        };
        if let Err(e) = done {
            // Half of it back would never match again.
            put_back(now.as_deref().unwrap_or_default());
            return Err(format!("{}: {e}", f.path.display()));
        }
    }
    if let Some(e) = all.iter_mut().find(|e| e.id == entry.id) {
        e.undone = true;
    }
    let words = format!("Hoàn tác: {}", entry.words);
    let redo = now
        .map(|now| push(&mut all, &words, &entry.target, entry.asked, now, true))
        .transpose()?;
    store(data_dir, &all)?;
    Ok(redo)
}

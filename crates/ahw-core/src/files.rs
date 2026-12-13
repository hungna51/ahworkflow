//! Read-only access to a folder for the Files pane: a path check that never
//! leaves the root, and a directory listing. See
//! `docs/specs/G5-khung-plugin-tro-ly/g5c-plan.md` sections 2 and 3.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Most entries `list_dir` returns; the rest are only counted.
pub const MAX_ENTRIES: usize = 500;

#[derive(Debug, thiserror::Error)]
pub enum FilesError {
    /// `..`, a drive, an absolute path, or a link that resolves outside the root.
    #[error("`{0}` is outside the folder")]
    Outside(String),
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{0} is not a folder")]
    NotDir(PathBuf),
}

/// `rel` inside `root`, resolved. Refuses `..`, absolute paths and drives at once, and a
/// path that a link (symlink or junction) carries out of `root`. `rel` empty is the root.
pub fn safe_path(root: &Path, rel: &Path) -> Result<PathBuf, FilesError> {
    let outside = || FilesError::Outside(rel.display().to_string());
    if rel
        .components()
        .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(outside());
    }
    let io = |path: &Path| {
        let path = path.to_owned();
        move |source| FilesError::Io { path, source }
    };
    let root = root.canonicalize().map_err(io(root))?;
    let full = root.join(rel);
    let full = full.canonicalize().map_err(io(&full))?;
    if full.starts_with(&root) {
        Ok(full)
    } else {
        Err(outside())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Dir,
    File,
    /// A link that resolves outside the root; it cannot be opened.
    OutsideLink,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    /// Milliseconds since the Unix epoch.
    pub modified_ms: Option<u64>,
    /// Why this entry alone could not be read; the rest of the listing is not affected.
    pub error: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// Entries past [`MAX_ENTRIES`] that are not in `entries`.
    pub more: usize,
}

/// The entries of the folder `rel` under `root`: folders first, then files, each group by
/// name without regard to case, at most [`MAX_ENTRIES`]. Reads that folder only, not the
/// folders inside it.
pub fn list_dir(root: &Path, rel: &Path) -> Result<Listing, FilesError> {
    let dir = safe_path(root, rel)?;
    if !dir.is_dir() {
        return Err(FilesError::NotDir(dir));
    }
    let root = root.canonicalize().map_err(|source| FilesError::Io {
        path: root.to_owned(),
        source,
    })?;
    let read = fs::read_dir(&dir).map_err(|source| FilesError::Io {
        path: dir.clone(),
        source,
    })?;
    let mut entries: Vec<Entry> = read
        .map(|e| match e {
            Ok(e) => entry(
                &root,
                &e.path(),
                e.file_name().to_string_lossy().into_owned(),
            ),
            Err(err) => Entry {
                name: String::new(),
                kind: Kind::File,
                size: 0,
                modified_ms: None,
                error: Some(err.to_string()),
            },
        })
        .collect();
    entries.sort_by_cached_key(|e| (e.kind != Kind::Dir, e.name.to_lowercase()));
    let more = entries.len().saturating_sub(MAX_ENTRIES);
    entries.truncate(MAX_ENTRIES);
    Ok(Listing { entries, more })
}

fn entry(root: &Path, path: &Path, name: String) -> Entry {
    let mut e = Entry {
        name,
        kind: Kind::File,
        size: 0,
        modified_ms: None,
        error: None,
    };
    match path.canonicalize() {
        Ok(real) if !real.starts_with(root) => e.kind = Kind::OutsideLink,
        Ok(_) => {}
        Err(err) => {
            e.error = Some(err.to_string());
            return e;
        }
    }
    if e.kind == Kind::OutsideLink {
        return e;
    }
    match fs::metadata(path) {
        Ok(m) => {
            if m.is_dir() {
                e.kind = Kind::Dir;
            } else {
                e.size = m.len();
            }
            e.modified_ms = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64);
        }
        Err(err) => e.error = Some(err.to_string()),
    }
    e
}

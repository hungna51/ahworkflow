//! The workflows in a `workflows/` folder: list, create, rename, move to the
//! recycle bin, import a copy, and open one with a readable reason when it
//! is broken (G2 plan.md section 3, task V11).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::WORKFLOW_SCHEMA_VERSION;
use crate::model::{ModelError, Workflow};
use crate::store::{EngineLock, StoreError, copy_into, write_atomic};
use crate::types::PortTypes;

/// Where deleted workflows go; tests pass a fake that records the call.
pub trait Trash {
    fn trash(&self, path: &Path) -> io::Result<()>;
}

/// The operating system's recycle bin.
pub struct SystemTrash;

impl Trash for SystemTrash {
    fn trash(&self, path: &Path) -> io::Result<()> {
        trash::delete(path).map_err(io::Error::other)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("cannot open workflow {}: {source}", .path.display())]
    Open { path: PathBuf, source: ModelError },
    #[error("{} has no workflow.json", .0.display())]
    NoWorkflow(PathBuf),
    #[error("the workflow is in use by an engine (lock held on {})", .0.display())]
    Locked(PathBuf),
}

impl From<StoreError> for CatalogError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::Locked(p) => Self::Locked(p),
            StoreError::Io(e) => Self::Io(e),
        }
    }
}

/// One workflow folder as the list shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub dir: PathBuf,
    /// `name` from `workflow.json`, or the folder name when it has none.
    pub name: String,
    pub blocks: usize,
    /// Why the workflow cannot be opened; `None` when it reads fine.
    pub error: Option<String>,
}

/// Lists the folders under `root` that hold a `workflow.json`, by folder name.
pub fn list(root: &Path) -> Result<Vec<Entry>, CatalogError> {
    let mut out = Vec::new();
    if !root.is_dir() {
        return Ok(out);
    }
    for e in fs::read_dir(root)? {
        let dir = e?.path();
        if !dir.join("workflow.json").is_file() {
            continue;
        }
        let folder = folder_name(&dir);
        out.push(match open(&dir) {
            Ok(wf) => Entry {
                name: if wf.name.is_empty() { folder } else { wf.name },
                blocks: wf.blocks.len(),
                error: None,
                dir,
            },
            Err(e) => Entry {
                name: folder,
                blocks: 0,
                error: Some(e.to_string()),
                dir,
            },
        });
    }
    out.sort_by(|a, b| a.dir.cmp(&b.dir));
    Ok(out)
}

/// Creates an empty workflow called `name` in a new folder under `root`.
pub fn create(root: &Path, name: &str) -> Result<PathBuf, CatalogError> {
    let dir = new_folder(root, name)?;
    let wf = Workflow {
        schema_version: WORKFLOW_SCHEMA_VERSION,
        name: name.trim().to_owned(),
        description: String::new(),
        revision: 0,
        blocks: Vec::new(),
        wires: Vec::new(),
    };
    save(&dir, &wf)?;
    Ok(dir)
}

/// Changes the display name only; the folder keeps its name.
pub fn rename(dir: &Path, name: &str) -> Result<(), CatalogError> {
    let mut wf = open(dir)?;
    wf.name = name.trim().to_owned();
    save(dir, &wf)
}

/// Moves the workflow folder to `trash`, unless an engine holds its lock.
pub fn delete(dir: &Path, trash: &dyn Trash) -> Result<(), CatalogError> {
    // The lock is dropped before trashing: Windows will not move a folder
    // with an open file in it.
    drop(EngineLock::acquire(dir)?);
    Ok(trash.trash(dir)?)
}

/// Copies the workflow in `src` to a new folder under `root`, leaving out the
/// source's run data (`state/`, `workspaces/`, `runs/`). `src` is not changed.
pub fn import(root: &Path, src: &Path) -> Result<PathBuf, CatalogError> {
    if !src.join("workflow.json").is_file() {
        return Err(CatalogError::NoWorkflow(src.to_owned()));
    }
    let dir = new_folder(root, &folder_name(src))?;
    for e in fs::read_dir(src)? {
        let p = e?.path();
        let name = p.file_name().unwrap_or_default();
        if p.is_dir() {
            if ["state", "workspaces", "runs"].iter().any(|s| name == *s) {
                continue;
            }
            copy_into(&p, &dir.join(name))?;
        } else {
            copy_into(&p, &dir)?;
        }
    }
    Ok(dir)
}

/// Reads and checks the workflow in `dir`; the error names the path and why.
pub fn open(dir: &Path) -> Result<Workflow, CatalogError> {
    let fail = |source| CatalogError::Open {
        path: dir.join("workflow.json"),
        source,
    };
    let wf = Workflow::load(dir).map_err(fail)?;
    wf.validate(&PortTypes::default()).map_err(fail)?;
    Ok(wf)
}

fn save(dir: &Path, wf: &Workflow) -> Result<(), CatalogError> {
    let json = serde_json::to_vec_pretty(wf).map_err(io::Error::other)?;
    Ok(write_atomic(&dir.join("workflow.json"), &json)?)
}

fn folder_name(dir: &Path) -> String {
    dir.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Makes a new folder under `root` named after `name` without the characters
/// Windows forbids; a taken name gets ` 2`, ` 3`, ... appended.
fn new_folder(root: &Path, name: &str) -> io::Result<PathBuf> {
    // shortcut: reserved device names (CON, NUL, ...) are not handled; add if users hit them.
    let clean: String = name
        .chars()
        .filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c))
        .collect();
    let clean = clean.trim().trim_end_matches('.').trim_end();
    let base = if clean.is_empty() { "workflow" } else { clean };
    fs::create_dir_all(root)?;
    for n in 1.. {
        let dir = root.join(if n == 1 {
            base.to_owned()
        } else {
            format!("{base} {n}")
        });
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!("ran out of folder numbers")
}

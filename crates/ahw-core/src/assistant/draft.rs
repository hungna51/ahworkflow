//! A chat's draft of a workflow (G5d2 plan.md J2, J12): a detached `Editor` on a copy plus the
//! `base` it started from, saved after every edit in `draft.json` as two whole workflows. The
//! undo history of a draft lives in memory only; a draft rebuilt from its file starts without.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::Redactor;
use super::merge::{Key, changed_keys, count_changes};
use crate::change::Change;
use crate::command::{Command, CommandError, Editor};
use crate::context::Context;
use crate::model::Workflow;
use crate::store::write_atomic;
use crate::types::PortTypes;

#[derive(Debug, thiserror::Error)]
pub enum DraftError {
    #[error("cannot read the draft {}: {why}", path.display())]
    Unreadable { path: PathBuf, why: String },
    #[error("the draft {} is damaged: {why}", path.display())]
    Damaged { path: PathBuf, why: String },
}

#[derive(Serialize, Deserialize)]
struct File {
    workflow_dir: PathBuf,
    base: Workflow,
    draft: Workflow,
    chat_name: String,
    changes: usize,
}

/// What a draft changed, in words for the draft card.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Summary {
    pub blocks_added: Vec<String>,
    pub blocks_removed: Vec<String>,
    /// `from -> to`
    pub wires_added: Vec<String>,
    pub wires_removed: Vec<String>,
    /// Position, title, colour, a config key, the name or the description that changed.
    pub values_changed: Vec<String>,
}

pub struct Draft {
    path: PathBuf,
    workflow_dir: PathBuf,
    base: Workflow,
    chat_name: String,
    editor: Editor,
    redactor: Option<Arc<Redactor>>,
}

impl Draft {
    /// A draft of the workflow in `workflow_dir` as it is now (`base`), saved at `path`. The
    /// file is written by the first [`Draft::save`].
    pub fn new(
        path: PathBuf,
        workflow_dir: PathBuf,
        base: Workflow,
        chat_name: &str,
        ctx: Context,
        types: PortTypes,
    ) -> Self {
        Self {
            editor: Editor::detached(base.clone(), ctx, types),
            path,
            workflow_dir,
            base,
            chat_name: chat_name.to_owned(),
            redactor: None,
        }
    }

    /// Rebuilds a draft from its file, as after the app was closed.
    pub fn open(path: &Path, ctx: Context, types: PortTypes) -> Result<Self, DraftError> {
        let text = std::fs::read_to_string(path).map_err(|e| DraftError::Unreadable {
            path: path.to_owned(),
            why: e.to_string(),
        })?;
        let file: File = serde_json::from_str(&text).map_err(|e| DraftError::Damaged {
            path: path.to_owned(),
            why: e.to_string(),
        })?;
        Ok(Self {
            editor: Editor::detached(file.draft, ctx, types),
            path: path.to_owned(),
            workflow_dir: file.workflow_dir,
            base: file.base,
            chat_name: file.chat_name,
            redactor: None,
        })
    }

    /// Masks every key in the file from now on (not in memory: a merge still writes what the
    /// draft holds). A key in a workflow value reads back as `***`; a merge of an untouched
    /// value then changes nothing, as the draft and its base are masked the same way.
    pub fn with_redactor(mut self, redactor: Arc<Redactor>) -> Self {
        self.redactor = Some(redactor);
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn workflow_dir(&self) -> &Path {
        &self.workflow_dir
    }

    pub fn base(&self) -> &Workflow {
        &self.base
    }

    pub fn workflow(&self) -> &Workflow {
        self.editor.workflow()
    }

    pub fn chat_name(&self) -> &str {
        &self.chat_name
    }

    pub fn set_chat_name(&mut self, name: &str) {
        self.chat_name = name.to_owned();
    }

    pub fn n_changes(&self) -> usize {
        count_changes(&self.base, self.workflow())
    }

    /// Runs `cmd` on the draft and saves it. On error nothing changed.
    pub fn apply(&mut self, cmd: Command) -> Result<Change, CommandError> {
        let change = self.editor.apply(cmd)?;
        self.save()?;
        Ok(change)
    }

    /// Like [`Draft::apply`]; commands with the same `drag` in a row are one undo step.
    pub fn apply_drag(&mut self, cmd: Command, drag: u64) -> Result<Change, CommandError> {
        let change = self.editor.apply_drag(cmd, drag)?;
        self.save()?;
        Ok(change)
    }

    /// Sets `model` on the `ai` block `block` as one undo step, and saves.
    pub fn assign_model(&mut self, block: &str, model: &str) -> Result<(), CommandError> {
        self.editor.assign_model(block, model)?;
        Ok(self.save()?)
    }

    /// Undoes the last edit made in this draft; `false` when there is none.
    pub fn undo(&mut self) -> Result<bool, CommandError> {
        let done = self.editor.undo()?;
        self.save()?;
        Ok(done)
    }

    pub fn redo(&mut self) -> Result<bool, CommandError> {
        let done = self.editor.redo()?;
        self.save()?;
        Ok(done)
    }

    /// Writes `draft.json` in one step: a reader sees the old file or the new one, never half.
    pub fn save(&self) -> std::io::Result<()> {
        let file = File {
            workflow_dir: self.workflow_dir.clone(),
            base: self.base.clone(),
            draft: self.workflow().clone(),
            chat_name: self.chat_name.clone(),
            changes: self.n_changes(),
        };
        let mut value = serde_json::to_value(&file).map_err(std::io::Error::other)?;
        if let Some(r) = &self.redactor {
            value = r.redact_value(&value);
        }
        let bytes = serde_json::to_vec_pretty(&value).map_err(std::io::Error::other)?;
        write_atomic(&self.path, &bytes)
    }

    /// Removes the file of a draft that was merged or thrown away.
    pub fn remove_file(&self) {
        let _ = std::fs::remove_file(&self.path);
    }

    pub fn summary(&self) -> Summary {
        let (base, draft) = (&self.base, self.workflow());
        let mut s = Summary::default();
        let in_wf = |w: &Workflow, id: &str| w.blocks.iter().any(|b| b.id == id);
        for k in changed_keys(base, draft) {
            match k {
                Key::Block(id) if in_wf(draft, &id) => s.blocks_added.push(id),
                Key::Block(id) => s.blocks_removed.push(id),
                Key::Wire(a, b) if draft.wires.iter().any(|w| w.from == a && w.to == b) => {
                    s.wires_added.push(format!("{a} -> {b}"));
                }
                Key::Wire(a, b) => s.wires_removed.push(format!("{a} -> {b}")),
                Key::Pos(id) | Key::Title(id) if in_wf(base, &id) && in_wf(draft, &id) => {
                    s.values_changed.push(id);
                }
                Key::Cfg(id, k) if in_wf(base, &id) && in_wf(draft, &id) => {
                    s.values_changed.push(format!("{id}.{k}"));
                }
                Key::WireColor(a, b) if base.wires.iter().any(|w| w.from == a && w.to == b) => {
                    s.values_changed.push(format!("{a} -> {b}"));
                }
                Key::Name | Key::Description => s.values_changed.push(format!("{k:?}")),
                _ => {}
            }
        }
        s
    }
}

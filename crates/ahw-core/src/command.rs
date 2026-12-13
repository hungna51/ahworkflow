//! The commands the app edits a workflow with. Each runs the same steps:
//! check, write `workflow.json` atomically, bump `revision`, announce
//! `WorkflowChanged`, hand back the `Change`.

use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::ai::models::{
    Affected, ModelChange, ModelDef, ModelEdit, Models, ModelsError, blocks_using,
};
use crate::change::{Change, ChangeError, Edit};
use crate::context::Context;
use crate::events::{Event, EventKind};
use crate::guard;
use crate::history::History;
use crate::model::{Block, ModelError, Port, Position, Wire, Workflow};
use crate::registry::{self, BlockType, ConfigField, FieldError};
use crate::secrets::{Secret, SecretError, SecretStore, key_name};
use crate::store::{EngineLock, StoreError, write_atomic};
use crate::types::PortTypes;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// A new block of a registered `kind`, with that type's ports and default config.
    AddBlock {
        kind: String,
        position: Position,
    },
    RemoveBlock {
        id: String,
    },
    MoveBlock {
        id: String,
        position: Position,
    },
    /// Changes the display `title` only; the `id` and its wires stay.
    RenameBlock {
        id: String,
        title: String,
    },
    SetBlockConfig {
        id: String,
        config: Value,
    },
    Connect {
        from: String,
        to: String,
    },
    Disconnect {
        from: String,
        to: String,
    },
    SetWireColor {
        from: String,
        to: String,
        color: String,
    },
    SetWorkflowInfo {
        name: String,
        description: String,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error("another process runs this workflow, so it cannot be edited here")]
    LockedElsewhere,
    #[error("block type `{0}` is not registered")]
    UnknownKind(String),
    #[error("config of block `{0}` must be a json object")]
    ConfigNotObject(String),
    #[error("block `{0}` is not an `ai` block")]
    NotAiBlock(String),
    #[error("a model id cannot be empty")]
    EmptyModel,
    #[error(transparent)]
    Change(#[from] ChangeError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Config(#[from] FieldError),
    /// A removed block or wire is still needed by unfinished jobs.
    #[error("{jobs} unfinished job(s) still need block(s) `{}`", .blocks.join("`, `"))]
    JobsPending { blocks: Vec<String>, jobs: usize },
    #[error("cannot write workflow.json: {0}")]
    Io(#[from] io::Error),
}

/// An open workflow that commands edit.
pub struct Editor {
    dir: PathBuf,
    ctx: Context,
    types: PortTypes,
    wf: Workflow,
    history: History,
}

impl Editor {
    pub fn open(dir: &Path, ctx: Context, types: PortTypes) -> Result<Self, ModelError> {
        Ok(Self {
            wf: Workflow::load(dir)?,
            dir: dir.to_path_buf(),
            ctx,
            types,
            history: History::default(),
        })
    }

    /// Reading never needs the engine lock.
    pub fn workflow(&self) -> &Workflow {
        &self.wf
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    /// Runs `cmd` as one undo step. On any error nothing changed: not the
    /// file, not the revision, not the history, and no event was sent.
    pub fn apply(&mut self, cmd: Command) -> Result<Change, CommandError> {
        self.run(cmd, None)
    }

    /// Like `apply`, but every command with the same `drag` in a row is one
    /// undo step: give each pointer drag its own number.
    pub fn apply_drag(&mut self, cmd: Command, drag: u64) -> Result<Change, CommandError> {
        self.run(cmd, Some(drag))
    }

    /// Undoes the last step as a new revision; `false` if there is none.
    /// On error (the reason why it is blocked) history stays as it was.
    pub fn undo(&mut self) -> Result<bool, CommandError> {
        let Some(step) = self.history.peek_undo() else {
            return Ok(false);
        };
        self.commit(step.inverse.clone())?;
        self.history.undone();
        Ok(true)
    }

    /// Redoes the last undone step as a new revision; `false` if there is none.
    pub fn redo(&mut self) -> Result<bool, CommandError> {
        let Some(step) = self.history.peek_redo() else {
            return Ok(false);
        };
        self.commit(step.forward.clone())?;
        self.history.redone();
        Ok(true)
    }

    /// Sets `model` on the `ai` block `block`, as one undo step. Does not check that the model
    /// is listed: a block may name one that is added later, as removal leaves names behind.
    pub fn assign_model(&mut self, block: &str, model: &str) -> Result<(), CommandError> {
        let edit = self.assign_edit(block, model)?;
        self.assign(vec![edit]).map(drop)
    }

    /// Sets `model` on every `ai` block, as one undo step; returns how many blocks it set.
    pub fn assign_all(&mut self, model: &str) -> Result<usize, CommandError> {
        let ids: Vec<String> = (self.wf.blocks.iter())
            .filter(|b| b.kind == "ai")
            .map(|b| b.id.clone())
            .collect();
        let edits = (ids.iter())
            .map(|id| self.assign_edit(id, model))
            .collect::<Result<Vec<_>, _>>()?;
        self.assign(edits)
    }

    fn assign(&mut self, edits: Vec<Edit>) -> Result<usize, CommandError> {
        if edits.is_empty() {
            return Ok(0);
        }
        let n = edits.len();
        let changes = self.commit(edits)?;
        self.history.record(changes, None);
        Ok(n)
    }

    fn assign_edit(&self, id: &str, model: &str) -> Result<Edit, CommandError> {
        if model.is_empty() {
            return Err(CommandError::EmptyModel);
        }
        let block = (self.wf.blocks.iter().find(|b| b.id == id))
            .ok_or_else(|| ChangeError::UnknownBlock(id.to_owned()))?;
        if block.kind != "ai" {
            return Err(CommandError::NotAiBlock(id.to_owned()));
        }
        let mut config = block.config.as_object().cloned().unwrap_or_default();
        config.insert("model".to_owned(), Value::String(model.to_owned()));
        Ok(Edit::SetBlockConfig {
            id: id.to_owned(),
            config: Value::Object(config),
        })
    }

    fn run(&mut self, cmd: Command, drag: Option<u64>) -> Result<Change, CommandError> {
        let edit = self.edit_for(cmd)?;
        let changes = self.commit(vec![edit])?;
        let change = changes[0].clone();
        self.history.record(changes, drag);
        Ok(change)
    }

    /// Applies `edits` as one revision: one write, one event.
    fn commit(&mut self, edits: Vec<Edit>) -> Result<Vec<Change>, CommandError> {
        // Held until the write is done, so an engine cannot start mid-edit.
        // An engine of this process already holds it and reloads the edit.
        let _lock = match EngineLock::acquire(&self.dir) {
            Ok(lock) => Some(lock),
            Err(StoreError::Locked(_)) if EngineLock::running_here(&self.dir) => None,
            Err(StoreError::Locked(_)) => return Err(CommandError::LockedElsewhere),
            Err(StoreError::Io(e)) => return Err(CommandError::Io(e)),
        };
        if let Some((blocks, jobs)) = guard::check(&self.dir, &self.wf, &edits)? {
            return Err(CommandError::JobsPending { blocks, jobs });
        }
        let mut next = self.wf.clone();
        next.revision += 1;
        let changes = (edits.into_iter())
            .map(|e| Change::apply(&mut next, e))
            .collect::<Result<Vec<_>, _>>()?;
        if (changes.iter()).any(|c| matches!(c.forward, Edit::Connect { .. })) {
            next.check_wires(&self.types)?;
        }
        let json = serde_json::to_vec_pretty(&next).map_err(io::Error::from)?;
        // Snapshot first: a job pinned to this revision must always find it.
        let snapshots = self.dir.join("state/revisions");
        std::fs::create_dir_all(&snapshots)?;
        // A workflow never edited has no snapshot of the revision it is at,
        // yet jobs pinned to it still need it once this edit replaces it.
        let before = snapshots.join(format!("{}.json", self.wf.revision));
        if !before.exists() {
            let old = serde_json::to_vec_pretty(&self.wf).map_err(io::Error::from)?;
            write_atomic(&before, &old)?;
        }
        write_atomic(&snapshots.join(format!("{}.json", next.revision)), &json)?;
        write_atomic(&self.dir.join("workflow.json"), &json)?;
        self.wf = next;
        let kind = EventKind::WorkflowChanged {
            revision: self.wf.revision,
        };
        self.ctx.emit(&Event::now("", "", kind));
        Ok(changes)
    }

    fn edit_for(&self, cmd: Command) -> Result<Edit, CommandError> {
        Ok(match cmd {
            Command::AddBlock { kind, position } => {
                let ty = self.block_type(&kind)?;
                let ports = |ports: &[registry::Port]| {
                    ports
                        .iter()
                        .map(|p| Port {
                            name: p.name.clone(),
                            port_type: p.ty.clone(),
                        })
                        .collect()
                };
                Edit::AddBlock {
                    index: self.wf.blocks.len(),
                    wires: vec![],
                    block: Block {
                        id: self.new_id(&kind),
                        kind,
                        title: String::new(),
                        description: String::new(),
                        position,
                        inputs: ports(&ty.inputs),
                        outputs: ports(&ty.outputs),
                        config: Value::Object(ty.config.clone()),
                    },
                }
            }
            Command::RemoveBlock { id } => Edit::RemoveBlock { id },
            Command::MoveBlock { id, position } => Edit::MoveBlock { id, position },
            Command::RenameBlock { id, title } => Edit::RenameBlock { id, title },
            Command::SetBlockConfig { id, config } => {
                let block = (self.wf.blocks.iter().find(|b| b.id == id))
                    .ok_or_else(|| ChangeError::UnknownBlock(id.clone()))?;
                let ty = self.block_type(&block.kind)?;
                let map = (config.as_object())
                    .ok_or_else(|| CommandError::ConfigNotObject(id.clone()))?;
                // A half-filled config is fine while editing: check the kind of
                // each key given, leave "required" to the run-time validation.
                let given: Vec<_> = (ty.fields().into_iter())
                    .filter(|f| map.contains_key(&f.key))
                    .map(|f| ConfigField {
                        required: false,
                        ..f
                    })
                    .collect();
                registry::validate_config(&given, map)?;
                Edit::SetBlockConfig { id, config }
            }
            Command::Connect { from, to } => Edit::Connect {
                index: self.wf.wires.len(),
                wire: Wire {
                    from,
                    to,
                    color: String::new(),
                },
            },
            Command::Disconnect { from, to } => Edit::Disconnect { from, to },
            Command::SetWireColor { from, to, color } => Edit::SetWireColor { from, to, color },
            Command::SetWorkflowInfo { name, description } => {
                Edit::SetWorkflowInfo { name, description }
            }
        })
    }

    fn block_type(&self, kind: &str) -> Result<std::sync::Arc<BlockType>, CommandError> {
        registry::get(&self.ctx, kind).ok_or_else(|| CommandError::UnknownKind(kind.to_owned()))
    }

    /// `<kind>-<n>` for the first `n` that no block uses and whose
    /// `workspaces/<id>` is not on disk (a deleted block's work is still there).
    fn new_id(&self, kind: &str) -> String {
        let taken = |id: &str| {
            self.wf.blocks.iter().any(|b| b.id == id)
                || self.dir.join("workspaces").join(id).exists()
        };
        (1u64..)
            .map(|n| format!("{kind}-{n}"))
            .find(|id| !taken(id))
            .unwrap_or_default()
    }
}

// The app-wide model list (G4). Not a workflow edit: it has its own change
// object, which `undo_model` applies back.

pub fn list_models(models: &Models) -> Result<Vec<ModelDef>, ModelsError> {
    models.list()
}

pub fn add_model(models: &Models, def: ModelDef) -> Result<ModelChange, ModelsError> {
    let index = models.list()?.len();
    models.apply(ModelEdit::Insert { index, def })
}

/// Replaces the model with the same `id`.
pub fn update_model(models: &Models, def: ModelDef) -> Result<ModelChange, ModelsError> {
    models.apply(ModelEdit::Replace(def))
}

/// A removed model and the blocks that were using it. Those blocks are not
/// changed: they report "chưa chọn model" when they run.
#[derive(Debug)]
pub struct Removed {
    pub change: ModelChange,
    pub affected: Vec<Affected>,
}

/// Removes model `id`; `workflows` are the workflow folders to look in for
/// blocks that use it.
pub fn remove_model(
    models: &Models,
    id: &str,
    workflows: &[&Path],
) -> Result<Removed, ModelsError> {
    let change = models.apply(ModelEdit::Remove { id: id.to_owned() })?;
    Ok(Removed {
        change,
        affected: blocks_using(id, workflows),
    })
}

/// [`Removed`] plus the saved key of the model: `key_error` is why that key could not be
/// deleted (the model is gone either way, so the caller says so instead of failing).
#[derive(Debug)]
pub struct RemovedWithKey {
    pub change: ModelChange,
    pub affected: Vec<Affected>,
    pub key_error: Option<SecretError>,
}

/// Like [`remove_model`], and deletes the model's saved key too. [`undo_model`] brings the
/// model back without the key: its value is kept nowhere.
pub fn remove_model_and_key(
    models: &Models,
    store: &dyn SecretStore,
    id: &str,
    workflows: &[&Path],
) -> Result<RemovedWithKey, ModelsError> {
    let Removed { change, affected } = remove_model(models, id, workflows)?;
    Ok(RemovedWithKey {
        change,
        affected,
        key_error: delete_key(store, id).err(),
    })
}

/// Applies the inverse of `change`.
pub fn undo_model(models: &Models, change: &ModelChange) -> Result<ModelChange, ModelsError> {
    models.apply(change.inverse.clone())
}

// The API key of a model (G5a). Keys live only in the store: none of these is undoable,
// and none returns a value except `reveal_key`, on purpose.

/// Where a model's key comes from, as a block would read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySource {
    /// The environment variable of this name is set.
    Env(String),
    /// Saved in the store.
    Stored,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyStatus {
    pub source: KeySource,
    /// A key is saved, even when the variable wins over it.
    pub stored: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    #[error("khóa không được để trống")]
    Empty,
    #[error(transparent)]
    Store(#[from] SecretError),
}

/// Saves `key` for model `id`, without the whitespace around a pasted key.
pub fn set_key(store: &dyn SecretStore, id: &str, key: &str) -> Result<(), KeyError> {
    let key = key.trim();
    if key.is_empty() {
        return Err(KeyError::Empty);
    }
    Ok(store.set(&key_name(id), key)?)
}

/// `true` when there was a saved key to delete.
pub fn delete_key(store: &dyn SecretStore, id: &str) -> Result<bool, SecretError> {
    store.delete(&key_name(id))
}

/// The saved key of model `id`: the only way a key value leaves the store.
pub fn reveal_key(store: &dyn SecretStore, id: &str) -> Result<Option<Secret>, SecretError> {
    Ok(store
        .get(&key_name(id))?
        .filter(|k| !k.is_empty())
        .map(Secret::new))
}

/// Where the key of `def` comes from. Never holds the key itself.
pub fn key_status(
    def: &ModelDef,
    env: impl Fn(&str) -> Option<String>,
    store: &dyn SecretStore,
) -> Result<KeyStatus, SecretError> {
    let stored = reveal_key(store, &def.id)?.is_some();
    let var_set = !def.key_env.is_empty() && env(&def.key_env).is_some_and(|v| !v.is_empty());
    let source = if var_set {
        KeySource::Env(def.key_env.clone())
    } else if stored {
        KeySource::Stored
    } else {
        KeySource::Missing
    };
    Ok(KeyStatus { source, stored })
}

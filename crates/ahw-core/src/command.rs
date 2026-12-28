//! The commands the app edits a workflow with. Each runs the same steps:
//! check, write `workflow.json` atomically, bump `revision`, announce
//! `WorkflowChanged`, hand back the `Change`.

use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::actions::{self, Action, Actor};
use crate::ai::models::{
    Affected, ModelChange, ModelDef, ModelEdit, Models, ModelsError, blocks_using,
};
use crate::change::{Change, ChangeError, Edit};
use crate::context::Context;
use crate::events::{Event, EventKind};
use crate::guard;
use crate::history::History;
use crate::model::{Block, ModelError, Port, Position, Wire, Workflow};
use crate::plugins::{InstallError, Keys, PluginManager, ReplaceReport, Usage};
use crate::registry::{self, BlockType, ConfigField, FieldError};
use crate::retention::{self, Done, Plan, Remover};
use crate::secrets::{Secret, SecretError, SecretStore, key_name};
use crate::settings::SettingsStore;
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
    /// Who the commands run for; written to the action log as `by`.
    actor: Actor,
    /// The drag whose first move was logged: its other moves add no line.
    drag_logged: Option<u64>,
    /// A draft held in memory: no lock, no guard, no file, no event, no action-log line.
    detached: bool,
}

impl Editor {
    pub fn open(dir: &Path, ctx: Context, types: PortTypes) -> Result<Self, ModelError> {
        Ok(Self {
            wf: Workflow::load(dir)?,
            dir: dir.to_path_buf(),
            ctx,
            types,
            history: History::default(),
            actor: Actor::User,
            drag_logged: None,
            detached: false,
        })
    }

    /// An editor on a copy of a workflow that never touches the disk: a draft. Commands,
    /// `undo`, `redo` and `history` behave as in [`Editor::open`]. Whether a removed block
    /// still has jobs, and whether another process runs the workflow, are checked when the
    /// draft is merged into the real editor with [`Editor::commit_merged`].
    pub fn detached(wf: Workflow, ctx: Context, types: PortTypes) -> Self {
        Self {
            wf,
            dir: PathBuf::new(),
            ctx,
            types,
            history: History::default(),
            actor: Actor::User,
            drag_logged: None,
            detached: true,
        }
    }

    /// Applies `edits` as ONE revision, one undo step and one event, with `label` shown for
    /// the step. Nothing changes on any error. No `edits` is not a change: no revision.
    /// The caller writes the action log line: it knows the chat and what the merge settled.
    pub fn commit_merged(&mut self, edits: Vec<Edit>, label: &str) -> Result<(), CommandError> {
        if edits.is_empty() {
            return Ok(());
        }
        self.drag_logged = None;
        self.commit(edits)
            .map(|changes| self.history.record_labeled(changes, label))
    }

    /// The commands run through the returned handle are the `actor`'s; the editor goes
    /// back to its own actor when the handle is dropped. History is shared.
    pub fn as_actor(&mut self, actor: Actor) -> AsActor<'_> {
        let before = std::mem::replace(&mut self.actor, actor);
        AsActor {
            editor: self,
            before,
        }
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
        let (edits, before) = (step.inverse.clone(), self.wf.revision);
        let result = self.commit(edits).map(|_| self.history.undone());
        self.note("undo", "hoàn tác", before, &result);
        result.map(|()| true)
    }

    /// Redoes the last undone step as a new revision; `false` if there is none.
    pub fn redo(&mut self) -> Result<bool, CommandError> {
        let Some(step) = self.history.peek_redo() else {
            return Ok(false);
        };
        let (edits, before) = (step.forward.clone(), self.wf.revision);
        let result = self.commit(edits).map(|_| self.history.redone());
        self.note("redo", "làm lại", before, &result);
        result.map(|()| true)
    }

    /// Sets `model` on the `ai` block `block`, as one undo step. Does not check that the model
    /// is listed: a block may name one that is added later, as removal leaves names behind.
    pub fn assign_model(&mut self, block: &str, model: &str) -> Result<(), CommandError> {
        let before = self.wf.revision;
        let result = (self.assign_edit(block, model)).and_then(|edit| self.assign(vec![edit]));
        let summary = format!("gán model {model} cho khối {block}");
        self.note_assign("assign_model", &summary, before, &result);
        result.map(drop)
    }

    /// Sets `model` on every `ai` block, as one undo step; returns how many blocks it set.
    pub fn assign_all(&mut self, model: &str) -> Result<usize, CommandError> {
        let ids: Vec<String> = (self.wf.blocks.iter())
            .filter(|b| b.kind == "ai")
            .map(|b| b.id.clone())
            .collect();
        let before = self.wf.revision;
        let result = (ids.iter())
            .map(|id| self.assign_edit(id, model))
            .collect::<Result<Vec<_>, _>>()
            .and_then(|edits| self.assign(edits));
        let summary = format!("gán model {model} cho mọi khối AI");
        self.note_assign("assign_all", &summary, before, &result);
        result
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

    /// Logs an assign unless it changed nothing and failed at nothing.
    fn note_assign(
        &mut self,
        command: &str,
        summary: &str,
        before: u64,
        result: &Result<usize, CommandError>,
    ) {
        if !matches!(result, Ok(0)) {
            self.note(command, summary, before, result);
        }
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
        let (command, summary) = describe(&cmd);
        let before = self.wf.revision;
        let same_drag = drag.is_some() && drag == self.drag_logged;
        let result = self.edit_for(cmd).and_then(|edit| {
            let changes = self.commit(vec![edit])?;
            let change = changes[0].clone();
            self.history.record(changes, drag);
            Ok(change)
        });
        if !(same_drag && result.is_ok()) {
            self.note(command, &summary, before, &result);
        }
        if result.is_ok() {
            self.drag_logged = drag;
        }
        result
    }

    /// Adds one line to the action log of the context, if it has one.
    fn note<T>(
        &mut self,
        command: &str,
        summary: &str,
        before: u64,
        result: &Result<T, CommandError>,
    ) {
        self.drag_logged = None;
        if self.detached {
            return;
        }
        let Some(log) = actions::log(&self.ctx) else {
            return;
        };
        let folder = self.dir.file_name().unwrap_or_default().to_string_lossy();
        let mut action = Action::now(self.actor, command, &format!("workflow/{folder}"), summary);
        (action.rev_before, action.rev_after) = (Some(before), Some(self.wf.revision));
        if let Err(e) = result {
            (action.ok, action.summary) = (false, e.to_string());
        }
        log.note(&action);
    }

    /// Applies `edits` as one revision: one write, one event.
    fn commit(&mut self, edits: Vec<Edit>) -> Result<Vec<Change>, CommandError> {
        if self.detached {
            let (next, changes) = self.applied(edits)?;
            self.wf = next;
            return Ok(changes);
        }
        let _lock = match EngineLock::acquire(&self.dir) {
            Ok(lock) => Some(lock),
            Err(StoreError::Locked(_)) if EngineLock::running_here(&self.dir) => None,
            Err(StoreError::Locked(_)) => return Err(CommandError::LockedElsewhere),
            Err(StoreError::Io(e)) => return Err(CommandError::Io(e)),
        };
        if let Some((blocks, jobs)) = guard::check(&self.dir, &self.wf, &edits)? {
            return Err(CommandError::JobsPending { blocks, jobs });
        }
        let (next, changes) = self.applied(edits)?;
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

    /// The workflow after `edits` as the next revision, and what changed; `self` is not touched.
    fn applied(&self, edits: Vec<Edit>) -> Result<(Workflow, Vec<Change>), CommandError> {
        let mut next = self.wf.clone();
        next.revision += 1;
        let changes = (edits.into_iter())
            .map(|e| Change::apply(&mut next, e))
            .collect::<Result<Vec<_>, _>>()?;
        if (changes.iter()).any(|c| matches!(c.forward, Edit::Connect { .. })) {
            next.check_wires(&self.types)?;
        }
        Ok((next, changes))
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
                let extra = matches!(block.kind.as_str(), "process" | "ai")
                    .then(registry::retry_field)
                    .filter(|_| !ty.config.contains_key("retry"));
                let keep_key = (block.kind == "ai").then(registry::keep_key_field);
                let given: Vec<_> = (ty.fields().into_iter())
                    .chain(extra)
                    .chain(keep_key)
                    .filter(|f| map.contains_key(&f.key))
                    .map(|f| ConfigField {
                        required: false,
                        ..f
                    })
                    .collect();
                registry::validate_config(&given, map)?;
                if block.kind == "ai" {
                    registry::validate_keep(map)?;
                }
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
                || (!self.detached && self.dir.join("workspaces").join(id).exists())
        };
        (1u64..)
            .map(|n| format!("{kind}-{n}"))
            .find(|id| !taken(id))
            .unwrap_or_default()
    }
}

/// What [`Editor::as_actor`] returns: an editor whose commands are the actor's.
pub struct AsActor<'a> {
    editor: &'a mut Editor,
    before: Actor,
}

impl std::ops::Deref for AsActor<'_> {
    type Target = Editor;
    fn deref(&self) -> &Editor {
        self.editor
    }
}

impl std::ops::DerefMut for AsActor<'_> {
    fn deref_mut(&mut self) -> &mut Editor {
        self.editor
    }
}

impl Drop for AsActor<'_> {
    fn drop(&mut self) {
        self.editor.actor = self.before;
    }
}

/// The action-log name of `cmd` and what it did, in words. A config is never printed.
fn describe(cmd: &Command) -> (&'static str, String) {
    match cmd {
        Command::AddBlock { kind, .. } => ("add_block", format!("thêm khối {kind}")),
        Command::RemoveBlock { id } => ("remove_block", format!("xóa khối {id}")),
        Command::MoveBlock { id, .. } => ("move_block", format!("di chuyển khối {id}")),
        Command::RenameBlock { id, .. } => ("rename_block", format!("đổi tên khối {id}")),
        Command::SetBlockConfig { id, .. } => {
            ("set_block_config", format!("sửa cấu hình khối {id}"))
        }
        Command::Connect { from, to } => ("connect", format!("nối {from} đến {to}")),
        Command::Disconnect { from, to } => ("disconnect", format!("ngắt {from} khỏi {to}")),
        Command::SetWireColor { from, to, .. } => {
            ("set_wire_color", format!("đổi màu dây {from} đến {to}"))
        }
        Command::SetWorkflowInfo { .. } => ("set_workflow_info", "sửa tên và mô tả luồng".into()),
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

// The commands above that are not workflow edits, each written to the action log of `ctx` as
// done by `by` (G5a). The summaries are fixed text: a key value never reaches the log.

fn note_by<T, E: std::fmt::Display>(
    ctx: &Context,
    by: Actor,
    (command, target, summary): (&str, &str, &str),
    result: &Result<T, E>,
) {
    let mut action = Action::now(by, command, target, summary);
    if let Err(e) = result {
        (action.ok, action.summary) = (false, e.to_string());
    }
    actions::note(ctx, &action);
}

pub fn add_model_as(
    ctx: &Context,
    by: Actor,
    models: &Models,
    def: ModelDef,
) -> Result<ModelChange, ModelsError> {
    let target = format!("model/{}", def.id);
    let result = add_model(models, def);
    note_by(ctx, by, ("add_model", &target, "thêm model"), &result);
    result
}

pub fn update_model_as(
    ctx: &Context,
    by: Actor,
    models: &Models,
    def: ModelDef,
) -> Result<ModelChange, ModelsError> {
    let target = format!("model/{}", def.id);
    let result = update_model(models, def);
    note_by(ctx, by, ("update_model", &target, "sửa model"), &result);
    result
}

pub fn remove_model_as(
    ctx: &Context,
    by: Actor,
    models: &Models,
    id: &str,
    workflows: &[&Path],
) -> Result<Removed, ModelsError> {
    let result = remove_model(models, id, workflows);
    note_by(
        ctx,
        by,
        ("remove_model", &format!("model/{id}"), "xóa model"),
        &result,
    );
    result
}

pub fn remove_model_and_key_as(
    ctx: &Context,
    by: Actor,
    models: &Models,
    store: &dyn SecretStore,
    id: &str,
    workflows: &[&Path],
) -> Result<RemovedWithKey, ModelsError> {
    let result = remove_model_and_key(models, store, id, workflows);
    let summary = "xóa model và khóa đã lưu";
    note_by(
        ctx,
        by,
        ("remove_model", &format!("model/{id}"), summary),
        &result,
    );
    result
}

pub fn undo_model_as(
    ctx: &Context,
    by: Actor,
    models: &Models,
    change: &ModelChange,
) -> Result<ModelChange, ModelsError> {
    let result = undo_model(models, change);
    let summary = "hoàn tác việc sửa danh sách model";
    note_by(ctx, by, ("undo_model", "models", summary), &result);
    result
}

pub fn set_key_as(
    ctx: &Context,
    by: Actor,
    store: &dyn SecretStore,
    id: &str,
    key: &str,
) -> Result<(), KeyError> {
    let result = set_key(store, id, key);
    let target = format!("key/{id}");
    note_by(ctx, by, ("set_key", &target, "lưu khóa"), &result);
    result
}

pub fn delete_key_as(
    ctx: &Context,
    by: Actor,
    store: &dyn SecretStore,
    id: &str,
) -> Result<bool, SecretError> {
    let result = delete_key(store, id);
    let target = format!("key/{id}");
    note_by(ctx, by, ("delete_key", &target, "xóa khóa đã lưu"), &result);
    result
}

/// Logs only when a key was shown: asking for a model with no saved key shows nothing.
pub fn reveal_key_as(
    ctx: &Context,
    by: Actor,
    store: &dyn SecretStore,
    id: &str,
) -> Result<Option<Secret>, SecretError> {
    let result = reveal_key(store, id);
    if !matches!(result, Ok(None)) {
        let target = format!("key/{id}");
        note_by(
            ctx,
            by,
            ("reveal_key", &target, "khóa đã được hiện"),
            &result,
        );
    }
    result
}

pub fn set_retention_as(
    ctx: &Context,
    by: Actor,
    store: &SettingsStore,
    days: Option<u32>,
) -> std::io::Result<()> {
    let result = retention::set_retention(store, days);
    let summary = days.map_or("giữ job mãi mãi".to_owned(), |d| {
        format!("giữ job {d} ngày")
    });
    note_by(ctx, by, ("set_retention", "settings", &summary), &result);
    result
}

/// [`retention::execute`], logged as one line: the failed jobs make it not `ok`.
pub fn purge_as(
    ctx: &Context,
    by: Actor,
    data_dir: &Path,
    plan: &Plan,
    remover: &dyn Remover,
) -> Done {
    let done = retention::execute(data_dir, plan, remover);
    let summary = format!(
        "dọn {} job vào Thùng rác, bỏ qua {}, lỗi {}",
        done.removed.len(),
        done.skipped.len(),
        done.failed.len()
    );
    let ok = if done.failed.is_empty() {
        Ok(())
    } else {
        Err(format!("{} job không dọn được", done.failed.len()))
    };
    note_by(ctx, by, ("purge", "data/jobs", &summary), &ok);
    done
}

/// Installs the plugin folder or `.zip` at `src` (G5b); logged as `install_plugin`.
pub fn install_plugin_as(
    ctx: &Context,
    by: Actor,
    manager: &PluginManager,
    src: &Path,
) -> Result<String, InstallError> {
    let zip = src
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    let result = if zip {
        manager.install_zip(src)
    } else {
        manager.install_dir(src)
    };
    let target = result
        .as_ref()
        .map_or_else(|_| "plugin".to_owned(), |id| format!("plugin/{id}"));
    note_by(ctx, by, ("install_plugin", &target, "cài plugin"), &result);
    result
}

fn replace_target(src: &Path) -> String {
    crate::plugins::target_id(src).map_or_else(|| "plugin".to_owned(), |id| format!("plugin/{id}"))
}

/// Records a failed `replace_plugin` preview attempt so `actions user` follows spec item 37.
pub fn record_replace_error(ctx: &Context, by: Actor, src: &Path, err: &InstallError) {
    let target = replace_target(src);
    let res: Result<(), &InstallError> = Err(err);
    note_by(ctx, by, ("replace_plugin", &target, "cài đè plugin"), &res);
}

/// Copies each saved plain value that the new version declares as a secret into the key store, before
/// the replace drops it from the file (G30).
fn keep_as_secret(
    ctx: &Context,
    manager: &PluginManager,
    src: &Path,
    zip: bool,
) -> Result<(), InstallError> {
    let Some(store) = crate::secrets::store(ctx) else {
        return Ok(());
    };
    // What is wrong with the source is told by the replace itself.
    let Ok(next) = (if zip {
        manager.preview_replace_zip(src)
    } else {
        manager.preview_replace_dir(src)
    }) else {
        return Ok(());
    };
    let dir = manager.plugin_dir(&next.info.id);
    for d in &next.info.settings {
        if d.kind != crate::plugin::SettingKind::Secret {
            continue;
        }
        let old = crate::plugin_settings::load_plain(&dir, &d.key);
        if let Some(old) = old
            .as_ref()
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
        {
            let name = crate::plugin_settings::secret_name(&next.info.id, &d.key);
            store
                .set(&name, old)
                .map_err(|e| InstallError::Io(std::io::Error::other(e)))?;
        }
    }
    Ok(())
}

/// Replaces (or installs if absent) the plugin at `src` (G9); logged as `replace_plugin`.
pub fn replace_plugin_as(
    ctx: &Context,
    by: Actor,
    manager: &PluginManager,
    remover: &dyn Remover,
    keys: &dyn Keys,
    src: &Path,
) -> Result<ReplaceReport, InstallError> {
    let zip = src
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    if let Err(e) = keep_as_secret(ctx, manager, src, zip) {
        let result = Err(e);
        note_by(
            ctx,
            by,
            ("replace_plugin", &replace_target(src), "cài đè plugin"),
            &result,
        );
        return result;
    }
    let result = if zip {
        manager.replace_zip(src, remover, keys)
    } else {
        manager.replace_dir(src, remover, keys)
    };
    let target = result
        .as_ref()
        .map_or_else(|_| replace_target(src), |r| format!("plugin/{}", r.info.id));
    note_by(
        ctx,
        by,
        ("replace_plugin", &target, "cài đè plugin"),
        &result,
    );
    result
}

/// Removes plugin `id` into `remover` and deletes its keys; logged as `remove_plugin`.
pub fn remove_plugin_as(
    ctx: &Context,
    by: Actor,
    manager: &PluginManager,
    remover: &dyn Remover,
    keys: &dyn Keys,
    id: &str,
) -> Result<Usage, InstallError> {
    let result = manager.remove(id, remover, keys);
    let summary = "gỡ plugin, cài đặt và khóa của nó";
    note_by(
        ctx,
        by,
        ("remove_plugin", &format!("plugin/{id}"), summary),
        &result,
    );
    result
}

/// Switches plugin `id` on or off; logged as `set_plugin_enabled`.
pub fn set_plugin_enabled_as(
    ctx: &Context,
    by: Actor,
    manager: &PluginManager,
    id: &str,
    on: bool,
) -> io::Result<()> {
    let result = manager.set_enabled(id, on);
    let summary = if on { "bật plugin" } else { "tắt plugin" };
    note_by(
        ctx,
        by,
        ("set_plugin_enabled", &format!("plugin/{id}"), summary),
        &result,
    );
    result
}

/// Saves one setting of plugin `id`, checked against its declaration; logged as
/// `set_plugin_setting`. The summary never holds the value: it may be a secret.
pub fn set_plugin_setting_as(
    ctx: &Context,
    by: Actor,
    manager: &PluginManager,
    store: Option<&dyn SecretStore>,
    id: &str,
    key: &str,
    value: &Value,
) -> Result<(), String> {
    let result = match manager.info(id) {
        Some(info) => crate::plugin_settings::save_value(
            &manager.plugin_dir(id),
            &info.settings,
            key,
            value,
            store,
        ),
        None => Err(format!("không có plugin `{id}`")),
    };
    let target = format!("plugin/{id}/{key}");
    note_by(
        ctx,
        by,
        ("set_plugin_setting", &target, "đặt cài đặt của plugin"),
        &result,
    );
    result
}

/// The kept conversations of the workflow in `wf_dir` (G12 item 46, 48): what the Inspector and
/// `ahw conversations <workflow> list` show. These two functions are the common layer for
/// seeing and deleting them, like `add_model` for models.
pub fn list_conversations(wf_dir: &Path, now_ms: u64) -> Vec<crate::ai::keep::Info> {
    crate::ai::keep::list(wf_dir, now_ms)
}

/// Deletes the conversation of (`module`, `key`), or every one of the module when `key` is
/// `None`; a warm-keeping stops with `deleted`. How many files went.
pub fn delete_conversation(
    wf_dir: &Path,
    module: &str,
    key: Option<&str>,
    now_ms: u64,
) -> std::io::Result<usize> {
    match key {
        Some(k) => crate::ai::keep::delete(wf_dir, module, k, now_ms).map(usize::from),
        None => crate::ai::keep::delete_all(wf_dir, module, now_ms),
    }
}

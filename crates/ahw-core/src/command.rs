//! The commands the app edits a workflow with. Each runs the same steps:
//! check, write `workflow.json` atomically, bump `revision`, announce
//! `WorkflowChanged`, hand back the `Change`.

use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::change::{Change, ChangeError, Edit};
use crate::context::Context;
use crate::events::{Event, EventKind};
use crate::model::{Block, ModelError, Port, Position, Wire, Workflow};
use crate::registry::{self, BlockType, ConfigField, FieldError, FieldKind};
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
    #[error(transparent)]
    Change(#[from] ChangeError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Config(#[from] FieldError),
    #[error("cannot write workflow.json: {0}")]
    Io(#[from] io::Error),
}

/// An open workflow that commands edit.
pub struct Editor {
    dir: PathBuf,
    ctx: Context,
    types: PortTypes,
    wf: Workflow,
}

impl Editor {
    pub fn open(dir: &Path, ctx: Context, types: PortTypes) -> Result<Self, ModelError> {
        Ok(Self {
            wf: Workflow::load(dir)?,
            dir: dir.to_path_buf(),
            ctx,
            types,
        })
    }

    /// Reading never needs the engine lock.
    pub fn workflow(&self) -> &Workflow {
        &self.wf
    }

    /// Runs `cmd`. On any error nothing changed: not the file, not the
    /// revision, and no event was sent.
    pub fn apply(&mut self, cmd: Command) -> Result<Change, CommandError> {
        // Held until the write is done, so an engine cannot start mid-edit.
        let _lock = EngineLock::acquire(&self.dir).map_err(|e| match e {
            StoreError::Locked(_) => CommandError::LockedElsewhere,
            StoreError::Io(e) => CommandError::Io(e),
        })?;
        let edit = self.edit_for(cmd)?;
        let mut next = self.wf.clone();
        next.revision += 1;
        let change = Change::apply(&mut next, edit)?;
        if matches!(change.forward, Edit::Connect { .. }) {
            next.check_wires(&self.types)?;
        }
        let json = serde_json::to_vec_pretty(&next).map_err(io::Error::from)?;
        write_atomic(&self.dir.join("workflow.json"), &json)?;
        self.wf = next;
        let kind = EventKind::WorkflowChanged {
            revision: change.revision,
        };
        self.ctx.emit(&Event::now("", "", kind));
        Ok(change)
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
                registry::validate_config(&fields(&ty), map)?;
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

// shortcut: the kind is read off the default value (number, bool, text; the
// `expr` key is an expression), and a type with no default is not checked,
// until `BlockType::fields()` (#55) describes every key.
fn fields(ty: &BlockType) -> Vec<ConfigField> {
    (ty.config.iter())
        .filter_map(|(key, default)| {
            let kind = match (key.as_str(), default) {
                ("expr", _) => FieldKind::Expr,
                (_, Value::Number(_)) => FieldKind::Number,
                (_, Value::Bool(_)) => FieldKind::Bool,
                (_, Value::String(_)) => FieldKind::Text,
                _ => return None,
            };
            Some(ConfigField {
                key: key.clone(),
                label: key.clone(),
                help: String::new(),
                kind,
                default: default.clone(),
                required: false,
            })
        })
        .collect()
}

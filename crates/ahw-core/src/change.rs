//! Edits to a `Workflow` and their exact inverses, for undo and redo.
//!
//! An `Edit` only changes the blocks, wires and info it names; checking
//! types, cycles and bumping `revision` is the caller's job.

use serde_json::Value;

use crate::model::{Block, Position, Wire, Workflow};

#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// Puts `block` at `index` and each wire at its index (ascending), so
    /// it can restore a removed block exactly where it was.
    AddBlock {
        index: usize,
        block: Block,
        wires: Vec<(usize, Wire)>,
    },
    /// Removes the block and every wire into or out of it.
    RemoveBlock {
        id: String,
    },
    MoveBlock {
        id: String,
        position: Position,
    },
    RenameBlock {
        id: String,
        title: String,
    },
    SetBlockConfig {
        id: String,
        config: Value,
    },
    Connect {
        index: usize,
        wire: Wire,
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

/// One applied edit: `inverse` undoes `forward`; `revision` is the
/// workflow revision the caller recorded for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub forward: Edit,
    pub inverse: Edit,
    pub revision: u64,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum ChangeError {
    #[error("block `{0}` does not exist")]
    UnknownBlock(String),
    #[error("block `{0}` already exists")]
    DuplicateBlock(String),
    #[error("wire `{0}` does not exist")]
    UnknownWire(String),
    #[error("wire `{0}` already exists")]
    DuplicateWire(String),
    #[error("index {0} is out of range")]
    BadIndex(usize),
}

impl Change {
    /// Applies `forward` to `wf`. On error `wf` is left unchanged.
    pub fn apply(wf: &mut Workflow, forward: Edit) -> Result<Change, ChangeError> {
        let inverse = forward.apply(wf)?;
        Ok(Change {
            forward,
            inverse,
            revision: wf.revision,
        })
    }
}

impl Edit {
    /// Applies the edit and returns the edit that undoes it. Every check
    /// runs before anything is changed, so an error leaves `wf` as it was.
    pub fn apply(&self, wf: &mut Workflow) -> Result<Edit, ChangeError> {
        match self {
            Edit::AddBlock {
                index,
                block,
                wires,
            } => {
                if wf.blocks.iter().any(|b| b.id == block.id) {
                    return Err(ChangeError::DuplicateBlock(block.id.clone()));
                }
                if *index > wf.blocks.len() {
                    return Err(ChangeError::BadIndex(*index));
                }
                for (k, (i, w)) in wires.iter().enumerate() {
                    for end in [&w.from, &w.to] {
                        let b = block_of(end);
                        if b != block.id && !wf.blocks.iter().any(|x| x.id == b) {
                            return Err(ChangeError::UnknownBlock(b.to_string()));
                        }
                    }
                    if wf.wires.iter().any(|x| x.from == w.from && x.to == w.to) {
                        return Err(ChangeError::DuplicateWire(w.name()));
                    }
                    // Ascending indices: each is valid once the earlier k are in.
                    if *i > wf.wires.len() + k {
                        return Err(ChangeError::BadIndex(*i));
                    }
                }
                wf.blocks.insert(*index, block.clone());
                for (i, w) in wires {
                    wf.wires.insert(*i, w.clone());
                }
                Ok(Edit::RemoveBlock {
                    id: block.id.clone(),
                })
            }
            Edit::RemoveBlock { id } => {
                let index = block_index(wf, id)?;
                let block = wf.blocks.remove(index);
                let mut wires = Vec::new();
                let mut i = 0;
                wf.wires.retain(|w| {
                    let touches = block_of(&w.from) == id || block_of(&w.to) == id;
                    if touches {
                        wires.push((i, w.clone()));
                    }
                    i += 1;
                    !touches
                });
                Ok(Edit::AddBlock {
                    index,
                    block,
                    wires,
                })
            }
            Edit::MoveBlock { id, position } => {
                let b = block_mut(wf, id)?;
                let old = std::mem::replace(&mut b.position, *position);
                Ok(Edit::MoveBlock {
                    id: id.clone(),
                    position: old,
                })
            }
            Edit::RenameBlock { id, title } => {
                let b = block_mut(wf, id)?;
                let old = std::mem::replace(&mut b.title, title.clone());
                Ok(Edit::RenameBlock {
                    id: id.clone(),
                    title: old,
                })
            }
            Edit::SetBlockConfig { id, config } => {
                let b = block_mut(wf, id)?;
                let old = std::mem::replace(&mut b.config, config.clone());
                Ok(Edit::SetBlockConfig {
                    id: id.clone(),
                    config: old,
                })
            }
            Edit::Connect { index, wire } => {
                for end in [&wire.from, &wire.to] {
                    block_index(wf, block_of(end))?;
                }
                if wf
                    .wires
                    .iter()
                    .any(|w| w.from == wire.from && w.to == wire.to)
                {
                    return Err(ChangeError::DuplicateWire(wire.name()));
                }
                if *index > wf.wires.len() {
                    return Err(ChangeError::BadIndex(*index));
                }
                wf.wires.insert(*index, wire.clone());
                Ok(Edit::Disconnect {
                    from: wire.from.clone(),
                    to: wire.to.clone(),
                })
            }
            Edit::Disconnect { from, to } => {
                let index = wire_index(wf, from, to)?;
                let wire = wf.wires.remove(index);
                Ok(Edit::Connect { index, wire })
            }
            Edit::SetWireColor { from, to, color } => {
                let index = wire_index(wf, from, to)?;
                let old = std::mem::replace(&mut wf.wires[index].color, color.clone());
                Ok(Edit::SetWireColor {
                    from: from.clone(),
                    to: to.clone(),
                    color: old,
                })
            }
            Edit::SetWorkflowInfo { name, description } => Ok(Edit::SetWorkflowInfo {
                name: std::mem::replace(&mut wf.name, name.clone()),
                description: std::mem::replace(&mut wf.description, description.clone()),
            }),
        }
    }
}

/// The block part of a `<block>.<port>` endpoint.
fn block_of(endpoint: &str) -> &str {
    endpoint.split_once('.').map_or(endpoint, |(b, _)| b)
}

fn block_index(wf: &Workflow, id: &str) -> Result<usize, ChangeError> {
    wf.blocks
        .iter()
        .position(|b| b.id == id)
        .ok_or_else(|| ChangeError::UnknownBlock(id.to_string()))
}

fn block_mut<'a>(wf: &'a mut Workflow, id: &str) -> Result<&'a mut Block, ChangeError> {
    let i = block_index(wf, id)?;
    Ok(&mut wf.blocks[i])
}

fn wire_index(wf: &Workflow, from: &str, to: &str) -> Result<usize, ChangeError> {
    wf.wires
        .iter()
        .position(|w| w.from == from && w.to == to)
        .ok_or_else(|| ChangeError::UnknownWire(format!("{from} -> {to}")))
}

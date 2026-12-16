//! `workflow.json`: blocks with typed ports, wires between them, and the
//! checks a workflow must pass before it can run.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::WORKFLOW_SCHEMA_VERSION;
use crate::types::PortTypes;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Workflow {
    pub schema_version: u32,
    /// Display name; empty means "use the folder name".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Bumped by every edit; 0 for a workflow never edited by the app.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub revision: u64,
    pub blocks: Vec<Block>,
    #[serde(default)]
    pub wires: Vec<Wire>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: String,
    pub kind: String,
    /// Display title; empty means "use the block type's label".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default)]
    pub position: Position,
    #[serde(default)]
    pub inputs: Vec<Port>,
    #[serde(default)]
    pub outputs: Vec<Port>,
    #[serde(default)]
    pub config: serde_json::Value,
}

impl Block {
    /// A `merge` in gather mode: it joins the child jobs of a `split`.
    pub fn is_gather_merge(&self) -> bool {
        self.kind == "merge" && self.config.get("mode").and_then(|m| m.as_str()) == Some("gather")
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Port {
    pub name: String,
    #[serde(rename = "type")]
    pub port_type: String,
}

/// Endpoints are written `<block>.<port>`; the wire's name is `from -> to`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wire {
    pub from: String,
    pub to: String,
    /// Display colour; empty means "default".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl Wire {
    pub fn name(&self) -> String {
        format!("{} -> {}", self.from, self.to)
    }
}

/// [`Workflow::between_split_and_gather`] as a function (G11 item 43).
pub fn between_split_and_gather(wf: &Workflow, block_id: &str) -> Option<(String, String)> {
    wf.between_split_and_gather(block_id)
}

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("cannot read {0}: {1}")]
    Io(String, std::io::Error),
    #[error("invalid workflow.json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("schema_version {found} is newer than this engine supports ({supported})")]
    NewerSchema { found: u32, supported: u32 },
    #[error("duplicate block id `{0}`")]
    DuplicateBlock(String),
    #[error("wire `{wire}`: endpoint `{endpoint}` must be `<block>.<port>`")]
    BadEndpoint { wire: String, endpoint: String },
    #[error("wire `{wire}`: block `{block}` does not exist")]
    UnknownBlock { wire: String, block: String },
    #[error("wire `{wire}`: block `{block}` has no {side} port `{port}`")]
    UnknownPort {
        wire: String,
        block: String,
        side: &'static str,
        port: String,
    },
    #[error("wire `{wire}`: cannot connect type `{from}` to `{to}`")]
    TypeMismatch {
        wire: String,
        from: String,
        to: String,
    },
    #[error("block `{block}`: invalid expression: {message}")]
    BadExpr { block: String, message: String },
    #[error("workflow has a cycle through blocks {}", .0.iter().map(|b| format!("`{b}`")).collect::<Vec<_>>().join(", "))]
    Cycle(Vec<String>),
}

impl Workflow {
    /// Parses a workflow, refusing a newer `schema_version` before reading
    /// anything else, since a newer format may not parse here at all.
    pub fn from_json(s: &str) -> Result<Self, ModelError> {
        #[derive(Deserialize)]
        struct Version {
            schema_version: u32,
        }
        let found = serde_json::from_str::<Version>(s)?.schema_version;
        if found > WORKFLOW_SCHEMA_VERSION {
            return Err(ModelError::NewerSchema {
                found,
                supported: WORKFLOW_SCHEMA_VERSION,
            });
        }
        Ok(serde_json::from_str(s)?)
    }

    /// Reads `workflow.json` from a workflow folder or from the file itself.
    pub fn load(path: &Path) -> Result<Self, ModelError> {
        let file = if path.is_dir() {
            path.join("workflow.json")
        } else {
            path.to_path_buf()
        };
        let s = std::fs::read_to_string(&file)
            .map_err(|e| ModelError::Io(file.display().to_string(), e))?;
        Self::from_json(&s)
    }

    /// Checks block ids, `if` expressions, wire endpoints, wire types and
    /// that the graph is a DAG.
    pub fn validate(&self, types: &PortTypes) -> Result<(), ModelError> {
        let mut ids = std::collections::HashSet::new();
        for b in &self.blocks {
            if !ids.insert(b.id.as_str()) {
                return Err(ModelError::DuplicateBlock(b.id.clone()));
            }
            // `"expr": null` or `""` is the placeholder of a block not
            // configured yet: it opens, and the engine names the key when a
            // job reaches it. A missing `expr` key is still refused (T11).
            let expr = b.config.get("expr");
            let placeholder = expr.is_some_and(|e| e.is_null() || e.as_str() == Some(""));
            if b.kind == "if" && !placeholder {
                let expr = expr.unwrap_or(&serde_json::Value::Null);
                crate::registry::compile_expr(expr).map_err(|message| ModelError::BadExpr {
                    block: b.id.clone(),
                    message,
                })?;
            }
        }
        self.check_wires(types)
    }

    /// The wire part of [`Self::validate`]: endpoints, wire types, no cycle.
    /// Block ids must be unique.
    pub fn check_wires(&self, types: &PortTypes) -> Result<(), ModelError> {
        let by_id: HashMap<&str, usize> = (self.blocks.iter().enumerate())
            .map(|(i, b)| (b.id.as_str(), i))
            .collect();
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); self.blocks.len()];
        for w in &self.wires {
            let (fb, from) = self.endpoint(w, &w.from, &by_id, false)?;
            let (tb, to) = self.endpoint(w, &w.to, &by_id, true)?;
            if !types.can_connect(&from.port_type, &to.port_type) {
                return Err(ModelError::TypeMismatch {
                    wire: w.name(),
                    from: from.port_type.clone(),
                    to: to.port_type.clone(),
                });
            }
            next[fb].push(tb);
        }

        match find_cycle(&next) {
            Some(c) => Err(ModelError::Cycle(
                c.into_iter().map(|i| self.blocks[i].id.clone()).collect(),
            )),
            None => Ok(()),
        }
    }

    /// The gather merge that joins the children of `split`: the nearest one
    /// along the wires, skipping the ones that belong to a `split` in between.
    pub fn gather_for(&self, split: &str) -> Option<&Block> {
        let mut todo = std::collections::VecDeque::from([(split, 0usize)]);
        let mut seen = std::collections::HashSet::new();
        while let Some((id, depth)) = todo.pop_front() {
            let prefix = format!("{id}.");
            for w in self.wires.iter().filter(|w| w.from.starts_with(&prefix)) {
                let to = w.to.split_once('.').map_or(w.to.as_str(), |(b, _)| b);
                let Some(b) = self.blocks.iter().find(|b| b.id == to) else {
                    continue;
                };
                let depth = if b.is_gather_merge() {
                    if depth == 0 {
                        return Some(b);
                    }
                    depth - 1
                } else if b.kind == "split" {
                    depth + 1
                } else {
                    depth
                };
                if seen.insert((to, depth)) {
                    todo.push_back((to, depth));
                }
            }
        }
        None
    }

    /// Why a job cannot be made at `block` from outside (G11 item 43): the module is a gather
    /// merge, or lies between a `split` and the gather of it, so the job would wait for its
    /// brothers for ever. The split and the gather (the split empty when there is none).
    pub fn between_split_and_gather(&self, block: &str) -> Option<(String, String)> {
        let target = self.blocks.iter().find(|b| b.id == block)?;
        let mut splits = self.blocks.iter().filter(|b| b.kind == "split");
        if target.is_gather_merge() {
            let of = splits.find(|s| self.gather_for(&s.id).is_some_and(|g| g.id == block));
            return Some((of.map_or(String::new(), |s| s.id.clone()), block.to_owned()));
        }
        splits.find_map(|s| {
            let gather = self.gather_for(&s.id)?;
            (self.reaches(&s.id, block) && self.reaches(block, &gather.id))
                .then(|| (s.id.clone(), gather.id.clone()))
        })
    }

    /// Whether the wires lead from block `from` on to block `to`.
    fn reaches(&self, from: &str, to: &str) -> bool {
        let mut todo = vec![from];
        let mut seen = std::collections::HashSet::new();
        while let Some(id) = todo.pop() {
            let prefix = format!("{id}.");
            for w in self.wires.iter().filter(|w| w.from.starts_with(&prefix)) {
                let next = w.to.split_once('.').map_or(w.to.as_str(), |(b, _)| b);
                if next == to {
                    return true;
                }
                if seen.insert(next) {
                    todo.push(next);
                }
            }
        }
        false
    }

    /// Things worth telling the user that do not stop the workflow running.
    pub fn warnings(&self) -> Vec<String> {
        self.blocks
            .iter()
            .filter(|b| b.kind == "split" && self.gather_for(&b.id).is_none())
            .map(|b| {
                format!(
                    "block `{}`: split has no merge in gather mode after it, so its child jobs are not joined",
                    b.id
                )
            })
            .collect()
    }

    fn endpoint(
        &self,
        w: &Wire,
        end: &str,
        by_id: &HashMap<&str, usize>,
        input: bool,
    ) -> Result<(usize, &Port), ModelError> {
        let Some((block, port)) = end.split_once('.') else {
            return Err(ModelError::BadEndpoint {
                wire: w.name(),
                endpoint: end.to_string(),
            });
        };
        let &i = by_id.get(block).ok_or_else(|| ModelError::UnknownBlock {
            wire: w.name(),
            block: block.to_string(),
        })?;
        let b = &self.blocks[i];
        let ports = if input { &b.inputs } else { &b.outputs };
        let p = ports
            .iter()
            .find(|p| p.name == port)
            .ok_or_else(|| ModelError::UnknownPort {
                wire: w.name(),
                block: block.to_string(),
                side: if input { "input" } else { "output" },
                port: port.to_string(),
            })?;
        Ok((i, p))
    }
}

/// Returns the blocks of one cycle, in wire order, if the graph has any.
fn find_cycle(next: &[Vec<usize>]) -> Option<Vec<usize>> {
    // 0 = unvisited, 1 = on the current path, 2 = done.
    fn dfs(
        n: usize,
        next: &[Vec<usize>],
        state: &mut [u8],
        path: &mut Vec<usize>,
    ) -> Option<Vec<usize>> {
        state[n] = 1;
        path.push(n);
        for &m in &next[n] {
            match state[m] {
                1 => {
                    let start = path.iter().position(|&p| p == m).unwrap_or(0);
                    return Some(path[start..].to_vec());
                }
                0 => {
                    if let Some(c) = dfs(m, next, state, path) {
                        return Some(c);
                    }
                }
                _ => {}
            }
        }
        path.pop();
        state[n] = 2;
        None
    }
    let mut state = vec![0u8; next.len()];
    (0..next.len()).find_map(|n| {
        if state[n] == 0 {
            dfs(n, next, &mut state, &mut Vec::new())
        } else {
            None
        }
    })
}

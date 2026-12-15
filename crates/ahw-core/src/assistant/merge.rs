//! The three-way merge of a chat's draft into the live workflow (G5d2 plan.md J1, J3 to J7).
//! A pure function of `base` (what the draft started from), `live` (what is on screen now) and
//! `draft`: each is flattened to keys (a block, its position, title, one config key, a wire, its
//! colour, the name, the description) and every key is merged on its own. The result is checked
//! before anything is written, so a merge is all or nothing: it returns the `Edit`s that take
//! `live` to the result, or why it is blocked.
// shortcut: a block id inside a `config` value (an expression naming another block) is not
// renamed when a clashing block id is; only wire ends are. Port changes of an existing block
// are not merged (no `Edit` changes ports).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

use crate::change::Edit;
use crate::guard;
use crate::model::{Block, ModelError, Wire, Workflow};
use crate::types::PortTypes;

/// One thing a merge compares.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Block(String),
    Pos(String),
    Title(String),
    /// One top-level key of a block's `config`; `*` for a `config` that is not an object.
    Cfg(String, String),
    Wire(String, String),
    WireColor(String, String),
    Name,
    Description,
}

impl Key {
    /// The key in words, for a note to the user.
    pub fn describe(&self) -> String {
        match self {
            Self::Block(b) => format!("khối `{b}`"),
            Self::Pos(b) => format!("khối `{b}`, vị trí"),
            Self::Title(b) => format!("khối `{b}`, tiêu đề"),
            Self::Cfg(b, k) => format!("khối `{b}`, khóa `{k}`"),
            Self::Wire(f, t) => format!("dây `{f}` - `{t}`"),
            Self::WireColor(f, t) => format!("dây `{f}` - `{t}`, màu"),
            Self::Name => "tên workflow".to_owned(),
            Self::Description => "mô tả workflow".to_owned(),
        }
    }
}

/// Who made the last change to a key of the live workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Writer {
    User,
    Chat(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Winner {
    Draft,
    Live,
}

/// A key both sides changed, to different values, and how it was settled.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    pub key: Key,
    /// The live value (`None`: absent) and the draft value.
    pub live: Option<Value>,
    pub draft: Option<Value>,
    pub winner: Winner,
    /// Who changed the live side last.
    pub live_writer: Writer,
}

impl Conflict {
    pub fn loser(&self) -> Winner {
        match self.winner {
            Winner::Draft => Winner::Live,
            Winner::Live => Winner::Draft,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Merged {
    /// The workflow after the merge; its `revision` is the live one (the commit bumps it).
    pub result: Workflow,
    /// Apply in this order to `live`; each applies without an error on the way.
    pub edits: Vec<Edit>,
    pub conflicts: Vec<Conflict>,
    /// Blocks of the draft whose id was taken: `(old, new)`.
    pub renamed: Vec<(String, String)>,
    /// What the draft changed against its base: a block added or removed, and for a block that
    /// stays a position, a title or a config key; a wire added or removed, or recoloured; the
    /// name or the description.
    pub n_changes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockedBy {
    /// (a) an unfinished job still needs a block or wire the draft removes.
    Jobs,
    /// (b) the live workflow removed a block the draft changed or wired to.
    Removed,
    /// (c) the merged workflow is not valid, or the live workflow cannot be opened.
    Invalid,
    /// (d) another process runs the workflow and holds its lock.
    Locked,
}

/// Why nothing was merged; the text is what a model reads as the tool result.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{reason}")]
pub struct Blocked {
    pub by: BlockedBy,
    pub reason: String,
}

fn blocked(by: BlockedBy, reason: String) -> Blocked {
    Blocked { by, reason }
}

type Flat = BTreeMap<Key, Value>;

fn flatten(wf: &Workflow) -> Flat {
    let mut out = Flat::new();
    for b in &wf.blocks {
        let id = b.id.clone();
        let shape = json!({ "kind": b.kind, "inputs": b.inputs, "outputs": b.outputs });
        out.insert(Key::Block(id.clone()), shape);
        out.insert(Key::Pos(id.clone()), json!([b.position.x, b.position.y]));
        out.insert(Key::Title(id.clone()), json!(b.title));
        match &b.config {
            Value::Object(map) => {
                for (k, v) in map {
                    out.insert(Key::Cfg(id.clone(), k.clone()), v.clone());
                }
            }
            other => {
                out.insert(Key::Cfg(id.clone(), "*".into()), other.clone());
            }
        }
    }
    for w in &wf.wires {
        out.insert(Key::Wire(w.from.clone(), w.to.clone()), json!(true));
        out.insert(Key::WireColor(w.from.clone(), w.to.clone()), json!(w.color));
    }
    out.insert(Key::Name, json!(wf.name));
    out.insert(Key::Description, json!(wf.description));
    out
}

fn block_of(endpoint: &str) -> &str {
    endpoint.split_once('.').map_or(endpoint, |(b, _)| b)
}

/// The keys of block `id` other than its presence.
fn parts(flat: &Flat, id: &str) -> BTreeSet<Key> {
    flat.keys()
        .filter(|k| match k {
            Key::Pos(b) | Key::Title(b) | Key::Cfg(b, _) => b == id,
            _ => false,
        })
        .cloned()
        .collect()
}

/// The keys of block `id` that `a` and `b` disagree on.
fn differ(a: &Flat, b: &Flat, id: &str) -> Vec<Key> {
    let keys: BTreeSet<Key> = parts(a, id).union(&parts(b, id)).cloned().collect();
    keys.into_iter().filter(|k| a.get(k) != b.get(k)).collect()
}

/// The id a clashing block takes: the digits at its end counted up until nothing has it.
fn fresh_id(old: &str, taken: &BTreeSet<String>, dir: Option<&Path>) -> String {
    let stem = old.trim_end_matches(|c: char| c.is_ascii_digit());
    let start: u64 = old[stem.len()..].parse().unwrap_or(1);
    (start + 1..)
        .map(|n| format!("{stem}{n}"))
        .find(|id| {
            !taken.contains(id) && !dir.is_some_and(|d| d.join("workspaces").join(id).exists())
        })
        .expect("an unbounded range has a free id")
}

/// Renames the draft's newly added blocks whose id a different block has in `live` (J6).
fn rename_clashes(
    base: &Workflow,
    live: &Workflow,
    draft: &Workflow,
    dir: Option<&Path>,
) -> (Workflow, Vec<(String, String)>) {
    let mut draft = draft.clone();
    let mut renamed = Vec::new();
    let mut taken: BTreeSet<String> = [base, live, &draft]
        .iter()
        .flat_map(|w| w.blocks.iter().map(|b| b.id.clone()))
        .collect();
    for old in draft
        .blocks
        .iter()
        .map(|b| b.id.clone())
        .collect::<Vec<_>>()
    {
        let theirs = live.blocks.iter().find(|b| b.id == old);
        let mine = draft.blocks.iter().find(|b| b.id == old);
        if base.blocks.iter().any(|b| b.id == old) || theirs.is_none() || theirs == mine {
            continue;
        }
        let new = fresh_id(&old, &taken, dir);
        taken.insert(new.clone());
        if let Some(b) = draft.blocks.iter_mut().find(|b| b.id == old) {
            b.id = new.clone();
        }
        let fix = |end: &mut String| {
            if block_of(end) == old {
                *end = format!("{new}{}", &end[old.len()..]);
            }
        };
        for w in &mut draft.wires {
            fix(&mut w.from);
            fix(&mut w.to);
        }
        renamed.push((old, new));
    }
    (draft, renamed)
}

/// The Vietnamese text of why a merged workflow is not valid.
fn invalid(e: &ModelError) -> String {
    match e {
        ModelError::DuplicateBlock(b) => format!("hai khối cùng mã `{b}`"),
        ModelError::UnknownBlock { wire, block } => {
            format!("dây `{wire}` nối tới khối `{block}` không có")
        }
        ModelError::UnknownPort {
            wire,
            block,
            side,
            port,
        } => {
            format!("dây `{wire}`: khối `{block}` không có cổng {side} `{port}`")
        }
        ModelError::BadEndpoint { wire, endpoint } => {
            format!("dây `{wire}`: đầu dây `{endpoint}` phải có dạng khối.cổng")
        }
        ModelError::TypeMismatch { wire, from, to } => {
            format!("dây `{wire}` nối cổng kiểu `{from}` vào cổng kiểu `{to}`, không khớp")
        }
        ModelError::BadExpr { block, message } => {
            format!("khối `{block}` có biểu thức sai: {message}")
        }
        ModelError::Cycle(blocks) => {
            format!("luồng bị vòng lặp qua các khối {}", blocks.join(", "))
        }
        other => other.to_string(),
    }
}

struct Settle<'a> {
    writers: &'a dyn Fn(&Key) -> Writer,
    conflicts: Vec<Conflict>,
}

impl Settle<'_> {
    /// The merged value of a key from its three values; records a conflict when both sides
    /// changed it differently (J5): the user's value stays, another chat's loses to the draft.
    fn value(
        &mut self,
        key: &Key,
        b: Option<&Value>,
        l: Option<&Value>,
        d: Option<&Value>,
    ) -> Option<Value> {
        if d == b || l == d {
            return l.cloned();
        }
        if l == b {
            return d.cloned();
        }
        let live_writer = (self.writers)(key);
        let winner = if live_writer == Writer::User {
            Winner::Live
        } else {
            Winner::Draft
        };
        self.conflicts.push(Conflict {
            key: key.clone(),
            live: l.cloned(),
            draft: d.cloned(),
            winner,
            live_writer,
        });
        if winner == Winner::Live {
            l.cloned()
        } else {
            d.cloned()
        }
    }
}

/// Merges `draft` into `live`. `writers` says who last changed a key of `live`; a key it knows
/// nothing of should answer `User`. `dir` is the workflow folder: with it the merge also refuses
/// to remove what an unfinished job needs and keeps new block ids clear of old workspaces.
pub fn merge(
    base: &Workflow,
    live: &Workflow,
    draft: &Workflow,
    writers: &dyn Fn(&Key) -> Writer,
    types: &PortTypes,
    dir: Option<&Path>,
) -> Result<Merged, Blocked> {
    let (draft, renamed) = rename_clashes(base, live, draft, dir);
    let (fb, fl, fd) = (flatten(base), flatten(live), flatten(&draft));
    let mut s = Settle {
        writers,
        conflicts: Vec::new(),
    };
    let has = |w: &Workflow, id: &str| w.blocks.iter().any(|b| b.id == id);

    // Which blocks stay (J5).
    let ids: BTreeSet<&str> = [base, live, &draft]
        .iter()
        .flat_map(|w| w.blocks.iter().map(|b| b.id.as_str()))
        .collect();
    let mut keep = BTreeSet::new();
    let mut live_only = BTreeSet::new(); // the draft deleted it, the user's edit keeps it as it is
    for id in ids {
        let (inb, inl, ind) = (has(base, id), has(live, id), has(&draft, id));
        match (inb, inl, ind) {
            (true, true, false) => {
                let touched = differ(&fb, &fl, id);
                let wired = live.wires.iter().any(|w| {
                    (block_of(&w.from) == id || block_of(&w.to) == id)
                        && !base.wires.iter().any(|x| x.from == w.from && x.to == w.to)
                });
                if touched.is_empty() && !wired {
                    continue;
                }
                let by_user = touched.iter().any(|k| (writers)(k) == Writer::User);
                let first = touched
                    .first()
                    .cloned()
                    .unwrap_or(Key::Block(id.to_owned()));
                s.conflicts.push(Conflict {
                    key: Key::Block(id.to_owned()),
                    live: fl.get(&Key::Block(id.to_owned())).cloned(),
                    draft: None,
                    winner: if by_user { Winner::Live } else { Winner::Draft },
                    live_writer: if by_user {
                        Writer::User
                    } else {
                        (writers)(&first)
                    },
                });
                if by_user {
                    keep.insert(id.to_owned());
                    live_only.insert(id.to_owned());
                }
            }
            (true, false, true) => {
                let wired = draft.wires.iter().any(|w| {
                    (block_of(&w.from) == id || block_of(&w.to) == id)
                        && !base.wires.iter().any(|x| x.from == w.from && x.to == w.to)
                });
                if !differ(&fb, &fd, id).is_empty() || wired {
                    return Err(blocked(
                        BlockedBy::Removed,
                        format!(
                            "khối `{id}` đã bị xóa ở luồng đang mở, nhưng bản nháp có sửa hoặc nối dây vào nó; \
                             không gộp gì, hãy tự quyết có khôi phục khối này không"
                        ),
                    ));
                }
            }
            (_, false, false) | (false, ..) => {
                if inl || ind {
                    keep.insert(id.to_owned());
                }
            }
            (true, true, true) => {
                keep.insert(id.to_owned());
            }
        }
    }

    // The blocks: live order first, then each new draft block after its predecessor.
    let mut blocks: Vec<Block> = Vec::new();
    for lb in &live.blocks {
        if !keep.contains(&lb.id) {
            continue;
        }
        let mut b = lb.clone();
        if let Some(db) = draft.blocks.iter().find(|x| x.id == lb.id)
            && !live_only.contains(&lb.id)
        {
            let all: BTreeSet<Key> = [&fb, &fl, &fd]
                .iter()
                .flat_map(|f| parts(f, &lb.id))
                .collect();
            let (mut cfg, mut whole) = (serde_json::Map::new(), None);
            for k in all {
                let v = s.value(&k, fb.get(&k), fl.get(&k), fd.get(&k));
                match (&k, v) {
                    (Key::Pos(_), Some(v)) => {
                        b.position.x = v[0].as_f64().unwrap_or(b.position.x);
                        b.position.y = v[1].as_f64().unwrap_or(b.position.y);
                    }
                    (Key::Title(_), Some(v)) => b.title = v.as_str().unwrap_or_default().to_owned(),
                    (Key::Cfg(_, name), Some(v)) if name == "*" => whole = Some(v),
                    (Key::Cfg(_, name), Some(v)) => {
                        cfg.insert(name.clone(), v);
                    }
                    _ => {}
                }
            }
            b.config = match whole {
                Some(v) => v,
                None if cfg.is_empty() && !lb.config.is_object() && !db.config.is_object() => {
                    lb.config.clone()
                }
                None => Value::Object(cfg),
            };
        }
        blocks.push(b);
    }
    for (i, db) in draft.blocks.iter().enumerate() {
        if has(live, &db.id) || !keep.contains(&db.id) {
            continue;
        }
        let at = draft.blocks[..i]
            .iter()
            .rev()
            .find_map(|p| blocks.iter().position(|b| b.id == p.id))
            .map_or(blocks.len(), |p| p + 1);
        blocks.insert(at, db.clone());
    }

    // The wires: live ones that stay, then the draft's new ones.
    let present = |end: &str| blocks.iter().any(|b| b.id == block_of(end));
    let mut wires: Vec<Wire> = Vec::new();
    for w in &live.wires {
        let key = Key::Wire(w.from.clone(), w.to.clone());
        let stays = if live_only.contains(block_of(&w.from)) || live_only.contains(block_of(&w.to))
        {
            true
        } else {
            s.value(&key, fb.get(&key), fl.get(&key), fd.get(&key))
                .is_some()
        };
        if !stays || !present(&w.from) || !present(&w.to) {
            continue;
        }
        let ck = Key::WireColor(w.from.clone(), w.to.clone());
        let color = s.value(&ck, fb.get(&ck), fl.get(&ck), fd.get(&ck));
        let color = color
            .and_then(|c| c.as_str().map(str::to_owned))
            .unwrap_or_default();
        wires.push(Wire {
            from: w.from.clone(),
            to: w.to.clone(),
            color,
        });
    }
    for w in &draft.wires {
        let known = |x: &Wire| x.from == w.from && x.to == w.to;
        if live.wires.iter().any(known) || wires.iter().any(known) {
            continue;
        }
        let key = Key::Wire(w.from.clone(), w.to.clone());
        if fb.contains_key(&key) {
            continue; // the live workflow removed it, the draft kept it: the removal stands
        }
        if !present(&w.from) || !present(&w.to) {
            continue;
        }
        wires.push(w.clone());
    }

    let (name, description) = (
        s.value(
            &Key::Name,
            fb.get(&Key::Name),
            fl.get(&Key::Name),
            fd.get(&Key::Name),
        ),
        s.value(
            &Key::Description,
            fb.get(&Key::Description),
            fl.get(&Key::Description),
            fd.get(&Key::Description),
        ),
    );
    let as_text = |v: Option<Value>| {
        v.and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    let result = Workflow {
        name: as_text(name),
        description: as_text(description),
        blocks,
        wires,
        ..live.clone()
    };

    result
        .validate(types)
        .map_err(|e| blocked(BlockedBy::Invalid, invalid(&e)))?;
    let edits = edits_between(live, &result);
    if let Some(dir) = dir
        && let Some((names, jobs)) =
            guard::check(dir, live, &edits).map_err(|e| blocked(BlockedBy::Jobs, e.to_string()))?
    {
        let names = names
            .iter()
            .map(|n| format!("`{n}`"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(blocked(
            BlockedBy::Jobs,
            format!(
                "còn {jobs} job chưa xong cần khối {names}; chờ job xong rồi gộp lại, nháp vẫn còn"
            ),
        ));
    }
    Ok(Merged {
        n_changes: count_flat(&fb, &fd),
        result,
        edits,
        conflicts: s.conflicts,
        renamed,
    })
}

/// How many changes `draft` holds against `base` (see [`Merged::n_changes`]).
pub fn count_changes(base: &Workflow, draft: &Workflow) -> usize {
    count_flat(&flatten(base), &flatten(draft))
}

/// Every key whose value differs between `a` and `b`, a block or wire present in only one of
/// them included.
pub fn changed_keys(a: &Workflow, b: &Workflow) -> Vec<Key> {
    let (fa, fb) = (flatten(a), flatten(b));
    let keys: BTreeSet<&Key> = fa.keys().chain(fb.keys()).collect();
    keys.into_iter()
        .filter(|k| fa.get(*k) != fb.get(*k))
        .cloned()
        .collect()
}

fn count_flat(fb: &Flat, fd: &Flat) -> usize {
    let keys: BTreeSet<&Key> = fb.keys().chain(fd.keys()).collect();
    let blocks = |f: &Flat, id: &str| f.contains_key(&Key::Block(id.to_owned()));
    let wire = |f: &Flat, a: &str, b: &str| f.contains_key(&Key::Wire(a.to_owned(), b.to_owned()));
    keys.into_iter()
        .filter(|k| fb.get(*k) != fd.get(*k))
        .filter(|k| match k {
            Key::Pos(id) | Key::Title(id) | Key::Cfg(id, _) => blocks(fb, id) && blocks(fd, id),
            Key::WireColor(a, b) => wire(fb, a, b) && wire(fd, a, b),
            _ => true,
        })
        .count()
}

/// The `Edit`s that take `from` to `to`, in an order that never fails half way: remove wires,
/// remove blocks, add blocks, move, rename, config, add wires, recolour, info.
fn edits_between(from: &Workflow, to: &Workflow) -> Vec<Edit> {
    let mut out = Vec::new();
    let wire_in = |w: &Workflow, x: &Wire| w.wires.iter().any(|y| y.from == x.from && y.to == x.to);
    for w in &from.wires {
        if !wire_in(to, w) {
            out.push(Edit::Disconnect {
                from: w.from.clone(),
                to: w.to.clone(),
            });
        }
    }
    for b in &from.blocks {
        if !to.blocks.iter().any(|x| x.id == b.id) {
            out.push(Edit::RemoveBlock { id: b.id.clone() });
        }
    }
    for (i, b) in to.blocks.iter().enumerate() {
        if !from.blocks.iter().any(|x| x.id == b.id) {
            out.push(Edit::AddBlock {
                index: i,
                block: b.clone(),
                wires: Vec::new(),
            });
        }
    }
    for b in &to.blocks {
        let Some(old) = from.blocks.iter().find(|x| x.id == b.id) else {
            continue;
        };
        if old.position != b.position {
            out.push(Edit::MoveBlock {
                id: b.id.clone(),
                position: b.position,
            });
        }
        if old.title != b.title {
            out.push(Edit::RenameBlock {
                id: b.id.clone(),
                title: b.title.clone(),
            });
        }
        if old.config != b.config {
            out.push(Edit::SetBlockConfig {
                id: b.id.clone(),
                config: b.config.clone(),
            });
        }
    }
    for (i, w) in to.wires.iter().enumerate() {
        if !wire_in(from, w) {
            out.push(Edit::Connect {
                index: i,
                wire: w.clone(),
            });
        }
    }
    for w in &to.wires {
        if let Some(old) = from.wires.iter().find(|y| y.from == w.from && y.to == w.to)
            && old.color != w.color
        {
            out.push(Edit::SetWireColor {
                from: w.from.clone(),
                to: w.to.clone(),
                color: w.color.clone(),
            });
        }
    }
    if from.name != to.name || from.description != to.description {
        out.push(Edit::SetWorkflowInfo {
            name: to.name.clone(),
            description: to.description.clone(),
        });
    }
    out
}

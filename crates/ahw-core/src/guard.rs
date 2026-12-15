//! Keeps an edit from breaking unfinished work: a block or wire stays while a
//! job that is queued, inflight or waiting in a `gather` still needs it by the
//! revision that job runs at.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::Path;

use crate::change::{Edit, block_of};
use crate::model::Workflow;
use crate::store::Queue;

/// The blocks `edits` would take from unfinished jobs, and how many jobs
/// need them; `None` when no job does. `wf` is the workflow before `edits`.
pub(crate) fn check(
    dir: &Path,
    wf: &Workflow,
    edits: &[Edit],
) -> io::Result<Option<(Vec<String>, usize)>> {
    let mut blocks = BTreeSet::new();
    let mut wires = Vec::new();
    for e in edits {
        match e {
            Edit::RemoveBlock { id } => {
                blocks.insert(id.as_str());
            }
            Edit::Disconnect { from, to } => wires.push((from.as_str(), to.as_str())),
            _ => {}
        }
    }
    if blocks.is_empty() && wires.is_empty() {
        return Ok(None);
    }
    let mut past = HashMap::new();
    let (mut hit, mut jobs) = (BTreeSet::new(), BTreeSet::new());
    for (job, at) in pending(dir)? {
        let revision = job_revision(dir, &job, wf.revision)?;
        if let Entry::Vacant(e) = past.entry(revision) {
            e.insert(load(dir, revision, wf)?);
        }
        let snap = &past[&revision];
        let reach = reachable(snap, &at);
        let mut needs: Vec<&str> = blocks
            .iter()
            .filter(|b| reach.contains(**b))
            .copied()
            .collect();
        for &(from, to) in &wires {
            // A job needs a wire only if it will still deliver over it.
            let used = (snap.wires.iter()).any(|w| w.from == from && w.to == to);
            if used && reach.contains(block_of(from)) {
                needs.extend([block_of(from), block_of(to)]);
            }
        }
        if !needs.is_empty() {
            hit.extend(needs);
            jobs.insert(job);
        }
    }
    let blocks = hit.into_iter().map(str::to_owned).collect();
    Ok((!jobs.is_empty()).then_some((blocks, jobs.len())))
}

/// `(job, block)` for every job queued or inflight at a block, and every
/// parent job a gather merge still waits on.
fn pending(dir: &Path) -> io::Result<Vec<(String, String)>> {
    let state = dir.join("state");
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for sub in ["queues", "inflight"] {
        for block in names(&state.join(sub))? {
            if !seen.insert(block.clone()) {
                continue;
            }
            let q = Queue::open(dir, &block)?;
            for job in q.jobs()?.into_iter().chain(q.inflight()?) {
                out.push((job, block.clone()));
            }
        }
    }
    for merge in names(&state.join("gather"))? {
        for file in names(&state.join("gather").join(&merge))? {
            let Some(parent) = file.strip_suffix(".json") else {
                continue;
            };
            let done = dir.join("workspaces").join(&merge).join(parent);
            if !done.join("done.json").exists() {
                out.push((parent.to_owned(), merge.clone()));
            }
        }
    }
    Ok(out)
}

/// Entry names in `dir`; none when it does not exist.
fn names(dir: &Path) -> io::Result<Vec<String>> {
    match fs::read_dir(dir) {
        Ok(entries) => entries
            .map(|e| Ok(e?.file_name().to_string_lossy().into_owned()))
            .collect(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// Same rule as `Engine::job_revision`: no pin means the current revision.
fn job_revision(dir: &Path, job: &str, current: u64) -> io::Result<u64> {
    match fs::read_to_string(dir.join("runs").join(job).join("revision")) {
        Ok(s) => Ok(s.trim().parse().unwrap_or(current)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(current),
        Err(e) => Err(e),
    }
}

fn load(dir: &Path, revision: u64, current: &Workflow) -> io::Result<Workflow> {
    if revision == current.revision {
        return Ok(current.clone());
    }
    let file = dir.join(format!("state/revisions/{revision}.json"));
    match fs::read(&file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::from),
        // shortcut: a lost snapshot is judged by the current workflow, upgrade if snapshots can go missing.
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(current.clone()),
        Err(e) => Err(e),
    }
}

/// `at` and every block downstream of it in `wf`.
fn reachable<'a>(wf: &'a Workflow, at: &'a str) -> BTreeSet<&'a str> {
    let mut reach = BTreeSet::from([at]);
    let mut todo = vec![at];
    while let Some(b) = todo.pop() {
        for w in wf.wires.iter().filter(|w| block_of(&w.from) == b) {
            if reach.insert(block_of(&w.to)) {
                todo.push(block_of(&w.to));
            }
        }
    }
    reach
}

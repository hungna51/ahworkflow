//! `ahw job`: where a job and its child jobs stand, read from
//! `runs/<job>/events.jsonl` and the block states.

use std::fs;
use std::io;
use std::path::Path;

use crate::engine::BlockState;
use crate::events::{self, EventKind};

/// One line per job, then its child jobs (`<job>.<n>`) indented below it.
pub fn render(wf_dir: &Path, job: &str) -> io::Result<String> {
    let mut out = String::new();
    write_job(wf_dir, job, 0, &mut out)?;
    Ok(out)
}

fn write_job(wf_dir: &Path, job: &str, depth: usize, out: &mut String) -> io::Result<()> {
    let mut passed: Vec<String> = Vec::new();
    // A fan-out queues the job at several blocks at once; each waits until its own `Finished`.
    let mut waiting: Vec<String> = Vec::new();
    for e in events::read(wf_dir, job)? {
        match e.kind {
            EventKind::Finished => {
                waiting.retain(|b| *b != e.block);
                passed.push(e.block);
            }
            // A paused job goes back to the queue, so it still waits at its block.
            EventKind::Queued | EventKind::Started | EventKind::BlockPaused { .. } => {
                if !waiting.contains(&e.block) {
                    waiting.push(e.block);
                }
            }
        }
    }
    let passed = if passed.is_empty() {
        "nothing yet".to_owned()
    } else {
        passed.join(", ")
    };
    let now = if waiting.is_empty() {
        "no block waiting".to_owned()
    } else {
        let at: Vec<String> = waiting
            .iter()
            .map(|b| match block_state(wf_dir, b) {
                BlockState::Running => format!("at `{b}`"),
                BlockState::PausedManual => format!("at `{b}`, paused by hand (ahw resume)"),
                BlockState::PausedError { error } => format!("at `{b}`, paused: {error}"),
            })
            .collect();
        at.join("; ")
    };
    let pad = "  ".repeat(depth);
    out.push_str(&format!("{pad}{job}: passed {passed}; {now}\n"));
    for child in children(wf_dir, job)? {
        write_job(wf_dir, &child, depth + 1, out)?;
    }
    Ok(())
}

/// A block with no readable state file runs, as in the engine.
fn block_state(wf_dir: &Path, block: &str) -> BlockState {
    fs::read(wf_dir.join("state/blocks").join(format!("{block}.json")))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Direct child jobs `<job>.<n>` that have a log, in numeric order.
fn children(wf_dir: &Path, job: &str) -> io::Result<Vec<String>> {
    let Ok(runs) = fs::read_dir(wf_dir.join("runs")) else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for e in runs {
        let name = e?.file_name().to_string_lossy().into_owned();
        let n = name.strip_prefix(job).and_then(|r| r.strip_prefix('.'));
        if let Some(n) = n.and_then(|n| n.parse::<u64>().ok()) {
            found.push((n, name));
        }
    }
    found.sort();
    Ok(found.into_iter().map(|(_, name)| name).collect())
}

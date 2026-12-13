//! `ahw job`: where a job and its child jobs stand, read from
//! `runs/<job>/events.jsonl` and the block states.

use std::fs;
use std::io;
use std::path::Path;

use crate::engine::BlockState;
use crate::events::{self, EventKind};

/// Where one job stands; what `ahw job` prints, for the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobReport {
    pub job: String,
    /// Blocks that finished the job, in order.
    pub passed: Vec<String>,
    /// Blocks the job waits at now, each with its state (the reason it stopped).
    pub waiting: Vec<(String, BlockState)>,
    /// Child jobs `<job>.<n>` in numeric order.
    pub children: Vec<JobReport>,
}

/// The report of `job` and its child jobs; a job with no log is `NotFound`.
pub fn job(wf_dir: &Path, job: &str) -> io::Result<JobReport> {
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
            EventKind::Queued
            | EventKind::Started
            | EventKind::AwaitingApproval { .. }
            | EventKind::BlockPaused { .. } => {
                if !waiting.contains(&e.block) {
                    waiting.push(e.block);
                }
            }
            // A cancelled job no longer waits at the block it was cancelled at.
            EventKind::Cancelled { .. } => waiting.retain(|b| *b != e.block),
            EventKind::ToolRun { .. }
            | EventKind::Approved { .. }
            | EventKind::Rejected { .. }
            | EventKind::WorkflowChanged { .. }
            | EventKind::AiCall { .. }
            | EventKind::AiToolCall { .. }
            | EventKind::AiToolResult { .. }
            | EventKind::AiFinal { .. } => {}
        }
    }
    let waiting = waiting
        .into_iter()
        .map(|b| {
            let state = block_state(wf_dir, &b);
            (b, state)
        })
        .collect();
    let children = children(wf_dir, job)?
        .iter()
        .map(|c| self::job(wf_dir, c))
        .collect::<io::Result<_>>()?;
    Ok(JobReport {
        job: job.to_owned(),
        passed,
        waiting,
        children,
    })
}

/// One line per job, then its child jobs (`<job>.<n>`) indented below it.
pub fn render(wf_dir: &Path, job: &str) -> io::Result<String> {
    let mut out = String::new();
    write_job(&self::job(wf_dir, job)?, 0, &mut out);
    Ok(out)
}

fn write_job(r: &JobReport, depth: usize, out: &mut String) {
    let passed = if r.passed.is_empty() {
        "nothing yet".to_owned()
    } else {
        r.passed.join(", ")
    };
    let now = if r.waiting.is_empty() {
        "no block waiting".to_owned()
    } else {
        let at: Vec<String> = r
            .waiting
            .iter()
            .map(|(b, state)| match state {
                BlockState::Running => format!("at `{b}`"),
                BlockState::PausedManual => format!("at `{b}`, paused by hand (ahw resume)"),
                BlockState::PausedError { error } => format!("at `{b}`, paused: {error}"),
            })
            .collect();
        at.join("; ")
    };
    let pad = "  ".repeat(depth);
    out.push_str(&format!("{pad}{}: passed {passed}; {now}\n", r.job));
    for child in &r.children {
        write_job(child, depth + 1, out);
    }
}

/// A block with no readable state file runs, as in the engine.
pub(crate) fn block_state(wf_dir: &Path, block: &str) -> BlockState {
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

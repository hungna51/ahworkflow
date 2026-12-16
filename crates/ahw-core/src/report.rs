//! `ahw job`: where a job and its child jobs stand, read from
//! `runs/<job>/events.jsonl` and the block states; and the assistant's line of the cost report.

use std::fs;
use std::io;
use std::path::Path;

use crate::ai::cost::Cost;
use crate::assistant::session::{SessionError, Sessions};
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
            | EventKind::AwaitingPlugin { .. }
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
            | EventKind::AiFinal { .. }
            | EventKind::AiKeep { .. }
            | EventKind::Resumed { .. }
            | EventKind::ListenerExited { .. }
            | EventKind::CalledWorkflow { .. }
            | EventKind::CalledBy { .. } => {}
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
    write_job(wf_dir, &self::job(wf_dir, job)?, 0, &mut out);
    Ok(out)
}

struct CallEndpoint {
    wf: String,
    block: String,
    job: String,
}

fn call_lines(wf_dir: &Path, job: &str) -> (Option<CallEndpoint>, Vec<CallEndpoint>) {
    let mut called_by = None;
    let mut called = Vec::new();
    for e in events::read(wf_dir, job).unwrap_or_default() {
        match e.kind {
            EventKind::CalledBy {
                caller_workflow,
                caller_block,
                caller_job,
            } => {
                called_by = Some(CallEndpoint {
                    wf: caller_workflow,
                    block: caller_block,
                    job: caller_job,
                });
            }
            EventKind::CalledWorkflow {
                target_workflow,
                target_block,
                target_job,
            } => called.push(CallEndpoint {
                wf: target_workflow,
                block: target_block,
                job: target_job,
            }),
            _ => {}
        }
    }
    (called_by, called)
}

fn write_job(wf_dir: &Path, r: &JobReport, depth: usize, out: &mut String) {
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
    let (called_by, called) = call_lines(wf_dir, &r.job);
    if let Some(ep) = called_by {
        out.push_str(&format!(
            "{pad}  called_by: {} / {} ({})\n",
            ep.wf, ep.block, ep.job
        ));
    }
    for ep in called {
        out.push_str(&format!(
            "{pad}  called: {} / {} ({})\n",
            ep.wf, ep.block, ep.job
        ));
    }
    for child in &r.children {
        write_job(wf_dir, child, depth + 1, out);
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

/// What one assistant chat cost: tokens and USD of its turns and summaries.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatCost {
    pub id: String,
    /// The first message of the chat, or the id when it has none.
    pub name: String,
    pub cost: Cost,
}

/// The "Trợ lý" line of the cost report: the total and what each chat cost.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AssistantCost {
    pub total: Cost,
    pub chats: Vec<ChatCost>,
}

/// The assistant's cost; each turn keeps the price it was made at.
pub fn assistant_cost(sessions: &Sessions) -> Result<AssistantCost, SessionError> {
    let mut out = AssistantCost::default();
    for (info, cost) in sessions.cost_by_chat()? {
        out.total.tokens_in += cost.tokens_in;
        out.total.tokens_out += cost.tokens_out;
        out.total.usd += cost.usd;
        let name = if info.title.is_empty() {
            info.id.clone()
        } else {
            info.title
        };
        out.chats.push(ChatCost {
            id: info.id,
            name,
            cost,
        });
    }
    Ok(out)
}

fn cost_text(c: &Cost) -> String {
    format!("{} in, {} out, {:.6} USD", c.tokens_in, c.tokens_out, c.usd)
}

/// `Trợ lý: <total>`, then one indented line per chat; a report with no split is one line.
pub fn render_assistant_cost(report: &AssistantCost) -> String {
    let mut out = format!("Trợ lý: {}\n", cost_text(&report.total));
    for c in &report.chats {
        out.push_str(&format!(
            "  {} ({}): {}\n",
            c.id,
            c.name,
            cost_text(&c.cost)
        ));
    }
    out
}

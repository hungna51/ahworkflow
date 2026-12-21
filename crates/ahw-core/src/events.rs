//! Job events: the typed `Event`, the append-only `runs/<job>/events.jsonl`
//! log, and `record`, which logs an event and then emits it on the bus.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::context::Context;

/// What happened to a job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventKind {
    /// The job was added to a block's queue.
    Queued,
    /// A block started running the job.
    Started,
    /// A block finished the job and its outputs were written.
    Finished,
    /// A block ran out of retries and paused; the job went back to the queue.
    BlockPaused { error: String },
    /// One run of a process block: how it ended and what it printed, each
    /// stream cut to 1 MB (the whole text is in the workspace `run.log`).
    /// `outcome`: `ok`, `exit`, `timeout`, `cancelled`, `bad_output`, `error`.
    ToolRun {
        command: Vec<String>,
        exit_code: Option<i32>,
        duration_ms: u64,
        outcome: String,
        stdout: String,
        stderr: String,
        truncated: bool,
    },
    /// The job was cancelled at this block; `running` if it was being run.
    Cancelled { running: bool },
    /// A job reached an `approval` block and waits for a person.
    AwaitingApproval { prompt: String },
    /// A person (`by`: `user` or `assistant`) approved the job.
    Approved { by: String },
    /// A person rejected the job, with a reason (may be empty).
    Rejected { by: String, reason: String },
    /// An edit was saved; `job` and `block` are empty.
    WorkflowChanged { revision: u64 },
    /// One answer from a model. The unit prices (USD per million tokens) are
    /// written here so a later price change leaves old costs as they were.
    AiCall {
        model: String,
        tokens_in: u64,
        tokens_out: u64,
        price_in: f64,
        price_out: f64,
        duration_ms: u64,
    },
    /// The model asked for a tool; `args` is its json, cut to 4 KB.
    AiToolCall { tool: String, args: String },
    /// A tool answered (`ok`) or failed; `summary` is cut to 4 KB.
    AiToolResult {
        tool: String,
        ok: bool,
        summary: String,
    },
    /// The model answered without asking for a tool, after `steps` calls.
    AiFinal { steps: u64 },
    /// The numbers of the call just logged, split by how the provider bills them (G12 item 26),
    /// with the cache prices (USD per million tokens) used. Written after an `AiCall` of a
    /// module that keeps, or whose answer reported cache numbers.
    AiCache {
        input: u64,
        cache_write: u64,
        /// The part of `cache_write` written for one hour.
        cache_write_1h: u64,
        cache_read: u64,
        output: u64,
        price_cache_read: f64,
        price_cache_write_5m: f64,
        price_cache_write_1h: f64,
    },
    /// The money of a `cli` turn as the CLI reports it (the rise of `total_cost_usd`), written
    /// after the `AiCache` of the call; the cost report takes it for the price of the call.
    AiCliCost { usd: f64 },
    /// What a job did with a kept conversation (G12). `action`: `resume`, `fresh`, `off` or
    /// `end`; `reason` is a code, empty for `resume` (`ai::keep::keep_text` words it).
    AiKeep {
        action: String,
        key: String,
        turns: u64,
        reason: String,
    },
    /// The listener of `plugin` ended while the engine ran (or could not start); the
    /// plugin's blocks paused with `error`. `job` and `block` are empty (G7).
    ListenerExited { plugin: String, error: String },
    /// The listener of `plugin` sent a notification message for the bell.
    PluginNotify { plugin: String, message: String },
    /// The job waits at this block until its plugin's listener resumes it (G7).
    AwaitingPlugin { reason: String },
    /// The plugin's listener resumed the job. `rerun`: the block runs it again from the
    /// start (it had asked to wait with exit code 75); else it goes on from a wait block.
    Resumed { rerun: bool },
    /// A `run_workflow` module made a job in another workflow (G11); logged at the caller.
    CalledWorkflow {
        target_workflow: String,
        target_block: String,
        target_job: String,
    },
    /// The job was made by a `run_workflow` module of another workflow; logged at the target.
    CalledBy {
        caller_workflow: String,
        caller_block: String,
        caller_job: String,
    },
}

/// One line of `events.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// Milliseconds since the Unix epoch.
    pub time_ms: u64,
    pub job: String,
    pub block: String,
    #[serde(flatten)]
    pub kind: EventKind,
}

impl Event {
    /// An event stamped with the current time.
    pub fn now(job: impl Into<String>, block: impl Into<String>, kind: EventKind) -> Self {
        let time_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        Self {
            time_ms,
            job: job.into(),
            block: block.into(),
            kind,
        }
    }
}

/// `<workflow_dir>/runs/<job>/events.jsonl`.
pub fn log_path(workflow_dir: &Path, job: &str) -> PathBuf {
    workflow_dir.join("runs").join(job).join("events.jsonl")
}

/// Appends `event` as one JSON line to its job's log; never truncates.
pub fn append(workflow_dir: &Path, event: &Event) -> io::Result<()> {
    let path = log_path(workflow_dir, &event.job);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_string(event)?;
    line.push('\n');
    // One write call per line so a crash leaves at most one partial last line.
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(line.as_bytes())
}

/// The events of `job` in the order they were logged. A line cut short by a
/// crash is skipped, even mid-character; a job with no log is `NotFound`.
pub fn read(workflow_dir: &Path, job: &str) -> io::Result<Vec<Event>> {
    let bytes = fs::read(log_path(workflow_dir, job))?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect())
}

/// Logs `event` to disk first, then emits it on the bus.
pub fn record(ctx: &Context, workflow_dir: &Path, event: &Event) -> io::Result<()> {
    append(workflow_dir, event)?;
    ctx.emit(event);
    Ok(())
}

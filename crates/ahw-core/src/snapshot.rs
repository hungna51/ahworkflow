//! What the UI shows of a workflow (G2 stories 11-13): block states, queue
//! sizes, the job list, a job's log and a block's log. Reads files only and takes no lock,
//! so it works whether or not an engine runs. The job report is
//! [`crate::report::job`].

use std::fs;
use std::io;
use std::path::Path;

use crate::engine::{BlockState, EngineError};
use crate::events::{self, Event};
use crate::model::Workflow;
use crate::report::block_state;
use crate::store::Queue;

/// Jobs per page of [`jobs`].
pub const JOB_PAGE: usize = 200;
/// Newest lines kept by [`log`].
pub const LOG_LINES: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockStatus {
    pub id: String,
    pub state: BlockState,
    /// Jobs waiting in the queue, not counting `inflight`.
    pub queued: usize,
    /// Jobs a block has taken and not finished.
    pub inflight: usize,
}

/// Every block of the workflow in `workflow.json` order.
pub fn blocks(wf_dir: &Path) -> Result<Vec<BlockStatus>, EngineError> {
    let wf = Workflow::load(wf_dir)?;
    wf.blocks
        .into_iter()
        .map(|b| {
            let q = Queue::open(wf_dir, &b.id)?;
            Ok(BlockStatus {
                state: block_state(wf_dir, &b.id),
                queued: q.jobs()?.len(),
                inflight: q.inflight()?.len(),
                id: b.id,
            })
        })
        .collect()
}

/// One block's state and the job ids in its queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockQueue {
    pub state: BlockState,
    /// Waiting jobs, the next one to run first.
    pub queued: Vec<String>,
    /// Jobs the block has taken and not finished.
    pub inflight: Vec<String>,
}

/// The state and queue of block `id`; a block never run has an empty queue.
pub fn block(wf_dir: &Path, id: &str) -> io::Result<BlockQueue> {
    let q = Queue::open(wf_dir, id)?;
    Ok(BlockQueue {
        state: block_state(wf_dir, id),
        queued: q.jobs()?,
        inflight: q.inflight()?,
    })
}

/// The newest [`LOG_LINES`] events of block `id` across every job (children
/// too), oldest first.
// shortcut: reads every job's log, so it slows with many runs; keep a per-block log if that shows.
pub fn block_log(wf_dir: &Path, id: &str) -> io::Result<Vec<Event>> {
    let mut all = Vec::new();
    match fs::read_dir(wf_dir.join("runs")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        dir => {
            for e in dir? {
                let job = e?.file_name().to_string_lossy().into_owned();
                match events::read(wf_dir, &job) {
                    Ok(evs) => all.extend(evs.into_iter().filter(|ev| ev.block == id)),
                    // A job folder without a log yet.
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
            }
        }
    }
    all.sort_by_key(|ev| ev.time_ms);
    all.drain(..all.len().saturating_sub(LOG_LINES));
    Ok(all)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobPage {
    /// Top-level job ids, newest first.
    pub jobs: Vec<String>,
    /// Older jobs remain: ask again with `before` = the last id here.
    pub more: bool,
}

/// Up to [`JOB_PAGE`] top-level jobs (not `<job>.<n>` children), newest
/// first, only those older than `before` when given. Job ids are ULIDs, so
/// id order is creation order.
pub fn jobs(wf_dir: &Path, before: Option<&str>) -> io::Result<JobPage> {
    let mut all = Vec::new();
    match fs::read_dir(wf_dir.join("runs")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        dir => {
            for e in dir? {
                let name = e?.file_name().to_string_lossy().into_owned();
                // `runs/listen` holds the plugin listeners' logs, not a job (G7).
                if !name.contains('.')
                    && name != "listen"
                    && before.is_none_or(|b| name.as_str() < b)
                {
                    all.push(name);
                }
            }
        }
    }
    all.sort_unstable_by(|a, b| b.cmp(a));
    let more = all.len() > JOB_PAGE;
    all.truncate(JOB_PAGE);
    Ok(JobPage { jobs: all, more })
}

/// The newest [`LOG_LINES`] events of `job`, oldest first. Lines that do not
/// parse (cut short by a crash) are skipped.
pub fn log(wf_dir: &Path, job: &str) -> io::Result<Vec<Event>> {
    let mut all = events::read(wf_dir, job)?;
    all.drain(..all.len().saturating_sub(LOG_LINES));
    Ok(all)
}

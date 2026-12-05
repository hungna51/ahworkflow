//! What the UI shows of a workflow (G2 stories 11-13): block states, queue
//! sizes, the job list and a job's log. Reads files only and takes no lock,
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
                if !name.contains('.') && before.is_none_or(|b| name.as_str() < b) {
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

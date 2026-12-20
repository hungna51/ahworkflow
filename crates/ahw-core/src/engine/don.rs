//! G17 item 24: one order, one job. A job made with a `ma_don` is found by it, and the
//! order's job can be paused and resumed as a whole. `state/don/<ma_don>.json` is the
//! file a Claude Code run reads between steps to learn whether it may go on.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{Engine, EngineError};
use crate::store::{Queue, write_atomic};

/// `state/don/<ma_don>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DonState {
    pub ma_don: String,
    /// The root job of the order; child jobs (`<job>.<n>`) follow it.
    pub job: String,
    /// While true no block takes the job or its children; one already running finishes.
    pub paused: bool,
    /// Set by `pause_don`; 0 until then.
    pub paused_at_ms: u64,
}

fn file(dir: &Path, ma_don: &str) -> std::path::PathBuf {
    dir.join("state/don").join(format!("{ma_don}.json"))
}

/// The state of the order `ma_don` in the workflow in `dir`; read from disk, so a viewer or
/// a Claude Code run needs no engine. `None`: no job was made for it.
pub fn don_in(dir: &Path, ma_don: &str) -> Result<Option<DonState>, EngineError> {
    match fs::read(file(dir, ma_don)) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// A `ma_don` is a file name: no separator, no dot-dot, not empty.
fn check(ma_don: &str) -> Result<(), EngineError> {
    let bad = ma_don.is_empty()
        || ma_don == "."
        || ma_don == ".."
        || ma_don.contains(['/', '\\', ':', '\0']);
    if bad {
        return Err(EngineError::BadDon(ma_don.to_owned()));
    }
    Ok(())
}

impl Engine {
    /// Like `trigger`, for the order `ma_don`. One order has one job: a second call for the
    /// same `ma_don` fails; pause and resume that job instead.
    pub fn trigger_don(
        &self,
        block: &str,
        text: Option<&str>,
        file_in: Option<&Path>,
        ma_don: &str,
    ) -> Result<String, EngineError> {
        check(ma_don)?;
        if don_in(&self.dir, ma_don)?.is_some() {
            return Err(EngineError::DonHasJob(ma_don.to_owned()));
        }
        self.trigger_with(block, text, file_in, Some(ma_don))
    }

    /// Links `job` to `ma_don`; called before the job is queued, so a pause holds it from
    /// its first block.
    pub(super) fn bind_don(&self, job: &str, ma_don: &str) -> Result<(), EngineError> {
        fs::create_dir_all(self.dir.join("state/don"))?;
        let st = DonState {
            ma_don: ma_don.to_owned(),
            job: job.to_owned(),
            paused: false,
            paused_at_ms: 0,
        };
        write_atomic(&file(&self.dir, ma_don), &serde_json::to_vec(&st)?)?;
        write_atomic(
            &self.dir.join("runs").join(job).join("ma_don"),
            ma_don.as_bytes(),
        )?;
        Ok(())
    }

    /// Stops every block taking the order's job (and its children). Takes no lock.
    pub fn pause_don(&self, ma_don: &str) -> Result<(), EngineError> {
        self.set_paused(ma_don, true)
    }

    /// Lets the order's job go on, in order.
    pub fn resume_don(&self, ma_don: &str) -> Result<(), EngineError> {
        self.set_paused(ma_don, false)
    }

    fn set_paused(&self, ma_don: &str, paused: bool) -> Result<(), EngineError> {
        check(ma_don)?;
        let mut st =
            don_in(&self.dir, ma_don)?.ok_or_else(|| EngineError::UnknownDon(ma_don.to_owned()))?;
        st.paused = paused;
        st.paused_at_ms = if paused {
            crate::ai::keep::clock(&self.ctx).now_ms()
        } else {
            0
        };
        Ok(write_atomic(
            &file(&self.dir, ma_don),
            &serde_json::to_vec(&st)?,
        )?)
    }

    /// Whether `job`, or the job it was split from, belongs to a paused order.
    fn is_held(&self, job: &str) -> bool {
        let root = job.split('.').next().unwrap_or(job);
        fs::read_to_string(self.dir.join("runs").join(root).join("ma_don"))
            .ok()
            .and_then(|m| don_in(&self.dir, &m).ok().flatten())
            .is_some_and(|s| s.paused)
    }

    /// `Queue::take` that passes over the jobs of paused orders.
    pub(super) fn take_free(&self, q: &Queue) -> Result<Option<(String, Vec<u8>)>, EngineError> {
        Ok(q.take_where(|job| !self.is_held(job))?)
    }
}

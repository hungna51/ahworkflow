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

/// A `ma_don` becomes a file name on any platform, Windows included. Checked before any write.
pub fn check_ma_don(ma_don: &str) -> Result<(), EngineError> {
    let stem = ma_don.split('.').next().unwrap_or("").to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0');
    let bad = ma_don.is_empty()
        || ma_don.chars().count() > 100
        || ma_don.starts_with(['.', ' '])
        || ma_don.ends_with(['.', ' '])
        || ma_don.contains(|c: char| c < ' ' || "/\\:*?\"<>|".contains(c))
        || device;
    if bad {
        return Err(EngineError::BadDon(ma_don.to_owned()));
    }
    Ok(())
}

/// Whether `job` or a child of it is still somewhere in the workflow `wf` in `dir`: in a queue, in
/// flight, waiting for an approval or parked for a plugin. Read from disk, so a viewer needs no engine.
pub fn job_alive_in(
    dir: &Path,
    wf: &crate::model::Workflow,
    job: &str,
) -> Result<bool, EngineError> {
    let mine = |id: &str| id.split('.').next() == Some(job);
    for b in &wf.blocks {
        let q = Queue::open(dir, &b.id)?;
        if q.jobs()?.iter().any(|j| mine(j)) || q.inflight()?.iter().any(|j| mine(j)) {
            return Ok(true);
        }
    }
    Ok(super::pending_in(dir)?.iter().any(|p| mine(&p.job))
        || super::parked_in(dir).iter().any(|p| mine(&p.job)))
}

/// Held while one `trigger_don` runs for an order; a lock older than a minute is a crash's.
struct DonLock(std::path::PathBuf);

impl DonLock {
    fn take(dir: &Path, ma_don: &str) -> Result<Self, EngineError> {
        fs::create_dir_all(dir.join("state/don"))?;
        let path = dir.join("state/don").join(format!("{ma_don}.lock"));
        for _ in 0..2 {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(_) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let old = fs::metadata(&path)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|age| age.as_secs() > 60);
                    if !old {
                        return Err(EngineError::DonHasJob(ma_don.to_owned()));
                    }
                    let _ = fs::remove_file(&path);
                }
                Err(e) => return Err(e.into()),
            }
        }
        Err(EngineError::DonHasJob(ma_don.to_owned()))
    }
}

impl Drop for DonLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

impl Engine {
    /// Like `trigger`, for the order `ma_don`. One order has one *live* job: a second call
    /// fails while the first job is queued, running or waiting; once it is done, failed for
    /// good or cancelled, the order starts a new job.
    pub fn trigger_don(
        &self,
        block: &str,
        text: Option<&str>,
        file_in: Option<&Path>,
        ma_don: &str,
    ) -> Result<String, EngineError> {
        check_ma_don(ma_don)?;
        let _lock = DonLock::take(&self.dir, ma_don)?;
        if let Some(old) = don_in(&self.dir, ma_don)? {
            if self.is_alive(&old.job)? {
                return Err(EngineError::DonHasJob(ma_don.to_owned()));
            }
            fs::remove_file(file(&self.dir, ma_don))?;
        }
        self.trigger_with(block, text, file_in, Some(ma_don))
    }

    /// Whether `job` or a child of it sits in any block's queue or inflight set.
    fn is_alive(&self, job: &str) -> Result<bool, EngineError> {
        let mine = |id: &String| id.split('.').next() == Some(job);
        for b in &self.current().blocks {
            let q = self.queue(&b.id)?;
            if q.jobs()?.iter().any(mine) || q.inflight()?.iter().any(mine) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Links `job` to `ma_don` once the job is queued: writes the state file.
    pub(super) fn bind_don(&self, job: &str, ma_don: &str) -> Result<(), EngineError> {
        fs::create_dir_all(self.dir.join("state/don"))?;
        let st = DonState {
            ma_don: ma_don.to_owned(),
            job: job.to_owned(),
            paused: false,
            paused_at_ms: 0,
        };
        Ok(write_atomic(
            &file(&self.dir, ma_don),
            &serde_json::to_vec(&st)?,
        )?)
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
        check_ma_don(ma_don)?;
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
    /// A pause that lands between this check and the take lets that one job through: the
    /// step then runs to its end, like any step already running.
    fn is_held(&self, job: &str) -> bool {
        let root = job.split('.').next().unwrap_or(job);
        let don = self
            .don_of
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(root.to_owned())
            .or_insert_with(|| {
                fs::read_to_string(self.dir.join("runs").join(root).join("ma_don")).ok()
            })
            .clone();
        don.and_then(|m| don_in(&self.dir, &m).ok().flatten())
            .is_some_and(|s| s.paused && s.job == root)
    }

    /// `Queue::take` that passes over the jobs of paused orders.
    pub(super) fn take_free(&self, q: &Queue) -> Result<Option<(String, Vec<u8>)>, EngineError> {
        Ok(q.take_where(|job| !self.is_held(job))?)
    }
}

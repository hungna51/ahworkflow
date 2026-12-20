//! On-disk state of one workflow: atomic file writes, per-block job queues
//! and the `state/engine.lock` that keeps a second engine out.
//! Layout: see `docs/specs/G1-engine/plan.md` section 2.

use std::fs::{self, File, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("another engine already runs this workflow (lock held on {0})")]
    Locked(PathBuf),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Writes `bytes` to `path` so readers only ever see the old or the new file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic_with(path, |f| f.write_all(bytes))
}

/// Like [`write_atomic`], but `write` fills the file. If it fails, `path` is
/// left untouched and the temp file is removed.
pub fn write_atomic_with(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = File::create(&tmp).and_then(|mut f| {
        write(&mut f)?;
        f.sync_all()
    });
    match result.and_then(|()| fs::rename(&tmp, path)) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Copies file `src` into `dest_dir`, or the contents of directory `src`.
pub fn copy_into(src: &Path, dest_dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dest_dir)?;
    if !src.is_dir() {
        fs::copy(src, dest_dir.join(src.file_name().unwrap_or_default()))?;
        return Ok(());
    }
    for e in fs::read_dir(src)? {
        let p = e?.path();
        let dest = if p.is_dir() {
            dest_dir.join(p.file_name().unwrap_or_default())
        } else {
            dest_dir.to_owned()
        };
        copy_into(&p, &dest)?;
    }
    Ok(())
}

/// Exclusive engine lock on `<wf>/state/engine.lock`. The OS drops it when the
/// process dies, so a killed engine never leaves a stale lock behind.
#[derive(Debug)]
pub struct EngineLock {
    _file: File,
    /// Set when an engine of this process holds the lock: see `running_here`.
    running: Option<PathBuf>,
}

/// Workflow folders whose engine runs in this process.
static RUNNING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn running_list() -> MutexGuard<'static, Vec<PathBuf>> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn running_key(dir: &Path) -> PathBuf {
    fs::canonicalize(dir).unwrap_or_else(|_| dir.to_owned())
}

impl EngineLock {
    pub fn acquire(wf_dir: &Path) -> Result<Self, StoreError> {
        let state = wf_dir.join("state");
        fs::create_dir_all(&state)?;
        let path = state.join("engine.lock");
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)?;
        match file.try_lock() {
            Ok(()) => Ok(Self {
                _file: file,
                running: None,
            }),
            Err(TryLockError::WouldBlock) => Err(StoreError::Locked(path)),
            Err(TryLockError::Error(e)) => Err(e.into()),
        }
    }

    /// Takes the lock for an engine that runs in this process, so an edit made
    /// here is let through (the engine reloads it) where one made by another
    /// process, or by a lock taken with `acquire`, is refused.
    pub fn acquire_running(wf_dir: &Path) -> Result<Self, StoreError> {
        let mut lock = Self::acquire(wf_dir)?;
        let key = running_key(wf_dir);
        running_list().push(key.clone());
        lock.running = Some(key);
        Ok(lock)
    }

    /// Whether an engine of this process holds the lock of `wf_dir`.
    pub fn running_here(wf_dir: &Path) -> bool {
        running_list().contains(&running_key(wf_dir))
    }
}

impl Drop for EngineLock {
    fn drop(&mut self) {
        if let Some(key) = &self.running {
            let mut list = running_list();
            if let Some(i) = list.iter().position(|k| k == key) {
                list.swap_remove(i);
            }
        }
    }
}

/// Queue of one block: `state/queues/<block>/<seq>_<job>.json`, ordered by
/// `seq`; a taken job sits in `state/inflight/<block>/<seq>_<job>.json` and
/// keeps its `seq`, so a failed job goes back to exactly where it stood.
#[derive(Debug, Clone)]
pub struct Queue {
    queue_dir: PathBuf,
    inflight_dir: PathBuf,
}

impl Queue {
    pub fn open(wf_dir: &Path, block: &str) -> io::Result<Self> {
        let state = wf_dir.join("state");
        let q = Self {
            queue_dir: state.join("queues").join(block),
            inflight_dir: state.join("inflight").join(block),
        };
        fs::create_dir_all(&q.queue_dir)?;
        fs::create_dir_all(&q.inflight_dir)?;
        Ok(q)
    }

    /// Job ids in queue order.
    pub fn jobs(&self) -> io::Result<Vec<String>> {
        Ok(self.entries()?.into_iter().map(|(_, job, _)| job).collect())
    }

    /// Appends `job` with its `data` at the back.
    pub fn push(&self, job: &str, data: &[u8]) -> io::Result<()> {
        let last = self.entries()?.last().map(|e| e.0);
        // Count inflight seqs too: a returning job must not tie with a new one.
        let inflight = self.inflight_entries()?.into_iter().map(|e| e.0).max();
        let seq = last.max(inflight).map_or(0, |s| s + 1);
        write_atomic(&self.queue_path(seq, job), data)
    }

    /// Moves the front job to inflight; returns its id and data.
    pub fn take(&self) -> io::Result<Option<(String, Vec<u8>)>> {
        self.take_where(|_| true)
    }

    /// Like `take`, for the first queued job `ok` accepts.
    pub fn take_where(&self, ok: impl Fn(&str) -> bool) -> io::Result<Option<(String, Vec<u8>)>> {
        let Some((seq, job, path)) = self.entries()?.into_iter().find(|e| ok(&e.1)) else {
            return Ok(None);
        };
        let inflight = self.inflight_path(seq, &job);
        fs::rename(&path, &inflight)?;
        let data = fs::read(&inflight)?;
        Ok(Some((job, data)))
    }

    /// Puts an inflight job back at the place it was taken from, which is the
    /// front unless an earlier job is still inflight: two jobs failing at once
    /// keep their order.
    pub fn return_front(&self, job: &str) -> io::Result<()> {
        let (seq, path) = self.find_inflight(job)?;
        fs::rename(path, self.queue_path(seq, job))
    }

    /// Takes `job` out of the queue (not from inflight); false if it was not queued.
    pub fn remove(&self, job: &str) -> io::Result<bool> {
        match self.entries()?.into_iter().find(|e| e.1 == job) {
            Some((_, _, path)) => fs::remove_file(path).map(|()| true),
            None => Ok(false),
        }
    }

    /// Drops a finished inflight job.
    pub fn complete(&self, job: &str) -> io::Result<()> {
        fs::remove_file(self.find_inflight(job)?.1)
    }

    /// Job ids currently inflight.
    pub fn inflight(&self) -> io::Result<Vec<String>> {
        let mut jobs: Vec<_> = self.inflight_entries()?.into_iter().map(|e| e.1).collect();
        jobs.sort();
        Ok(jobs)
    }

    fn find_inflight(&self, job: &str) -> io::Result<(i64, PathBuf)> {
        let found = self.inflight_entries()?.into_iter().find(|e| e.1 == job);
        found
            .map(|(seq, _, path)| (seq, path))
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn queue_path(&self, seq: i64, job: &str) -> PathBuf {
        self.queue_dir.join(format!("{seq}_{job}.json"))
    }

    fn inflight_path(&self, seq: i64, job: &str) -> PathBuf {
        self.inflight_dir.join(format!("{seq}_{job}.json"))
    }

    /// `(seq, job, path)` of the queued jobs, sorted by seq then job; skips
    /// temp and foreign files.
    fn entries(&self) -> io::Result<Vec<(i64, String, PathBuf)>> {
        Self::scan(&self.queue_dir)
    }

    /// Same shape as [`Self::entries`], for the taken jobs.
    fn inflight_entries(&self) -> io::Result<Vec<(i64, String, PathBuf)>> {
        Self::scan(&self.inflight_dir)
    }

    fn scan(dir: &Path) -> io::Result<Vec<(i64, String, PathBuf)>> {
        let mut out = Vec::new();
        for e in fs::read_dir(dir)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            let parsed = name
                .strip_suffix(".json")
                .and_then(|s| s.split_once('_'))
                .and_then(|(seq, job)| Some((seq.parse().ok()?, job.to_owned())));
            if let Some((seq, job)) = parsed {
                out.push((seq, job, e.path()));
            }
        }
        out.sort();
        Ok(out)
    }
}
